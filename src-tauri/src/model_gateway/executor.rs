//! Model Gateway — 执行层与 fallback
//!
//! v0.14.0: 按候选链顺序执行，主模型失败时自动降级。

use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Manager, Runtime, Wry};

use super::{
    dispatcher::TaskClassifier,
    health::{HealthRegistry, ProbeEngine},
    registry::GatewayRegistry,
    types::{GatewayRequest, GatewayRoutingDecision, ProbeResult},
};
use crate::{
    db::DbPool,
    error::AppError,
    error_recovery::retry_with_backoff,
    llm::{adapter::GenerateRequest, service::LlmService, GenerateResponse as LlmGenerateResponse},
    ports::{LlmPort, LlmPortRequest},
};

/// v0.23.59: 活跃模型连续失败降级阈值。
///
/// 连续失败达到此值后，活跃模型不再被 `+1000` 强制置顶，
/// 让其他健康候选接管。成功 1 次即清零恢复。
/// 设为 2：容忍 1 次偶发失败（网络抖动/单次超时），2 次连续失败才降级。
const ACTIVE_MODEL_DEMOTION_THRESHOLD: u32 = 2;

/// 为补全预留的 token，避免「窗口刚好塞满、生成立刻 400」。
const CONTEXT_COMPLETION_RESERVE_TOKENS: usize = 256;

/// 候选模型上下文窗口是否装得下当前提示。
///
/// token 估算与心跳日志一致：`prompt_chars / 2`。`max_context_tokens == 0`
/// 视为未知窗口，不跳过（避免误杀未填窗口的配置）。
///
/// 路由器 `select_candidates` 也会按 `estimated_input_tokens` 过滤，但
/// `GatewayExecutor::generate` 常把该字段留 0；创作档仍会把活跃模型插回首位，
/// 工具/后台档不再插回（v0.51.6）。超窗时 19k token 续写提示曾被打到 n_ctx=8192
/// 的本地模型（Gemma 返回
/// `exceed_context_size_error`）。此函数是候选循环内的第二道闸门。
pub(crate) fn candidate_fits_prompt(max_context_tokens: u32, prompt_chars: usize) -> bool {
    if max_context_tokens == 0 {
        return true;
    }
    let prompt_tokens_est = prompt_chars / 2;
    (max_context_tokens as usize)
        >= prompt_tokens_est.saturating_add(CONTEXT_COMPLETION_RESERVE_TOKENS)
}

