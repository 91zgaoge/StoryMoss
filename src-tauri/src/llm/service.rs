#![allow(dead_code)]
//! LLM Service - 统一的大语言模型服务
//!
//! 提供同步生成和流式生成两种模式
//! 支持多提供商配置管理和自动切换

use std::{
    collections::{hash_map::DefaultHasher, HashMap, HashSet},
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use tokio::sync::Semaphore;

/// 持有 tokio::task::AbortHandle 并在 drop 时调用 abort，
/// 确保心跳任务在 panic、early return 或任何错误路径下都能可靠终止。
struct AbortOnDrop(tokio::task::AbortHandle);

/// 大提示词“警示”阈值（估算 token）。超过它就在进度里提示，但不等于
/// 一定要豁免超时：2×4090 跑 27B MoE 的冷预填充约 2,200–2,900 tok/s，
/// 1 万 token 全新内容只需约 4 秒；98.7% 前缀命中时更接近零成本。
/// 按字符估算沿用 status 栏的 `chars / 2` 口径。
const LARGE_PROMPT_TOKEN_THRESHOLD: usize = 10_000;
/// 冷预填充吞吐的保守估计（tok/s），用于把提示词规模换算成首字节预算。
const COLD_PREFILL_TOKENS_PER_SEC: u64 = 2_500;
/// 预填充完成后的余量：让服务端把首字节推回来。
const PREFILL_TIMEOUT_MARGIN_SECS: u64 = 30;
/// 生成总超时里给正文输出预留的时间。
const GENERATION_OUTPUT_RESERVE_SECS: u64 = 120;
/// 大提示词放宽后的总超时上限，避免错误配置导致无限等待。
const LARGE_PROMPT_TIMEOUT_CEILING_SECS: u64 = 900;
/// 大提示词首字节 cap 上限；1M 新 token 在 2,200 tok/s 下约 455 秒，
/// 600 秒足够覆盖，同时保留可操作的失败时间。
const LARGE_PROMPT_FIRST_CHUNK_CEILING_SECS: u64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LargePromptLimits {
    /// 超过警示阈值（>1 万），用于进度文案；不直接决定是否放宽超时。
    is_large: bool,
    /// 本次是否真的放大了超时。
    timeout_extended: bool,
    /// 按 2,500 tok/s 估算的冷缓存预填充秒数。
    expected_prefill_seconds: u64,
    timeout_seconds: u64,
    first_chunk_timeout_seconds: u64,
}

fn expected_prefill_seconds(prompt_tokens_est: usize) -> u64 {
    (prompt_tokens_est as u64).div_ceil(COLD_PREFILL_TOKENS_PER_SEC)
}

/// 只放大、不缩小调用方/配置的超时；短提示词保持原有行为。
///
/// 豁免条件不是“总 token >1 万”，而是“按冷缓存吞吐估算，预填充会撞上
/// 当前首字节 cap 或总超时”。这样 1M token 但前缀命中 98.7% 的请求
/// 仍走原超时，不会被无谓地拖到 10 分钟。
fn large_prompt_limits(
    prompt_tokens_est: usize,
    timeout_seconds: u64,
    first_chunk_timeout_seconds: u64,
) -> LargePromptLimits {
    let is_large = prompt_tokens_est > LARGE_PROMPT_TOKEN_THRESHOLD;
    let expected_prefill = expected_prefill_seconds(prompt_tokens_est);
    let mut effective_timeout = timeout_seconds;
    let mut effective_first_chunk = first_chunk_timeout_seconds;

    if is_large {
        let needed_first = expected_prefill.saturating_add(PREFILL_TIMEOUT_MARGIN_SECS);
        let needed_total = expected_prefill.saturating_add(GENERATION_OUTPUT_RESERVE_SECS);
        let first_chunk_would_timeout =
            first_chunk_timeout_seconds > 0 && needed_first > first_chunk_timeout_seconds;
        let generation_would_timeout = needed_total > timeout_seconds;

        if first_chunk_would_timeout || generation_would_timeout {
            let extended_first = if first_chunk_timeout_seconds == 0 {
                // 0 = adapter 不设 cap，直接用生成超时。
                timeout_seconds.max(needed_first)
            } else {
                first_chunk_timeout_seconds
                    .max(needed_first.min(LARGE_PROMPT_FIRST_CHUNK_CEILING_SECS))
            };
            let extended_total = timeout_seconds
                .max(needed_total)
                .max(extended_first.saturating_add(GENERATION_OUTPUT_RESERVE_SECS))
                .min(LARGE_PROMPT_TIMEOUT_CEILING_SECS);
            effective_timeout = timeout_seconds.max(extended_total);
            effective_first_chunk = extended_first;
        }
    }

    LargePromptLimits {
        is_large,
        timeout_extended: effective_timeout != timeout_seconds
            || effective_first_chunk != first_chunk_timeout_seconds,
        expected_prefill_seconds: expected_prefill,
        timeout_seconds: effective_timeout,
        first_chunk_timeout_seconds: effective_first_chunk,
    }
}

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime, Wry};
use tokio::time::timeout;

use super::{
    adapter::{GenerateRequest, GenerateResponse, ResponseFormat, ToolSpec},
    anthropic::AnthropicAdapter,
    ollama::OllamaAdapter,
    openai::OpenAiAdapter,
};
use crate::{
    config::settings::{AppConfig, LlmProfile, LlmProvider, ModelCapability},
    diagnostics::{DiagnosticStore, LastLlmPrompt},
    error::AppError,
    events::{emit_generation_status, GenerationPhase},
    memory::tokenizer::count_tokens,
    ports::{LlmPort, LlmPortRequest, NoOpLlmPort},
    router::{
        Complexity, Priority, RoutingRequest, TaskType, UnifiedModelRegistry, UnifiedModelRouter,
    },
};

/// v0.99.11: 推理模型的思考强度（OpenAI 兼容 `reasoning_effort`）。
///
/// 优先级：profile 显式值 > JSON 结构化任务默认 `low` > 不发送。
/// v0.99.20 曾把创作调用也默认 low，但 v0.99.20 真机报告 voice 6.5/style 6.75
/// 低于 v0.99.18 的 voice 7.125/style 6.875——创作降智压低了人物声口。
/// v0.99.21 回滚：创作保持模型/显式 effort；只有空正文重试时由适配器临时
/// 降 low（见 `llm/openai.rs` 的 truncation retry），兼顾空稿止血与质量。
fn default_reasoning_effort(profile: &LlmProfile, structured: bool) -> Option<String> {
    if let Some(effort) = profile
        .reasoning_effort
        .as_ref()
        .filter(|e| !e.trim().is_empty())
    {
        return Some(effort.clone());
    }
    if structured && profile.capabilities.contains(&ModelCapability::Reasoning) {
        return Some("low".to_string());
    }
    None
}

/// v0.99.31: 「工具型小额度」调用的输出预算上限。
///
/// ≤1024 tokens 的调用只可能是标题、场契约核对、提交摘要这类工具型产出，
/// 不可能是创作长文（创作走 `CREATIVE_MAX_OUTPUT_TOKENS=32768`）。
const UTILITY_TOKEN_BUDGET: i32 = 1_024;

/// v0.99.31: 该调用是否应按结构化/工具任务处理（决定 reasoning_effort）。
///
/// 真机 12-02：`[chapter-title]`（256 tokens）与场契约核对（256）没有
/// response_format，旧逻辑 structured=false → 不给推理模型发 `reasoning_effort`
/// → 服务端默认 high，CoT 先把 256 全烧光（reasoning 305–328 字符、
/// finish_reason=length、content 为空），适配器再 ×4 重试并降 low 才出结果：
/// 每次工具调用都白花一个往返（当日 3 次标题 + 1 次契约核对）。小额度本身
/// 就说明没有思考空间，按 low 起步只会更容易出正文。
fn is_utility_token_budget(max_tokens: Option<i32>) -> bool {
    matches!(max_tokens, Some(t) if t > 0 && t <= UTILITY_TOKEN_BUDGET)
}

/// 输出预算 ≤ 工具型上限，或显式 JSON/结构化输出 → 视为结构化任务。
fn structured_for_reasoning_effort(has_response_format: bool, max_tokens: Option<i32>) -> bool {
    has_response_format || is_utility_token_budget(max_tokens)
}

/// v0.99.39：空正文是否真的是「失败」（供 `llm_calls.success` 统计）。
///
/// 原生 tool_calls 响应按 OpenAI 规范 content 可以为空；旧实现把这类响应当
/// 失败记账——真机 2026-12-07 训练 `agency_writer` 单日 23 次 `empty content`
/// 失败，而 gateway 一条「返回空内容」都没有（`gateway_content_is_empty`
/// 已按 tool_calls 排除），成功率被严重低估。只有「既无正文也无工具调用」
/// 才是失败。
fn response_is_empty_failure(response: Option<&GenerateResponse>) -> bool {
    response
        .map(|r| r.content.trim().is_empty() && r.tool_calls.is_empty())
        .unwrap_or(false)
}

/// Prompt/Response 缓存键
#[derive(Debug, Clone)]
struct PromptCacheKey {
    provider: String,
    model: String,
    max_tokens: Option<i32>,
    temperature: Option<f32>,
    /// v0.23: JSON mode 与普通文本输出必须隔离缓存键
    response_format: Option<String>,
    prompt_hash: u64,
}

impl PartialEq for PromptCacheKey {
    fn eq(&self, other: &Self) -> bool {
        self.provider == other.provider
            && self.model == other.model
            && self.max_tokens == other.max_tokens
            && self.temperature.map(|f| f.to_bits()) == other.temperature.map(|f| f.to_bits())
            && self.response_format == other.response_format
            && self.prompt_hash == other.prompt_hash
    }
}

impl Eq for PromptCacheKey {}

impl Hash for PromptCacheKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.provider.hash(state);
        self.model.hash(state);
        self.max_tokens.hash(state);
        self.temperature.map(|f| f.to_bits()).hash(state);
        self.response_format.hash(state);
        self.prompt_hash.hash(state);
    }
}

/// 缓存条目
struct PromptCacheEntry {
    response: GenerateResponse,
    created_at: Instant,
}

/// Prompt/Response 缓存：对确定性请求（如 test_connection、风格分析）复用结果。
#[derive(Clone)]
pub struct PromptCache {
    inner: Arc<Mutex<HashMap<PromptCacheKey, PromptCacheEntry>>>,
    ttl: Duration,
    max_entries: usize,
}

impl PromptCache {
    pub fn new(ttl: Duration, max_entries: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(HashMap::new())),
            ttl,
            max_entries,
        }
    }

    fn key(
        profile: &LlmProfile,
        prompt: &str,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        response_format: Option<ResponseFormat>,
    ) -> PromptCacheKey {
        let mut hasher = DefaultHasher::new();
        prompt.hash(&mut hasher);
        PromptCacheKey {
            provider: format!("{:?}", profile.provider),
            model: profile.model.clone(),
            max_tokens,
            temperature,
            response_format: response_format.map(|f| format!("{:?}", f)),
            prompt_hash: hasher.finish(),
        }
    }

    pub fn get(
        &self,
        profile: &LlmProfile,
        prompt: &str,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        response_format: Option<ResponseFormat>,
    ) -> Option<GenerateResponse> {
        let key = Self::key(profile, prompt, max_tokens, temperature, response_format);
        let mut inner = self.inner.lock().ok()?;
        if let Some(entry) = inner.get(&key) {
            if entry.created_at.elapsed() < self.ttl {
                log::debug!("[LlmService] Prompt cache hit");
                return Some(entry.response.clone());
            }
            inner.remove(&key);
        }
        None
    }

    pub fn put(
        &self,
        profile: &LlmProfile,
        prompt: &str,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        response_format: Option<ResponseFormat>,
        response: GenerateResponse,
    ) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if inner.len() >= self.max_entries {
            let oldest = inner
                .iter()
                .min_by_key(|(_, entry)| entry.created_at)
                .map(|(k, _)| k.clone());
            if let Some(k) = oldest {
                inner.remove(&k);
            }
        }
        let key = Self::key(profile, prompt, max_tokens, temperature, response_format);
        inner.insert(
            key,
            PromptCacheEntry {
                response,
                created_at: Instant::now(),
            },
        );
    }
}

fn default_prompt_cache() -> PromptCache {
    PromptCache::new(Duration::from_secs(300), 100)
}

/// 流式生成事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamChunk {
    pub chunk: String,
    pub is_first: bool,
    pub is_last: bool,
    pub model: String,
}

/// 生成完成事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationComplete {
    pub full_text: String,
    pub model: String,
    pub tokens_used: i32,
    pub cost: f64,
    pub duration_ms: u64,
}

/// 生成错误事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationError {
    pub error: String,
    pub error_code: String,
}

/// LLM生成进度事件 —
/// 携带Pipeline步骤上下文与模型/提示词细节，让用户知道"当前在进行哪一步"
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmGeneratingProgress {
    pub stage: String, // "connecting" | "sent" | "generating" | "completed" | "error"
    pub message: String,
    pub elapsed_seconds: u64,
    /// 实际模型名，如 "qwen2.5-7b-instruct"
    pub model: String,
    /// 模型配置 ID，如 "local-qwen"
    pub model_id: String,
    /// 提供商，如 "ollama" / "openai"
    pub provider: String,
    /// 提示词字符数
    pub prompt_chars: Option<usize>,
    /// 提示词 token 估算（仅参考）
    pub prompt_tokens: Option<usize>,
    /// 模型返回 token 数
    pub response_tokens: Option<usize>,
    /// Pipeline步骤上下文（可选）— 用于Bootstrap等长流程，显示"步骤名 X/Y"
    pub pipeline_context: Option<PipelineContext>,
    /// v0.26.0: 生成链路 trace_id
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub trace_id: Option<String>,
}

/// Pipeline步骤上下文 — 让进度消息显示当前所处的Pipeline步骤
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineContext {
    pub step_name: String,
    pub step_number: usize,
    pub total_steps: usize,
    pub action: String,
}

/// v0.23.59: 从 context_label 派生 SING 意图动词-宾语。
///
/// 创世 pipeline 各步骤的 `context_label`（如 "生成故事概念"）此前不携带
/// 意图信息，网关无法用 `classify_by_intention` 做意图感知路由。此函数将
/// 常见创世步骤标签映射到 (verb, object) 对，让网关能区分生成任务
/// （HeavyCreation）与分析任务（LightTool），路由到合适的模型。
fn derive_intent_from_label(label: Option<&str>) -> (Option<&str>, Option<&str>) {
    match label {
        Some("生成故事概念") => (Some("create"), Some("concept")),
        Some("生成世界观设定") => (Some("create"), Some("world")),
        Some("生成故事大纲") => (Some("plan"), Some("outline")),
        Some("生成角色") => (Some("create"), Some("character")),
        Some("生成场景大纲") => (Some("generate"), Some("scene")),
        Some("生成伏笔") => (Some("generate"), Some("foreshadowing")),
        _ => (None, None),
    }
}

/// v0.23.69: 从 context_label 推导模型角色。
///
/// 含"世界观/大纲/角色/场景/伏笔/图谱/后台/审计/洞察/入库/记忆"等关键字的
/// 标注为 Background，确保后台任务通过
/// `crate::concurrency::BACKGROUND_LLM_SEMAPHORE`
/// 串行化后使用后台模型而非抢占创作/工具模型。
pub(crate) fn derive_model_role_from_label(
    label: Option<&str>,
) -> Option<crate::config::settings::ModelRole> {
    let label = label.unwrap_or("");
    // agency 多代理角色显式映射（创世 2.0）：主创质量优先 / 管理速度优先 /
    // 编辑后台档
    if let Some(rest) = label.strip_prefix("agency_") {
        return match rest {
            r if r.starts_with("director") => Some(crate::config::settings::ModelRole::Tool),
            r if r.starts_with("writer") => Some(crate::config::settings::ModelRole::Creative),
            r if r.starts_with("producer") => Some(crate::config::settings::ModelRole::Tool),
            r if r.starts_with("editor") => Some(crate::config::settings::ModelRole::Background),
            _ => None,
        };
    }
    let bg_keywords = [
        "世界观",
        "大纲",
        "角色",
        "场景",
        "伏笔",
        "图谱",
        "后台",
        "审计",
        "洞察",
        "入库",
        "记忆",
        "strategy_select",
        "background",
    ];
    if bg_keywords.iter().any(|kw| label.contains(kw)) {
        Some(crate::config::settings::ModelRole::Background)
    } else {
        None // 网关按 TaskClass 自动推导
    }
}