/// v0.99.2：从 llama.cpp 的 GPU OOM 错误里解析「prompt tokens / 需要 MB /
/// 可用 MB」，用于学习该模型实际能承载的 prompt 上限。
///
/// 典型错误：
/// `Prompt (13240 tokens) requires ~9223MB GPU memory but only ~3093MB is
/// available` `This prompt (4275 tokens) does not fit in GPU memory ...
/// requires ~4924MB ... only ~4590MB`
pub(crate) fn parse_gpu_memory_error(error: &str) -> Option<(u32, u64, u64)> {
    fn digits_before(text: &str, marker: &str) -> Option<u64> {
        let idx = text.find(marker)?;
        let rest = &text[idx + marker.len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse::<u64>().ok()
    }
    fn prompt_tokens(text: &str) -> Option<u32> {
        let lower = text.to_ascii_lowercase();
        for marker in ["prompt (", "this prompt ("] {
            if let Some(idx) = lower.find(marker) {
                let rest = &text[idx + marker.len()..];
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(n) = digits.parse::<u32>() {
                    return Some(n);
                }
            }
        }
        None
    }
    let prompt = prompt_tokens(error)?;
    let required = digits_before(error, "requires ~")?;
    let available = digits_before(error, "only ~")?;
    if required > 0 && available > 0 {
        Some((prompt, required, available))
    } else {
        None
    }
}

/// v0.99.16: 客户端 prompt token 估算（与心跳/候选容量闸门同一口径）。
///
/// 调用方已给出 `estimated_input_tokens` 时直接采用；否则按
/// `(prompt + system) chars / 2` 估算。GPU 容量学习也必须用这个值，
/// 不能用服务端 tokenizer 的 token 数（中文约 0.71 token/字）。
pub(crate) fn estimate_prompt_tokens(
    prompt_chars: usize,
    system_chars: usize,
    estimated_input_tokens: u32,
) -> u32 {
    if estimated_input_tokens > 0 {
        estimated_input_tokens
    } else {
        ((prompt_chars + system_chars) / 2) as u32
    }
}

/// 用户/看门狗取消后不得再试下一个候选。否则 600s 前端超时会再点燃本地模型。
pub(crate) fn candidate_chain_stops_on(err: &AppError) -> bool {
    matches!(err, AppError::Cancellation { .. })
}

/// 探测超时的候选是否仍要尝试：**最后一个候选不再跳过**。
///
/// 探测超时只说明端点忙（单槽推理服务在跑别的请求时，30s 探测会排在生成后面），
/// 不等于不可用；跳过它却在后面还有候选时是合理的快速回退，而把它作为最后一个
/// 候选跳过就等于整轮必然失败——真机 2026-10-07：三个端点里只有 10.62.x:17098
/// 可用，它被 5s 探测跳过，续写报「过短（0
/// 字符）」整轮失败（端点当时实际健康）。
pub(crate) fn should_attempt_after_probe_timeout(idx: usize, total: usize) -> bool {
    idx + 1 >= total
}

/// v0.99.41：预调用探测超时的健康状态。
///
/// 30s 只是探测守卫：大模型预填充 + CoT 首字常 20–60s，端点忙时会排在
/// 别的请求之后超时。与 v0.99.29 的保活探测超时同理——「慢 ≠ 不可用」，
/// 应记 `Degraded`（-20 分、保留候选资格），而不是 `Unhealthy`
/// （-1000 分且被 `is_model_available` 过滤出候选池，直到保活探测恢复）。
/// 真机 2026-12-09 Ds10 因一次 30s 预调用探测超时被判 Unhealthy，日志却
/// 仍写「5s」，后续请求直接跳过该候选。
pub(crate) fn probe_timeout_health_status() -> super::types::HealthStatus {
    super::types::HealthStatus::Degraded
}

/// v0.30.51: 空正文（含仅空白）对调用方等同失败——网关视为候选失败并继续尝试
/// 下一个候选模型。
///
/// 真机故障：推理模型 200 返回、usage 正常，但 token 全烧在
/// `reasoning_content`（CoT）上，`content` 为空（适配器 v0.30.45 不会再拿
/// 思维链顶替）。此前它被当作成功透传到 writer，计划「完成」却无正文，最终
/// 报 Fatal。此处是候选循环的产出闸门（与 `candidate_fits_prompt` 的上下文
/// 闸门互补）。
///
/// v0.80.4: 原生 function calling 的响应允许 content 为空、只有 tool_calls
/// （OpenAI 兼容端点的常见形态）。此前只看 content 会把合法的工具回合判成
/// 空正文：候选被冷却，LlmService 再走一次旧路径，工具循环每轮多烧一次
/// 调用。有 tool_calls 时不得判失败。
pub(crate) fn gateway_content_is_empty(resp: &LlmGenerateResponse) -> bool {
    resp.content.trim().is_empty() && resp.tool_calls.is_empty()
}

/// 从候选链中剔除「因连续空正文处于冷却期」的模型。
///
/// 空正文冷却模型继续留在候选链末尾会再次空转（真机 Ds10 单次可等
/// 100s+），即使有更健康的候选也会被它拖慢。返回剔除数量。
fn drop_empty_content_demoted<F>(
    candidates: &mut Vec<crate::router::RankedCandidate>,
    is_demoted: F,
) -> usize
where
    F: Fn(&str) -> bool,
{
    let before = candidates.len();
    candidates.retain(|c| !is_demoted(&c.model_id));
    before - candidates.len()
}

/// v0.99.11: 冷却过滤 + 全冷却兜底。
///
/// `candidate_count=1` 是常见配置；旧逻辑把唯一候选剔除后直接报
/// 「所有候选模型都因连续空正文进入冷却」，一次撞额度的空正文就锁死
/// 10 分钟。全部被剔除时恢复原候选做尽力而为尝试，返回
/// `(剔除数, 是否恢复)`。
fn filter_cooled_candidates_or_restore<F>(
    candidates: &mut Vec<crate::router::RankedCandidate>,
    is_cooled: F,
) -> (usize, bool)
where
    F: Fn(&str) -> bool,
{
    let original = candidates.clone();
    let dropped = drop_empty_content_demoted(candidates, is_cooled);
    if candidates.is_empty() && !original.is_empty() {
        *candidates = original;
        return (dropped, true);
    }
    (dropped, false)
}

/// v0.99.26：探测提示词缓存 TTL。
///
/// 探测提示词只在用户在「提示词」面板保存覆盖时才变化，60s 足够新；
/// 缓存换掉的是每次探测一次 `resolve_prompt`（SQLite 查询）以及 DB 忙时
/// 的 `AppConfig::load`（新建连接池 + 建表 + 查询）。
const PROBE_PROMPT_CACHE_TTL: std::time::Duration = std::time::Duration::from_secs(60);

/// v0.99.26：探测提示词的短 TTL 缓存（锁内只有一次 clone）。
#[derive(Debug, Default)]
struct ProbePromptCache {
    entry: std::sync::Mutex<Option<(std::time::Instant, String)>>,
}

impl ProbePromptCache {
    fn get(&self, now: std::time::Instant, ttl: std::time::Duration) -> Option<String> {
        let guard = self.entry.lock().ok()?;
        guard.as_ref().and_then(|(at, prompt)| {
            (now.saturating_duration_since(*at) < ttl).then(|| prompt.clone())
        })
    }

    fn put(&self, now: std::time::Instant, prompt: String) {
        if let Ok(mut guard) = self.entry.lock() {
            *guard = Some((now, prompt));
        }
    }
}

/// 网关执行器
pub struct GatewayExecutor<R: Runtime = Wry> {
    app_handle: AppHandle<R>,
    pub registry: Arc<Mutex<GatewayRegistry>>,
    classifier: TaskClassifier,
    probe_engine: ProbeEngine,
    llm_service: LlmService<R>,
    pool: DbPool,
    probe_prompt_cache: Arc<ProbePromptCache>,
}

impl<R: Runtime> Clone for GatewayExecutor<R> {
    fn clone(&self) -> Self {
        Self {
            app_handle: self.app_handle.clone(),
            registry: self.registry.clone(),
            classifier: self.classifier.clone(),
            probe_engine: self.probe_engine.clone(),
            llm_service: self.llm_service.clone(),
            pool: self.pool.clone(),
            probe_prompt_cache: self.probe_prompt_cache.clone(),
        }
    }
}

impl<R: Runtime> GatewayExecutor<R> {
    /// Issue #4: `pool` must be passed explicitly — never `state::<DbPool>()`
    /// here. When `init_db` fails, setup skips `manage(pool)` and must not
    /// construct this type.
    pub fn new(
        app_handle: AppHandle<R>,
        registry: GatewayRegistry,
        llm_service: LlmService<R>,
        pool: DbPool,
    ) -> Self {
        Self {
            app_handle,
            registry: Arc::new(Mutex::new(registry)),
            classifier: TaskClassifier::new(),
            probe_engine: ProbeEngine::new(),
            llm_service,
            pool,
            probe_prompt_cache: Arc::new(ProbePromptCache::default()),
        }
    }

    #[cfg(test)]
    fn reload_llm_config_for_test(&self) {
        self.llm_service.reload_config();
    }

    pub fn health_registry(&self) -> Arc<Mutex<HealthRegistry>> {
        self.probe_engine.registry()
    }

    fn registry_guard(&self) -> std::sync::MutexGuard<'_, GatewayRegistry> {
        // v0.26.19 Phase 2.3: 中毒锁恢复——任一持有 registry 锁的线程 panic 后，
        //   原 `.expect("registry lock poisoned")` 会让网关路由全部 panic。
        //   改用 `into_inner()` 取回内部数据，避免级联 panic；数据可能不一致
        //   但允许上层逻辑继续（健康探测/候选 fallback 仍可工作）。
        self.registry.lock().unwrap_or_else(|e| e.into_inner())
    }

    // =========================================================================
    // v0.23.66: 模型角色分配 — 按请求的角色偏好解析目标模型
    // =========================================================================

    /// 解析请求对应的角色模型。
    ///
    /// 优先级：
    /// 1. 请求显式指定 `model_role` + 用户已为该角色设置模型 + 模型健康 →
    ///    返回该模型
    /// 2. 用户未设置 → 自动分配（Tool→TTFB最快，Background→最空闲，
    ///    Creative→active）
    /// 3. 角色模型不健康 → 返回 None，让网关正常打分
    fn resolve_role_model(
        &self,
        request: &GatewayRequest,
    ) -> Option<crate::config::settings::LlmProfile> {
        let app_dir = self
            .app_handle
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default());
        let config = crate::config::AppConfig::load(&app_dir).ok()?;

        // 确定目标角色：显式指定 > TaskClass 推导
        let role = request.model_role.or_else(|| {
            Some(match TaskClassifier::classify_task(request) {
                super::types::TaskClass::LightTool => crate::config::settings::ModelRole::Tool,
                super::types::TaskClass::HeavyCreation => {
                    crate::config::settings::ModelRole::Creative
                }
                _ => crate::config::settings::ModelRole::Creative,
            })
        })?;

        // 1. 用户已为该角色设置模型 → 检查健康后返回
        // v0.26.52: 用户显式指定的角色模型允许 Unknown（刚创建尚未探测），
        // 否则设为创作模型后仍回退到旧
        // active_llm_profile，表现为「默认创作模型不生效」。
        // v0.26.54: 用户显式角色模型不再受连续失败降级阈值拦截——
        // failover 后粘性 demotion 曾让 creative 永远 fall-through，
        // Call3 候选链首位变成本地高分模型（Oblivion）。
        // 粘性 Unhealthy：用户仍指定该角色时清一次降级→Unknown，给 5s 预探测
        // 再试机会（探测失败仍会 fallback，不会卡死）。
        if let Some(profile) = config.get_model_for_role(role) {
            if !self.is_promotable_user_model(&profile.id) {
                self.clear_model_demotion(&profile.id);
            }
            // v0.73.7: 连续空正文的显式角色模型在冷却期内不置顶，
            // 交给自动分配/候选打分（否则每轮都要先等它空转一次）。
            let empty_demoted = self.empty_content_demoted(&profile.id);
            // v0.99.2：本地模型实测 GPU 容量不足以承载当前 prompt 时也不置顶；
            // 大 prompt 直接交给网关打分（通常是远端大模型）。
            let prompt_tokens = self.prompt_tokens_est(request);
            let prompt_too_large = self.prompt_limit_exceeded(&profile.id, prompt_tokens);
            if empty_demoted {
                log::warn!(
                    "[Gateway] resolve_role_model: 角色 {:?} 指定模型 {} 连续返回空正文，冷却期内跳过置顶",
                    role,
                    profile.id
                );
            } else if prompt_too_large {
                log::warn!(
                    "[Gateway] resolve_role_model: 角色 {:?} 指定模型 {} 实测 GPU 上限不足以承载 {} tokens，回退自动分配",
                    role,
                    profile.id,
                    prompt_tokens
                );
            } else if self.is_promotable_user_model(&profile.id) {
                log::info!(
                    "[Gateway] resolve_role_model: 使用角色指定模型 {:?} → {}",
                    role,
                    profile.id
                );
                return Some(profile.clone());
            } else {
                // 角色模型不在注册表 → fall through 到自动分配
                log::warn!(
                    "[Gateway] resolve_role_model: 角色 {:?} 指定模型 {} 不可置顶，回退自动分配",
                    role,
                    profile.id
                );
            }
        }

        // 2. 自动分配
        match role {
            crate::config::settings::ModelRole::Tool => {
                // 工具模型：选 TTFB 最快的可用模型（≥2 可用时避让
                // active/creative）
                self.pick_fastest_for_role(&config)
            }
            crate::config::settings::ModelRole::Background => {
                // 后台模型：避免抢占创作/当前活跃模型
                self.pick_idle_for_background(&config)
            }
            crate::config::settings::ModelRole::Creative => {
                // 创作模型：回退到 active_llm_profile
                self.llm_service.get_active_profile()
            }
        }
    }

    /// 自动分配工具模型：选 TTFB 最快的健康模型
    ///
    /// v0.30.1: 与 `pick_idle_for_background` 的避让逻辑对齐——排除当前活跃
    /// 模型与用户指定的创作模型（主创模型优先，其它角色不抢主创模型），
    /// 排除在 TTFB 排序分支与健康回退分支都生效。排除后无候选时（如单模型
    /// 场景）回退允许 active，不把 Tool 档饿死。
    fn pick_fastest_for_role(
        &self,
        config: &crate::config::AppConfig,
    ) -> Option<crate::config::settings::LlmProfile> {
        let active_id = config.active_llm_profile.as_deref();
        let creative_id = config.creative_model_id.as_deref();
        let is_active_or_creative =
            |model_id: &str| Some(model_id) == active_id || Some(model_id) == creative_id;

        // 从 capability profiles 按 TTFB 排序选最快（排除 active/creative）
        if let Some(pool_state) = self.app_handle.try_state::<crate::db::DbPool>() {
            if let Ok(profiles) =
                super::capability_store::CapabilityStore::new(pool_state.inner().clone()).load_all()
            {
                let registry = self.registry_guard();
                let mut candidates: Vec<_> = profiles
                    .iter()
                    .filter(|p| {
                        self.is_model_available(&p.model_id)
                            && registry.get(&p.model_id).is_some()
                            && !is_active_or_creative(&p.model_id)
                    })
                    .collect();
                candidates.sort_by_key(|p| p.short_ttfb_ms_p50.unwrap_or(u64::MAX));
                if let Some(fastest) = candidates.first() {
                    return registry.get(&fastest.model_id).cloned();
                }
            }
        }
        // 回退：从注册表选第一个健康的（同样排除 active/creative）
        let idle = {
            let registry = self.registry_guard();
            registry
                .enabled_generative_models()
                .into_iter()
                .find(|p| self.is_model_available(&p.id) && !is_active_or_creative(&p.id))
                .cloned()
        };
        // 最终回退：排除后无候选（如单模型场景）时允许 active，不饿死 Tool 档
        idle.or_else(|| {
            active_id.and_then(|id| {
                if self.is_model_available(id) {
                    self.registry_guard().get(id).cloned()
                } else {
                    None
                }
            })
        })
    }

    /// 自动分配后台模型：避免使用当前活跃模型和创作模型
    fn pick_idle_for_background(
        &self,
        config: &crate::config::AppConfig,
    ) -> Option<crate::config::settings::LlmProfile> {
        let registry = self.registry_guard();
        let active_id = config.active_llm_profile.as_deref();
        let creative_id = config.creative_model_id.as_deref();

        // 优先选一个非活跃、非创作的模型
        let idle = registry
            .enabled_generative_models()
            .into_iter()
            .filter(|p| {
                self.is_model_available(&p.id)
                    && Some(p.id.as_str()) != active_id
                    && Some(p.id.as_str()) != creative_id
            })
            .next()
            .cloned();

        // 回退：如果只有 active/creative 模型可用，用 active
        idle.or_else(|| {
            active_id.and_then(|id| {
                if self.is_model_available(id) {
                    registry.get(id).cloned()
                } else {
                    None
                }
            })
        })
    }

    /// v0.23.13: 从最新配置刷新网关模型注册表，确保新增/修改模型后立即可见。
    pub fn refresh_registry(&self) {
        let app_dir = self
            .app_handle
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default());
        match crate::config::AppConfig::load(&app_dir) {
            Ok(config) => {
                if let Ok(mut reg) = self.registry.lock() {
                    reg.reload(&config);
                    log::info!(
                        "[GatewayExecutor] 注册表已刷新，当前启用模型数: {}",
                        reg.inner.len()
                    );
                }
            }
            Err(e) => {
                log::warn!("[GatewayExecutor] 刷新注册表失败: {}", e);
            }
        }
    }

    /// v0.23.12: 快捷记录工作流日志
    fn workflow_log(
        &self,
        phase: impl Into<String>,
        message: impl Into<String>,
        details: Option<serde_json::Value>,
    ) {
        if let Some(logger) = self
            .app_handle
            .try_state::<std::sync::Arc<crate::workflow_logger::WorkflowLogger>>()
        {
            logger.info(phase, message, details);
        }
    }

    /// v0.23.63: 路由细节日志仅输出到控制台 debug，不写入工作流日志文件。
    /// 避免 8 次 LLM 调用产生 ~96 行 gateway 路由噪声。
    fn gateway_debug(
        &self,
        phase: &str,
        message: impl Into<String>,
        details: Option<serde_json::Value>,
    ) {
        let msg: String = message.into();
        if let Some(d) = &details {
            log::debug!("[{}] {} | {}", phase, msg, d);
        } else {
            log::debug!("[{}] {}", phase, msg);
        }
    }

    /// v0.23.13: 模型必须出现在健康注册表且状态为 Healthy/Degraded
    /// 才可用于调度。
    fn is_model_available(&self, model_id: &str) -> bool {
        let health = self.health_registry();
        if let Ok(guard) = health.lock() {
            if let Some(snap) = guard.get(model_id) {
                return matches!(
                    snap.status,
                    super::types::HealthStatus::Healthy | super::types::HealthStatus::Degraded
                );
            }
        }
        false
    }

    /// v0.26.52: 用户显式指定的角色/活跃模型是否可强制置顶。
    ///
    /// 比 `is_model_available` 更宽：允许 Unknown（刚新增尚未探测），
    /// 仍拒绝 Unhealthy。自动候选池继续走 `is_model_available`，避免未探测模型
    /// 被网关自动选中。
    ///
    /// v0.26.54: 必须仍在网关注册表（enabled）；禁用后 refresh 会移出注册表，
    /// 即使残留 Healthy 快照也不可置顶。
    ///
    /// 健康锁在嵌套块内释放后再读 registry，避免与持 registry 再锁 health
    /// 的路径死锁。
    fn is_promotable_user_model(&self, model_id: &str) -> bool {
        if self.registry_guard().get(model_id).is_none() {
            return false;
        }
        let snapshot_status = {
            let health = self.health_registry();
            health
                .lock()
                .ok()
                .and_then(|guard| guard.get(model_id).map(|s| s.status))
        };
        match snapshot_status {
            Some(status) => matches!(
                status,
                super::types::HealthStatus::Healthy
                    | super::types::HealthStatus::Degraded
                    | super::types::HealthStatus::Unknown
            ),
            // 注册表有模型但尚无健康快照：视为 Unknown，允许用户显式选择
            None => true,
        }
    }

    /// v0.26.54: 指定模型是否因连续失败达到降级阈值。
    ///
    /// 降级后该模型不再被 `+1000` 强制置顶，让其他健康候选接管。
    /// 成功 1 次或用户显式重选（`clear_model_demotion`）即清零恢复。
    /// 阈值 2：容忍 1 次偶发失败，2 次连续失败才降级。
    pub fn model_demoted(&self, model_id: &str) -> bool {
        let failures = self
            .health_registry()
            .lock()
            .ok()
            .map(|g| g.consecutive_failures(model_id))
            .unwrap_or(0);
        failures >= ACTIVE_MODEL_DEMOTION_THRESHOLD
    }

    /// v0.23.59: 当前活跃模型是否已降级（兼容旧调用点）。
    pub fn active_model_demoted(&self) -> bool {
        self.llm_service
            .get_active_profile()
            .map(|active| self.model_demoted(&active.id))
            .unwrap_or(false)
    }

    /// v0.26.54: 用户显式指定模型后清除粘性降级，让创作/活跃置顶立即恢复。
    pub fn clear_model_demotion(&self, model_id: &str) {
        if let Ok(mut guard) = self.health_registry().lock() {
            guard.clear_demotion(model_id);
        }
    }

    /// v0.23.60: 健康数据是否新鲜（<15s 前探测过）。
    ///
    /// 若为 true，网关可跳过内联 30s 预探测，直接信任缓存。
    /// 后台 keepalive 每 10s 刷新一次健康模型，保证正常运行时缓存始终新鲜。
    fn is_health_fresh(&self, model_id: &str) -> bool {
        let health = self.health_registry();
        if let Ok(guard) = health.lock() {
            if let Some(snap) = guard.get(model_id) {
                if let Some(ref ts) = snap.last_checked_at {
                    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(ts) {
                        let age_secs = chrono::Utc::now()
                            .signed_duration_since(dt.with_timezone(&chrono::Utc))
                            .num_seconds();
                        return age_secs >= 0 && age_secs < 15;
                    }
                }
            }
        }
        false
    }

    /// v0.23.60: 供 LlmService 调用的公开健康新鲜度查询。
    pub fn is_health_fresh_public(&self, model_id: &str) -> bool {
        self.is_health_fresh(model_id)
    }

    /// v0.23.59: 记录候选模型真实调用失败（探测通过但生成失败）。
    ///
    /// 标记为 Degraded（保留在候选池中受 -20 惩罚），递增连续失败计数。
    /// 这是让"能说 OK 但无法生成正文"的模型对调度器可见的关键。
    fn record_gateway_failure(
        &self,
        model_id: &str,
        model_name: &str,
        status: super::types::HealthStatus,
        error: Option<String>,
    ) {
        if let Ok(mut guard) = self.health_registry().lock() {
            guard.record_failure(model_id, model_name, status, error);
        }
    }

    /// v0.23.59: 记录候选模型成功（探测通过或真实调用成功），重置连续失败计数。
    fn record_gateway_success(&self, model_id: &str, model_name: &str) {
        if let Ok(mut guard) = self.health_registry().lock() {
            guard.record_success(model_id, model_name);
        }
    }

    /// v0.73.7: 记录一次空正文（推理模型 content 为空）失败。
    fn record_empty_content_failure(&self, model_id: &str, model_name: &str) {
        if let Ok(mut guard) = self.health_registry().lock() {
            guard.record_empty_content(model_id, model_name);
        }
    }

    /// v0.73.7: 真实非空生成成功，清零空正文连续计数。
    fn clear_empty_content_failure(&self, model_id: &str) {
        if let Ok(mut guard) = self.health_registry().lock() {
            guard.clear_empty_content_failures(model_id);
        }
    }

    /// v0.73.7: 模型是否因连续空正文处于冷却期。
    fn empty_content_demoted(&self, model_id: &str) -> bool {
        self.health_registry()
            .lock()
            .ok()
            .map(|guard| guard.empty_content_demoted(model_id))
            .unwrap_or(false)
    }

    /// v0.99.2: 模型是否因实测 GPU 容量不足以承载当前 prompt。
    fn prompt_limit_exceeded(&self, model_id: &str, prompt_tokens: u32) -> bool {
        self.health_registry()
            .lock()
            .ok()
            .map(|guard| guard.prompt_limit_exceeded(model_id, prompt_tokens))
            .unwrap_or(false)
    }

    fn record_prompt_limit_failure(
        &self,
        model_id: &str,
        model_name: &str,
        prompt_tokens: u32,
        required_mb: u64,
        available_mb: u64,
    ) {
        if let Ok(mut guard) = self.health_registry().lock() {
            guard.record_prompt_limit_failure(
                model_id,
                model_name,
                prompt_tokens,
                required_mb,
                available_mb,
            );
        }
    }

    /// v0.99.2: prompt token 估算；优先用 request.estimated_input_tokens，
    /// 缺省时按 heartbeat 口径 prompt_chars / 2。
    ///
    /// v0.99.16：必须把 system_prompt 计入。候选循环的 GPU 容量闸门用的是
    /// 「prompt + system chars / 2」，若这里只数 prompt，`resolve_role_model`
    /// 与候选打分看到的 token 数会偏小，同一请求在不同闸门得到相反结论。
    fn prompt_tokens_est(&self, request: &GatewayRequest) -> u32 {
        estimate_prompt_tokens(
            request.prompt.chars().count(),
            request
                .system_prompt
                .as_deref()
                .map(|s| s.chars().count())
                .unwrap_or(0),
            request.estimated_input_tokens,
        )
    }

    /// v0.23.59: 供 LlmService 调用的公开标记 Unhealthy 接口。
    ///
    /// `generate_with_fastest` 在 30s 预探测失败时调用此方法标记模型，
    /// 随后回退到网关候选链（自带探测 + fallback）。
    pub fn mark_unhealthy(&self, model_id: &str, model_name: &str, error: Option<String>) {
        if let Ok(mut guard) = self.health_registry().lock() {
            guard.record_failure(
                model_id,
                model_name,
                super::types::HealthStatus::Unhealthy,
                error,
            );
        }
    }

    /// v0.23.59: 供 LlmService 调用的公开标记成功接口。
    ///
    /// `generate_with_fastest` 在预探测通过后调用此方法重置连续失败计数，
    /// 恢复活跃模型的强制置顶资格。
    pub fn record_success_public(&self, model_id: &str, model_name: &str) {
        if let Ok(mut guard) = self.health_registry().lock() {
            guard.record_success(model_id, model_name);
        }
    }

    /// 选择候选模型链（v0.15.0 三维打分：算力 50% + 偏好 30% + 适配 20%）
    pub fn select_candidates(
        &self,
        request: &GatewayRequest,
        // v0.23.28: 预加载的能力档案，由异步 generate 通过 spawn_blocking 传入，
        // 避免同步 DB 查询阻塞 tokio worker 线程。
        preloaded_capability_profiles: Option<Vec<crate::model_gateway::types::CapabilityProfile>>,
    ) -> Result<GatewayRoutingDecision, AppError> {
        let routing_request = self.classifier.classify(request);
        let router = {
            let guard = self.registry_guard();
            crate::router::UnifiedModelRouter::new(guard.inner.clone())
        };

        // 先获取基础路由决策与候选链
        let mut decision = router.route(&routing_request)?;

        // 应用健康权重与任务匹配微调
        let health_registry = self.health_registry();

        // Phase 2/3: 计算请求 asset_tags 与模型 tags 的重叠，用于候选模型微调
        let request_tag_set: std::collections::HashSet<&str> =
            request.asset_tags.iter().map(|s| s.as_str()).collect();

        // 从注册表一次性取出候选模型（克隆，避免持有锁跨后续计算）
        let candidate_profiles: Vec<(f64, crate::config::settings::LlmProfile)> = {
            let registry = self.registry_guard();
            decision
                .candidates
                .iter()
                .filter_map(|c| registry.get(&c.model_id).map(|m| (c.score, m.clone())))
                .collect()
        };

        // v0.23.34: health 锁限定在块作用域内，块结束后 MutexGuard 自动释放。
        // 根因：std::sync::Mutex 不可重入，若 health 锁未释放，后续
        // is_model_available / health_registry().lock() 会自死锁 → 600s 超时。
        let prompt_tokens_est = self.prompt_tokens_est(request);
        let mut re_scored: Vec<(f64, crate::config::settings::LlmProfile)> = {
            let health = health_registry.lock().ok();
            let result: Vec<_> = candidate_profiles
                .into_iter()
                .map(|(base_score, m)| {
                    let mut score = base_score;
                    // v0.15.0 三维打分
                    // 健康状态约束
                    if let Some(ref h) = health {
                        if let Some(snapshot) = h.get(&m.id) {
                            match snapshot.status {
                                super::types::HealthStatus::Unhealthy => score -= 1000.0,
                                super::types::HealthStatus::Degraded => score -= 20.0,
                                super::types::HealthStatus::Unknown => score *= 0.5,
                                _ => {}
                            }
                        }
                        // v0.73.7: 连续空正文（推理模型 token 全烧在 CoT）的
                        // 模型在冷却期内大幅降权，避免每轮调用先等它空转。
                        if h.empty_content_demoted(&m.id) {
                            score -= 1000.0;
                        }
                        // v0.99.2: 实测 GPU 容量不足以承载当前 prompt
                        // 的本地模型
                        // 不参与本轮候选排序（避免反复 OOM / 空转）。
                        if h.prompt_limit_exceeded(&m.id, prompt_tokens_est) {
                            score -= 1000.0;
                        }
                    }

                    // Phase 2/3: 标签重叠加分（最多
                    // +10），让匹配到同类标签的模型优先
                    if !request_tag_set.is_empty() {
                        let overlap = m
                            .tags
                            .iter()
                            .filter(|t| request_tag_set.contains(t.as_str()))
                            .count() as f64;
                        score += (overlap * 3.0).min(10.0);
                    }

                    (score, m)
                })
                .collect();
            // health MutexGuard 在此块结束时释放
            result
        };
        re_scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        // ↑ health 锁已释放，is_model_available 可以安全地重新锁定
        // health_registry

        // 更新候选链顺序与 primary
        let candidates: Vec<crate::router::RankedCandidate> = re_scored
            .iter()
            .take(3)
            .map(|(score, m)| crate::router::RankedCandidate {
                model_id: m.id.clone(),
                model_name: m.name.clone(),
                score: *score,
                reason: format!("综合得分 {:.1}", score),
            })
            .collect();

        // v0.23.13: 只保留健康检查结果为可用（Healthy/Degraded）的模型。
        let candidates: Vec<_> = candidates
            .into_iter()
            .filter(|c| self.is_model_available(&c.model_id))
            .collect();

        if let Some(primary) = candidates.first() {
            decision.model_id = primary.model_id.clone();
            decision.model_name = primary.model_name.clone();
        }
        decision.candidates = candidates;

        // v0.22.0: 算力档案消费闭环（Phase D）
        // v0.22.1: 按 TaskClass 应用差异化权重（意见5）
        // v0.23.28: 能力档案由异步 generate 通过 spawn_blocking 预加载，
        // 避免同步 DB 查询阻塞 tokio worker 线程。
        if let Some(profiles) = preloaded_capability_profiles {
            if !profiles.is_empty() {
                let task_class = TaskClassifier::classify_task(request);
                let mut candidates = decision.candidates.clone();
                for c in &mut candidates {
                    if let Some(cap) = profiles.iter().find(|p| p.model_id == c.model_id) {
                        let ttfb = cap.short_ttfb_ms_p50.unwrap_or(5000) as f64;
                        let tps = cap.sustained_tps.unwrap_or(10.0);
                        let success = cap.success_rate_24h.unwrap_or(0.9);
                        let cap_score = cap.capability_score.unwrap_or(0.0);

                        let speed_bonus = if ttfb < 2000.0 {
                            5.0 * (1.0 - ttfb / 2000.0) + tps * 0.2
                        } else {
                            0.0
                        };
                        let quality_bonus = success * 3.0 + cap_score * 2.0;

                        use super::types::TaskClass;
                        c.score += match task_class {
                            TaskClass::HeavyCreation => speed_bonus * 0.2 + quality_bonus * 0.8,
                            TaskClass::LightTool => speed_bonus * 0.6 + quality_bonus * 0.4,
                            _ => speed_bonus * 0.4 + quality_bonus * 0.6,
                        };
                    }
                }
                candidates.sort_by(|a, b| {
                    b.score
                        .partial_cmp(&a.score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });

                // v0.23.10: 保证用户当前设置的活跃模型始终在候选链中（只要健康），
                // 避免路由结果完全脱离用户预期。
                if let Some(active) = self.llm_service.get_active_profile() {
                    if !candidates.iter().any(|c| c.model_id == active.id) {
                        let active_healthy = self
                            .health_registry()
                            .lock()
                            .ok()
                            .and_then(|h| h.get(&active.id).cloned())
                            .map(|s| s.status != super::types::HealthStatus::Unhealthy)
                            .unwrap_or(true);
                        if active_healthy {
                            let base_score = candidates.first().map(|c| c.score).unwrap_or(50.0);
                            candidates.push(crate::router::RankedCandidate {
                                model_id: active.id.clone(),
                                model_name: active.name.clone(),
                                score: base_score,
                                reason: "当前活跃模型兜底".to_string(),
                            });
                            candidates.sort_by(|a, b| {
                                b.score
                                    .partial_cmp(&a.score)
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            });
                        }
                    }
                }

                decision.candidates = candidates;
            }
        }

        log::debug!(
            "[Gateway] select_candidates: 能力档案段结束, 候选={}",
            decision.candidates.len()
        );

        // v0.23.66: 角色模型优先 — 若请求有角色偏好且用户为该角色指定了模型，
        // 用角色模型替代 active_llm_profile 做强制置顶。
        // 未指定角色时回退到现有 active 逻辑，保持完全向后兼容。
        let role_profile = self.resolve_role_model(request);
        let is_role = role_profile.is_some();
        let promotion_profile = role_profile.or_else(|| self.llm_service.get_active_profile());

        // v0.23.13: 活跃模型强制置顶。v0.23.32: 每步 Mutex 前后加标记诊断。
        // v0.23.59: 连续失败达阈值时跳过强制置顶，交给候选打分选择。
        // v0.23.66: 若已解析到角色模型，使用角色模型；否则回退 active。
        // v0.26.54: 用户显式角色模型（创作/工具/后台）不受粘性降级影响——
        // 否则 failover 到本地模型后，设好的创作模型永远进不了候选链首位。
        // 降级仅约束「自动活跃模型」置顶；Unhealthy 仍由 is_promotable 拒绝。
        if let Some(ref promote) = promotion_profile {
            log::debug!("[Gateway] select_candidates: 置顶模型={}", promote.id);
            let empty_demoted = self.empty_content_demoted(&promote.id);
            let demoted = !is_role && self.model_demoted(&promote.id);
            if empty_demoted {
                // v0.73.7: 显式角色模型不受普通粘性降级约束，但连续空正文
                // 是功能性问题（模型无法产出正文），必须让出首位。
                log::warn!(
                    "[Gateway] select_candidates: 模型 {} 连续返回空正文，冷却期内跳过置顶",
                    promote.id
                );
            } else if demoted {
                let failures = self
                    .health_registry()
                    .lock()
                    .ok()
                    .map(|g| g.consecutive_failures(&promote.id))
                    .unwrap_or(0);
                log::warn!(
                    "[Gateway] select_candidates: 活跃模型 {} 连续失败 {} 次，跳过强制置顶",
                    promote.id,
                    failures
                );
            } else if self.is_promotable_user_model(&promote.id) {
                if self.registry_guard().get(&promote.id).is_some() {
                    log::debug!("[Gateway] select_candidates: 注册表查询成功");
                    let mut candidates = decision.candidates.clone();
                    candidates.retain(|c| c.model_id != promote.id);
                    let top_score = candidates.first().map(|c| c.score).unwrap_or(50.0);
                    let reason = if is_role {
                        format!(
                            "角色模型({:?})强制优先",
                            request
                                .model_role
                                .unwrap_or(crate::config::settings::ModelRole::Creative)
                        )
                    } else {
                        "当前活跃模型强制优先".to_string()
                    };
                    let promote_candidate = crate::router::RankedCandidate {
                        model_id: promote.id.clone(),
                        model_name: promote.name.clone(),
                        score: top_score + 1000.0,
                        reason,
                    };
                    candidates.insert(0, promote_candidate);
                    decision.model_id = promote.id.clone();
                    decision.model_name = promote.name.clone();
                    decision.candidates = candidates;
                    log::debug!(
                        "[Gateway] select_candidates: 强制使用{}模型 {} (score={})",
                        if is_role { "角色" } else { "活跃" },
                        promote.id,
                        top_score + 1000.0
                    );
                }
            } else {
                log::warn!(
                    "[Gateway] select_candidates: {}模型 {} 不可用，继续按网关打分选择",
                    if is_role { "角色" } else { "活跃" },
                    promote.id
                );
            }
        }

        log::debug!(
            "[Gateway] select_candidates 返回, {} 个候选",
            decision.candidates.len()
        );
        Ok(decision)
    }

    /// 创作档 / 未指定档：把当前活跃模型抬到候选链首位。
    ///
    /// 工具档、后台档已经由 `select_candidates` 按角色置顶。禁止再把创作/
    /// 当前模型盖回去——否则管理 Agent 与资产回流会挤占主创同一台机
    /// （v0.51.6，诊断 2026-08-20 Qwren127 600s）。
    pub(crate) fn apply_active_model_front(
        &self,
        request: &GatewayRequest,
        decision: &mut GatewayRoutingDecision,
    ) {
        if matches!(
            request.model_role,
            Some(crate::config::settings::ModelRole::Tool)
                | Some(crate::config::settings::ModelRole::Background)
        ) {
            return;
        }

        // v0.23.12: 用户当前设置的活跃模型应该作为第一候选，避免路由器选一个
        // 用户没预期的模型（尤其是旧模型或算力档案看起来“快”但实际挂起的模型）。
        // v0.23.59: 连续失败达阈值时跳过再提升，select_candidates
        // 已不强制置顶。 v0.26.54: 再提升与 select_candidates
        // 对齐——允许 Unknown；若活跃模型同时是
        // 用户指定的创作角色，忽略粘性降级（与角色置顶契约一致）。
        let Some(active) = self.llm_service.get_active_profile() else {
            return;
        };
        let is_explicit_creative = {
            let app_dir = self
                .app_handle
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default());
            crate::config::AppConfig::load(&app_dir)
                .ok()
                .and_then(|c| c.creative_model_id)
                .as_deref()
                == Some(active.id.as_str())
        };
        if !is_explicit_creative && self.model_demoted(&active.id) {
            let failures = self
                .health_registry()
                .lock()
                .ok()
                .map(|g| g.consecutive_failures(&active.id))
                .unwrap_or(0);
            log::warn!(
                "[Gateway] generate: 活跃模型 {} 连续失败 {} 次，跳过候选链首位提升",
                active.id,
                failures
            );
            return;
        }
        if decision.candidates.first().map(|c| c.model_id.as_str()) == Some(active.id.as_str()) {
            return;
        }
        if let Some(pos) = decision
            .candidates
            .iter()
            .position(|c| c.model_id == active.id)
        {
            let item = decision.candidates.remove(pos);
            decision.candidates.insert(0, item);
            log::debug!("[Gateway] 将活跃模型 {} 提升至候选链首位", active.id);
        } else if self.registry_guard().get(&active.id).is_some()
            && self.is_promotable_user_model(&active.id)
        {
            // Unhealthy 已被 is_promotable 拒绝；Unknown/Healthy/Degraded
            // 允许插回首位，由后续 30s 预探测验证连通性。
            decision.candidates.insert(
                0,
                crate::router::RankedCandidate {
                    model_id: active.id.clone(),
                    model_name: active.name.clone(),
                    score: decision.candidates.first().map(|c| c.score).unwrap_or(50.0) + 1000.0,
                    reason: if is_explicit_creative {
                        "创作角色模型优先".to_string()
                    } else {
                        "当前活跃模型优先".to_string()
                    },
                },
            );
            log::debug!("[Gateway] 将活跃模型 {} 插入候选链首位", active.id);
        }
    }

    /// v0.23 TriShot：选取「最快可用模型」profile，用于 Call 1 路由合成器。
    ///
    /// 策略：从所有 enabled 模型中，按算力档案 `short_ttfb_ms_p50` 升序 +
    /// `success_rate_24h` 降序排序，剔除 Unhealthy。无算力档案时回退到
    /// `select_candidates`（让网关三维打分兜底）。最终都失败则回退 active
    /// profile。
    pub fn select_fastest_profile(&self) -> Option<crate::config::settings::LlmProfile> {
        // v0.23.66: 工具模型优先 — 若用户设置了工具模型且健康，优先使用。
        // select_fastest_profile 主要用于 TriShot Call 1（路由合成），属于 Tool
        // 角色。
        let app_dir = self
            .app_handle
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default());
        if let Ok(config) = crate::config::AppConfig::load(&app_dir) {
            if let Some(tool_model) =
                config.get_model_for_role(crate::config::settings::ModelRole::Tool)
            {
                if self.is_model_available(&tool_model.id)
                    && self.registry_guard().get(&tool_model.id).is_some()
                    && !self.model_demoted(&tool_model.id)
                {
                    log::info!(
                        "[Gateway] select_fastest_profile: 使用工具模型 {}",
                        tool_model.id
                    );
                    return Some(tool_model.clone());
                }
            }
        }

        let active = self.llm_service.get_active_profile();

        // v0.23.13: 用户 explicit 设置的活跃模型无条件优先（只要健康检查未判定
        // Unhealthy）。 这是为了避免 TriShot Call 1
        // 等「最快模型」路径绕过用户当前设置的模型，
        // 连接到用户未预期或实际不可用的模型。
        // v0.23.59: 连续失败达阈值时跳过短路，走 TTFB 排序选其他候选。
        if let Some(ref active_profile) = active {
            let active_available = self.is_model_available(&active_profile.id);
            let active_in_registry = self.registry_guard().get(&active_profile.id).is_some();
            let active_demoted = self.active_model_demoted();
            if active_in_registry && active_available && !active_demoted {
                log::info!(
                    "[Gateway] select_fastest_profile: 无条件使用当前活跃模型 {}",
                    active_profile.id
                );
                log::debug!(
                    "[Gateway] select_fastest_profile: 无条件使用当前活跃模型 {}",
                    active_profile.id
                );
                return self.registry_guard().get(&active_profile.id).cloned();
            } else if active_demoted {
                log::warn!(
                    "[Gateway] select_fastest_profile: 活跃模型 {} 连续失败已降级，走 TTFB 排序",
                    active_profile.id
                );
            }
        }

        // 1) 优先用算力档案按 TTFB 选最快模型
        if let Some(pool) = self.app_handle.try_state::<crate::db::DbPool>() {
            if let Ok(profiles) =
                super::capability_store::CapabilityStore::new(pool.inner().clone()).load_all()
            {
                let health = self.health_registry();
                let health_guard = health.lock().ok();

                // v0.23.14: 排序键改为 (ttfb_bucket, -capability_score,
                // -success_rate, id) ttfb_bucket 将 TTFB 按 20%
                // 宽度分桶，同桶内按能力分降序，
                // 避免"快 1ms 但质量差 10 倍"的模型被选中。
                let mut ranked: Vec<(u64, f64, f64, String)> = profiles
                    .iter()
                    .filter(|cap| cap.status != super::types::HealthStatus::Unhealthy)
                    .filter_map(|cap| {
                        // 只保留 registry 中存在且 enabled 的模型
                        self.registry_guard().get(&cap.model_id)?;
                        let ttfb = cap.short_ttfb_ms_p50.unwrap_or(10_000);
                        let success = cap.success_rate_24h.unwrap_or(0.0);
                        let cap_score = cap.capability_score.unwrap_or(0.0);
                        // 若有健康快照且 Unhealthy 则跳过（双保险）
                        if let Some(ref h) = health_guard {
                            if let Some(snap) = h.get(&cap.model_id) {
                                if snap.status == super::types::HealthStatus::Unhealthy {
                                    return None;
                                }
                            }
                        }
                        // 分桶：每 200ms 一桶，同桶内能力分高的优先
                        let ttfb_bucket = (ttfb / 200) * 200;
                        Some((ttfb_bucket, -cap_score, -success, cap.model_id.clone()))
                    })
                    .collect();
                ranked.sort_by(|a, b| {
                    a.0.cmp(&b.0) // ttfb_bucket 升序
                        .then_with(|| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)) // -cap_score 升序（即 cap_score 降序）
                        .then_with(|| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
                    // -success 降序
                });

                if let Some((fastest_ttfb, _, _, fastest_id)) = ranked.first() {
                    // v0.23.12: 用户当前设置的活跃模型优先使用：
                    // 1) 活跃模型无算力档案（用户刚添加或从未探测），直接用它；
                    // 2) 活跃模型有档案且 TTFB 不比最快模型差太多（<= 3x 且至少
                    //    3000ms），用它；
                    // 3) 否则才回退到全局最快模型。
                    if let Some(ref active_profile) = active {
                        let active_healthy = health_guard
                            .as_ref()
                            .and_then(|h| h.get(&active_profile.id))
                            .map(|s| s.status != super::types::HealthStatus::Unhealthy)
                            .unwrap_or(true);
                        if active_healthy {
                            let active_cap =
                                profiles.iter().find(|p| p.model_id == active_profile.id);
                            let prefer_active = match active_cap {
                                Some(cap)
                                    if cap.status != super::types::HealthStatus::Unhealthy =>
                                {
                                    let active_ttfb = cap.short_ttfb_ms_p50.unwrap_or(10_000);
                                    let threshold = (*fastest_ttfb * 3).max(3000);
                                    active_ttfb <= threshold
                                }
                                // 没有算力档案时，优先使用用户 explicit 设置的活跃模型
                                None => true,
                                _ => false,
                            };
                            if prefer_active {
                                let active_ttfb =
                                    active_cap.and_then(|c| c.short_ttfb_ms_p50).unwrap_or(0);
                                log::info!(
                                    "[Gateway] select_fastest_profile: 偏好使用当前活跃模型 {} (ttfb_p50={}ms, fastest={}ms)",
                                    active_profile.id, active_ttfb, fastest_ttfb
                                );
                                return self.registry_guard().get(&active_profile.id).cloned();
                            }
                        }
                    }

                    if let Some(profile) = self.registry_guard().get(fastest_id).cloned() {
                        log::info!(
                            "[Gateway] select_fastest_profile: 选中 {} (ttfb_p50={}ms)",
                            profile.id,
                            profiles
                                .iter()
                                .find(|p| &p.model_id == fastest_id)
                                .and_then(|p| p.short_ttfb_ms_p50)
                                .unwrap_or(0)
                        );
                        return Some(profile);
                    }
                }
            }
        }

        // 2) 无算力档案：用 select_candidates 走网关三维打分兜底
        let req = super::types::GatewayRequest::for_fast_routing(String::new(), "tri-shot-router");
        if let Ok(decision) = self.select_candidates(&req, None) {
            if let Some(primary) = decision.candidates.first() {
                if let Some(profile) = self.registry_guard().get(&primary.model_id).cloned() {
                    log::info!(
                        "[Gateway] select_fastest_profile (无档案兜底): 选中 {} (score={:.1})",
                        profile.id,
                        primary.score
                    );
                    return Some(profile);
                }
            }
        }

        // 3) 最终回退：active profile
        log::warn!("[Gateway] select_fastest_profile: 回退到 active profile");
        self.llm_service.get_active_profile()
    }

    /// 统一生成入口：选择候选链并顺序执行 fallback
    pub async fn generate(&self, request: GatewayRequest) -> Result<LlmGenerateResponse, AppError> {
        let request_id = request.request_id.clone();
        let trace_store = self
            .app_handle
            .try_state::<crate::tracing::TraceStore>()
            .map(|s| s.inner().clone());
        if let (Some(trace_id), Some(store)) = (request.trace_id.as_ref(), trace_store.as_ref()) {
            let _ = store.add_step(trace_id, "gateway.generate", "model_gateway");
            let _ = store.associate_request_id(trace_id, &request_id);
        }
        log::debug!("[Gateway] generate.enter request_id={}", request_id);

        // v0.23.28: 用 spawn_blocking 预加载能力档案（同步 DB 查询），
        // 连接池满时不会阻塞 tokio worker 线程导致 Call 3 hang住。
        let pool = self.pool.clone();
        let capability_profiles = tokio::task::spawn_blocking(move || {
            super::capability_store::CapabilityStore::new(pool)
                .load_all()
                .ok()
        })
        .await
        .unwrap_or(None);
        log::debug!(
            "[Gateway] 能力档案加载完成: {} 条",
            capability_profiles.as_ref().map(|v| v.len()).unwrap_or(0)
        );

        log::debug!("[Gateway] 开始 select_candidates");
        let mut decision = self.select_candidates(&request, capability_profiles)?;
        log::debug!(
            "[Gateway] select_candidates 完成: 候选数={}",
            decision.candidates.len()
        );

        // v0.26.0: 记录候选链信息到 trace
        if let (Some(trace_id), Some(store)) = (request.trace_id.as_ref(), trace_store.as_ref()) {
            let candidate_ids: Vec<String> = decision
                .candidates
                .iter()
                .map(|c| c.model_id.clone())
                .collect();
            let _ = store.record_step_detail(trace_id, 0, |step| {
                step.details = Some(serde_json::json!({
                    "candidates": candidate_ids,
                    "primary_model": decision.candidates.first().map(|c| c.model_id.clone()),
                    "candidate_count": decision.candidates.len(),
                }));
            });
        }

        self.apply_active_model_front(&request, &mut decision);

        let candidates_before_filter = decision.candidates.len();
        // v0.99.11: 冷却过滤可能把唯一候选（candidate_count=1 的常见配置）
        // 全部剔除；旧行为直接失败并把应用锁死 10 分钟。全冷却时恢复候选兜底。
        let (dropped, restored_all) =
            filter_cooled_candidates_or_restore(&mut decision.candidates, |id| {
                self.empty_content_demoted(id)
            });
        if dropped > 0 {
            log::warn!(
                "[Gateway] 跳过 {} 个因连续空正文处于冷却期的候选（原 {} 个）",
                dropped,
                candidates_before_filter
            );
            self.workflow_log(
                "gateway.generate.candidate_skip_empty_demoted",
                format!(
                    "跳过 {} 个连续空正文冷却候选（原 {}）",
                    dropped, candidates_before_filter
                ),
                Some(serde_json::json!({
                    "request_id": request.request_id,
                    "dropped": dropped,
                    "before": candidates_before_filter,
                    "after": if restored_all { candidates_before_filter } else { decision.candidates.len() },
                })),
            );
        }

        log::debug!(
            "[Gateway] 候选链已确定（剔除空正文冷却后），共 {} 个模型",
            decision.candidates.len()
        );

        if restored_all {
            log::warn!(
                "[Gateway] 所有 {} 个候选都在空正文冷却期，恢复候选做兜底尝试（不再直接失败）",
                decision.candidates.len()
            );
            self.workflow_log(
                "gateway.generate.candidate_restore_cooled",
                format!(
                    "全部 {} 个候选处于空正文冷却，恢复候选兜底",
                    decision.candidates.len()
                ),
                Some(serde_json::json!({
                    "request_id": request.request_id,
                    "restored": decision.candidates.len(),
                })),
            );
        }

        if decision.candidates.is_empty() {
            return Err(AppError::Internal {
                message: "没有可用的模型候选".to_string(),
            });
        }

        let mut last_error: Option<AppError> = None;
        log::debug!(
            "[Gateway] 进入候选链循环, {} 个候选项",
            decision.candidates.len()
        );
        // v0.73.13: 创作链路会并发发起多个 generate，可见消息里带上请求前缀
        // 才能把交错打印的候选链分开（完整 id 仍在 details 里）。
        let request_tag: String = request.request_id.chars().take(8).collect();
        for (idx, candidate) in decision.candidates.iter().enumerate() {
            self.workflow_log(
                "gateway.generate.candidate_try",
                format!("尝试候选 [{}/{}] req={}: {} ({})", idx + 1, decision.candidates.len(), request_tag, candidate.model_name, candidate.model_id),
                Some(serde_json::json!({"request_id": request.request_id, "idx": idx, "model_id": candidate.model_id})),
            );
            let profile = self.registry_guard().get(&candidate.model_id).cloned();
            let Some(profile) = profile else {
                continue;
            };

            let prompt_chars = request.prompt.chars().count()
                + request
                    .system_prompt
                    .as_deref()
                    .map(|s| s.chars().count())
                    .unwrap_or(0);
            if !candidate_fits_prompt(profile.max_context_length, prompt_chars) {
                let est = prompt_chars / 2;
                log::warn!(
                    "[Gateway] 候选 [{}/{}] {} 上下文窗口 {} tokens 装不下当前提示（约 {} tokens / {} 字符），跳过",
                    idx + 1,
                    decision.candidates.len(),
                    candidate.model_id,
                    profile.max_context_length,
                    est,
                    prompt_chars
                );
                self.workflow_log(
                    "gateway.generate.candidate_skip_context",
                    format!(
                        "跳过候选 {}：上下文 {} < 估算 {} tokens",
                        candidate.model_name, profile.max_context_length, est
                    ),
                    Some(serde_json::json!({
                        "request_id": request.request_id,
                        "idx": idx,
                        "model_id": candidate.model_id,
                        "max_context_length": profile.max_context_length,
                        "prompt_chars": prompt_chars,
                        "prompt_tokens_est": est,
                    })),
                );
                last_error = Some(AppError::Internal {
                    message: format!(
                        "模型 {} 上下文窗口 {} tokens 装不下当前提示（约 {} tokens）",
                        candidate.model_name, profile.max_context_length, est
                    ),
                });
                continue;
            }

            let prompt_est = self.prompt_tokens_est(&request);
            if self.prompt_limit_exceeded(&candidate.model_id, prompt_est) {
                log::warn!(
                    "[Gateway] 候选 [{}/{}] {} 实测 GPU 容量上限装不下当前提示（约 {} tokens / {} 字符），跳过",
                    idx + 1,
                    decision.candidates.len(),
                    candidate.model_id,
                    prompt_est,
                    prompt_chars
                );
                self.workflow_log(
                    "gateway.generate.candidate_skip_gpu_limit",
                    format!(
                        "跳过候选 {}：实测 GPU prompt 上限不足",
                        candidate.model_name
                    ),
                    Some(serde_json::json!({
                        "request_id": request.request_id,
                        "idx": idx,
                        "model_id": candidate.model_id,
                        "prompt_tokens_est": prompt_est,
                    })),
                );
                last_error = Some(AppError::Internal {
                    message: format!(
                        "模型 {} 实测 GPU 容量不适配当前提示（约 {} tokens）",
                        candidate.model_name, prompt_est
                    ),
                });
                continue;
            }

            // v0.23.47: 调用模型前必须实时检测连接是否正常
            // （v0.99.11: 30s 超时/64 tokens，避免大推理模型忙时误判）。
            // v0.23.60: 若后台 keepalive
            // 已保持健康数据新鲜（<15s），跳过内联探测，
            // 直接信任缓存。keepalive 每 10s 刷新一次，保证正常运行时 0ms
            // 延迟。
            let health_fresh = self.is_health_fresh(&candidate.model_id);
            let probe_passed = if health_fresh {
                log::debug!(
                    "[Gateway] 候选 [{}] 健康数据新鲜（<15s），跳过内联探测",
                    idx + 1
                );
                true
            } else {
                let probe_request_id = format!("pre-call-probe-{}", &candidate.model_id);
                let probe_profile = profile.clone();
                let probe_service = self.llm_service.clone();
                // v0.99.11: 5s/4 tokens 对大推理模型必然误判（预填充 + CoT
                // 首字常 20–60s）。与 keepalive 对齐到 30s/64 tokens。
                let probe_result =
                    tokio::time::timeout(std::time::Duration::from_secs(30), async {
                        let (_, result) = probe_service
                            .generate_with_profile_and_request_id(
                                &probe_profile.id,
                                "Respond with exactly the word OK.".to_string(),
                                Some(64),
                                Some(0.0),
                                Some("pre-call-probe"),
                                Some(probe_request_id),
                                Some(30),
                                Some(0),
                            )
                            .await;
                        result
                    })
                    .await;
                match probe_result {
                    Ok(Ok(_resp)) => {
                        log::debug!("[Gateway] 候选 [{}] 实时探测通过", idx + 1);
                        self.record_gateway_success(&candidate.model_id, &candidate.model_name);
                        true
                    }
                    Ok(Err(e)) => {
                        log::warn!(
                            "[Gateway] 候选 [{}/{}] {} 实时探测失败，跳过: {}",
                            idx + 1,
                            decision.candidates.len(),
                            candidate.model_id,
                            e
                        );
                        self.record_gateway_failure(
                            &candidate.model_id,
                            &candidate.model_name,
                            super::types::HealthStatus::Unhealthy,
                            Some(e.to_string()),
                        );
                        last_error = Some(e);
                        false
                    }
                    Err(_elapsed) => {
                        if should_attempt_after_probe_timeout(idx, decision.candidates.len()) {
                            // 探测超时只说明端点**忙**
                            // （单槽推理服务在跑别的请求时，30s 探测会排在
                            // 生成之后），不等于不可用；
                            // 作为最后一个
                            // 候选不再跳过，交给真实调用（自带 60s
                            // 超时与重试）判定。
                            // 真机 2026-10-07：唯一健康端点被探测跳过 →
                            // 全部候选
                            // 失败 → 续写整轮失败。
                            log::warn!(
                                "[Gateway] 候选 [{}/{}] {} 实时探测超时（30s），最后候选仍尝试一次",
                                idx + 1,
                                decision.candidates.len(),
                                candidate.model_id
                            );
                            true
                        } else {
                            log::warn!(
                                "[Gateway] 候选 [{}/{}] {} 实时探测超时（30s），跳过",
                                idx + 1,
                                decision.candidates.len(),
                                candidate.model_id
                            );
                            self.record_gateway_failure(
                                &candidate.model_id,
                                &candidate.model_name,
                                probe_timeout_health_status(),
                                Some("pre-call probe timeout (30s)".to_string()),
                            );
                            last_error = Some(AppError::Internal {
                                message: format!("模型 {} 实时探测超时", candidate.model_name),
                            });
                            false
                        }
                    }
                }
            }; // end probe_passed assignment

            if !probe_passed {
                continue;
            }

            // 实际调用底层 LlmService 的按 profile 执行接口，透传
            // response_format 以支持 OpenAI/Ollama 的 JSON mode。
            // v0.23.65: 透传请求级 system_prompt（writer_system 写作准则）。
            let max_retries = request.max_retries_override.unwrap_or(1);
            let candidate_idx = idx + 1;
            let trace_id_for_retry = request.trace_id.clone();
            let outcome = retry_with_backoff(
                || {
                    let service = self.llm_service.clone();
                    let profile_id = profile.id.clone();
                    let prompt = request.prompt.clone();
                    let max_tokens = request.max_tokens;
                    let temperature = request.temperature;
                    let context_label_owned = request.context_label.clone();
                    let request_id = request.request_id.clone();
                    let timeout_override = request.timeout_seconds_override;
                    let retries_override = Some(0u32); // 网关外层接管重试，内层不再重复
                    let response_format = request.response_format;
                    let system_prompt = request.system_prompt.clone();
                    let trace_id = trace_id_for_retry.clone();
                    let tools = request.tools.clone();
                    async move {
                        let (_, result) = service
                            .generate_with_profile_and_request_id_with_format(
                                &profile_id,
                                prompt,
                                max_tokens,
                                temperature,
                                context_label_owned.as_deref(),
                                Some(request_id),
                                timeout_override,
                                retries_override,
                                response_format,
                                system_prompt,
                                trace_id,
                                tools,
                            )
                            .await;
                        result
                    }
                },
                max_retries,
                200,
                2000,
                &format!(
                    "gateway.generate candidate [{}/{}] {}",
                    candidate_idx,
                    decision.candidates.len(),
                    candidate.model_id
                ),
            )
            .await;
            match outcome.into_result() {
                Ok(resp) if gateway_content_is_empty(&resp) => {
                    // v0.30.51: 推理模型可能返回 200 但 content 为空（token
                    // 全部 消耗在 reasoning_content/CoT
                    // 上，例如 max_tokens 在推理阶段
                    // 耗尽）。空正文对调用方等同失败——此前它被当作成功一路透传到
                    // writer 步骤，导致计划"完成"却无正文，最终报 Fatal。
                    // 这里视为候选失败：标记 Degraded
                    // 并继续尝试下一个候选模型。
                    let e = AppError::Internal {
                        message: format!("模型 {} 返回了空内容", candidate.model_name),
                    };
                    log::warn!(
                        "[Gateway] 模型 {} 返回空内容（第 {}/{} 候选），视为失败并尝试下一个候选",
                        candidate.model_id,
                        candidate_idx,
                        decision.candidates.len()
                    );
                    self.record_gateway_failure(
                        &candidate.model_id,
                        &candidate.model_name,
                        super::types::HealthStatus::Degraded,
                        Some(e.to_string()),
                    );
                    // v0.73.7: 空正文单独记账——探测成功不能清零，连续 2 次后
                    // 冷却期内不再优先选择，避免每轮调用都先等它空转。
                    self.record_empty_content_failure(&candidate.model_id, &candidate.model_name);
                    last_error = Some(e);
                    continue;
                }
                Ok(resp) => {
                    // v0.23.59: 真实调用成功，重置连续失败计数，
                    // 恢复强制置顶资格
                    self.record_gateway_success(&candidate.model_id, &candidate.model_name);
                    // v0.73.7: 真实非空正文才清空空正文冷却
                    self.clear_empty_content_failure(&candidate.model_id);
                    if let (Some(trace_id), Some(store)) =
                        (request.trace_id.as_ref(), trace_store.as_ref())
                    {
                        let _ = store.record_step_detail(trace_id, 0, |step| {
                            step.model_id = Some(candidate.model_id.clone());
                            step.provider = candidate
                                .model_name
                                .split('/')
                                .next()
                                .map(|s| s.to_string());
                        });
                        let _ = store.finish_last_step(trace_id, "completed", None);
                    }
                    return Ok(resp);
                }
                Err(e) => {
                    log::warn!(
                        "[Gateway] 模型 {} 调用失败（第 {} 候选，含重试）: {}",
                        candidate.model_id,
                        candidate_idx,
                        e
                    );
                    if let Some((tokens, required_mb, available_mb)) =
                        parse_gpu_memory_error(&e.to_string())
                    {
                        // v0.99.16：学习上限必须与闸门比较使用同一单位。
                        // 服务端 tokens 来自本地模型的 tokenizer（中文实测约
                        // 0.71 token/字，2026-11-24 真机 10,275 字符 → 7,346
                        // tokens），而候选闸门用客户端估算（chars / 2）。若直接
                        // 存服务端 tokens，学到的上限（约 6.8k）永远高于随后
                        // 请求的估算值（约 5.1k）——v0.99.2 的容量路由因此从未
                        // 触发，同一天连续 8 次重撞 OOM。这里改用与闸门同一个
                        // `prompt_tokens_est` 折算上限。
                        let prompt_est = self.prompt_tokens_est(&request).max(1);
                        log::warn!(
                            "[Gateway] 学习 GPU 容量上限: model={} prompt_tokens={} prompt_tokens_est={} required_mb={} available_mb={}",
                            candidate.model_id,
                            tokens,
                            prompt_est,
                            required_mb,
                            available_mb
                        );
                        self.record_prompt_limit_failure(
                            &candidate.model_id,
                            &candidate.model_name,
                            prompt_est,
                            required_mb,
                            available_mb,
                        );
                    }
                    // v0.23.59: 真实调用失败标记 Degraded（保留在候选池受 -20
                    // 惩罚）， 递增连续失败计数。这是让"
                    // 能说 OK 但无法生成正文"的模型
                    // 对调度器可见的关键——下次 generate 不再强制置顶它。
                    self.record_gateway_failure(
                        &candidate.model_id,
                        &candidate.model_name,
                        super::types::HealthStatus::Degraded,
                        Some(e.to_string()),
                    );
                    if candidate_chain_stops_on(&e) {
                        return Err(e);
                    }
                    last_error = Some(e);
                    continue;
                }
            }
        }

        // v0.26.0: 网关失败时标记 trace 步骤失败
        if let (Some(trace_id), Some(store)) = (request.trace_id.as_ref(), trace_store.as_ref()) {
            let error_msg = last_error
                .as_ref()
                .map(|e| e.to_string())
                .unwrap_or_else(|| "所有候选模型均调用失败".to_string());
            let _ = store.finish_last_step(trace_id, "failed", Some(error_msg));
        }

        Err(last_error.unwrap_or_else(|| AppError::Internal {
            message: "所有候选模型均调用失败".to_string(),
        }))
    }

    /// v0.99.26：探测提示词（60s 缓存）。
    fn resolve_probe_prompt(&self) -> String {
        let now = std::time::Instant::now();
        if let Some(prompt) = self.probe_prompt_cache.get(now, PROBE_PROMPT_CACHE_TTL) {
            return prompt;
        }
        let prompt = self.resolve_probe_prompt_uncached();
        self.probe_prompt_cache.put(now, prompt.clone());
        prompt
    }

    /// 探测提示词的真实解析顺序（仅在缓存未命中时执行）。
    fn resolve_probe_prompt_uncached(&self) -> String {
        let from_registry = self
            .app_handle
            .try_state::<crate::db::DbPool>()
            .and_then(|pool| {
                crate::prompts::registry::resolve_prompt(pool.inner(), "model_gateway_probe").ok()
            });
        from_registry
            .or_else(|| {
                // v0.18.1 修复：使用 app_data_dir() 而非 current_dir()
                let app_dir = self
                    .app_handle
                    .path()
                    .app_data_dir()
                    .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default());
                crate::config::AppConfig::load(&app_dir)
                    .ok()
                    .and_then(|cfg| {
                        if cfg.probe_prompt_override.is_empty() {
                            None
                        } else {
                            Some(cfg.probe_prompt_override.clone())
                        }
                    })
            })
            .unwrap_or_else(|| "Respond with exactly the word OK.".to_string())
    }

    /// 轻量探测：用极短 prompt 测试模型可用性
    ///
    /// v0.26.54: 禁用模型（不在 enabled 注册表）直接拒绝，不发起 LLM 调用。
    /// keepalive/retry 可能仍持有旧健康快照；本闸门是探测咽喉点。
    pub async fn probe_model(&self, model_id: &str) -> Result<ProbeResult, AppError> {
        let profile = self
            .registry_guard()
            .get(model_id)
            .cloned()
            .ok_or_else(|| AppError::Internal {
                message: format!("模型 {} 不存在或已禁用", model_id),
            })?;
        if !profile.enabled {
            return Err(AppError::Internal {
                message: format!("模型 {} 已禁用，跳过探测", model_id),
            });
        }

        // v0.17.1: 优先从 PromptRegistry 读取，回退到
        // AppConfig.probe_prompt_override，
        // 最后回退到内置默认。让前端能在「提示词」面板编辑探测 prompt。
        // v0.99.26: 解析结果缓存 60s。真机单日 15,584 次探测每次都查
        // SQLite；DB 忙时还会回退 AppConfig::load（新建连接池），
        // 单日 3,324 次 `[AppConfig] Loaded from SQLite` 就是这条路径。
        let probe_prompt = self.resolve_probe_prompt();

        let request = GenerateRequest {
            prompt: probe_prompt,
            // v0.99.11: 4 → 64。推理模型对「Respond with exactly the word OK」
            // 也会先产出思维链；4 tokens 会让 content 必然为空。探测只关心
            // 端点是否可达，给足最小思考余量即可（DeepSeek 2 tokens 就答 OK）。
            max_tokens: Some(64),
            temperature: Some(0.0),
            ..Default::default()
        };

        let start = std::time::Instant::now();
        let (_, result) = self
            .llm_service
            .generate_with_profile_and_request_id(
                &profile.id,
                request.prompt,
                request.max_tokens,
                request.temperature,
                Some("model_gateway_probe"),
                Some(format!("probe-{}", model_id)),
                Some(30),
                Some(0),
            )
            .await;
        match result {
            Ok(resp) => {
                let duration_ms = start.elapsed().as_millis() as u64;
                let total_tokens = resp.tokens_used.max(1);
                let ttft_ms = duration_ms / 3; // v0.15.0: 粗略估计，
                                               // 真实TTFB由benchmark.
                                               // rs流式基准提供
                let tps = if duration_ms > ttft_ms {
                    total_tokens as f64 * 1000.0 / (duration_ms - ttft_ms).max(1) as f64
                } else {
                    0.0
                };
                let result = ProbeResult {
                    success: true,
                    ttft_ms,
                    total_tokens,
                    duration_ms,
                    tps,
                    error: None,
                };
                self.probe_engine
                    .record_probe(&profile, &result, &self.pool);
                Ok(result)
            }
            Err(e) => {
                let result = ProbeResult {
                    success: false,
                    ttft_ms: 0,
                    total_tokens: 0,
                    duration_ms: start.elapsed().as_millis() as u64,
                    tps: 0.0,
                    error: Some(e.to_string()),
                };
                self.probe_engine
                    .record_probe(&profile, &result, &self.pool);
                Ok(result)
            }
        }
    }

    /// v0.15.0: 启动时运行流式基准（短+长任务），结果写入 capability_store
    /// 供 select_candidates 三维打分使用。真实 TTFB/TPS 替换旧 probe 魔法数。
    pub async fn run_initial_benchmark(&self) {
        use crate::model_gateway::{benchmark::StreamBenchmark, capability_store::CapabilityStore};

        let app_dir = self
            .app_handle
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default());
        let profiles = StreamBenchmark::load_enabled_profiles(&app_dir);
        if profiles.is_empty() {
            log::info!("[GatewayExecutor] 无启用模型，跳过基准");
            return;
        }
        log::info!(
            "[GatewayExecutor] 启动首轮流式基准（{} 个模型）",
            profiles.len()
        );

        let benchmarker = StreamBenchmark::new(self.pool.clone());
        let store = CapabilityStore::new(self.pool.clone());

        for profile in &profiles {
            log::info!("[GatewayExecutor] 基准短任务 {}...", profile.name);
            let short = benchmarker.run_benchmark(profile, false).await;
            log::info!("[GatewayExecutor] 基准长任务 {}...", profile.name);
            let long = benchmarker.run_benchmark(profile, true).await;

            let mut cap = crate::model_gateway::types::CapabilityProfile {
                model_id: profile.id.clone(),
                short_ttfb_ms_p50: short.real_ttfb_ms,
                long_ttfb_ms_p50: long.real_ttfb_ms,
                sustained_tps: long.sustained_tps,
                short_output_tps: short.sustained_tps,
                success_rate_24h: Some(if short.success && long.success {
                    1.0
                } else {
                    0.5
                }),
                last_full_benchmark_at: Some(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs() as i64,
                ),
                benchmark_sample_count: 1,
                status: crate::model_gateway::types::HealthStatus::Unknown,
                ..Default::default()
            };
            // v0.23.14: 从实测数据合成 speed/quality/capability 三个分数
            cap.compute_scores();
            if let Err(e) = store.upsert(&cap) {
                log::error!("[GatewayExecutor] 保存算力档案失败 {}: {}", profile.id, e);
            } else {
                log::info!(
                    "[GatewayExecutor] 算力档案已保存 {}: 长TTFB={:?}ms TPS={:?}",
                    profile.name,
                    long.real_ttfb_ms,
                    long.sustained_tps
                );
            }
        }
        log::info!("[GatewayExecutor] 首轮基准完成");
    }
}