/// 封装一次 LLM 调用记录所需的数据，避免 `record_llm_call` 参数过多。
struct LlmCallRecord<'a> {
    model_id: &'a str,
    model_name: Option<&'a str>,
    purpose: &'a str,
    prompt: &'a str,
    response: Option<&'a GenerateResponse>,
    duration_ms: u64,
    error: Option<&'a AppError>,
}

/// LLM服务 - 管理所有LLM调用
pub struct LlmService<R: Runtime = Wry> {
    app_handle: AppHandle<R>,
    config: Arc<Mutex<AppConfig>>,
    cancel_senders: Arc<Mutex<HashMap<String, Option<tokio::sync::mpsc::Sender<()>>>>>,
    /// 按配置缓存适配器，避免每次调用重复创建 reqwest::Client
    adapter_cache: Arc<Mutex<HashMap<String, Box<dyn super::LlmAdapter>>>>,
    /// Prompt/Response 缓存，对确定性请求复用结果
    prompt_cache: PromptCache,
    /// 已被取消的 request_id 集合，用于协作式取消检查
    cancelled_requests: Arc<Mutex<HashSet<String>>>,
    /// 本地模型 Writer 全局并发限制（默认 1）
    writer_local_semaphore: Arc<Semaphore>,
    /// 远端模型 Writer 全局并发限制（默认 2）
    writer_remote_semaphore: Arc<Semaphore>,
    /// v0.30.2: 模型网关端口。启动阶段由 `lib.rs` 在构造 `GatewayExecutor`
    /// 后注入，打破 `llm` 与 `model_gateway` 的循环依赖。
    llm_port: Arc<Mutex<Arc<dyn LlmPort>>>,
}

impl<R: Runtime> LlmService<R> {
    /// 创建新的 LLM 服务实例。
    ///
    /// 优先返回通过 Tauri State 管理的共享实例（由 setup() 注入），
    /// 复用 reqwest 连接池与 adapter 缓存；若 State 不存在（例如测试），
    /// 则创建独立实例。
    pub fn new(app_handle: AppHandle<R>) -> Self {
        // 优先返回 Tauri State 中的共享实例，避免每次命令重建 client 与缓存。
        if let Some(state) = app_handle.try_state::<Self>() {
            return state.inner().clone();
        }

        let app_dir = app_handle
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default());

        let config = AppConfig::load(&app_dir).unwrap_or_default();
        let writer_local_concurrency = config.writer_local_concurrency.max(1);
        let writer_remote_concurrency = config.writer_remote_concurrency.max(1);