#[async_trait::async_trait]
impl<R: Runtime> LlmPort for GatewayExecutor<R> {
    async fn generate(&self, request: LlmPortRequest) -> Result<LlmGenerateResponse, AppError> {
        let gateway_request = super::types::GatewayRequest {
            prompt: request.prompt,
            agent_id: request.agent_id,
            task: request.task,
            complexity: Some(request.complexity),
            budget_priority: request.budget_priority,
            speed_priority: request.speed_priority,
            estimated_input_tokens: request.estimated_input_tokens,
            max_tokens: request.max_tokens,
            temperature: request.temperature,
            stream: false,
            request_id: request.request_id,
            context_label: request.context_label,
            timeout_seconds_override: request.timeout_seconds_override,
            max_retries_override: request.max_retries_override,
            intent_verb: request.intent_verb,
            intent_object: request.intent_object,
            asset_tags: request.asset_tags,
            discovered_asset_ids: request.discovered_asset_ids,
            response_format: request.response_format,
            system_prompt: request.system_prompt,
            model_role: request.model_role,
            trace_id: request.trace_id,
            tools: request.tools,
        };
        self.generate(gateway_request).await
    }

    fn select_fastest_profile(&self) -> Option<crate::config::settings::LlmProfile> {
        self.select_fastest_profile()
    }