        Self {
            app_handle,
            config: Arc::new(Mutex::new(config)),
            cancel_senders: Arc::new(Mutex::new(HashMap::new())),
            adapter_cache: Arc::new(Mutex::new(HashMap::new())),
            prompt_cache: default_prompt_cache(),
            cancelled_requests: Arc::new(Mutex::new(HashSet::new())),
            writer_local_semaphore: Arc::new(Semaphore::new(writer_local_concurrency)),
            writer_remote_semaphore: Arc::new(Semaphore::new(writer_remote_concurrency)),
            llm_port: Arc::new(Mutex::new(Arc::new(NoOpLlmPort))),
        }
    }

    /// v0.30.2: 注入模型网关端口。必须在 `GatewayExecutor` 构造完成后调用，
    /// 通常在 `lib.rs` 的组合根中一次性注入。
    pub fn set_llm_port(&self, port: Arc<dyn LlmPort>) {
        if let Ok(mut guard) = self.llm_port.lock() {
            *guard = port;
        }
    }

    /// 获取 Writer 全局并发许可。本地模型与远端模型使用不同的 Semaphore，
    /// 默认分别为 1 和 2，避免本地服务端被多个 Writer 同时压垮。
    pub async fn acquire_writer_permit(
        &self,
        is_local: bool,
    ) -> Result<tokio::sync::SemaphorePermit<'_>, AppError> {
        let sem = if is_local {
            &self.writer_local_semaphore
        } else {
            &self.writer_remote_semaphore
        };
        sem.acquire()
            .await
            .map_err(|e| AppError::internal(format!("Failed to acquire writer permit: {}", e)))
    }

    /// 重新加载配置，同时清空适配器缓存
    pub fn reload_config(&self) {
        let app_dir = self
            .app_handle
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default());

        match AppConfig::load(&app_dir) {
            Ok(config) => {
                if let Ok(mut guard) = self.config.lock() {
                    *guard = config;
                }
                if let Ok(mut cache) = self.adapter_cache.lock() {
                    cache.clear();
                }
            }
            Err(e) => {
                log::warn!("[LLM] Failed to reload config: {}", e);
            }
        }
    }

    /// 获取当前活跃的LLM配置
    pub fn get_active_profile(&self) -> Option<LlmProfile> {
        let guard = self.config.lock().ok()?;
        guard.get_active_llm_profile().cloned()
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
            .try_state::<Arc<crate::workflow_logger::WorkflowLogger>>()
        {
            logger.info(phase, message, details);
        }
    }

    /// 获取指定ID的LLM配置（仅返回 enabled 的模型）
    fn get_profile_by_id(&self, profile_id: &str) -> Option<LlmProfile> {
        let guard = self.config.lock().ok()?;
        guard
            .llm_profiles
            .get(profile_id)
            .filter(|p| p.enabled)
            .cloned()
    }

    /// 根据路由请求选择最合适的 LLM 配置
    ///
    /// v0.23.13: 优先使用用户当前设置的活跃模型，避免路由器在用户未预期的
    /// 模型上执行（特别是本地/远程模型混用时）。活跃模型不可用时才走统一路由。
    pub fn select_profile_for_request(
        &self,
        request: &RoutingRequest,
    ) -> Result<LlmProfile, AppError> {
        let guard = self.config.lock().map_err(|_| {
            AppError::internal("Failed to lock AppConfig while selecting model".to_string())
        })?;

        // 1) 优先返回用户 explicit 设置的活跃模型
        if let Some(active_id) = guard.active_llm_profile.as_deref() {
            if let Some(profile) = guard.llm_profiles.get(active_id) {
                if profile.enabled {
                    log::info!(
                        "[LLM] select_profile_for_request: 优先使用活跃模型 {}",
                        profile.id
                    );
                    return Ok(profile.clone());
                }
            }
        }

        // 2) 活跃模型不可用时走统一路由
        let registry = UnifiedModelRegistry::from_app_config(&*guard);
        let router = UnifiedModelRouter::new(registry);
        let decision = router.route(request)?;
        guard
            .llm_profiles
            .get(&decision.model_id)
            .cloned()
            .ok_or_else(|| AppError::NotFound {
                resource: "llm_profile".to_string(),
                id: decision.model_id.clone(),
            })
    }

    /// 根据任务请求生成文本：先路由选择模型，再调用指定模型生成
    pub async fn generate_for_request(
        &self,
        request: RoutingRequest,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
    ) -> Result<GenerateResponse, AppError> {
        let (_, result) = self
            .generate_for_request_with_request_id(
                request,
                prompt,
                max_tokens,
                temperature,
                context_label,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .await;
        result
    }

    /// 根据任务请求生成文本，返回 (request_id, Result)，支持取消
    ///
    /// v0.14.0: 优先通过 ModelGateway 执行，实现模型健康感知与自动 fallback。
    /// 若网关不可用则回退到旧版本地路由。
    ///
    /// Phase 2/3: 新增 asset_tags /
    /// discovered_asset_ids，把意图图发现的资产信息
    /// 透传给模型网关，用于任务分类与候选模型筛选。
    ///
    /// v0.23: 新增 `response_format`，结构化输出请求可透传到 OpenAI/Ollama 的
    /// JSON mode；Anthropic 适配器暂忽略，仍靠 prompt 约束。
    pub async fn generate_for_request_with_request_id(
        &self,
        request: RoutingRequest,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        request_id: Option<String>,
        timeout_seconds_override: Option<u64>,
        max_retries_override: Option<u32>,
        // v0.22.0: SING 意图感知调度
        intent_verb: Option<&str>,
        intent_object: Option<&str>,
        // Phase 2/3: 意图图资产标签与发现资产 ID
        asset_tags: Option<Vec<String>>,
        discovered_asset_ids: Option<Vec<String>>,
        response_format: Option<ResponseFormat>,
        // v0.23.65: 请求级 system_prompt（来自 PromptRegistry writer_system 渲染）
        system_prompt: Option<String>,
        // v0.26.0: 生成链路 trace_id，用于全链路可观测性
        trace_id: Option<String>,
        // v0.54.0: 原生 function calling
        tools: Option<Vec<ToolSpec>>,
    ) -> (String, Result<GenerateResponse, AppError>) {
        let req_id = request_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

        // 优先尝试模型网关
        self.workflow_log(
            "llm.generate.pre_gateway",
            "准备调用 LlmPort.generate",
            Some(serde_json::json!({"request_id": req_id, "context_label": context_label, "trace_id": trace_id})),
        );
        let port = {
            let guard = self.llm_port.lock().unwrap();
            guard.clone()
        };
        let port_request = LlmPortRequest {
            prompt: prompt.clone(),
            agent_id: context_label.unwrap_or("llm_service").to_string(),
            task: request.task,
            complexity: request.complexity,
            budget_priority: request.budget_priority,
            speed_priority: request.speed_priority,
            estimated_input_tokens: request.estimated_input_tokens,
            max_tokens,
            temperature,
            request_id: req_id.clone(),
            context_label: context_label.map(|s| s.to_string()),
            timeout_seconds_override,
            max_retries_override,
            // v0.22.0: 注入意图动词-宾语，激活 classify_by_intention
            intent_verb: intent_verb.map(|s| s.to_string()),
            intent_object: intent_object.map(|s| s.to_string()),
            // Phase 2/3: 注入意图图资产发现信息
            asset_tags: asset_tags.unwrap_or_default(),
            discovered_asset_ids: discovered_asset_ids.unwrap_or_default(),
            // v0.23: 结构化输出格式透传
            response_format,
            // v0.23.65: 请求级 system_prompt 透传
            system_prompt: system_prompt.clone(),
            // v0.23.66: 模型角色偏好（留 None，网关按 TaskClass 自动推导）
            // v0.23.69: 从 context_label 推导 model_role。含"世界观/大纲/角色/场景/
            // 伏笔/图谱/后台/审计/洞察/入库/记忆"等关键字的标注为 Background，
            // 确保后台任务不抢占创作/工具模型。
            model_role: derive_model_role_from_label(context_label),
            // v0.26.0: 生成链路 trace_id 透传
            trace_id: trace_id.clone(),
            tools: tools.clone(),
        };
        match port.generate(port_request).await {
            Ok(resp) => {
                self.workflow_log(
                    "llm.generate.gateway_ok",
                    "LlmPort.generate 返回成功",
                    Some(serde_json::json!({"request_id": req_id})),
                );
                return (req_id, Ok(resp));
            }
            Err(e) => {
                log::warn!("[LlmService] LlmPort 调用失败，回退旧路径: {}", e);
            }
        }

        // 回退：旧版本地路由
        let profile = match self.select_profile_for_request(&request) {
            Ok(p) => p,
            Err(e) => return (req_id, Err(e)),
        };
        self.generate_with_profile_and_request_id_with_format(
            &profile.id,
            prompt,
            max_tokens,
            temperature,
            context_label,
            Some(req_id),
            None,
            None,
            response_format,
            system_prompt,
            trace_id,
            tools,
        )
        .await
    }

    /// 简化入口：仅指定任务类型，使用默认复杂度/优先级进行路由生成
    pub async fn generate_for_task(
        &self,
        task: TaskType,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
    ) -> Result<GenerateResponse, AppError> {
        let (_, result) = self
            .generate_for_task_with_format_impl(
                task,
                prompt,
                max_tokens,
                temperature,
                context_label,
                None,
                None,
                None,
            )
            .await;
        result
    }

    /// v0.23.65: 带 system_prompt 的简化入口——供 TimeSliced/TriShot 等
    /// 需要注入 writer_system 写作准则的路径使用。其余 ~40 处
    /// `generate_for_task` 调用不受影响（保持 5 参数签名）。
    /// v0.26.0: 返回 (request_id, response)，并透传 trace_id
    /// 用于全链路可观测性。
    pub async fn generate_for_task_with_system_prompt(
        &self,
        task: TaskType,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        system_prompt: Option<String>,
        trace_id: Option<String>,
    ) -> (String, Result<GenerateResponse, AppError>) {
        self.generate_for_task_with_format_impl(
            task,
            prompt,
            max_tokens,
            temperature,
            context_label,
            None,
            system_prompt,
            trace_id,
        )
        .await
    }

    /// v0.98.7: system_prompt + response_format 组合入口。结构化评审必须
    /// 走 JSON mode，否则推理模型会把完整 JSON 留在 reasoning_content、
    /// content 为空（续写训练编审曾 3/10 章不可用）。
    #[allow(clippy::too_many_arguments)]
    pub async fn generate_for_task_with_system_prompt_and_format(
        &self,
        task: TaskType,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        system_prompt: Option<String>,
        response_format: Option<ResponseFormat>,
        trace_id: Option<String>,
    ) -> (String, Result<GenerateResponse, AppError>) {
        self.generate_for_task_with_format_impl(
            task,
            prompt,
            max_tokens,
            temperature,
            context_label,
            response_format,
            system_prompt,
            trace_id,
        )
        .await
    }

    /// 简化入口（显式指定输出格式）：仅指定任务类型，使用默认复杂度/
    /// 优先级进行路由生成
    pub async fn generate_for_task_with_format(
        &self,
        task: TaskType,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        response_format: Option<ResponseFormat>,
    ) -> Result<GenerateResponse, AppError> {
        let (_, result) = self
            .generate_for_task_with_format_impl(
                task,
                prompt,
                max_tokens,
                temperature,
                context_label,
                response_format,
                None,
                None,
            )
            .await;
        result
    }

    /// v0.23.65: 带 system_prompt + response_format 的版本。
    /// v0.26.0: 返回 (request_id, response) 并透传 trace_id。
    async fn generate_for_task_with_format_impl(
        &self,
        task: TaskType,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        response_format: Option<ResponseFormat>,
        system_prompt: Option<String>,
        trace_id: Option<String>,
    ) -> (String, Result<GenerateResponse, AppError>) {
        let request = RoutingRequest {
            task,
            complexity: Complexity::Medium,
            budget_priority: Priority::Low,
            speed_priority: Priority::Low,
            estimated_input_tokens: 0,
            constraints: vec![],
        };
        self.generate_for_request_with_request_id(
            request,
            prompt,
            max_tokens,
            temperature,
            context_label,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            response_format,
            system_prompt,
            trace_id,
            None,
        )
        .await
    }

    /// v0.23.9: 生成任务并携带资产标签/已发现资产 ID，供 ModelGateway
    /// 做意图感知路由。
    pub async fn generate_for_task_with_tags(
        &self,
        task: TaskType,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        asset_tags: Vec<String>,
        discovered_asset_ids: Vec<String>,
    ) -> Result<GenerateResponse, AppError> {
        self.generate_for_task_with_tags_and_timeout(
            task,
            prompt,
            max_tokens,
            temperature,
            context_label,
            asset_tags,
            discovered_asset_ids,
            None,
        )
        .await
    }

    /// v0.23.15: 带 timeout_seconds_override 的版本，供 TriShot Call 3 使用。
    pub async fn generate_for_task_with_tags_and_timeout(
        &self,
        task: TaskType,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        asset_tags: Vec<String>,
        discovered_asset_ids: Vec<String>,
        timeout_seconds_override: Option<u64>,
    ) -> Result<GenerateResponse, AppError> {
        let (_, result) = self
            .generate_for_task_with_tags_and_timeout_impl(
                task,
                prompt,
                max_tokens,
                temperature,
                context_label,
                asset_tags,
                discovered_asset_ids,
                timeout_seconds_override,
                None,
                None,
            )
            .await;
        result
    }

    /// v0.23.65: 带 system_prompt + timeout 的版本，供 TriShot Call 3 使用。
    /// v0.26.0: 返回 (request_id, response) 并透传 trace_id。
    pub async fn generate_for_task_with_tags_timeout_and_system_prompt(
        &self,
        task: TaskType,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        asset_tags: Vec<String>,
        discovered_asset_ids: Vec<String>,
        timeout_seconds_override: Option<u64>,
        system_prompt: Option<String>,
        trace_id: Option<String>,
    ) -> (String, Result<GenerateResponse, AppError>) {
        self.generate_for_task_with_tags_and_timeout_impl(
            task,
            prompt,
            max_tokens,
            temperature,
            context_label,
            asset_tags,
            discovered_asset_ids,
            timeout_seconds_override,
            system_prompt,
            trace_id,
        )
        .await
    }

    /// v0.23.65: 带 timeout + system_prompt 的实现（内部共享）。
    /// v0.26.0: 返回 (request_id, response) 并透传 trace_id。
    async fn generate_for_task_with_tags_and_timeout_impl(
        &self,
        task: TaskType,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        asset_tags: Vec<String>,
        discovered_asset_ids: Vec<String>,
        timeout_seconds_override: Option<u64>,
        system_prompt: Option<String>,
        trace_id: Option<String>,
    ) -> (String, Result<GenerateResponse, AppError>) {
        let request = RoutingRequest {
            task,
            complexity: Complexity::Medium,
            budget_priority: Priority::Low,
            speed_priority: Priority::Low,
            estimated_input_tokens: 0,
            constraints: vec![],
        };
        self.generate_for_request_with_request_id(
            request,
            prompt,
            max_tokens,
            temperature,
            context_label,
            None,
            timeout_seconds_override,
            None,
            None,
            None,
            Some(asset_tags),
            Some(discovered_asset_ids),
            None,
            system_prompt,
            trace_id,
            None,
        )
        .await
    }

    /// v0.23 TriShot：用「最快可用模型」生成文本，用于 Call 1 路由合成器。
    ///
    /// 通过 `GatewayExecutor::select_fastest_profile` 按算力档案 TTFB
    /// 选最快模型， 失败回退 active profile。
    ///
    /// v0.23.59: 新增 5s 预探测 + 候选 fallback。此前直接调适配器，死模型
    /// 挂起 300s 直到 LLM 超时无候选切换。现在探测通过才直接调用（保留
    /// 最快模型速度优势），探测失败则标记 Unhealthy 并回退到网关候选链
    /// （自带探测 + fallback）。
    pub async fn generate_with_fastest(
        &self,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
    ) -> Result<GenerateResponse, AppError> {
        let port = {
            let guard = self.llm_port.lock().unwrap();
            guard.clone()
        };

        let profile = port
            .select_fastest_profile()
            .or_else(|| self.get_active_profile())
            .ok_or_else(|| AppError::internal("无可用模型（generate_with_fastest）".to_string()))?;

        // v0.23.59: 5s 预探测——验证最快模型确实可用，避免死模型挂起。
        // v0.23.60: 若后台 keepalive 已保持健康数据新鲜（<15s），跳过探测。
        let health_fresh = port.is_health_fresh(&profile.id);
        let probe_ok = if health_fresh {
            log::debug!(
                "[LlmService] generate_with_fastest: {} 健康数据新鲜，跳过预探测",
                profile.id
            );
            true
        } else {
            self.probe_profile_quick(&profile.id, &profile.name).await
        };

        if probe_ok {
            // 探测通过：直接调用，保留最快模型速度优势
            port.record_success(&profile.id, &profile.name);
            let (_, result) = self
                .generate_with_profile_and_request_id(
                    &profile.id,
                    prompt,
                    max_tokens,
                    temperature,
                    context_label,
                    None,
                    None,
                    None,
                )
                .await;
            return result;
        }

        // 探测失败：标记 Unhealthy + 递增连续失败计数
        log::warn!(
            "[LlmService] generate_with_fastest: 最快模型 {} 预探测失败，回退到网关候选链",
            profile.id
        );
        port.mark_unhealthy(
            &profile.id,
            &profile.name,
            Some("generate_with_fastest pre-call probe failed".to_string()),
        );

        // 回退：走网关候选链（自带 5s 探测 + 候选 fallback）
        let request = crate::router::RoutingRequest {
            task: crate::router::TaskType::Analysis,
            complexity: crate::router::Complexity::Low,
            budget_priority: crate::router::Priority::Low,
            speed_priority: crate::router::Priority::High,
            estimated_input_tokens: 0,
            constraints: vec![],
        };
        let (_, result) = self
            .generate_for_request_with_request_id(
                request,
                prompt,
                max_tokens,
                temperature,
                context_label,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .await;
        result
    }

    /// v0.23.59: 轻量预探测——验证模型连接是否正常。
    ///
    /// v0.99.11: 5s/4 tokens → 30s/64 tokens。推理模型对大模型冷预填充 +
    /// 思维链首字常超过 5s，4 tokens 也会被 CoT 吃满判成空正文。
    async fn probe_profile_quick(&self, profile_id: &str, _profile_name: &str) -> bool {
        let probe_request_id = format!("pre-call-probe-fastest-{}", profile_id);
        let probe_service = self.clone();
        let profile_id = profile_id.to_string();
        let result = tokio::time::timeout(std::time::Duration::from_secs(30), async {
            let (_, res) = probe_service
                .generate_with_profile_and_request_id(
                    &profile_id,
                    "Respond with exactly the word OK.".to_string(),
                    Some(64),
                    Some(0.0),
                    Some("pre-call-probe"),
                    Some(probe_request_id),
                    Some(30),
                    Some(0),
                )
                .await;
            res
        })
        .await;
        matches!(result, Ok(Ok(_)))
    }

    /// 路由生成，支持 Pipeline 步骤上下文
    ///
    /// v0.23.59: 改为委托 `generate_for_request_with_request_id`（网关路径），
    /// 让概念生成和后台 pipeline 步骤获得 5s 预探测 + 候选 fallback 保护。
    /// 此前直接走 `select_profile_for_request` + 单适配器，死模型会挂起 300s
    /// 直到 LLM 超时，无候选切换。
    ///
    /// `pipeline_ctx`（心跳步骤前缀 `[step_name N/M]`）不再透传——后台步骤
    /// 均在 `is_silent_background` 中不发射心跳，概念步骤的 `context_label`
    /// 已足够标识当前阶段。
    pub async fn generate_for_request_with_context_and_pipeline(
        &self,
        request: RoutingRequest,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        pipeline_ctx: Option<PipelineContext>,
    ) -> Result<GenerateResponse, AppError> {
        // 从 context_label 派生意图动词-宾语，激活网关意图感知分类
        // （classify_by_intention），让概念/世界观/大纲等生成任务路由到
        // 合适的模型类别（HeavyCreation vs LightTool）。
        let (intent_verb, intent_object) = derive_intent_from_label(context_label);
        let _ = pipeline_ctx; // 保留参数签名兼容现有调用方，网关路径不使用
        let (_, result) = self
            .generate_for_request_with_request_id(
                request,
                prompt,
                max_tokens,
                temperature,
                context_label,
                None,
                None,
                None,
                intent_verb,
                intent_object,
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .await;
        result
    }

    /// 计算实际生效的超时秒数
    ///
    /// 统一所有生成路径的超时策略：优先使用 profile 配置；若未设置（0）则回退到
    /// 项目默认 300 秒，避免本地大模型被 120 秒误超时。
    fn effective_timeout_seconds(profile: &LlmProfile) -> u64 {
        if profile.timeout_seconds > 0 {
            profile.timeout_seconds
        } else {
            crate::config::settings::DEFAULT_LLM_TIMEOUT_SECONDS
        }
    }

    /// 将本次 LLM 调用记录到 `llm_calls` 表，并输出结构化指标日志。
    ///
    /// v0.23.20: 整个函数体移入 `spawn_blocking`，不在 tokio worker
    /// 线程做任何工作。 v0.23.19 只把 DB 写入移入 spawn_blocking，但
    /// `try_state` + `count_tokens` + `get_active_profile` + 数据收集仍在
    /// async 线程同步执行，worker 线程被占满时
    /// 仍卡 4 分钟。指标记录是审计用途，失败不影响生成结果，永不阻塞主流程。
    fn record_llm_call(&self, record: LlmCallRecord<'_>) {
        // 在 async 线程只做最小工作：clone owned 数据，然后全部交给阻塞线程池。
        let app_handle = self.app_handle.clone();
        let model_id = record.model_id.to_string();
        let model_name = record.model_name.map(|s| s.to_string());
        let purpose = record.purpose.to_string();
        let prompt = record.prompt.to_string();
        let duration_ms = record.duration_ms as u32;
        let completion_tokens = record.response.map(|r| r.tokens_used).unwrap_or(0);
        // v0.99.2：HTTP 200 但 content 为空（推理模型 token 全烧在 CoT）不是
        // 成功；否则 llm_calls 的成功率误报，asset/editor 故障无法归因。
        // v0.99.39：原生 tool_calls 响应例外——content
        // 本就允许为空，不能记失败。
        let empty_content = response_is_empty_failure(record.response);
        let error_msg = record
            .error
            .map(|e| e.to_string())
            .or_else(|| empty_content.then(|| "empty content".to_string()));
        let success = record.error.is_none() && !empty_content;

        self.workflow_log(
            "llm.record_call.spawn",
            "整个 record_llm_call 已提交到阻塞线程池（fire-and-forget）",
            None,
        );

        // fire-and-forget：不等待结果，指标记录失败不影响生成主流程。
        tokio::task::spawn_blocking(move || {
            // 以下所有工作在阻塞线程池执行，不占用 tokio worker 线程。
            let prompt_tokens = count_tokens(&prompt, &model_id) as i32;
            let total_tokens = prompt_tokens + completion_tokens;
            let cached = completion_tokens > 0 && prompt_tokens == 0;

            // 统一结构化指标日志
            let metrics = serde_json::json!({
                "event": "llm_call",
                "model": model_id,
                "purpose": purpose,
                "prompt_tokens": prompt_tokens,
                "completion_tokens": completion_tokens,
                "total_tokens": total_tokens,
                "duration_ms": duration_ms,
                "success": success,
                "cached": cached,
            });
            log::info!(target: "llm_metrics", "{}", metrics);

            // 获取连接池
            let pool = match app_handle.try_state::<crate::db::DbPool>() {
                Some(p) => p.inner().clone(),
                None => {
                    // 此前静默 return，llm_calls 永远为空时无任何线索（issue
                    // #14）
                    log::warn!(
                        "[LLM] record llm_call 跳过：DbPool 未就绪（purpose={}）",
                        purpose
                    );
                    return;
                }
            };

            use crate::db::{repositories_pipeline::LlmCallRepository, RecordLlmCallRequest};
            let req = RecordLlmCallRequest {
                story_id: None,
                draft_id: None,
                model_id,
                model_name,
                purpose,
                prompt_tokens,
                completion_tokens,
                duration_ms: duration_ms as i32,
                success,
                error_message: error_msg,
                task_type: None,
                quality_score: None,
                latency_ms: Some(duration_ms as i32),
                route_decision: None,
                audit_feedback: None,
            };
            // 按字符截取而非字节：prompt[..200] 在长中文 prompt 下会落在 UTF-8
            // 字符中间直接 panic，spawn_blocking 的 JoinHandle 被
            // fire-and-forget 丢弃，panic 无任何日志、llm_calls
            // 永远写不进（issue #14 根因）。
            let preview: String = prompt.chars().take(200).collect();
            let metadata = serde_json::json!({
                "cached": cached,
            })
            .to_string();

            let repo = LlmCallRepository::new(pool);
            if let Err(e) = repo.create(
                req,
                total_tokens,
                duration_ms as i32,
                Some(&preview),
                Some(&metadata),
            ) {
                log::warn!("[LLM] Failed to record llm_call: {}", e);
            }
        });
    }

    /// 判断错误是否可重试（超时/网络/5xx）
    fn is_retriable_error(error: &AppError) -> bool {
        match error {
            // v0.11.8: 连接阶段超时可重试 1 次；生成阶段超时不可重试。
            AppError::LlmConnectionTimeout { .. } => true,
            // v0.73.6: 首字节超时（连接已建立但模型迟迟不返回响应头）同样可重试
            // 1 次——典型场景是推理模型非流式调用的思考阶段。
            AppError::LlmResponseTimeout { .. } => true,
            // v0.93.3: 发送阶段失败（reqwest "error sending request"）包装点已
            // 归为 LlmRequestFailed(Retry)，统一可重试。
            AppError::LlmRequestFailed { .. } => true,
            AppError::LlmGenerationTimeout { .. } => false,
            // v0.11.2: 模型响应超时通常是服务端/本地模型无法及时处理，重试只会
            // 让用户等待更久（候选阶段 120s 超时 × 重试会轻松超过 500s）。
            // 因此超时错误不再重试，立即反馈给用户。
            AppError::LlmTimeout { .. } => false,
            AppError::Internal { message, .. } => {
                let m = message.to_lowercase();
                m.contains("timeout")
                    || m.contains("connection")
                    || m.contains("network")
                    || m.contains("error sending request")
                    // v0.86.0：reqwest 发送阶段失败（DNS/拒连/网络瞬断）的
                    // Display 是「error sending request for url (...)」，不含
                    // 上述任何子串——2026-11-07 真机导演派发续写因瞬时断网
                    // 0 次重试直接判死。归为可重试，走既有退避。
                    || m.contains("5")
                    || m.contains("502")
                    || m.contains("503")
                    || m.contains("504")
            }
            _ => false,
        }
    }

    /// 适配器缓存键
    fn adapter_cache_key(
        profile: &LlmProfile,
        connect_timeout_seconds: u64,
        first_chunk_timeout_seconds: u64,
    ) -> String {
        format!(
            "{:?}|{}|{:?}|{}|{}|{}|{}|{}",
            profile.provider,
            profile.model,
            profile.api_base,
            profile.max_tokens,
            profile.temperature,
            profile.timeout_seconds,
            connect_timeout_seconds,
            first_chunk_timeout_seconds,
        )
    }

    /// 创建适配器（优先从缓存获取）
    fn create_adapter(&self, profile: &LlmProfile) -> Result<Box<dyn super::LlmAdapter>, AppError> {
        self.create_adapter_with_first_chunk_timeout(profile, None)
    }

    /// 与大提示词豁免配套：允许调用方用更长的首字节 cap 创建/复用适配器。
    /// 缓存键包含该值，避免短提示词命中大提示词的长超时适配器。
    fn create_adapter_with_first_chunk_timeout(
        &self,
        profile: &LlmProfile,
        first_chunk_timeout_override: Option<u64>,
    ) -> Result<Box<dyn super::LlmAdapter>, AppError> {
        let timeout_seconds = Self::effective_timeout_seconds(profile);
        // v0.73.6: 与 AppConfig/前端默认值对齐（连接 60s / 首字节 180s）。
        let connect_timeout_seconds = self
            .config
            .lock()
            .ok()
            .map(|c| c.llm_connect_timeout_secs)
            .unwrap_or(60u64);
        let first_chunk_timeout_seconds = first_chunk_timeout_override.unwrap_or_else(|| {
            self.config
                .lock()
                .ok()
                .map(|c| c.llm_first_chunk_timeout_secs)
                .unwrap_or(180u64)
        });

        let key = Self::adapter_cache_key(
            profile,
            connect_timeout_seconds,
            first_chunk_timeout_seconds,
        );
        if let Ok(cache) = self.adapter_cache.lock() {
            if let Some(adapter) = cache.get(&key) {
                log::debug!("[LLM] Reusing cached adapter for key: {}", key);
                return Ok(adapter.box_clone());
            }
        }

        let adapter: Box<dyn super::LlmAdapter> = match profile.provider {
            LlmProvider::OpenAI
            | LlmProvider::Custom
            | LlmProvider::DeepSeek
            | LlmProvider::Qwen => Box::new(OpenAiAdapter::new(
                profile.api_key.clone(),
                profile.model.clone(),
                profile.api_base.clone(),
                profile.max_tokens,
                profile.temperature,
                timeout_seconds,
                connect_timeout_seconds,
                first_chunk_timeout_seconds,
            )),
            LlmProvider::Anthropic => Box::new(AnthropicAdapter::new(
                profile.api_key.clone(),
                profile.model.clone(),
                profile.api_base.clone(),
                profile.max_tokens,
                profile.temperature,
                timeout_seconds,
                connect_timeout_seconds,
                first_chunk_timeout_seconds,
            )),
            LlmProvider::Ollama => Box::new(OllamaAdapter::new(
                profile.api_key.clone(),
                profile.model.clone(),
                profile.api_base.clone(),
                profile.max_tokens,
                profile.temperature,
                timeout_seconds,
                connect_timeout_seconds,
                first_chunk_timeout_seconds,
            )),
            _ => {
                log::error!("[LLM] Unsupported provider: {:?}", profile.provider);
                return Err(AppError::validation_failed(
                    format!("Provider {:?} not supported", profile.provider),
                    Some("provider"),
                ));
            }
        };

        if let Ok(mut cache) = self.adapter_cache.lock() {
            cache.insert(key, adapter.box_clone());
        }
        Ok(adapter)
    }

    /// 发送 LLM 生成进度事件
    #[allow(clippy::too_many_arguments)]
    fn emit_llm_progress(
        &self,
        stage: &str,
        message: &str,
        elapsed_seconds: u64,
        model: &str,
        model_id: &str,
        provider: &str,
        prompt_chars: Option<usize>,
        prompt_tokens: Option<usize>,
        response_tokens: Option<usize>,
        pipeline_ctx: Option<&PipelineContext>,
        request_id: Option<&str>,
    ) {
        let trace_id = request_id
            .and_then(|req_id| {
                self.app_handle
                    .try_state::<crate::tracing::TraceStore>()
                    .and_then(|store| store.trace_id_for_request(req_id))
            })
            .map(|s| s.to_string());
        let _ = self.app_handle.emit(
            "llm-generating-progress",
            LlmGeneratingProgress {
                stage: stage.to_string(),
                message: message.to_string(),
                elapsed_seconds,
                model: model.to_string(),
                model_id: model_id.to_string(),
                provider: provider.to_string(),
                prompt_chars,
                prompt_tokens,
                response_tokens,
                pipeline_context: pipeline_ctx.cloned(),
                trace_id,
            },
        );

        // C1: 同时发射统一生成状态事件，使用 request_id 作为 task_id 标识
        if let Some(req_id) = request_id {
            let phase = match stage {
                "connecting" | "sent" => GenerationPhase::PreparingContext,
                "generating" => GenerationPhase::GeneratingCandidates,
                "completed" => GenerationPhase::FinalOutput,
                _ => GenerationPhase::GeneratingCandidates,
            };
            emit_generation_status(
                &self.app_handle,
                req_id,
                phase,
                if stage == "completed" { 1.0 } else { 0.4 },
                message,
                Some(req_id.to_string()),
            );
        }
    }

    /// 同步生成文本（带上下文描述 + 600秒整体超时 + 心跳进度）
    pub async fn generate(
        &self,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
    ) -> Result<GenerateResponse, AppError> {
        log::info!("[LLM] generate() called");
        let (_, result) = self
            .generate_with_request_id(prompt, max_tokens, temperature, None, None, None)
            .await;
        result
    }

    /// 同步生成文本，支持上下文描述
    pub async fn generate_with_context(
        &self,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
    ) -> Result<GenerateResponse, AppError> {
        let (_, result) = self
            .generate_with_request_id(prompt, max_tokens, temperature, context_label, None, None)
            .await;
        result
    }

    /// 同步生成文本，支持上下文描述 + Pipeline步骤上下文
    pub async fn generate_with_context_and_pipeline(
        &self,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        pipeline_ctx: Option<PipelineContext>,
    ) -> Result<GenerateResponse, AppError> {
        let (_, result) = self
            .generate_with_request_id(
                prompt,
                max_tokens,
                temperature,
                context_label,
                pipeline_ctx,
                None,
            )
            .await;
        result
    }

    /// 同步生成核心逻辑：使用指定 profile，支持 pipeline 上下文与 request_id。
    /// v0.26.0: 透传 trace_id，用于全链路可观测性。
    async fn execute_generation(
        &self,
        profile: LlmProfile,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        pipeline_ctx: Option<PipelineContext>,
        request_id: Option<String>,
        timeout_seconds_override: Option<u64>,
        max_retries_override: Option<u32>,
        response_format: Option<ResponseFormat>,
        // v0.23.65: 请求级 system_prompt（来自 PromptRegistry writer_system 渲染）
        request_system_prompt: Option<String>,
        // v0.26.0: 生成链路 trace_id 透传
        trace_id: Option<String>,
        // v0.54.0: 原生 function calling
        tools: Option<Vec<ToolSpec>>,
    ) -> (String, Result<GenerateResponse, AppError>) {
        if !profile.enabled {
            let msg = format!("模型 {} 已被禁用，请在设置中启用或切换可用模型", profile.id);
            log::warn!(
                "[LLM] Refusing generation for disabled profile: {}",
                profile.id
            );
            return (
                request_id.unwrap_or_default(),
                Err(AppError::validation_failed(msg, Some("model_disabled"))),
            );
        }

        // v0.23.53: 状态提示使用用户定义的显示名称（profile.name），而非
        // API 模型标识符（profile.model，通常是 .gguf 文件名或 API model
        // 字段）。 若 name 为空则回退到 model。
        let model_name = if profile.name.trim().is_empty() {
            profile.model.clone()
        } else {
            profile.name.clone()
        };
        let provider = profile.provider.clone();
        let model_id = profile.id.clone();
        let pipeline_ref = pipeline_ctx.as_ref();
        let effective_retries = max_retries_override.unwrap_or(2u32);

        // v0.23.65: 解析系统提示词覆盖（三级优先级）。
        //
        // 优先级：LlmProfile.system_prompt_override（每模型）
        //       > AppConfig.writer_system_prompt_override（全局配置）
        //       > 请求级 request_system_prompt（PromptRegistry writer_system
        //       > 渲染）
        //
        // 这补全了 v0.23.61 注释声称但未实现的三级链——此前网关路径只读
        // profile.system_prompt_override，AppConfig 和 registry writer_system
        // 从未被消费。TimeSliced/TriShot 路径现在通过 request_system_prompt
        // 传入渲染好的 writer_system 写作准则。
        let system_prompt = profile
            .system_prompt_override
            .as_ref()
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .or_else(|| {
                // 2) AppConfig.writer_system_prompt_override（全局配置）
                self.config.lock().ok().and_then(|c| {
                    let s = &c.writer_system_prompt_override;
                    if s.trim().is_empty() {
                        None
                    } else {
                        Some(s.clone())
                    }
                })
            })
            .or(request_system_prompt); // 3) 请求级（registry writer_system
                                        //    渲染产物）

        // 大提示词判定必须包含 system：稳定文档通常放在 system 前缀里，
        // 只统计 user prompt 会漏掉几十万 token 的预填充。
        let system_chars = system_prompt
            .as_deref()
            .map(|s| s.chars().count())
            .unwrap_or(0);
        let prompt_chars = prompt.chars().count() + system_chars;
        let prompt_tokens_est = prompt_chars / 2;
        let configured_timeout =
            timeout_seconds_override.unwrap_or_else(|| Self::effective_timeout_seconds(&profile));
        let configured_first_chunk = self
            .config
            .lock()
            .ok()
            .map(|c| c.llm_first_chunk_timeout_secs)
            .unwrap_or(180u64);
        let limits = large_prompt_limits(
            prompt_tokens_est,
            configured_timeout,
            configured_first_chunk,
        );
        let effective_timeout = limits.timeout_seconds;

        // v0.11.8: 让 adapter 内部超时使用 override 值，这样移除外层
        // tokio::time::timeout 后仍然能保证单候选/整体超时策略生效。
        // 冷缓存预填充超预算时在这里一并放大：调用方（如 TriShot Call 3）
        // 给的短 timeout 会先于模型预填充结束，必须豁免。
        let mut profile_for_adapter = profile.clone();
        profile_for_adapter.timeout_seconds = effective_timeout;

        if limits.is_large {
            log::warn!(
                "[LLM] large prompt detected: model={}, prompt_chars={}, prompt_tokens_est={}, expected_prefill_seconds={}, timeout_extended={}, timeout_seconds={} (configured {}), first_chunk_timeout_seconds={} (configured {})",
                model_name,
                prompt_chars,
                prompt_tokens_est,
                limits.expected_prefill_seconds,
                limits.timeout_extended,
                effective_timeout,
                configured_timeout,
                limits.first_chunk_timeout_seconds,
                configured_first_chunk
            );
        }
        log::info!(
            target: "llm_metrics",
            "[LLM] execute_generation start: model={}, provider={:?}, timeout_seconds={}, max_retries={}",
            model_name,
            provider,
            effective_timeout,
            effective_retries
        );
        let adapter = match self.create_adapter_with_first_chunk_timeout(
            &profile_for_adapter,
            if limits.timeout_extended {
                Some(limits.first_chunk_timeout_seconds)
            } else {
                None
            },
        ) {
            Ok(a) => a,
            Err(e) => {
                log::error!(
                    "[LLM] Failed to create adapter for provider {:?}: {}",
                    provider,
                    e
                );
                return (request_id.unwrap_or_default(), Err(e));
            }
        };

        // v0.99.31: 小额度工具型调用（≤1024）也按结构化任务给 low——否则
        // 推理模型的 CoT 会先把预算烧光，每次工具调用都多花一个往返。
        let reasoning_effort = default_reasoning_effort(
            &profile,
            structured_for_reasoning_effort(response_format.is_some(), max_tokens),
        );
        let req = GenerateRequest {
            prompt,
            max_tokens,
            temperature,
            top_p: profile.top_p,
            frequency_penalty: profile.frequency_penalty,
            presence_penalty: profile.presence_penalty,
            response_format,
            system_prompt,
            trace_id: trace_id.clone(),
            tools,
            reasoning_effort,
        };

        let label = context_label.unwrap_or("");

        // v0.14.4: 识别后台静默调用（如模型健康探测），跳过心跳发射避免误导前端
        // 模型探测在应用启动时自动触发，不应让前端误以为用户的生成任务正在进行
        // v0.16.2: 时间线 2/3 的后台审计与洞察 LLM 调用同样静默——主流程已发出
        // GenerationPhase::Completed，若它们继续 emit 普通 progress event
        // 会让前端误以为主流程仍在跑（实测「写第二章」场景下被这些后台事件
        // 拖到 200s 假超时）。
        let is_silent_background = is_silent_background_label(label);

        // v0.23.11: 只有非静默/非探测调用才更新诊断提示词，避免 probe prompt
        // "Respond with exactly the word OK." 覆盖用户真正关心的生成提示词。
        if !is_silent_background {
            let req_id = request_id
                .clone()
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
            if let Some(store) = self.app_handle.try_state::<Arc<DiagnosticStore>>() {
                store.set_last_llm_prompt(LastLlmPrompt {
                    request_id: req_id.clone(),
                    context_label: label.to_string(),
                    model_id: model_id.clone(),
                    model_name: model_name.clone(),
                    provider: format!("{:?}", provider),
                    prompt: req.prompt.clone(),
                    prompt_chars,
                    prompt_tokens: prompt_tokens_est,
                    updated_at: chrono::Utc::now().to_rfc3339(),
                });
            }
            let prompt_preview: String = req.prompt.chars().take(500).collect();
            let _ = self.app_handle.emit(
                "llm-prompt-sent",
                serde_json::json!({
                    "request_id": req_id,
                    "context_label": context_label,
                    "model_id": model_id,
                    "model_name": model_name,
                    "provider": format!("{:?}", provider),
                    "prompt_preview": prompt_preview,
                    "prompt_chars": prompt_chars,
                    "prompt_tokens": prompt_tokens_est,
                }),
            );
        }
        let step_prefix = pipeline_ref
            .map(|p| format!("[{} {}/{}] ", p.step_name, p.step_number, p.total_steps))
            .unwrap_or_default();

        // v0.23.8: 进度文案带上具体模型 ID、提供商、提示词规模，让用户随时知道
        // backend 在做什么
        let provider_str = format!("{:?}", provider).to_lowercase();
        let connecting_msg = if label.is_empty() {
            format!(
                "{}连接模型 {}（{}）...",
                step_prefix, model_name, provider_str
            )
        } else {
            format!(
                "{}连接模型 {}（{}）用于 [{}]...",
                step_prefix, model_name, provider_str, label
            )
        };
        let large_prompt_notice = if !limits.is_large {
            String::new()
        } else if limits.timeout_extended {
            format!(
                "⚠️ 大提示词警示：约 {} tokens（超过 1 万），冷缓存预计预填充约 {} 秒；本次超时已放宽至 {} 秒、首字节 {} 秒。",
                prompt_tokens_est,
                limits.expected_prefill_seconds,
                effective_timeout,
                limits.first_chunk_timeout_seconds
            )
        } else {
            format!(
                "⚠️ 大提示词警示：约 {} tokens（超过 1 万），冷缓存预计预填充约 {} 秒；前缀命中时几乎无额外成本，仍按原超时等待。",
                prompt_tokens_est, limits.expected_prefill_seconds
            )
        };
        let sent_msg =
            if label.is_empty() {
                format!(
                    "{}已连接 {}，组合提示词约 {} 字符（估算 {} tokens），正在发送请求...{}",
                    step_prefix, model_name, prompt_chars, prompt_tokens_est, large_prompt_notice
                )
            } else {
                format!(
                "{}已连接 {} 用于 [{}]，组合提示词约 {} 字符（估算 {} tokens），正在发送请求...{}",
                step_prefix, model_name, label, prompt_chars, prompt_tokens_est, large_prompt_notice
            )
            };
        let completed_msg = if label.is_empty() {
            format!(
                "{}模型 {} 回应完成，正在解析结果...",
                step_prefix, model_name
            )
        } else {
            format!(
                "{}模型 {} 回应完成 [{}]，正在解析结果...",
                step_prefix, model_name, label
            )
        };

        if !is_silent_background {
            self.emit_llm_progress(
                "connecting",
                &connecting_msg,
                0,
                &model_name,
                &model_id,
                &provider_str,
                Some(prompt_chars),
                Some(prompt_tokens_est),
                None,
                pipeline_ref,
                request_id.as_deref(),
            );
        }

        // 启动心跳任务
        // v0.14.4: 后台静默调用（如 model_gateway_probe）跳过心跳，
        // 避免应用启动时探测请求误触发前端"AI 正在深度思考中..."状态栏
        // v0.23.8: 心跳文案带上具体模型 ID 与等待时长，不再只用“构思故事”。
        let app_handle = self.app_handle.clone();
        let model_hb = model_name.clone();
        let model_id_hb = model_id.clone();
        let provider_hb = provider_str.clone();
        let label_owned = label.to_string();
        let pipeline_ctx_for_heartbeat = pipeline_ctx.clone();
        let prompt_chars_hb = prompt_chars;
        let prompt_tokens_hb = prompt_tokens_est;
        let large_prompt_notice_hb = large_prompt_notice.clone();
        let trace_id_for_hb = request_id
            .as_ref()
            .and_then(|req_id| {
                self.app_handle
                    .try_state::<crate::tracing::TraceStore>()
                    .and_then(|store| store.trace_id_for_request(req_id))
            })
            .map(|s| s.to_string());
        let heartbeat_handle = if is_silent_background {
            tokio::spawn(async {
                // 静默调用：不发心跳
            })
        } else {
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(10));
                // v0.99.28: tokio interval 的第一次 tick 立即完成。消费掉它，
                // 否则每次 LLM 调用都会在 0 秒时发一条「已等待 0 秒」心跳并
                // 写 WARN（真机 2026-11-27 单日 431 条）。
                interval.tick().await;
                let start = std::time::Instant::now();
                loop {
                    interval.tick().await;
                    let elapsed = start.elapsed().as_secs();
                    let step_prefix_hb = pipeline_ctx_for_heartbeat
                        .as_ref()
                        .map(|p| format!("[{} {}/{}] ", p.step_name, p.step_number, p.total_steps))
                        .unwrap_or_default();
                    let message = if label_owned.is_empty() {
                        format!(
                            "{}等待模型 {}（{}）回应中，提示词约 {} 字符（估算 {} tokens），已等待 {} 秒{}",
                            step_prefix_hb, model_hb, provider_hb, prompt_chars_hb, prompt_tokens_hb, elapsed, large_prompt_notice_hb
                        )
                    } else {
                        format!(
                            "{}等待模型 {}（{}）的 [{}] 回应中，提示词约 {} 字符（估算 {} tokens），已等待 {} 秒{}",
                            step_prefix_hb, model_hb, provider_hb, label_owned, prompt_chars_hb, prompt_tokens_hb, elapsed, large_prompt_notice_hb
                        )
                    };
                    let emit_result = app_handle.emit(
                        "llm-generating-progress",
                        LlmGeneratingProgress {
                            stage: "generating".to_string(),
                            message: message.clone(),
                            elapsed_seconds: elapsed,
                            model: model_hb.clone(),
                            model_id: model_id_hb.clone(),
                            provider: provider_hb.clone(),
                            prompt_chars: Some(prompt_chars_hb),
                            prompt_tokens: Some(prompt_tokens_hb),
                            response_tokens: None,
                            pipeline_context: pipeline_ctx_for_heartbeat.clone(),
                            trace_id: trace_id_for_hb.clone(),
                        },
                    );
                    // v0.13.2: 用 warn!
                    // 级别记录心跳，确保无论日志过滤设置如何都能输出
                    // 如果 emit 失败（如序列化错误），同步记录错误原因
                    if let Err(e) = &emit_result {
                        log::warn!("[Heartbeat] emit FAILED after {}s: {}", elapsed, e);
                    } else {
                        log::warn!(
                            "[Heartbeat] fired: elapsed={}s msg=\"{}\"",
                            elapsed,
                            message
                        );
                    }
                    // v0.11.5: 不再在 600 秒后停止心跳。只要生成仍在继续，
                    // 前端就应该持续收到进度反馈；生成结束时 heartbeat_handle
                    // 会被 abort。
                }
            })
        };
        let _heartbeat_guard = AbortOnDrop(heartbeat_handle.abort_handle());

        if !is_silent_background {
            self.emit_llm_progress(
                "sent",
                &sent_msg,
                0,
                &model_name,
                &model_id,
                &provider_str,
                Some(prompt_chars),
                Some(prompt_tokens_est),
                None,
                pipeline_ref,
                request_id.as_deref(),
            );
        }

        // Wave 1: 注册取消通道（同步生成也支持取消）
        let request_id = request_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let (cancel_tx, mut cancel_rx) = tokio::sync::mpsc::channel::<()>(1);
        {
            let mut senders = self.cancel_senders.lock().unwrap();
            senders.insert(request_id.clone(), Some(cancel_tx));
        }

        let start_time = std::time::Instant::now();
        let timeout_seconds = effective_timeout;
        let max_retries = effective_retries;
        // v0.73.6: 与 AppConfig/前端默认值对齐（连接 60s / 首字节 180s）。
        let connect_timeout_seconds = self
            .config
            .lock()
            .ok()
            .map(|c| c.llm_connect_timeout_secs)
            .unwrap_or(60u64);
        let first_chunk_timeout_seconds = limits.first_chunk_timeout_seconds;

        if !is_silent_background {
            self.workflow_log(
                "llm.generate.start",
                format!("开始 LLM 调用: model_id={}", model_id),
                Some(serde_json::json!({
                    "request_id": request_id,
                    "model_id": model_id,
                    "model_name": model_name,
                    "provider": format!("{:?}", provider),
                    "context_label": context_label,
                    "prompt_chars": prompt_chars,
                    "prompt_tokens_est": prompt_tokens_est,
                    "timeout_seconds": timeout_seconds,
                    "first_chunk_timeout_seconds": first_chunk_timeout_seconds,
                    "connect_timeout_seconds": connect_timeout_seconds,
                    "large_prompt": limits.is_large,
                    "timeout_extended": limits.timeout_extended,
                    "expected_prefill_seconds": limits.expected_prefill_seconds,
                    "max_retries": max_retries,
                    "is_silent_background": is_silent_background,
                })),
            );
        }

        // v0.11.8: 超时与重试策略
        // - adapter.generate
        //   内部已拆分连接超时（10s）与生成超时（timeout_seconds），
        //   并在读取响应流时按 chunk 刷新计时器。
        // - 连接超时最多重试 1 次；生成超时/其他不可重试错误直接返回。
        let mut result: Result<GenerateResponse, AppError> =
            Err(AppError::internal("Generation did not run".to_string()));
        for attempt in 0..=max_retries {
            let adapter = adapter.box_clone();
            let req = req.clone();
            let attempt_result = tokio::select! {
                r = adapter.generate(req) => {
                    match r {
                        Ok(resp) => Ok(resp),
                        Err(e) => {
                            let err_msg = e.to_string();
                            if err_msg.contains(super::adapter::CONNECTION_TIMEOUT_MARKER) {
                                Err(AppError::llm_connection_timeout(
                                    connect_timeout_seconds * 1000,
                                ))
                            } else if err_msg
                                .contains(super::adapter::RESPONSE_HEADERS_TIMEOUT_MARKER)
                            {
                                Err(AppError::llm_response_timeout(
                                    first_chunk_timeout_seconds * 1000,
                                ))
                            } else if err_msg.contains(super::adapter::GENERATION_TIMEOUT_MARKER) {
                                Err(AppError::llm_generation_timeout(timeout_seconds * 1000))
                            } else if err_msg.contains("error sending request") {
                                // v0.93.3: 发送阶段失败（reqwest DNS/拒连/网络
                                // 瞬断）包成 LlmRequestFailed(Retry)——网关
                                // per-candidate retry_with_backoff 按 severity
                                // 门控，此前 Internal(Fatal) 使网关路径 0 重试
                                // 直接换候选（v0.86.0 分类在网关路径是死代码）。
                                Err(AppError::llm_request_failed(format!(
                                    "Generation failed: {}",
                                    e
                                )))
                            } else {
                                Err(AppError::internal(format!("Generation failed: {}", e)))
                            }
                        }
                    }
                }
                _ = cancel_rx.recv() => {
                    log::info!("[LLM] Generation cancelled for request_id: {}", request_id);
                    Err(AppError::cancelled("生成已取消"))
                }
            };

            match attempt_result {
                Ok(resp) => {
                    result = Ok(resp);
                    break;
                }
                Err(e) => {
                    result = Err(e.clone());
                    let is_connection_timeout = matches!(e, AppError::LlmConnectionTimeout { .. });
                    let is_response_timeout = matches!(e, AppError::LlmResponseTimeout { .. });
                    let can_retry = if is_connection_timeout {
                        // 连接超时重试 1 次（attempt 0 -> attempt 1）
                        attempt == 0
                    } else if is_response_timeout && limits.timeout_extended {
                        // 首字节 cap 已按冷预填充放宽；再重试一次等于让用户
                        // 再等一个完整预填充窗口，直接返回可操作错误。
                        log::warn!(
                            "[LLM] large prompt first-byte timeout after {}s, skip retry: model={}",
                            first_chunk_timeout_seconds,
                            model_name
                        );
                        false
                    } else if is_response_timeout {
                        attempt == 0
                    } else {
                        Self::is_retriable_error(&e) && attempt < max_retries
                    };
                    if !can_retry {
                        break;
                    }
                    // 指数退避：500ms, 1000ms, 2000ms...
                    let backoff_ms = 500u64 * 2u64.pow(attempt);
                    log::info!(
                        "[LLM] Retrying generation in {}ms (attempt {})",
                        backoff_ms,
                        attempt + 2
                    );
                    tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
                }
            }
        }

        let _ = self
            .cancel_senders
            .lock()
            .unwrap()
            .remove(&request_id)
            .flatten();

        if !is_silent_background {
            self.workflow_log(
                "llm.heartbeat.abort",
                "开始中止心跳任务",
                Some(serde_json::json!({"request_id": request_id})),
            );
        }
        heartbeat_handle.abort();
        // v0.23.17: 带超时的心跳等待——若心跳 task 卡在 emit()
        // 等同步阻塞操作中， tokio::task::abort() 无法立即终止。用 5s
        // 超时防止主流程被无限阻塞。
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), heartbeat_handle).await;
        if !is_silent_background {
            self.workflow_log(
                "llm.heartbeat.aborted",
                "心跳任务已完成/超时终止",
                Some(serde_json::json!({"request_id": request_id})),
            );
        }

        match result {
            Ok(response) => {
                let duration = start_time.elapsed().as_millis() as u64;
                log::info!(
                    "[LLM] Sync generation completed in {}ms response_len={}",
                    duration,
                    response.content.len()
                );
                if !is_silent_background {
                    self.workflow_log(
                        "llm.generate.completed",
                        format!("LLM 调用完成: model_id={} 耗时={}ms", model_id, duration),
                        Some(serde_json::json!({
                            "request_id": request_id,
                            "model_id": model_id,
                            "model_name": model_name,
                            "duration_ms": duration,
                            "response_tokens": response.tokens_used,
                            "response_chars": response.content.chars().count(),
                        })),
                    );
                    self.workflow_log(
                        "llm.record_call.start",
                        "开始写入 llm_calls 记录",
                        Some(serde_json::json!({"request_id": request_id})),
                    );
                }
                // v0.23.63: 探测调用跳过 llm_calls DB 写入，避免每 10s
                // keepalive 产生大量噪声记录。
                if !is_silent_background {
                    self.record_llm_call(LlmCallRecord {
                        model_id: &model_name,
                        model_name: Some(&model_name),
                        purpose: label,
                        prompt: &req.prompt,
                        response: Some(&response),
                        duration_ms: duration,
                        error: None,
                    });
                }
                // v0.23.19: record_llm_call 现在是 fire-and-forget，DB
                // 写入在阻塞线程池异步执行。 此处已立即返回，不会阻塞后续
                // emit_llm_progress。
                if !is_silent_background {
                    self.workflow_log(
                        "llm.record_call.done",
                        "llm_calls 记录已提交（fire-and-forget，DB 写入在后台线程）",
                        Some(serde_json::json!({"request_id": request_id})),
                    );
                    self.workflow_log(
                        "llm.emit_completed.start",
                        "准备发射 completed 进度事件",
                        Some(serde_json::json!({"request_id": request_id})),
                    );
                }
                if !is_silent_background {
                    self.emit_llm_progress(
                        "completed",
                        &completed_msg,
                        0,
                        &model_name,
                        &model_id,
                        &provider_str,
                        Some(prompt_chars),
                        Some(prompt_tokens_est),
                        Some(response.tokens_used as usize),
                        pipeline_ref,
                        Some(request_id.as_str()),
                    );
                }
                if !is_silent_background {
                    self.workflow_log(
                        "llm.emit_completed.done",
                        "completed 进度事件已发射",
                        Some(serde_json::json!({"request_id": request_id})),
                    );
                    self.workflow_log(
                        "llm.generate.return_ok",
                        "LLM 生成成功，准备返回结果给调用者",
                        Some(serde_json::json!({"request_id": request_id, "content_len": response.content.len()})),
                    );
                }
                (request_id.clone(), Ok(response))
            }
            Err(e) => {
                let is_timeout = matches!(
                    e,
                    AppError::LlmTimeout { .. }
                        | AppError::LlmConnectionTimeout { .. }
                        | AppError::LlmResponseTimeout { .. }
                        | AppError::LlmGenerationTimeout { .. }
                );
                let duration = start_time.elapsed().as_millis() as u64;
                if !is_silent_background {
                    self.workflow_log(
                        "llm.generate.error",
                        format!("LLM 调用失败: model_id={} 错误={}", model_id, e),
                        Some(serde_json::json!({
                            "request_id": request_id,
                            "model_id": model_id,
                            "model_name": model_name,
                            "duration_ms": duration,
                            "is_timeout": is_timeout,
                            "error": e.to_string(),
                        })),
                    );
                }
                // v0.23.63: 探测调用跳过 llm_calls DB 写入。
                if !is_silent_background {
                    self.record_llm_call(LlmCallRecord {
                        model_id: &model_name,
                        model_name: Some(&model_name),
                        purpose: label,
                        prompt: &req.prompt,
                        response: None,
                        duration_ms: duration,
                        error: Some(&e),
                    });
                }
                if !is_silent_background {
                    self.emit_llm_progress(
                        "error",
                        &e.to_string(),
                        if is_timeout { 600 } else { 0 },
                        &model_name,
                        &model_id,
                        &provider_str,
                        Some(prompt_chars),
                        Some(prompt_tokens_est),
                        None,
                        pipeline_ref,
                        Some(request_id.as_str()),
                    );
                }
                (request_id.clone(), Err(e))
            }
        }
    }

    /// 同步生成文本，返回 (request_id, Result) — 供上层取消使用
    ///
    /// `request_id`: 上层传入的取消标识；为 None 时内部生成 UUID。
    pub async fn generate_with_request_id(
        &self,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        pipeline_ctx: Option<PipelineContext>,
        request_id: Option<String>,
    ) -> (String, Result<GenerateResponse, AppError>) {
        let profile = match self.get_active_profile() {
            Some(p) => p,
            None => {
                log::error!("[LLM] Active profile not found");
                return (
                    request_id.unwrap_or_default(),
                    Err(AppError::internal("No active LLM profile configured")),
                );
            }
        };
        self.execute_generation(
            profile,
            prompt,
            max_tokens,
            temperature,
            context_label,
            pipeline_ctx,
            request_id,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .await
    }

    /// 使用指定模型配置同步生成文本（带统一超时 + 心跳进度）
    pub async fn generate_with_profile(
        &self,
        profile_id: &str,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
    ) -> Result<GenerateResponse, AppError> {
        let (_, result) = self
            .generate_with_profile_and_request_id(
                profile_id,
                prompt,
                max_tokens,
                temperature,
                None,
                None,
                None,
                None,
            )
            .await;
        result
    }

    /// 使用指定模型配置同步生成文本，支持上下文描述
    pub async fn generate_with_profile_and_context(
        &self,
        profile_id: &str,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
    ) -> Result<GenerateResponse, AppError> {
        let (_, result) = self
            .generate_with_profile_and_request_id(
                profile_id,
                prompt,
                max_tokens,
                temperature,
                context_label,
                None,
                None,
                None,
            )
            .await;
        result
    }

    /// 使用指定模型配置同步生成文本，返回 (request_id, Result) — 供上层取消使用
    pub async fn generate_with_profile_and_request_id(
        &self,
        profile_id: &str,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        request_id: Option<String>,
        timeout_seconds_override: Option<u64>,
        max_retries_override: Option<u32>,
    ) -> (String, Result<GenerateResponse, AppError>) {
        log::info!(
            "[LLM] Starting sync generation with profile={} prompt_len={}",
            profile_id,
            prompt.len()
        );

        let profile = match self.get_profile_by_id(profile_id) {
            Some(p) => p,
            None => {
                log::error!("[LLM] Active profile not found: {}", profile_id);
                return (
                    request_id.unwrap_or_default(),
                    Err(AppError::not_found("llm_profile", profile_id)),
                );
            }
        };

        self.execute_generation(
            profile,
            prompt,
            max_tokens,
            temperature,
            context_label,
            None,
            request_id,
            timeout_seconds_override,
            max_retries_override,
            None,
            None,
            None,
            None,
        )
        .await
    }

    /// 使用指定模型配置同步生成文本，返回 (request_id, Result)，并显式指定
    /// `response_format`。供模型网关/审稿等需要结构化输出的路径使用。
    /// v0.26.0: 透传 trace_id 用于全链路可观测性。
    pub async fn generate_with_profile_and_request_id_with_format(
        &self,
        profile_id: &str,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        request_id: Option<String>,
        timeout_seconds_override: Option<u64>,
        max_retries_override: Option<u32>,
        response_format: Option<ResponseFormat>,
        // v0.23.65: 请求级 system_prompt 透传
        system_prompt: Option<String>,
        // v0.26.0: 生成链路 trace_id 透传
        trace_id: Option<String>,
        // v0.54.0: 原生 function calling
        tools: Option<Vec<ToolSpec>>,
    ) -> (String, Result<GenerateResponse, AppError>) {
        log::info!(
            "[LLM] Starting sync generation with profile={} prompt_len={} format={:?}",
            profile_id,
            prompt.len(),
            response_format
        );

        let profile = match self.get_profile_by_id(profile_id) {
            Some(p) => p,
            None => {
                log::error!("[LLM] Active profile not found: {}", profile_id);
                return (
                    request_id.unwrap_or_default(),
                    Err(AppError::not_found("llm_profile", profile_id)),
                );
            }
        };

        self.execute_generation(
            profile,
            prompt,
            max_tokens,
            temperature,
            context_label,
            None,
            request_id,
            timeout_seconds_override,
            max_retries_override,
            response_format,
            system_prompt,
            trace_id,
            tools,
        )
        .await
    }

    /// 使用指定模型配置同步生成文本，支持上下文描述 + Pipeline步骤上下文
    pub async fn generate_with_profile_context_and_pipeline(
        &self,
        profile_id: &str,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        pipeline_ctx: Option<PipelineContext>,
    ) -> Result<GenerateResponse, AppError> {
        let (_, result) = self
            .generate_with_profile_context_and_pipeline_and_request_id(
                profile_id,
                prompt,
                max_tokens,
                temperature,
                context_label,
                pipeline_ctx,
                None,
                None,
                None,
                None,
                None,
            )
            .await;
        result
    }

    /// 使用指定模型配置同步生成文本，支持 Pipeline 步骤上下文，返回
    /// (request_id, Result)
    pub async fn generate_with_profile_context_and_pipeline_and_request_id(
        &self,
        profile_id: &str,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        pipeline_ctx: Option<PipelineContext>,
        request_id: Option<String>,
        timeout_seconds_override: Option<u64>,
        max_retries_override: Option<u32>,
        response_format: Option<ResponseFormat>,
        // v0.26.0: 生成链路 trace_id 透传
        trace_id: Option<String>,
    ) -> (String, Result<GenerateResponse, AppError>) {
        log::info!(
            "[LLM] Starting sync generation with profile={} prompt_len={}",
            profile_id,
            prompt.len()
        );

        let profile = match self.get_profile_by_id(profile_id) {
            Some(p) => p,
            None => {
                log::error!("[LLM] Active profile not found: {}", profile_id);
                return (
                    request_id.unwrap_or_default(),
                    Err(AppError::not_found("llm_profile", profile_id)),
                );
            }
        };

        self.execute_generation(
            profile,
            prompt,
            max_tokens,
            temperature,
            context_label,
            pipeline_ctx,
            request_id,
            timeout_seconds_override,
            max_retries_override,
            response_format,
            None,
            trace_id,
            None,
        )
        .await
    }

    /// 流式生成文本（启动 30 秒超时 + chunk 60 秒超时）
    ///
    /// 通过Tauri事件向前端发送生成进度
    /// 事件名称: `llm-stream-chunk`, `llm-stream-complete`, `llm-stream-error`
    pub async fn generate_stream(
        &self,
        request_id: String,
        prompt: String,
        context: Option<String>,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
    ) -> Result<(), AppError> {
        let start_time = std::time::Instant::now();

        let profile = self.get_active_profile().ok_or_else(|| {
            AppError::validation_failed(
                "没有可用的活跃语言模型，请先在设置中启用模型",
                Some("no_active_model"),
            )
        })?;

        if !profile.enabled {
            return Err(AppError::validation_failed(
                format!("活跃模型 {} 已被禁用，请在设置中启用或切换", profile.id),
                Some("model_disabled"),
            ));
        }

        // 构建增强提示词
        let enhanced_prompt = self.build_writing_prompt(&prompt, context.as_deref());

        log::info!(
            "[LLM] Starting stream generation with request_id: {}",
            request_id
        );
        log::debug!(
            "[LLM] Prompt: {}...",
            enhanced_prompt.chars().take(100).collect::<String>()
        );

        let adapter = self.create_adapter(&profile)?;

        let request = GenerateRequest {
            prompt: enhanced_prompt,
            max_tokens,
            temperature,
            top_p: profile.top_p,
            frequency_penalty: profile.frequency_penalty,
            presence_penalty: profile.presence_penalty,
            response_format: None,
            system_prompt: None,
            trace_id: None,
            tools: None,
            reasoning_effort: default_reasoning_effort(&profile, false),
        };

        // 流式首 chunk 超时：本地模型冷启动可能需要更久，按 profile
        // 超时动态计算， 最低 30 秒、最高 120 秒，避免硬编码 30
        // 秒误杀本地大模型。
        let startup_timeout_seconds = Self::effective_timeout_seconds(&profile).min(120).max(30);
        let mut rx = timeout(
            Duration::from_secs(startup_timeout_seconds),
            adapter.generate_stream(request),
        )
        .await
        .map_err(|_| AppError::llm_timeout(startup_timeout_seconds * 1000))?
        .map_err(|e| AppError::internal(format!("Stream setup failed: {}", e)))?;

        let mut full_text = String::new();
        let mut is_first = true;

        // 注册取消通道
        let (cancel_tx, mut cancel_rx) = tokio::sync::mpsc::channel::<()>(1);
        {
            let mut senders = self.cancel_senders.lock().unwrap();
            senders.insert(request_id.clone(), Some(cancel_tx));
        }

        // chunk 超时：60 秒没有收到新数据就中断（与本地大模型实际速度匹配）
        let chunk_timeout_seconds = 60u64;
        let chunk_timeout = Duration::from_secs(chunk_timeout_seconds);

        // 流式 batching：聚合高频小 chunk 再跨 webview 发送，降低 IPC 开销。
        // 首 chunk 立即发送；后续按 80ms 或 40 字符批量发送。
        const BATCH_MAX_CHARS: usize = 40;
        const BATCH_TIMEOUT: Duration = Duration::from_millis(80);
        let mut buffer = String::with_capacity(BATCH_MAX_CHARS);
        let mut flush_deadline: Option<Instant> = None;

        let flush_buffer =
            |buffer: &mut String, full_text: &mut String, is_first: &mut bool, is_last: bool| {
                if buffer.is_empty() && !is_last {
                    return;
                }
                full_text.push_str(buffer);
                let chunk = std::mem::take(buffer);
                let stream_chunk = StreamChunk {
                    chunk,
                    is_first: *is_first,
                    is_last,
                    model: profile.model.clone(),
                };
                let _ = self
                    .app_handle
                    .emit(&format!("llm-stream-chunk-{}", request_id), stream_chunk);
                *is_first = false;
            };

        loop {
            let deadline_sleep = async {
                match flush_deadline {
                    Some(d) => {
                        let now = Instant::now();
                        if d > now {
                            tokio::time::sleep(d - now).await;
                        }
                    }
                    None => std::future::pending::<()>().await,
                }
            };

            tokio::select! {
                biased;
                _ = cancel_rx.recv() => {
                    log::info!("[LLM] Generation cancelled for request_id: {}", request_id);
                    flush_buffer(&mut buffer, &mut full_text, &mut is_first, false);
                    break;
                }
                _ = deadline_sleep, if flush_deadline.is_some() => {
                    flush_buffer(&mut buffer, &mut full_text, &mut is_first, false);
                    flush_deadline = None;
                }
                chunk_result = timeout(chunk_timeout, rx.recv()) => {
                    match chunk_result {
                        Ok(Some(Ok(chunk))) => {
                            buffer.push_str(&chunk);
                            if is_first || buffer.len() >= BATCH_MAX_CHARS {
                                flush_buffer(&mut buffer, &mut full_text, &mut is_first, false);
                                flush_deadline = None;
                            } else if flush_deadline.is_none() {
                                flush_deadline = Some(Instant::now() + BATCH_TIMEOUT);
                            }
                        }
                        Ok(Some(Err(e))) => {
                            flush_buffer(&mut buffer, &mut full_text, &mut is_first, false);
                            let _ = self.cancel_senders.lock().unwrap().remove(&request_id);
                            let error = GenerationError {
                                error: e.to_string(),
                                error_code: "STREAM_ERROR".to_string(),
                            };
                            let _ = self.app_handle.emit(&format!("llm-stream-error-{}", request_id), error);
                            return Err(AppError::internal(format!("Stream error: {}", e)));
                        }
                        Ok(None) => {
                            flush_buffer(&mut buffer, &mut full_text, &mut is_first, true);
                            break;
                        }
                        Err(_) => {
                            // chunk 超时
                            flush_buffer(&mut buffer, &mut full_text, &mut is_first, false);
                            let _ = self.cancel_senders.lock().unwrap().remove(&request_id);
                            let error = GenerationError {
                                error: format!("模型响应超时（{}秒内未收到新数据）", chunk_timeout_seconds),
                                error_code: "CHUNK_TIMEOUT".to_string(),
                            };
                            let _ = self.app_handle.emit(&format!("llm-stream-error-{}", request_id), error);
                            return Err(AppError::llm_timeout(chunk_timeout_seconds * 1000));
                        }
                    }
                }
            }
        }

        let _ = self.cancel_senders.lock().unwrap().remove(&request_id);
        self.clear_cancellation(&request_id);

        // 发送完成事件
        let duration = start_time.elapsed().as_millis() as u64;
        let complete = GenerationComplete {
            full_text: full_text.clone(),
            model: profile.model.clone(),
            tokens_used: full_text.len() as i32 / 2, // 粗略估计
            cost: 0.001,                             // 粗略估计
            duration_ms: duration,
        };

        let _ = self
            .app_handle
            .emit(&format!("llm-stream-complete-{}", request_id), complete);

        log::info!("[LLM] Stream generation completed in {}ms", duration);

        Ok(())
    }

    /// 构建写作专用提示词
    fn build_writing_prompt(&self, user_input: &str, context: Option<&str>) -> String {
        build_writing_prompt(user_input, context)
    }

    /// 带 Prompt/Response 缓存的同步生成（主要用于 test_connection
    /// 等确定性请求）
    async fn generate_cached(
        &self,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
    ) -> Result<GenerateResponse, AppError> {
        let profile = match self.get_active_profile() {
            Some(p) => p,
            None => {
                return Err(AppError::internal("No active LLM profile configured"));
            }
        };

        if let Some(cached) =
            self.prompt_cache
                .get(&profile, &prompt, max_tokens, temperature, None)
        {
            return Ok(cached);
        }

        let response = self
            .generate(prompt.clone(), max_tokens, temperature)
            .await?;
        self.prompt_cache.put(
            &profile,
            &prompt,
            max_tokens,
            temperature,
            None,
            response.clone(),
        );
        Ok(response)
    }

    /// 测试连接
    pub async fn test_connection(&self) -> Result<(bool, u64), AppError> {
        let profile = self
            .get_active_profile()
            .ok_or_else(|| AppError::internal("No active LLM profile configured"))?;

        let base_url = profile.api_base.as_deref().unwrap_or("default");
        log::debug!("[LLM] Testing connection to {}", base_url);

        let start = std::time::Instant::now();

        // 发送一个简单的测试请求；使用缓存避免频繁测试时重复调用模型
        let test_prompt = "Hello, respond with 'OK' only.";

        match self
            .generate_cached(test_prompt.to_string(), Some(10), Some(0.0))
            .await
        {
            Ok(_) => {
                let latency = start.elapsed().as_millis() as u64;
                log::info!("[LLM] Connection test passed for {}", base_url);
                Ok((true, latency))
            }
            Err(e) => {
                log::warn!("[LLM] Connection test failed: {}", e);
                Err(e)
            }
        }
    }

    /// 取消指定 request_id 的流式生成，并传播取消信号到关联的后台 ingest 任务。
    pub fn cancel_generation(&self, request_id: &str) {
        {
            let mut cancelled = self.cancelled_requests.lock().unwrap();
            cancelled.insert(request_id.to_string());
        }
        let mut senders = self.cancel_senders.lock().unwrap();
        if let Some(opt_sender) = senders.get_mut(request_id) {
            if let Some(sender) = opt_sender.take() {
                let _ = sender.try_send(());
                log::info!("[LLM] Cancel signal sent for request_id: {}", request_id);
            } else {
                log::info!(
                    "[LLM] Cancel already requested for request_id: {}",
                    request_id
                );
            }
        } else {
            log::info!(
                "[LLM] No active generation found for request_id: {}",
                request_id
            );
        }

        // C2: 传播取消到该 request_id 对应的后台记忆 ingest 任务。
        crate::memory::writer::cancel_ingest_token(request_id);
    }

    /// v0.14.0: 取消所有进行中的 LLM 生成。
    ///
    /// 在 `smart_execute` 整体超时或前端超时时调用，确保不会留下孤儿 LLM 任务
    /// 继续占用模型服务端资源。遍历所有已注册的 `cancel_senders` 发送取消信号。
    pub fn cancel_all_generations(&self) {
        let mut senders = self.cancel_senders.lock().unwrap();
        let count = senders.len();
        if count == 0 {
            return;
        }
        log::warn!(
            "[LLM] Cancelling all {} in-flight generation(s) due to timeout/cancel",
            count
        );
        for (request_id, opt_sender) in senders.iter_mut() {
            // 标记为已取消
            self.cancelled_requests
                .lock()
                .unwrap()
                .insert(request_id.clone());
            if let Some(sender) = opt_sender.take() {
                let _ = sender.try_send(());
            }
            // 传播取消到后台 ingest
            crate::memory::writer::cancel_ingest_token(request_id);
        }
        senders.clear();
    }

    /// 检查指定 request_id 是否已被请求取消
    pub fn is_cancelled(&self, request_id: &str) -> bool {
        self.cancelled_requests.lock().unwrap().contains(request_id)
    }

    /// 清理已完成的 request_id 取消记录（可选，防止集合无限增长）
    pub fn clear_cancellation(&self, request_id: &str) {
        let mut cancelled = self.cancelled_requests.lock().unwrap();
        cancelled.remove(request_id);
    }
}