    fn is_health_fresh(&self, model_id: &str) -> bool {
        self.is_health_fresh_public(model_id)
    }

    fn mark_unhealthy(&self, model_id: &str, model_name: &str, error: Option<String>) {
        self.mark_unhealthy(model_id, model_name, error);
    }

    fn record_success(&self, model_id: &str, model_name: &str) {
        self.record_success_public(model_id, model_name);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, OnceLock};

    use super::*;
    use crate::{
        config::settings::{
            LlmProfile, LlmProvider, ModelCapability, ModelKind, ModelSource, QualityTier,
            SpeedTier,
        },
        db::connection::create_test_pool,
        llm::service::LlmService,
        router::{UnifiedModel, UnifiedModelRegistry},
    };

    #[test]
    fn probe_prompt_cache_expires_after_ttl() {
        let cache = ProbePromptCache::default();
        let now = std::time::Instant::now();
        assert!(cache.get(now, PROBE_PROMPT_CACHE_TTL).is_none());
        cache.put(now, "Respond with exactly the word OK.".to_string());
        assert_eq!(
            cache.get(
                now + std::time::Duration::from_secs(5),
                PROBE_PROMPT_CACHE_TTL
            ),
            Some("Respond with exactly the word OK.".to_string())
        );
        // 超过 TTL 后必须重新解析（用户可能刚改了探测提示词）
        assert!(cache
            .get(now + PROBE_PROMPT_CACHE_TTL, PROBE_PROMPT_CACHE_TTL)
            .is_none());
    }

    #[test]
    fn probe_timeout_is_degraded_not_unhealthy() {
        // v0.99.41：30s 预调用探测超时只说明端点忙，不等于不可用。
        // 记 Unhealthy 会被 `is_model_available` 过滤出候选池（-1000），
        // 直到保活探测恢复；应记 Degraded 保留候选资格（-20）。
        assert_eq!(
            probe_timeout_health_status(),
            super::super::types::HealthStatus::Degraded
        );
        // 最后一个候选仍要尝试（真机 2026-10-07 唯一健康端点被探测跳过）。
        assert!(should_attempt_after_probe_timeout(2, 3));
        assert!(!should_attempt_after_probe_timeout(0, 3));
    }

    #[test]
    fn drop_empty_content_demoted_filters_only_marked_models() {
        let mut candidates = vec![
            crate::router::RankedCandidate {
                model_id: "empty".into(),
                model_name: "Empty".into(),
                score: 90.0,
                reason: "test".into(),
            },
            crate::router::RankedCandidate {
                model_id: "healthy".into(),
                model_name: "Healthy".into(),
                score: 80.0,
                reason: "test".into(),
            },
        ];
        let dropped = drop_empty_content_demoted(&mut candidates, |id| id == "empty");
        assert_eq!(dropped, 1);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].model_id, "healthy");

        let mut all_empty = vec![crate::router::RankedCandidate {
            model_id: "empty".into(),
            model_name: "Empty".into(),
            score: 90.0,
            reason: "test".into(),
        }];
        let dropped = drop_empty_content_demoted(&mut all_empty, |_| true);
        assert_eq!(dropped, 1);
        assert!(all_empty.is_empty());
    }

    #[test]
    fn all_cooled_candidates_are_restored_instead_of_hard_failure() {
        let candidate = |id: &str| crate::router::RankedCandidate {
            model_id: id.into(),
            model_name: id.into(),
            score: 90.0,
            reason: "test".into(),
        };

        // 唯一候选被冷却：恢复原候选，不再让整条链路判死
        let mut only = vec![candidate("only")];
        let (dropped, restored) = filter_cooled_candidates_or_restore(&mut only, |_| true);
        assert_eq!(dropped, 1);
        assert!(restored);
        assert_eq!(only.len(), 1);
        assert_eq!(only[0].model_id, "only");

        // 有健康候选时照常剔除冷却项
        let mut mixed = vec![candidate("cold"), candidate("warm")];
        let (dropped, restored) =
            filter_cooled_candidates_or_restore(&mut mixed, |id| id == "cold");
        assert_eq!(dropped, 1);
        assert!(!restored);
        assert_eq!(mixed.len(), 1);
        assert_eq!(mixed[0].model_id, "warm");

        // 原本就没有候选：保持为空，由调用方报「没有可用的模型候选」
        let mut empty: Vec<crate::router::RankedCandidate> = vec![];
        let (dropped, restored) = filter_cooled_candidates_or_restore(&mut empty, |_| true);
        assert_eq!(dropped, 0);
        assert!(!restored);
        assert!(empty.is_empty());
    }

    #[test]
    fn candidate_fits_prompt_skips_8k_window_for_19k_token_continue() {
        // 诊断：续写第26章 prompt ≈24559 字符 / 估算 12279 tokens，Gemma
        // n_ctx=8192。
        assert!(
            !candidate_fits_prompt(8192, 24559),
            "8k 窗口不得接下约 12k token 的续写提示"
        );
        assert!(
            !candidate_fits_prompt(8192, 23270),
            "complete() 路径同样超窗"
        );
    }

    #[test]
    fn candidate_fits_prompt_accepts_cloud_128k_and_short_local() {
        assert!(candidate_fits_prompt(128000, 24559));
        assert!(candidate_fits_prompt(8192, 100));
    }

    #[test]
    fn probe_timeout_still_attempts_last_candidate() {
        // 最后一个候选被探测超时 → 仍要真打一次（真机 2026-10-07 单一健康端点
        // 被跳过导致整轮续写失败）
        assert!(should_attempt_after_probe_timeout(0, 1));
        assert!(should_attempt_after_probe_timeout(2, 3));
        // 后面还有候选 → 保持快速回退，不浪费一次可能的 60s 等待
        assert!(!should_attempt_after_probe_timeout(0, 3));
        assert!(!should_attempt_after_probe_timeout(1, 3));
    }

    #[test]
    fn candidate_fits_prompt_unknown_window_does_not_skip() {
        assert!(candidate_fits_prompt(0, 24559));
    }

    #[test]
    fn candidate_chain_stops_on_cancellation_not_timeout() {
        assert!(candidate_chain_stops_on(&AppError::cancelled("生成已取消")));
        assert!(!candidate_chain_stops_on(&AppError::LlmTimeout {
            message: "LLM call timed out after 300000ms".into(),
            elapsed_ms: 300000,
        }));
    }

    // ===== 故障注入：空正文候选回退（v0.30.51 真机故障）=====

    fn gateway_response(content: &str) -> LlmGenerateResponse {
        LlmGenerateResponse {
            content: content.to_string(),
            model: "deepseek-v4".into(),
            tokens_used: 2048,
            cost: 0.0,
            tool_calls: vec![],
        }
    }

    #[test]
    fn empty_or_whitespace_content_counts_as_candidate_failure() {
        assert!(gateway_content_is_empty(&gateway_response("")));
        assert!(gateway_content_is_empty(&gateway_response("   \n\t ")));
    }

    #[test]
    fn reasoning_only_empty_content_triggers_next_candidate() {
        // 适配器 v0.30.45 已保证 reasoning_content 不会出现在 content 里；
        // 网关据此把「只有思维链」的响应判为候选失败，继续下一个候选，
        // 而不是把空正文透传给 writer。
        let resp = gateway_response("");
        assert!(gateway_content_is_empty(&resp));
    }

    #[test]
    fn non_empty_prose_is_not_a_candidate_failure() {
        assert!(!gateway_content_is_empty(&gateway_response(
            "血雾还没落尽，苏会山向西跨院踉跄。"
        )));
        // 前后空白不影响判定（只有全空白才算失败）。
        assert!(!gateway_content_is_empty(&gateway_response(" 正文 ")));
    }

    #[test]
    fn empty_content_with_tool_calls_is_not_a_candidate_failure() {
        // 原生 function calling 的合法形态：content 为空，动作在 tool_calls。
        // 网关不得把它当成空正文候选去冷却/重试。
        let mut resp = gateway_response("");
        resp.tool_calls = vec![crate::llm::adapter::ToolCall {
            id: "call-1".into(),
            name: "board_write".into(),
            arguments: serde_json::json!({"zone": "draft", "key": "第2章"}),
        }];
        assert!(!gateway_content_is_empty(&resp));

        // 空白 content + tool_calls 同样合法。
        let mut resp = gateway_response("   \n\t ");
        resp.tool_calls = vec![crate::llm::adapter::ToolCall {
            id: "call-2".into(),
            name: "board_read".into(),
            arguments: serde_json::json!({}),
        }];
        assert!(!gateway_content_is_empty(&resp));
    }

    /// mock_app 共享同一 app_data_dir；写 config 的契约测试必须串行。
    fn mock_app_config_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn test_profile(id: &str, name: &str) -> LlmProfile {
        LlmProfile {
            id: id.to_string(),
            name: name.to_string(),
            description: None,
            provider: LlmProvider::OpenAI,
            model_source: ModelSource::default(),
            model: "gpt-4".to_string(),
            api_key: String::new(),
            api_base: None,
            is_local_model: false,
            max_tokens: 1024,
            temperature: 0.7,
            top_p: None,
            frequency_penalty: None,
            presence_penalty: None,
            timeout_seconds: 30,
            is_default: false,
            enabled: true,
            kind: ModelKind::Chat,
            capabilities: vec![ModelCapability::Chat],
            max_context_length: 8192,
            quality_tier: QualityTier::Medium,
            speed_tier: SpeedTier::Normal,
            cost_per_1k_input: None,
            cost_per_1k_output: None,
            tags: vec![],
            supports_system_prompt: true,
            system_prompt_override: None,
            supports_streaming: true,
            knowledge_cutoff: None,
            reasoning_effort: None,
        }
    }

    fn test_executor(
        registry: GatewayRegistry,
    ) -> (
        GatewayExecutor<tauri::test::MockRuntime>,
        tauri::App<tauri::test::MockRuntime>,
    ) {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let pool = create_test_pool().unwrap();
        let llm = LlmService::new(handle.clone());
        let executor = GatewayExecutor::new(handle, registry, llm, pool);
        (executor, app)
    }

    #[test]
    fn test_select_candidates_returns_healthy_model() {
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile(
            "test-model",
            "Test Model",
        )));
        let (executor, _app) = test_executor(GatewayRegistry::new(registry_inner));
        executor.record_success_public("test-model", "Test Model");

        let request = crate::model_gateway::types::GatewayRequest::for_fast_routing(
            "hello".to_string(),
            "test-agent",
        );
        let decision = executor.select_candidates(&request, None).unwrap();

        assert!(!decision.candidates.is_empty());
        assert_eq!(decision.candidates[0].model_id, "test-model");
        assert_eq!(decision.candidates[0].model_name, "Test Model");
    }

    #[test]
    fn test_select_candidates_empty_registry_errors() {
        let (executor, _app) = test_executor(GatewayRegistry::default());
        let request = crate::model_gateway::types::GatewayRequest::for_fast_routing(
            "hello".to_string(),
            "test-agent",
        );
        let err = executor.select_candidates(&request, None).unwrap_err();
        assert!(
            err.to_string().contains("没有满足任务"),
            "unexpected error: {}",
            err
        );
    }

    #[test]
    fn test_mark_unhealthy_makes_model_unavailable() {
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("m", "M")));
        let (executor, _app) = test_executor(GatewayRegistry::new(registry_inner));

        executor.record_success_public("m", "M");
        assert!(executor.is_model_available("m"));

        executor.mark_unhealthy("m", "M", Some("down".to_string()));
        assert!(!executor.is_model_available("m"));
    }

    /// v0.26.52: 刚加入注册表、尚无健康快照的模型对用户显式选择可置顶，
    /// 但对自动候选池仍不可用。
    #[test]
    fn test_promotable_allows_unknown_without_health_snapshot() {
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("new-m", "New")));
        let (executor, _app) = test_executor(GatewayRegistry::new(registry_inner));

        assert!(
            !executor.is_model_available("new-m"),
            "Unknown/no-snapshot must stay out of auto candidate pool"
        );
        assert!(
            executor.is_promotable_user_model("new-m"),
            "user-selected role/active model must promote before probe completes"
        );
    }

    #[test]
    fn test_promotable_rejects_unhealthy() {
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("bad", "Bad")));
        let (executor, _app) = test_executor(GatewayRegistry::new(registry_inner));
        executor.mark_unhealthy("bad", "Bad", Some("down".to_string()));
        assert!(!executor.is_promotable_user_model("bad"));
    }

    fn save_two_model_creative_config(
        app: &tauri::App<tauri::test::MockRuntime>,
        creative_id: &str,
        other_id: &str,
    ) {
        let app_dir = app
            .handle()
            .path()
            .app_data_dir()
            .expect("mock app_data_dir");
        std::fs::create_dir_all(&app_dir).ok();
        let mut config = crate::config::AppConfig::default();
        config.llm_profiles.clear();
        config
            .add_llm_profile(test_profile(creative_id, creative_id))
            .unwrap();
        config
            .add_llm_profile(test_profile(other_id, other_id))
            .unwrap();
        config
            .set_model_for_role(crate::config::settings::ModelRole::Creative, creative_id)
            .unwrap();
        config.set_active_llm_profile(creative_id).unwrap();
        config.save(&app_dir).unwrap();
    }

    fn save_three_role_config(
        app: &tauri::App<tauri::test::MockRuntime>,
        creative_id: &str,
        tool_id: &str,
        background_id: &str,
    ) {
        let app_dir = app
            .handle()
            .path()
            .app_data_dir()
            .expect("mock app_data_dir");
        std::fs::create_dir_all(&app_dir).ok();
        let mut config = crate::config::AppConfig::default();
        config.llm_profiles.clear();
        config
            .add_llm_profile(test_profile(creative_id, creative_id))
            .unwrap();
        config
            .add_llm_profile(test_profile(tool_id, tool_id))
            .unwrap();
        config
            .add_llm_profile(test_profile(background_id, background_id))
            .unwrap();
        config
            .set_model_for_role(crate::config::settings::ModelRole::Creative, creative_id)
            .unwrap();
        config
            .set_model_for_role(crate::config::settings::ModelRole::Tool, tool_id)
            .unwrap();
        config
            .set_model_for_role(
                crate::config::settings::ModelRole::Background,
                background_id,
            )
            .unwrap();
        config.set_active_llm_profile(creative_id).unwrap();
        config.save(&app_dir).unwrap();
    }

    /// v0.26.54: 连续失败达阈值后 clear_model_demotion 必须恢复可置顶。
    #[test]
    fn test_clear_model_demotion_restores_promotable() {
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("ds", "Deepseek")));
        let (executor, _app) = test_executor(GatewayRegistry::new(registry_inner));

        executor.mark_unhealthy("ds", "Deepseek", Some("timeout".into()));
        executor.mark_unhealthy("ds", "Deepseek", Some("timeout".into()));
        assert!(executor.model_demoted("ds"));
        assert!(!executor.is_promotable_user_model("ds"));

        executor.clear_model_demotion("ds");
        assert!(!executor.model_demoted("ds"));
        assert!(
            executor.is_promotable_user_model("ds"),
            "user re-select must restore Unknown promotable after sticky demotion"
        );
    }

    /// v0.26.54 契约：粘性 Unhealthy 的显式创作模型在 resolve/select 时
    /// 自动清降级并置顶，给 30s 预探测再试机会（不必等用户再次点选）。
    #[test]
    fn test_resolve_role_model_auto_clears_sticky_unhealthy_creative() {
        let _guard = mock_app_config_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("creative-x", "CX")));
        registry_inner.register(UnifiedModel::Generative(test_profile("local-fast", "LF")));
        let (executor, app) = test_executor(GatewayRegistry::new(registry_inner));
        save_two_model_creative_config(&app, "creative-x", "local-fast");
        executor.record_success_public("local-fast", "LF");

        executor.mark_unhealthy("creative-x", "CX", Some("fail1".into()));
        executor.mark_unhealthy("creative-x", "CX", Some("fail2".into()));
        assert!(executor.model_demoted("creative-x"));
        assert!(!executor.is_promotable_user_model("creative-x"));

        let mut req = crate::model_gateway::types::GatewayRequest::for_fast_routing(
            "写一段正文".to_string(),
            "trishot-writer",
        );
        req.task = crate::router::TaskType::CreativeWriting;
        req.model_role = Some(crate::config::settings::ModelRole::Creative);

        assert_eq!(
            executor
                .resolve_role_model(&req)
                .as_ref()
                .map(|p| p.id.as_str()),
            Some("creative-x"),
            "resolve must auto-clear sticky Unhealthy for still-selected creative"
        );
        assert!(
            executor.is_promotable_user_model("creative-x"),
            "after resolve clear, creative must be Unknown-promotable"
        );
        let decision = executor.select_candidates(&req, None).unwrap();
        assert_eq!(
            decision.candidates.first().map(|c| c.model_id.as_str()),
            Some("creative-x"),
            "creative role must be forced to candidate[0] after sticky clear"
        );
    }

    /// v0.26.54 契约：Degraded + 连续失败≥阈值时，显式创作角色仍置顶。
    /// （旧逻辑用 failure count 拦截 resolve_role_model，导致 Call3
    /// 用本地模型。）
    #[test]
    fn test_demoted_degraded_creative_still_promoted() {
        let _guard = mock_app_config_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("creative-x", "CX")));
        registry_inner.register(UnifiedModel::Generative(test_profile("local-fast", "LF")));
        let (executor, app) = test_executor(GatewayRegistry::new(registry_inner));
        save_two_model_creative_config(&app, "creative-x", "local-fast");

        // Degraded failures (still promotable) but past demotion threshold
        executor.record_gateway_failure(
            "creative-x",
            "CX",
            crate::model_gateway::types::HealthStatus::Degraded,
            Some("gen fail 1".into()),
        );
        executor.record_gateway_failure(
            "creative-x",
            "CX",
            crate::model_gateway::types::HealthStatus::Degraded,
            Some("gen fail 2".into()),
        );
        assert!(executor.model_demoted("creative-x"));
        assert!(
            executor.is_promotable_user_model("creative-x"),
            "Degraded remains promotable for user-explicit models"
        );

        let mut req = crate::model_gateway::types::GatewayRequest::for_fast_routing(
            "写一段正文".to_string(),
            "trishot-writer",
        );
        req.task = crate::router::TaskType::CreativeWriting;
        req.model_role = Some(crate::config::settings::ModelRole::Creative);

        assert_eq!(
            executor
                .resolve_role_model(&req)
                .as_ref()
                .map(|p| p.id.as_str()),
            Some("creative-x"),
            "demotion threshold must not drop explicit creative role"
        );
        let decision = executor.select_candidates(&req, None).unwrap();
        assert_eq!(
            decision.candidates.first().map(|c| c.model_id.as_str()),
            Some("creative-x"),
            "select_candidates must force creative role to front despite demotion"
        );
    }

    /// v0.26.54 契约：旧模型 Y 粘性降级后，用户改设创作模型为 X，
    /// 下一轮 creative resolve 必须用 X（不等待 Y 成功清零）。
    #[test]
    fn test_user_sets_creative_x_overrides_demoted_y() {
        let _guard = mock_app_config_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("model-y", "Y")));
        registry_inner.register(UnifiedModel::Generative(test_profile("model-x", "X")));
        let (executor, app) = test_executor(GatewayRegistry::new(registry_inner));

        executor.record_gateway_failure(
            "model-y",
            "Y",
            crate::model_gateway::types::HealthStatus::Degraded,
            Some("fail1".into()),
        );
        executor.record_gateway_failure(
            "model-y",
            "Y",
            crate::model_gateway::types::HealthStatus::Degraded,
            Some("fail2".into()),
        );
        assert!(executor.model_demoted("model-y"));

        // 用户在幕后改设创作模型为 X（等价 set_active_model / save_settings）
        save_two_model_creative_config(&app, "model-x", "model-y");
        executor.clear_model_demotion("model-x");
        executor.record_success_public("model-x", "X");

        let mut req = crate::model_gateway::types::GatewayRequest::for_fast_routing(
            "续写".to_string(),
            "trishot-writer",
        );
        req.task = crate::router::TaskType::CreativeWriting;
        req.model_role = Some(crate::config::settings::ModelRole::Creative);

        assert_eq!(
            executor
                .resolve_role_model(&req)
                .as_ref()
                .map(|p| p.id.as_str()),
            Some("model-x"),
            "user-selected creative X must win over sticky demotion on Y"
        );
        let decision = executor.select_candidates(&req, None).unwrap();
        assert_eq!(
            decision.candidates.first().map(|c| c.model_id.as_str()),
            Some("model-x"),
            "candidate chain must promote creative X, not demoted Y"
        );
        assert!(
            executor.model_demoted("model-y"),
            "Y demotion state may remain; it must not affect creative X routing"
        );
    }

    /// v0.26.54 契约：禁用模型不在注册表 → probe_model 拒绝且不发起调用。
    #[tokio::test]
    async fn test_probe_model_rejects_missing_or_disabled() {
        let (executor, _app) = test_executor(GatewayRegistry::default());
        let err = executor.probe_model("gone").await.unwrap_err();
        assert!(
            err.to_string().contains("不存在") || err.to_string().contains("禁用"),
            "unexpected: {}",
            err
        );
    }

    /// v0.26.54 契约：禁用后 refresh_registry 使模型不可选、不可置顶。
    #[test]
    fn test_disabled_model_not_selected_after_registry_reload() {
        let _guard = mock_app_config_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("keep", "Keep")));
        registry_inner.register(UnifiedModel::Generative(test_profile("drop", "Drop")));
        let (executor, app) = test_executor(GatewayRegistry::new(registry_inner));
        executor.record_success_public("keep", "Keep");
        executor.record_success_public("drop", "Drop");

        let app_dir = app.handle().path().app_data_dir().expect("app_data_dir");
        std::fs::create_dir_all(&app_dir).ok();
        let mut config = crate::config::AppConfig::default();
        config.llm_profiles.clear();
        config
            .add_llm_profile(test_profile("keep", "Keep"))
            .unwrap();
        let mut drop = test_profile("drop", "Drop");
        drop.enabled = false;
        config.add_llm_profile(drop).unwrap();
        config.set_active_llm_profile("keep").unwrap();
        config.save(&app_dir).unwrap();

        executor.refresh_registry();

        assert!(
            executor.registry_guard().get("drop").is_none(),
            "disabled model must leave gateway registry"
        );
        assert!(
            !executor.is_promotable_user_model("drop"),
            "disabled model must not be promotable"
        );

        let request = crate::model_gateway::types::GatewayRequest::for_fast_routing(
            "hello".to_string(),
            "test-agent",
        );
        let decision = executor.select_candidates(&request, None).unwrap();
        assert!(
            decision.candidates.iter().all(|c| c.model_id != "drop"),
            "disabled model must not appear in generation candidates: {:?}",
            decision.candidates
        );
    }

    /// v0.30.1 契约：≥2 个可用生成模型时，Tool 档自动分配必须排除
    /// active/creative 模型（主创模型优先，其它角色不抢主创模型），
    /// 与 pick_idle_for_background 既有避让逻辑对齐。
    #[test]
    fn test_tool_role_excludes_active_when_multiple_models() {
        let _guard = mock_app_config_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("lead-model", "Lead")));
        registry_inner.register(UnifiedModel::Generative(test_profile("aux-model", "Aux")));
        let (executor, app) = test_executor(GatewayRegistry::new(registry_inner));
        // active = creative = lead-model；aux-model 未指派任何角色
        save_two_model_creative_config(&app, "lead-model", "aux-model");
        executor.record_success_public("lead-model", "Lead");
        executor.record_success_public("aux-model", "Aux");

        let mut req = crate::model_gateway::types::GatewayRequest::for_fast_routing(
            "提取章节 JSON".to_string(),
            "genesis-producer",
        );
        req.model_role = Some(crate::config::settings::ModelRole::Tool);

        let resolved = executor.resolve_role_model(&req);
        assert_eq!(
            resolved.as_ref().map(|p| p.id.as_str()),
            Some("aux-model"),
            "≥2 可用生成模型时 Tool 档不得解析到 active/creative 模型 lead-model"
        );
    }

    /// v0.30.1 契约：单模型场景下 Tool 档必须回退到唯一可用模型，
    /// 不得因避让逻辑把 Tool 档饿死。
    #[test]
    fn test_tool_role_falls_back_to_active_when_single_model() {
        let _guard = mock_app_config_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("solo-model", "Solo")));
        let (executor, app) = test_executor(GatewayRegistry::new(registry_inner));

        let app_dir = app.handle().path().app_data_dir().expect("app_data_dir");
        std::fs::create_dir_all(&app_dir).ok();
        let mut config = crate::config::AppConfig::default();
        config.llm_profiles.clear();
        config
            .add_llm_profile(test_profile("solo-model", "Solo"))
            .unwrap();
        config.set_active_llm_profile("solo-model").unwrap();
        config
            .set_model_for_role(crate::config::settings::ModelRole::Creative, "solo-model")
            .unwrap();
        config.save(&app_dir).unwrap();
        executor.record_success_public("solo-model", "Solo");

        let mut req = crate::model_gateway::types::GatewayRequest::for_fast_routing(
            "提取章节 JSON".to_string(),
            "genesis-producer",
        );
        req.model_role = Some(crate::config::settings::ModelRole::Tool);

        let resolved = executor.resolve_role_model(&req);
        assert_eq!(
            resolved.as_ref().map(|p| p.id.as_str()),
            Some("solo-model"),
            "单模型时 Tool 档必须回退到唯一可用的 active 模型"
        );
    }

    /// v0.51.6 契约：用户为工具档指定了独立模型时，generate 不得把
    /// 当前/创作模型再抬到候选链首位（管理 Agent 不得挤占主创）。
    #[test]
    fn apply_active_front_does_not_steal_explicit_tool_role() {
        let _guard = mock_app_config_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("qwren", "Qwren127")));
        registry_inner.register(UnifiedModel::Generative(test_profile("gemma", "Gemma 4")));
        registry_inner.register(UnifiedModel::Generative(test_profile(
            "qwen-bg", "Qwen 3.8",
        )));
        let (executor, app) = test_executor(GatewayRegistry::new(registry_inner));
        save_three_role_config(&app, "qwren", "gemma", "qwen-bg");
        executor.reload_llm_config_for_test();
        executor.record_success_public("qwren", "Qwren127");
        executor.record_success_public("gemma", "Gemma 4");
        executor.record_success_public("qwen-bg", "Qwen 3.8");

        let mut req = crate::model_gateway::types::GatewayRequest::for_fast_routing(
            "归纳资产 JSON".to_string(),
            "agency_producer",
        );
        req.model_role = Some(crate::config::settings::ModelRole::Tool);

        let mut decision = executor.select_candidates(&req, None).unwrap();
        assert_eq!(
            decision.candidates.first().map(|c| c.model_id.as_str()),
            Some("gemma"),
            "select_candidates 须先置顶工具档 Gemma"
        );
        executor.apply_active_model_front(&req, &mut decision);
        assert_eq!(
            decision.candidates.first().map(|c| c.model_id.as_str()),
            Some("gemma"),
            "generate 不得把创作模型 Qwren 盖回工具档链头"
        );
    }

    /// v0.51.6 契约：后台档（编辑审计 / 资产回流）指定独立模型后，
    /// 不得被当前创作模型挤到同一台机。
    #[test]
    fn apply_active_front_does_not_steal_explicit_background_role() {
        let _guard = mock_app_config_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("qwren", "Qwren127")));
        registry_inner.register(UnifiedModel::Generative(test_profile("gemma", "Gemma 4")));
        registry_inner.register(UnifiedModel::Generative(test_profile(
            "qwen-bg", "Qwen 3.8",
        )));
        let (executor, app) = test_executor(GatewayRegistry::new(registry_inner));
        save_three_role_config(&app, "qwren", "gemma", "qwen-bg");
        executor.reload_llm_config_for_test();
        executor.record_success_public("qwren", "Qwren127");
        executor.record_success_public("gemma", "Gemma 4");
        executor.record_success_public("qwen-bg", "Qwen 3.8");

        let mut req = crate::model_gateway::types::GatewayRequest::for_fast_routing(
            "从正文提取角色".to_string(),
            "记忆-内容分析",
        );
        req.model_role = Some(crate::config::settings::ModelRole::Background);

        let mut decision = executor.select_candidates(&req, None).unwrap();
        assert_eq!(
            decision.candidates.first().map(|c| c.model_id.as_str()),
            Some("qwen-bg"),
            "select_candidates 须先置顶后台档 Qwen"
        );
        executor.apply_active_model_front(&req, &mut decision);
        assert_eq!(
            decision.candidates.first().map(|c| c.model_id.as_str()),
            Some("qwen-bg"),
            "generate 不得把创作模型 Qwren 盖回后台档链头"
        );
    }

    /// v0.51.6 回归：创作档仍把当前/创作模型抬到首位。
    #[test]
    fn apply_active_front_still_promotes_creative_role() {
        let _guard = mock_app_config_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("qwren", "Qwren127")));
        registry_inner.register(UnifiedModel::Generative(test_profile("gemma", "Gemma 4")));
        registry_inner.register(UnifiedModel::Generative(test_profile(
            "qwen-bg", "Qwen 3.8",
        )));
        let (executor, app) = test_executor(GatewayRegistry::new(registry_inner));
        save_three_role_config(&app, "qwren", "gemma", "qwen-bg");
        executor.reload_llm_config_for_test();
        executor.record_success_public("qwren", "Qwren127");
        executor.record_success_public("gemma", "Gemma 4");
        executor.record_success_public("qwen-bg", "Qwen 3.8");

        let mut req = crate::model_gateway::types::GatewayRequest::for_fast_routing(
            "续写".to_string(),
            "agency_writer",
        );
        req.model_role = Some(crate::config::settings::ModelRole::Creative);

        let mut decision = executor.select_candidates(&req, None).unwrap();
        executor.apply_active_model_front(&req, &mut decision);
        assert_eq!(
            decision.candidates.first().map(|c| c.model_id.as_str()),
            Some("qwren"),
            "创作档仍须把 Qwren 放在链头"
        );
    }

    /// v0.30.2: `GatewayExecutor` 必须实现 `LlmPort`，供 `LlmService` 通过
    /// `Arc<dyn LlmPort>` 依赖注入。
    #[test]
    fn test_gateway_executor_implements_llm_port() {
        fn assert_implements<T: LlmPort>(_: &T) {}
        let mut registry_inner = UnifiedModelRegistry::default();
        registry_inner.register(UnifiedModel::Generative(test_profile("port-model", "Port")));
        let (executor, _app) = test_executor(GatewayRegistry::new(registry_inner));
        assert_implements(&executor);
    }

    #[test]
    fn parse_gpu_memory_error_learns_prompt_limit() {
        let err = r#"OpenAI API error: {"error":{"message":"Prompt (13240 tokens) requires ~9223MB GPU memory but only ~3093MB is available"}}"#;
        let (tokens, required, available) = parse_gpu_memory_error(err).expect("parse");
        assert_eq!(tokens, 13240);
        assert_eq!(required, 9223);
        assert_eq!(available, 3093);

        let err2 = "This prompt (4275 tokens) does not fit in GPU memory even after freeing the prefix cache: it requires ~4924MB GPU memory but only ~4590MB is available.";
        let (tokens2, required2, available2) = parse_gpu_memory_error(err2).expect("parse 2");
        assert_eq!(tokens2, 4275);
        assert_eq!(required2, 4924);
        assert_eq!(available2, 4590);
        assert!(parse_gpu_memory_error("普通网络错误").is_none());
    }

    #[test]
    fn health_registry_records_and_checks_prompt_limit() {
        let mut registry = HealthRegistry::new();
        registry.record_prompt_limit_failure("qwren", "Qwren127", 16781, 9439, 3387);
        let limit = registry.prompt_limit_tokens("qwren").expect("limit");
        assert!(limit < 7000, "保守估算应低于 7000: {limit}");
        assert!(registry.prompt_limit_exceeded("qwren", 8000));
        assert!(!registry.prompt_limit_exceeded("qwren", 1000));
        registry.clear_prompt_limit("qwren");
        assert!(registry.prompt_limit_tokens("qwren").is_none());
    }

    /// v0.99.16 真机回归（2026-11-24）：GPU 容量上限必须与候选闸门同单位。
    ///
    /// 10,275 字符的 prompt（客户端估算 5,137 tokens）被 Qwren 服务端报成
    /// 7,346 tokens（requires 8,068MB / available 7,459MB）。若存服务端
    /// tokens，上限 ≈6,790，随后 11,381 字符（估算 5,690）仍被判「装得下」
    /// → 再次 OOM；按客户端估算学习，上限 ≈4,748，下一次必须跳过。
    #[test]
    fn prompt_limit_learned_in_client_estimate_units() {
        let mut registry = HealthRegistry::new();
        registry.record_prompt_limit_failure("qwren", "Qwren127", 5137, 8068, 7459);
        let limit = registry.prompt_limit_tokens("qwren").expect("limit");
        assert!(limit < 5000, "应折算到 chars/2 估算单位: {limit}");
        assert!(
            registry.prompt_limit_exceeded("qwren", 5690),
            "下一轮 11,381 字符（估算 5,690）必须被容量闸门跳过"
        );
        assert!(!registry.prompt_limit_exceeded("qwren", 4000));
    }

    #[test]
    fn prompt_token_estimate_includes_system_prompt() {
        // 候选闸门数 prompt+system；估算函数不得漏掉 system_prompt。
        assert_eq!(estimate_prompt_tokens(1000, 200, 0), 600);
        // 调用方已给出估算值时优先采用。
        assert_eq!(estimate_prompt_tokens(1000, 200, 9000), 9000);
        // 空 prompt 也不 panic。
        assert_eq!(estimate_prompt_tokens(0, 0, 0), 0);
    }
}