#[async_trait::async_trait]
impl<R: Runtime + 'static> crate::ports::LlmService for LlmService<R> {
    async fn generate(
        &self,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
    ) -> Result<GenerateResponse, AppError> {
        self.generate(prompt, max_tokens, temperature).await
    }

    async fn generate_with_context(
        &self,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
    ) -> Result<GenerateResponse, AppError> {
        self.generate_with_context(prompt, max_tokens, temperature, context_label)
            .await
    }

    async fn generate_with_request_id(
        &self,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
        pipeline_ctx: Option<PipelineContext>,
        request_id: Option<String>,
    ) -> (String, Result<GenerateResponse, AppError>) {
        self.generate_with_request_id(
            prompt,
            max_tokens,
            temperature,
            context_label,
            pipeline_ctx,
            request_id,
        )
        .await
    }

    async fn generate_with_profile(
        &self,
        profile_id: &str,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
    ) -> Result<GenerateResponse, AppError> {
        self.generate_with_profile(profile_id, prompt, max_tokens, temperature)
            .await
    }

    async fn generate_stream(
        &self,
        request_id: String,
        prompt: String,
        context: Option<String>,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
    ) -> Result<(), AppError> {
        self.generate_stream(request_id, prompt, context, max_tokens, temperature)
            .await
    }

    fn is_cancelled(&self, request_id: &str) -> bool {
        self.is_cancelled(request_id)
    }

    async fn test_connection(&self) -> Result<(bool, u64), AppError> {
        self.test_connection().await
    }

    fn get_active_profile(&self) -> Option<LlmProfile> {
        self.get_active_profile()
    }
}

/// 构建写作专用提示词（纯函数，无需 self）
fn build_writing_prompt(user_input: &str, context: Option<&str>) -> String {
    let mut prompt = String::new();

    // 系统提示
    prompt.push_str("你是一位专业的小说创作助手，擅长中文写作。\n\n");

    // 上下文
    if let Some(ctx) = context {
        prompt.push_str("【前文上下文】\n");
        prompt.push_str(ctx);
        prompt.push_str("\n\n");
    }

    // 用户输入
    prompt.push_str("【续写要求】\n");
    prompt.push_str(user_input);
    prompt.push_str("\n\n");

    // 输出要求
    prompt.push_str("请直接输出续写内容，不要添加解释。保持文风一致，情节连贯。");

    prompt
}

impl<R: Runtime> Clone for LlmService<R> {
    fn clone(&self) -> Self {
        Self {
            app_handle: self.app_handle.clone(),
            config: Arc::clone(&self.config),
            cancel_senders: Arc::clone(&self.cancel_senders),
            adapter_cache: Arc::clone(&self.adapter_cache),
            prompt_cache: self.prompt_cache.clone(),
            cancelled_requests: Arc::clone(&self.cancelled_requests),
            writer_local_semaphore: Arc::clone(&self.writer_local_semaphore),
            writer_remote_semaphore: Arc::clone(&self.writer_remote_semaphore),
            llm_port: Arc::clone(&self.llm_port),
        }
    }
}

/// 后台 LLM 标签：不发射心跳、不拉高幕前 isGenerating。
pub(crate) fn is_silent_background_label(label: &str) -> bool {
    matches!(
        label,
        "model_gateway_probe"
            | "pre-call-probe"
            | "input_hint"
            | "intent_detection"
            | "async-audit-inspector"
            | "async-insight"
            | "async-deep-insight"
            | "background-summary"
            | "tri-shot-router"
            | "tri-shot-refiner"
            | "bg-auto-rewriter"
            | "bg-ingest"
            | "bg-producer-resume"
            | "background-commit-digest"
            | "记忆-内容分析"
            | "记忆-生成知识"
            | "记忆-叙事事件提取"
            | "strategy_select"
            | "生成世界观设定"
            | "生成故事大纲"
            | "生成角色"
            | "生成场景大纲"
            | "生成伏笔"
            | "mini_review"
            | "auto_contract_master_setting"
            | "auto_contract_chapter"
            | "auto_contract_scene_outline"
            | "auto_contract_default_character"
            | "bg-observe-editor"
            | "后台级联扫描"
            | "后台风格提炼"
    )
}

// =============================================================================
// W4-B5: 配额逻辑单元测试
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observe_editor_label_is_silent_background() {
        assert!(is_silent_background_label("bg-observe-editor"));
        assert!(!is_silent_background_label("smart_execute"));
    }

    fn reasoning_profile(capabilities: Vec<ModelCapability>) -> LlmProfile {
        LlmProfile {
            id: "test".to_string(),
            name: "Test".to_string(),
            description: None,
            provider: LlmProvider::OpenAI,
            model_source: crate::config::settings::ModelSource::Local,
            model: "deepseek-flash".to_string(),
            api_key: "key".to_string(),
            api_base: None,
            is_local_model: false,
            max_tokens: 100,
            temperature: 0.7,
            top_p: None,
            frequency_penalty: None,
            presence_penalty: None,
            timeout_seconds: 300,
            is_default: false,
            capabilities,
            enabled: true,
            kind: crate::config::settings::ModelKind::Chat,
            max_context_length: 8192,
            quality_tier: crate::config::settings::QualityTier::Medium,
            speed_tier: crate::config::settings::SpeedTier::Normal,
            cost_per_1k_input: None,
            cost_per_1k_output: None,
            tags: vec![],
            supports_system_prompt: true,
            supports_streaming: true,
            knowledge_cutoff: None,
            reasoning_effort: None,
            system_prompt_override: None,
        }
    }

    /// v0.99.39：真机 2026-12-07 `agency_writer` 单日 23 次「empty content」
    /// 失败全部是原生 tool_calls 响应（chapter 稿件由 board_write 参数承载）。
    /// 只有「既无正文也无工具调用」才计入失败。
    #[test]
    fn response_is_empty_failure_excludes_tool_call_responses() {
        let tool_call = crate::llm::adapter::ToolCall {
            id: "call_1".into(),
            name: "board_write".into(),
            arguments: serde_json::json!({"key": "第1章"}),
        };
        let tool_only = GenerateResponse {
            content: String::new(),
            model: "deepseek-v4".into(),
            tokens_used: 100,
            cost: 0.0,
            tool_calls: vec![tool_call],
        };
        assert!(!response_is_empty_failure(Some(&tool_only)));
        let empty = GenerateResponse {
            tool_calls: Vec::new(),
            ..tool_only.clone()
        };
        assert!(response_is_empty_failure(Some(&empty)));
        let with_content = GenerateResponse {
            content: "正文".into(),
            ..empty
        };
        assert!(!response_is_empty_failure(Some(&with_content)));
        assert!(!response_is_empty_failure(None));
    }

    #[test]
    fn structured_reasoning_task_defaults_to_low_effort() {
        let profile = reasoning_profile(vec![ModelCapability::Reasoning]);
        assert_eq!(
            default_reasoning_effort(&profile, true).as_deref(),
            Some("low")
        );
        // v0.99.21：创作保持模型/显式 effort，空正文时适配器重试临时降 low。
        assert_eq!(default_reasoning_effort(&profile, false), None);
    }

    /// v0.99.31: 真机 12-02 标题自动取名（256 tokens，无 response_format）
    /// 连续撞额度：deepseek-v4 默认 high，CoT 先烧掉 256 → 空正文 → ×4 重试。
    /// 小额度调用必须按结构化任务给 low。
    #[test]
    fn utility_token_budget_counts_as_structured_for_effort() {
        // 真机预算：标题 256、提交摘要 400、场契约核对 256
        assert!(is_utility_token_budget(Some(256)));
        assert!(is_utility_token_budget(Some(400)));
        assert!(is_utility_token_budget(Some(600)));
        assert!(is_utility_token_budget(Some(1_024)));
        // 创作/长文预算与未声明预算不算工具型
        assert!(!is_utility_token_budget(Some(1_025)));
        assert!(!is_utility_token_budget(Some(8_192)));
        assert!(!is_utility_token_budget(Some(32_768)));
        assert!(!is_utility_token_budget(None));
        assert!(!is_utility_token_budget(Some(0)));
        assert!(!is_utility_token_budget(Some(-1)));

        // 接线：无 response_format 的 256-token 调用 → structured=true → low
        let profile = reasoning_profile(vec![ModelCapability::Reasoning]);
        assert!(structured_for_reasoning_effort(false, Some(256)));
        assert_eq!(
            default_reasoning_effort(&profile, structured_for_reasoning_effort(false, Some(256)))
                .as_deref(),
            Some("low")
        );
        // 无 format 的创作长文仍是模型/显式 effort（v0.99.21 质量护栏）
        assert!(!structured_for_reasoning_effort(false, Some(32_768)));
        assert_eq!(
            default_reasoning_effort(
                &profile,
                structured_for_reasoning_effort(false, Some(32_768))
            ),
            None
        );
        // JSON 任务不依赖预算
        assert!(structured_for_reasoning_effort(true, None));
    }

    /// v0.99.35：章节摘要预算必须留在工具型额度内（≤1024），否则会掉出
    /// 低 effort 通道；同时不能回到 400 那种被 CoT 一口吃光的紧预算。
    #[test]
    fn chapter_summary_budget_stays_within_utility_lane() {
        let budget = crate::story_system::chapter_summary::CHAPTER_SUMMARY_MAX_TOKENS;
        assert!(budget >= 800, "推理模型 CoT 常 >400 tokens: {budget}");
        assert!(
            is_utility_token_budget(Some(budget)),
            "必须走低 effort: {budget}"
        );
    }

    #[test]
    fn explicit_reasoning_effort_wins_over_task_default() {
        let mut profile = reasoning_profile(vec![ModelCapability::Reasoning]);
        profile.reasoning_effort = Some("high".to_string());
        assert_eq!(
            default_reasoning_effort(&profile, true).as_deref(),
            Some("high")
        );
        assert_eq!(
            default_reasoning_effort(&profile, false).as_deref(),
            Some("high")
        );
    }

    #[test]
    fn non_reasoning_profile_never_gets_reasoning_effort() {
        // Qwren127 这类本地 OpenAI 兼容端点未声明 reasoning；带未知参数
        // reasoning_effort 可能被直接 400。
        let profile = reasoning_profile(vec![ModelCapability::Chat]);
        assert_eq!(default_reasoning_effort(&profile, true), None);
        assert_eq!(default_reasoning_effort(&profile, false), None);
    }

    #[test]
    fn large_prompt_limits_leave_short_prompts_untouched() {
        let limits = large_prompt_limits(9_999, 120, 60);
        assert!(!limits.is_large);
        assert_eq!(limits.timeout_seconds, 120);
        assert_eq!(limits.first_chunk_timeout_seconds, 60);
    }

    #[test]
    fn large_prompt_limits_warn_without_extending_cheap_cold_prefill() {
        // 1 万 token 全新内容约 4 秒；默认 180s/300s 足够，不应仅因
        // 超过警示阈值就放宽到 10 分钟。
        let limits = large_prompt_limits(10_001, 300, 180);
        assert!(limits.is_large);
        assert!(!limits.timeout_extended);
        assert_eq!(limits.expected_prefill_seconds, 5);
        assert_eq!(limits.timeout_seconds, 300);
        assert_eq!(limits.first_chunk_timeout_seconds, 180);
    }

    #[test]
    fn large_prompt_limits_extend_by_cold_prefill_estimate() {
        // 40 万 token 冷预填充约 160 秒，超过默认 180s 首字节 cap 的
        // 安全余量，才放宽。
        let limits = large_prompt_limits(400_000, 300, 180);
        assert!(limits.is_large);
        assert!(limits.timeout_extended);
        assert_eq!(limits.expected_prefill_seconds, 160);
        assert_eq!(limits.first_chunk_timeout_seconds, 190);
        assert_eq!(limits.timeout_seconds, 310);

        // 100 万 token 冷预填充约 400 秒：首字节 430s，总超时 550s。
        let million = large_prompt_limits(1_000_000, 300, 180);
        assert_eq!(million.expected_prefill_seconds, 400);
        assert_eq!(million.first_chunk_timeout_seconds, 430);
        assert_eq!(million.timeout_seconds, 550);
    }

    #[test]
    fn large_prompt_limits_never_shrink_configured_timeouts() {
        let already_long = large_prompt_limits(20_000, 1_200, 800);
        assert!(!already_long.timeout_extended);
        assert_eq!(already_long.timeout_seconds, 1_200);
        assert_eq!(already_long.first_chunk_timeout_seconds, 800);

        let huge = large_prompt_limits(2_000_000, 1_200, 800);
        assert_eq!(huge.timeout_seconds, 1_200);
        assert_eq!(huge.first_chunk_timeout_seconds, 800);
        assert!(!huge.timeout_extended);
    }

    #[test]
    fn test_build_writing_prompt_without_context() {
        let prompt = build_writing_prompt("写一个关于太空的故事", None);
        assert!(prompt.contains("你是一位专业的小说创作助手"));
        assert!(prompt.contains("【续写要求】"));
        assert!(prompt.contains("写一个关于太空的故事"));
        assert!(prompt.contains("请直接输出续写内容"));
        assert!(!prompt.contains("【前文上下文】"));
    }

    #[test]
    fn test_build_writing_prompt_with_context() {
        let prompt = build_writing_prompt("继续写下去", Some("之前的章节内容..."));
        assert!(prompt.contains("你是一位专业的小说创作助手"));
        assert!(prompt.contains("【前文上下文】"));
        assert!(prompt.contains("之前的章节内容..."));
        assert!(prompt.contains("【续写要求】"));
        assert!(prompt.contains("继续写下去"));
        assert!(prompt.contains("请直接输出续写内容"));
    }

    #[test]
    fn test_build_writing_prompt_empty_input() {
        let prompt = build_writing_prompt("", None);
        assert!(prompt.contains("【续写要求】"));
        assert!(prompt.contains("请直接输出续写内容"));
    }

    #[test]
    fn test_stream_chunk_serialization() {
        let chunk = StreamChunk {
            chunk: "Hello".to_string(),
            is_first: true,
            is_last: false,
            model: "gpt-4".to_string(),
        };
        let json = serde_json::to_string(&chunk).unwrap();
        assert!(json.contains("Hello"));
        assert!(json.contains("gpt-4"));

        let deserialized: StreamChunk = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.chunk, "Hello");
        assert!(deserialized.is_first);
        assert!(!deserialized.is_last);
    }

    #[test]
    fn test_generation_complete_serialization() {
        let complete = GenerationComplete {
            full_text: "全文内容".to_string(),
            model: "claude-3".to_string(),
            tokens_used: 100,
            cost: 0.002,
            duration_ms: 1234,
        };
        let json = serde_json::to_string(&complete).unwrap();
        let deserialized: GenerationComplete = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.full_text, "全文内容");
        assert_eq!(deserialized.tokens_used, 100);
        assert_eq!(deserialized.cost, 0.002);
        assert_eq!(deserialized.duration_ms, 1234);
    }

    #[test]
    fn test_generation_error_serialization() {
        let error = GenerationError {
            error: "连接超时".to_string(),
            error_code: "TIMEOUT".to_string(),
        };
        let json = serde_json::to_string(&error).unwrap();
        let deserialized: GenerationError = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.error, "连接超时");
        assert_eq!(deserialized.error_code, "TIMEOUT");
    }

    #[test]
    fn test_llm_generating_progress_serialization() {
        let pipeline_ctx = PipelineContext {
            step_name: "内容评审".to_string(),
            step_number: 2,
            total_steps: 5,
            action: "正在生成评审意见".to_string(),
        };
        let progress = LlmGeneratingProgress {
            stage: "generating".to_string(),
            message: "AI 正在深度思考中...".to_string(),
            elapsed_seconds: 30,
            model: "gpt-4".to_string(),
            model_id: "profile-gpt4".to_string(),
            provider: "openai".to_string(),
            prompt_chars: Some(1200),
            prompt_tokens: Some(600),
            response_tokens: None,
            pipeline_context: Some(pipeline_ctx),
            trace_id: None,
        };
        let json = serde_json::to_string(&progress).unwrap();
        let deserialized: LlmGeneratingProgress = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.stage, "generating");
        assert_eq!(deserialized.elapsed_seconds, 30);
        assert_eq!(deserialized.model_id, "profile-gpt4");
        assert_eq!(deserialized.prompt_chars, Some(1200));
        let ctx = deserialized.pipeline_context.unwrap();
        assert_eq!(ctx.step_name, "内容评审");
        assert_eq!(ctx.step_number, 2);
        assert_eq!(ctx.total_steps, 5);
    }

    #[test]
    fn test_llm_generating_progress_without_pipeline_context() {
        let progress = LlmGeneratingProgress {
            stage: "connecting".to_string(),
            message: "正在连接模型...".to_string(),
            elapsed_seconds: 0,
            model: "deepseek-chat".to_string(),
            model_id: "profile-deepseek".to_string(),
            provider: "openai".to_string(),
            prompt_chars: Some(0),
            prompt_tokens: Some(0),
            response_tokens: None,
            pipeline_context: None,
            trace_id: None,
        };
        let json = serde_json::to_string(&progress).unwrap();
        let deserialized: LlmGeneratingProgress = serde_json::from_str(&json).unwrap();
        assert!(deserialized.pipeline_context.is_none());
    }

    #[test]
    fn test_generate_request_serialization() {
        let req = GenerateRequest {
            prompt: "Hello".to_string(),
            max_tokens: Some(100),
            temperature: Some(0.7),
            top_p: None,
            frequency_penalty: None,
            presence_penalty: None,
            response_format: None,
            system_prompt: None,
            trace_id: None,
            tools: None,
            reasoning_effort: None,
        };
        let json = serde_json::to_string(&req).unwrap();
        let deserialized: GenerateRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.prompt, "Hello");
        assert_eq!(deserialized.max_tokens, Some(100));
        assert_eq!(deserialized.temperature, Some(0.7));
    }

    #[test]
    fn test_generate_response_serialization() {
        let resp = GenerateResponse {
            content: "World".to_string(),
            model: "gpt-4".to_string(),
            tokens_used: 10,
            cost: 0.001,
            tool_calls: vec![],
        };
        let json = serde_json::to_string(&resp).unwrap();
        let deserialized: GenerateResponse = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.content, "World");
        assert_eq!(deserialized.tokens_used, 10);
    }

    #[test]
    fn test_prompt_cache_hit_and_miss() {
        use std::time::Duration;

        let cache = PromptCache::new(Duration::from_secs(60), 10);
        let profile = LlmProfile {
            id: "test".to_string(),
            name: "Test".to_string(),
            description: None,
            provider: LlmProvider::OpenAI,
            model_source: crate::config::settings::ModelSource::Local,
            model: "gpt-4".to_string(),
            api_key: "key".to_string(),
            api_base: None,
            is_local_model: false,
            max_tokens: 100,
            temperature: 0.7,
            top_p: None,
            frequency_penalty: None,
            presence_penalty: None,
            timeout_seconds: 300,
            is_default: false,
            capabilities: vec![],
            enabled: true,
            kind: crate::config::settings::ModelKind::Chat,
            max_context_length: 8192,
            quality_tier: crate::config::settings::QualityTier::Medium,
            speed_tier: crate::config::settings::SpeedTier::Normal,
            cost_per_1k_input: None,
            cost_per_1k_output: None,
            tags: vec![],
            supports_system_prompt: true,
            supports_streaming: true,
            knowledge_cutoff: None,
            reasoning_effort: None,
            system_prompt_override: None,
        };
        let response = GenerateResponse {
            content: "OK".to_string(),
            model: "gpt-4".to_string(),
            tokens_used: 1,
            cost: 0.0,
            tool_calls: vec![],
        };

        assert!(cache
            .get(&profile, "hello", Some(10), Some(0.0), None)
            .is_none());
        cache.put(
            &profile,
            "hello",
            Some(10),
            Some(0.0),
            None,
            response.clone(),
        );
        let hit = cache.get(&profile, "hello", Some(10), Some(0.0), None);
        assert!(hit.is_some());
        assert_eq!(hit.unwrap().content, "OK");

        // 不同参数未命中
        assert!(cache
            .get(&profile, "hello", Some(20), Some(0.0), None)
            .is_none());
        assert!(cache
            .get(&profile, "world", Some(10), Some(0.0), None)
            .is_none());
    }

    #[test]
    fn test_prompt_cache_ttl_eviction() {
        use std::time::Duration;

        let cache = PromptCache::new(Duration::from_millis(10), 10);
        let profile = LlmProfile {
            id: "test".to_string(),
            name: "Test".to_string(),
            description: None,
            provider: LlmProvider::OpenAI,
            model_source: crate::config::settings::ModelSource::Local,
            model: "gpt-4".to_string(),
            api_key: "key".to_string(),
            api_base: None,
            is_local_model: false,
            max_tokens: 100,
            temperature: 0.7,
            top_p: None,
            frequency_penalty: None,
            presence_penalty: None,
            timeout_seconds: 300,
            is_default: false,
            capabilities: vec![],
            enabled: true,
            kind: crate::config::settings::ModelKind::Chat,
            max_context_length: 8192,
            quality_tier: crate::config::settings::QualityTier::Medium,
            speed_tier: crate::config::settings::SpeedTier::Normal,
            cost_per_1k_input: None,
            cost_per_1k_output: None,
            tags: vec![],
            supports_system_prompt: true,
            supports_streaming: true,
            knowledge_cutoff: None,
            reasoning_effort: None,
            system_prompt_override: None,
        };
        let response = GenerateResponse {
            content: "OK".to_string(),
            model: "gpt-4".to_string(),
            tokens_used: 1,
            cost: 0.0,
            tool_calls: vec![],
        };

        cache.put(&profile, "hello", None, None, None, response);
        assert!(cache.get(&profile, "hello", None, None, None).is_some());
        std::thread::sleep(Duration::from_millis(50));
        assert!(cache.get(&profile, "hello", None, None, None).is_none());
    }

    // ==================== 阶段一超时/重试策略 ====================

    #[test]
    fn test_connection_timeout_is_retriable_but_generation_timeout_is_not() {
        use crate::error::AppError;

        let connection_err = AppError::llm_connection_timeout(10_000);
        let response_err = AppError::llm_response_timeout(180_000);
        let generation_err = AppError::llm_generation_timeout(120_000);
        let generic_timeout = AppError::llm_timeout(120_000);

        assert!(LlmService::<Wry>::is_retriable_error(&connection_err));
        assert!(LlmService::<Wry>::is_retriable_error(&response_err));
        assert!(!LlmService::<Wry>::is_retriable_error(&generation_err));
        assert!(!LlmService::<Wry>::is_retriable_error(&generic_timeout));
    }

    /// v0.86.0：reqwest 发送阶段失败（DNS/拒连/瞬断）包装后的消息必须
    /// 可重试——2026-11-07 真机导演派发续写因瞬时断网 0 次重试直接判死。
    #[test]
    fn test_reqwest_send_error_is_retriable() {
        use crate::error::AppError;

        let send_err = AppError::internal(
            "Generation failed: error sending request for url (https://api.deepseek.com/chat/completions)"
                .to_string(),
        );
        assert!(LlmService::<Wry>::is_retriable_error(&send_err));
    }

    #[test]
    fn test_timeout_error_codes() {
        use crate::error::AppError;

        assert_eq!(
            AppError::llm_connection_timeout(10_000).code(),
            "LLM_CONNECTION_TIMEOUT"
        );
        assert_eq!(
            AppError::llm_response_timeout(180_000).code(),
            "LLM_RESPONSE_TIMEOUT"
        );
        assert_eq!(
            AppError::llm_generation_timeout(120_000).code(),
            "LLM_GENERATION_TIMEOUT"
        );
        assert_eq!(AppError::llm_timeout(120_000).code(), "LLM_TIMEOUT");
        assert_eq!(AppError::cancelled("用户取消").code(), "CANCELLATION");
    }

    // ====================================================================
    // v0.23.17: 独立模块测试 — 验证不在 Python E2E 测试中的关键路径
    // 1. heartbeat abort/await 是否会陷入无限阻塞
    // 2. TASK_START_TIMES Mutex 并发死锁
    // 3. record_llm_call 连接池满时的行为
    // ====================================================================

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn test_heartbeat_abort_does_not_block_indefinitely() {
        // 模拟心跳任务：emit 可能阻塞的情况下，abort+await 应在合理时间内完成
        use std::sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        };

        let emitted = Arc::new(AtomicBool::new(false));
        let emitted_clone = emitted.clone();

        // 启动心跳：在一个间隔内至少 emit 一次
        let heartbeat = tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_millis(50));
            loop {
                interval.tick().await;
                emitted_clone.store(true, Ordering::SeqCst);
                // 模拟 emit 的同步操作（可能阻塞的情形）
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        });

        // 等待第一次 emit
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert!(emitted.load(Ordering::SeqCst), "心跳应至少 emit 一次");

        // abort + await 应在 5 秒内完成
        heartbeat.abort();
        let result = tokio::time::timeout(std::time::Duration::from_secs(5), heartbeat).await;

        assert!(
            result.is_ok(),
            "heartbeat abort + await 应在 5 秒内完成，但超时了！这证明心跳任务卡在同步代码中无法被 abort"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn test_heartbeat_with_blocking_emit_handled_by_timeout() {
        use std::sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        };

        let entered = Arc::new(AtomicBool::new(false));
        let entered_clone = entered.clone();

        let heartbeat = tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            entered_clone.store(true, Ordering::SeqCst);
            // 模拟长时间阻塞（但在测试中只用 2 秒，避免 CI 超时）
            std::thread::sleep(std::time::Duration::from_secs(2));
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        });

        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert!(entered.load(Ordering::SeqCst));

        heartbeat.abort();
        // abort 后 JoinHandle 应立即 resolve（即使任务在 std::thread::sleep
        // 中）， 因为 tokio 的 abort
        // 会立即标记任务取消，JoinHandle.await 不会阻塞
        let result = tokio::time::timeout(std::time::Duration::from_millis(500), heartbeat).await;

        assert!(result.is_ok(), "abort 后 JoinHandle 应在 500ms 内 resolve");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn test_task_start_times_mutex_no_deadlock() {
        // 验证 std::sync::Mutex 在并发场景下不会死锁
        use std::{
            collections::HashMap,
            sync::{Arc, Mutex},
        };

        let map = Arc::new(Mutex::new(HashMap::<String, std::time::Instant>::new()));
        let handles: Vec<_> = (0..10)
            .map(|i| {
                let map = map.clone();
                let task_id = format!("test-task-{}", i);
                std::thread::spawn(move || {
                    for _ in 0..100 {
                        let mut guard = map.lock().unwrap_or_else(|e| e.into_inner());
                        guard
                            .entry(task_id.clone())
                            .or_insert_with(std::time::Instant::now);
                    }
                })
            })
            .collect();

        for h in handles {
            let start = std::time::Instant::now();
            while !h.is_finished() && start.elapsed() < std::time::Duration::from_secs(5) {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert!(h.is_finished(), "Mutex 并发线程应在 5 秒内完成但卡住了");
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn test_record_llm_call_pool_timeout() {
        use r2d2::Pool;
        use r2d2_sqlite::SqliteConnectionManager;

        // 创建一个小连接池（仅 1 个连接）
        let manager = SqliteConnectionManager::file(":memory:");
        let pool = Pool::builder()
            .max_size(1)
            .connection_timeout(std::time::Duration::from_secs(2))
            .build(manager)
            .expect("应能创建连接池");

        // 占用唯一的连接
        let _holder = pool.get().expect("应能获取连接");

        // 尝试再次获取连接——应该超时（2 秒内）
        let pool_clone = pool.clone();
        let start = std::time::Instant::now();
        let result = tokio::task::spawn_blocking(move || pool_clone.get())
            .await
            .expect("spawn_blocking 应成功");

        let elapsed = start.elapsed();

        match result {
            Ok(_) => {
                // 意外获取到了连接（可能是内部创建了新连接？检查 max_size）
                // 这仍然可以接受，只要不无限阻塞
            }
            Err(_) => {
                // 预期的超时
                assert!(
                    elapsed < std::time::Duration::from_secs(5),
                    "pool.get() 应在 5 秒内返回（超时或成功），但耗时 {:?}",
                    elapsed
                );
            }
        }
    }

    /// v0.23.17 关键测试：模拟真实应用的 record_llm_call 路径
    /// 使用与生产环境相同的连接池配置，验证 DB 写入不会无限阻塞
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn test_record_llm_call_non_blocking() {
        use r2d2::Pool;
        use r2d2_sqlite::SqliteConnectionManager;

        // 创建与生产环境相同的连接池配置
        let manager = SqliteConnectionManager::file(":memory:");
        let pool = Pool::builder()
            .max_size(10)
            .connection_timeout(std::time::Duration::from_secs(10))
            .build(manager)
            .expect("应能创建连接池");

        // 初始化 llm_calls 表
        {
            let conn = pool.get().expect("获取连接失败");
            conn.execute(
                "CREATE TABLE llm_calls (
                id TEXT PRIMARY KEY,
                story_id TEXT,
                draft_id TEXT,
                model_id TEXT NOT NULL,
                model_name TEXT,
                purpose TEXT,
                prompt_tokens INTEGER DEFAULT 0,
                completion_tokens INTEGER DEFAULT 0,
                total_tokens INTEGER DEFAULT 0,
                duration_ms INTEGER DEFAULT 0,
                success INTEGER DEFAULT 0,
                error_message TEXT,
                prompt_preview TEXT,
                metadata TEXT,
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                task_type TEXT,
                quality_score REAL,
                latency_ms INTEGER,
                route_decision TEXT,
                audit_feedback TEXT
            )",
                [],
            )
            .expect("建表失败");
        }

        use std::sync::{Arc, Barrier};

        // 并发写入测试：10 个线程同时写 llm_calls
        let pool = Arc::new(pool);
        let barrier = Arc::new(Barrier::new(10));
        let handles: Vec<_> = (0..10)
            .map(|i| {
                let pool = pool.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait(); // 所有线程同步启动
                    let start = std::time::Instant::now();
                    let conn = pool.get();
                    let elapsed = start.elapsed();
                    match conn {
                        Ok(conn) => {
                            let id = format!("test-{}-{}", i, uuid::Uuid::new_v4());
                            conn.execute(
                                "INSERT INTO llm_calls (id, model_id, purpose, created_at) VALUES (?1, 'test', 'test', datetime('now'))",
                                rusqlite::params![id],
                            ).ok();
                            assert!(
                                elapsed < std::time::Duration::from_secs(10),
                                "线程 {} pool.get() 耗时 {:?}，超过 10s",
                                i, elapsed
                            );
                        }
                        Err(e) => {
                            // 连接池满时允许超时
                            assert!(
                                elapsed < std::time::Duration::from_secs(15),
                                "线程 {} pool.get() 失败耗时 {:?}，超过 15s: {}",
                                i, elapsed, e
                            );
                        }
                    }
                })
            })
            .collect();

        for h in handles {
            let start = std::time::Instant::now();
            while !h.is_finished() && start.elapsed() < std::time::Duration::from_secs(15) {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            assert!(
                h.is_finished(),
                "record_llm_call 并发测试线程在 15 秒内未完成，存在死锁风险"
            );
        }
    }

    #[test]
    fn test_agency_role_label_mapping() {
        use crate::config::settings::ModelRole;
        assert_eq!(
            derive_model_role_from_label(Some("agency_writer")),
            Some(ModelRole::Creative)
        );
        assert_eq!(
            derive_model_role_from_label(Some("agency_producer")),
            Some(ModelRole::Tool)
        );
        assert_eq!(
            derive_model_role_from_label(Some("agency_editor")),
            Some(ModelRole::Background)
        );
        // 既有行为不回退
        assert_eq!(
            derive_model_role_from_label(Some("世界观生成")),
            Some(ModelRole::Background)
        );
        assert_eq!(derive_model_role_from_label(Some("普通写作")), None);
        assert_eq!(derive_model_role_from_label(None), None);
    }

    // ====================================================================
    // v0.30.2: LlmPort 注入测试 — 验证 LlmService 不再依赖具体 GatewayExecutor
    // ====================================================================

    struct FakeLlmPort {
        response: GenerateResponse,
    }

    #[async_trait::async_trait]
    impl LlmPort for FakeLlmPort {
        async fn generate(&self, request: LlmPortRequest) -> Result<GenerateResponse, AppError> {
            Ok(GenerateResponse {
                content: format!("fake:{}:{}", self.response.content, request.request_id),
                ..self.response.clone()
            })
        }

        fn select_fastest_profile(&self) -> Option<LlmProfile> {
            None
        }

        fn is_health_fresh(&self, _model_id: &str) -> bool {
            false
        }

        fn mark_unhealthy(&self, _model_id: &str, _model_name: &str, _error: Option<String>) {}

        fn record_success(&self, _model_id: &str, _model_name: &str) {}
    }

    #[tokio::test]
    async fn test_llm_service_uses_injected_llm_port() {
        let app = tauri::test::mock_app();
        let service = LlmService::new(app.handle().clone());

        let expected_request_id = "test-req-42".to_string();
        let fake_port = Arc::new(FakeLlmPort {
            response: GenerateResponse {
                content: "OK".to_string(),
                model: "fake-model".to_string(),
                tokens_used: 1,
                cost: 0.0,
                tool_calls: vec![],
            },
        });
        service.set_llm_port(fake_port);

        let request = RoutingRequest {
            task: TaskType::Analysis,
            complexity: Complexity::Low,
            budget_priority: Priority::Low,
            speed_priority: Priority::High,
            estimated_input_tokens: 0,
            constraints: vec![],
        };
        let (request_id, result) = service
            .generate_for_request_with_request_id(
                request,
                "hello".to_string(),
                Some(10),
                Some(0.0),
                Some("test-label"),
                Some(expected_request_id.clone()),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .await;

        assert_eq!(request_id, expected_request_id);
        let response = result.expect("应使用 fake port 返回成功结果");
        assert_eq!(response.content, "fake:OK:test-req-42");
        assert_eq!(response.model, "fake-model");
    }
}
