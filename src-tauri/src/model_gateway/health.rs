//! Model Gateway — 模型健康探测与注册表
//!
//! v0.14.0: 负责维护每个启用模型的实时健康快照，包括 TTFB、TPS、成功率。

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use super::types::{HealthStatus, ModelHealthSnapshot, ProbeResult};
use crate::{config::settings::LlmProfile, db::DbPool};

/// 单个模型的历史健康记录
#[derive(Debug, Clone, Default)]
pub struct HealthRecord {
    pub snapshot: ModelHealthSnapshot,
    /// 最近若干次探测结果（用于计算平均 TTFB/TPS）
    pub recent_probes: Vec<ProbeResult>,
    /// v0.23.59: 连续失败次数（预探测失败 + 真实调用失败）。
    ///
    /// 真实调用失败（模型能说 "OK" 但无法生成正文）以前对调度器
    /// 完全不可见，活跃模型仍被 `+1000` 强制置顶。此计数让连续
    /// 失败的活跃模型降级，交给其他健康候选接管；成功 1 次即清零。
    pub consecutive_failures: u32,
    /// v0.73.7: 连续「真实调用返回空正文」次数。
    ///
    /// 推理模型可能把 token 全烧在 `reasoning_content` 上、`content` 为空；
    /// 这不同于普通失败：探测用的短提示词通常能返回内容，所以探测成功
    /// **不能**清零此计数（只有真实非空生成才清零）。
    pub empty_content_failures: u32,
    /// v0.73.7: 最近一次空正文失败时间（冷却窗口起点）。
    pub last_empty_content_at: Option<chrono::DateTime<chrono::Utc>>,
    /// v0.99.2：从 GPU OOM 错误学习到的「该模型实际能承载的 prompt 上限」。
    /// 本地 llama.cpp 报 `Prompt (N tokens) requires ~X MB ... only ~Y MB`
    /// 时，按 N * Y / X 估算；只在 30 分钟窗口内生效，避免永久误杀。
    pub prompt_limit_tokens: Option<u32>,
    pub last_prompt_limit_at: Option<chrono::DateTime<chrono::Utc>>,
    /// v0.99.26：最近一次**真实生成调用**（成功或失败）的时间。
    ///
    /// 与 `snapshot.last_checked_at` 不同：后者也会被健康探测刷新。保活
    /// 调度器用它区分「正在被使用的模型」（10s 保活）与「闲置模型」
    /// （5 分钟保活）——真机 v0.99.25 一天 15,584 次探测 vs 45 次真实生成，
    /// 99.7% 的 LLM 请求只是为了说 OK。
    pub last_real_activity_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// 健康注册表
#[derive(Debug, Clone, Default)]
pub struct HealthRegistry {
    records: HashMap<String, HealthRecord>,
}

impl HealthRegistry {
    pub fn new() -> Self {
        Self {
            records: HashMap::new(),
        }
    }

    /// 获取单个模型健康快照
    pub fn get(&self, model_id: &str) -> Option<&ModelHealthSnapshot> {
        self.records.get(model_id).map(|r| &r.snapshot)
    }

    /// 获取所有模型健康快照
    pub fn all(&self) -> Vec<ModelHealthSnapshot> {
        self.records.values().map(|r| r.snapshot.clone()).collect()
    }

    /// 更新或插入模型健康快照
    pub fn update(&mut self, snapshot: ModelHealthSnapshot) {
        let record = self.records.entry(snapshot.model_id.clone()).or_default();
        record.snapshot = snapshot;
    }

    /// 获取所有 healthy / degraded 模型的 ID（用于路由候选过滤）
    pub fn usable_model_ids(&self) -> Vec<String> {
        self.records
            .values()
            .filter(|r| {
                matches!(
                    r.snapshot.status,
                    HealthStatus::Healthy | HealthStatus::Degraded | HealthStatus::Unknown
                )
            })
            .map(|r| r.snapshot.model_id.clone())
            .collect()
    }

    /// 从历史 llm_calls 聚合最近 24 小时成功率
    pub fn aggregate_success_rate_from_history(
        &mut self,
        model_id: &str,
        pool: &DbPool,
    ) -> Option<f64> {
        let conn = pool.get().ok()?;
        let since = chrono::Local::now() - chrono::Duration::hours(24);
        let since_str = since.to_rfc3339();

        let result = conn.query_row(
            "SELECT COUNT(*), SUM(CASE WHEN success = 1 THEN 1 ELSE 0 END) \
             FROM llm_calls WHERE model_id = ?1 AND created_at > ?2",
            rusqlite::params![model_id, since_str],
            |row| {
                let total: i64 = row.get(0)?;
                let success: i64 = row.get(1)?;
                Ok((total, success))
            },
        );

        match result {
            Ok((total, success)) if total > 0 => {
                let rate = success as f64 / total as f64;
                if let Some(record) = self.records.get_mut(model_id) {
                    record.snapshot.success_rate_24h = Some(rate);
                }
                Some(rate)
            }
            _ => None,
        }
    }

    /// 根据探测结果更新模型健康状态
    /// v0.23.13: 健康状态严格由本次探测结果决定，不保留历史失败状态，
    /// 避免用户修复模型后仍然显示不可用。
    /// v0.23.59: 同步维护 `consecutive_failures`，成功清零、失败递增。
    pub fn apply_probe_result(
        &mut self,
        profile: &LlmProfile,
        result: &ProbeResult,
        pool: &DbPool,
    ) {
        let status = if result.success {
            HealthStatus::Healthy
        } else {
            HealthStatus::Unhealthy
        };

        // 历史成功率仅用于展示，不再用来降级当前状态。
        let success_rate = self.aggregate_success_rate_from_history(&profile.id, pool);

        let record = self.records.entry(profile.id.clone()).or_default();
        // v0.23.59: 同步连续失败计数
        if result.success {
            record.consecutive_failures = 0;
        } else {
            record.consecutive_failures = record.consecutive_failures.saturating_add(1);
        }
        record.recent_probes.push(result.clone());
        // 保留最近 20 次
        if record.recent_probes.len() > 20 {
            record.recent_probes.remove(0);
        }

        let ttfb_values: Vec<u64> = record
            .recent_probes
            .iter()
            .filter(|p| p.success)
            .map(|p| p.ttft_ms)
            .collect();
        let tps_values: Vec<f64> = record
            .recent_probes
            .iter()
            .filter(|p| p.success && p.tps > 0.0)
            .map(|p| p.tps)
            .collect();

        let avg_ttfb = if !ttfb_values.is_empty() {
            Some(ttfb_values.iter().sum::<u64>() / ttfb_values.len() as u64)
        } else {
            None
        };
        let avg_tps = if !tps_values.is_empty() {
            Some(tps_values.iter().sum::<f64>() / tps_values.len() as f64)
        } else {
            None
        };

        record.snapshot = ModelHealthSnapshot {
            model_id: profile.id.clone(),
            model_name: profile.name.clone(),
            status,
            ttfb_ms: avg_ttfb,
            tps: avg_tps,
            success_rate_24h: success_rate,
            avg_latency_ms: None,
            last_error: result.error.clone(),
            last_checked_at: Some(chrono::Local::now().to_rfc3339()),
            enabled: profile.enabled,
            is_primary: false,
            is_fallback: false,
        };
    }

    /// v0.23.59: 记录一次真实调用失败（探测通过但生成失败）。
    ///
    /// 这是让"能说 OK 但无法生成正文"的模型对调度器可见的关键。
    /// 真实调用失败标记为 `Degraded`（而非 Unhealthy），保留在候选池
    /// 中（受 `-20` 分惩罚）但不再被强制置顶。
    pub fn record_failure(
        &mut self,
        model_id: &str,
        model_name: &str,
        status: HealthStatus,
        error: Option<String>,
    ) {
        let record = self.records.entry(model_id.to_string()).or_default();
        record.consecutive_failures = record.consecutive_failures.saturating_add(1);
        // 保留原 TTFB/TPS/success_rate 展示数据，仅更新状态与错误
        record.snapshot.status = status;
        record.snapshot.last_error = error;
        record.snapshot.last_checked_at = Some(chrono::Utc::now().to_rfc3339());
        record.snapshot.model_id = model_id.to_string();
        record.last_real_activity_at = Some(chrono::Utc::now());
        if record.snapshot.model_name.is_empty() {
            record.snapshot.model_name = model_name.to_string();
        }
    }

    /// v0.99.29: 记录一次保活探测超时（外层 30s guard 触发时调用）。
    ///
    /// `tokio::time::timeout` 取消 `probe_model` 后，内部的
    /// `apply_probe_result` 永远不会执行——既不加连续失败计数，也不刷新
    /// `last_checked_at`。调度器于是每一轮都判定「该探测了」：真机
    /// v0.99.27（2026-11-28）对同一端点 12 分钟里连续探测 24 次、每次
    /// 阻塞 30s，`keepalive_due` 的闲置 300s 节奏完全失效，也永不进入
    /// 退避重试；11-27 同一签名 42 次（Qwen 端点 21 连超时）。
    ///
    /// 与 `record_failure` 的区别：
    /// - 不写 `last_real_activity_at`：探测不是真实使用，写了会被当成
    ///   「活跃模型」按 10s 节奏继续打；
    /// - 状态记 `Degraded` 而非 `Unhealthy`：30s 只是探测守卫，端点可能
    ///   只是慢（真机同一端点在 22.5s 后正常应答），不该直接踢出候选池； 已
    ///   `Unhealthy` 的模型保持原状，其恢复归退避重试管。
    pub fn record_probe_timeout(&mut self, model_id: &str, model_name: &str, error: String) {
        let record = self.records.entry(model_id.to_string()).or_default();
        record.consecutive_failures = record.consecutive_failures.saturating_add(1);
        if !matches!(record.snapshot.status, HealthStatus::Unhealthy) {
            record.snapshot.status = HealthStatus::Degraded;
        }
        record.snapshot.last_error = Some(error);
        record.snapshot.last_checked_at = Some(chrono::Utc::now().to_rfc3339());
        record.snapshot.model_id = model_id.to_string();
        if record.snapshot.model_name.is_empty() {
            record.snapshot.model_name = model_name.to_string();
        }
    }

    /// v0.23.59: 记录一次成功（预探测或真实调用），重置连续失败计数。
    ///
    /// 成功 1 次即清零，让用户修复模型后立即恢复强制置顶资格。
    pub fn record_success(&mut self, model_id: &str, model_name: &str) {
        let record = self.records.entry(model_id.to_string()).or_default();
        record.consecutive_failures = 0;
        record.snapshot.status = HealthStatus::Healthy;
        record.snapshot.last_error = None;
        record.snapshot.last_checked_at = Some(chrono::Utc::now().to_rfc3339());
        record.snapshot.model_id = model_id.to_string();
        record.last_real_activity_at = Some(chrono::Utc::now());
        if record.snapshot.model_name.is_empty() {
            record.snapshot.model_name = model_name.to_string();
        }
    }

    /// v0.99.26：最近一次真实生成调用的时间（探测不写入）。
    pub fn last_real_activity(&self, model_id: &str) -> Option<chrono::DateTime<chrono::Utc>> {
        self.records
            .get(model_id)
            .and_then(|r| r.last_real_activity_at)
    }

    /// v0.23.59: 查询模型连续失败次数（预探测 + 真实调用合计）。
    pub fn consecutive_failures(&self, model_id: &str) -> u32 {
        self.records
            .get(model_id)
            .map(|r| r.consecutive_failures)
            .unwrap_or(0)
    }

    /// v0.73.7: 记录一次「真实调用返回空正文」。
    ///
    /// 与 `record_failure` 分开记账：探测成功不会清零它，避免「短提示词能答、
    /// 长任务空正文」的模型在每次 keepalive 后又被重新置顶。
    pub fn record_empty_content(&mut self, model_id: &str, model_name: &str) {
        let record = self.records.entry(model_id.to_string()).or_default();
        record.empty_content_failures = record.empty_content_failures.saturating_add(1);
        record.last_empty_content_at = Some(chrono::Utc::now());
        record.last_real_activity_at = Some(chrono::Utc::now());
        record.snapshot.model_id = model_id.to_string();
        if record.snapshot.model_name.is_empty() {
            record.snapshot.model_name = model_name.to_string();
        }
    }

    /// v0.73.7: 真实调用返回非空正文，清零空正文连续计数。
    pub fn clear_empty_content_failures(&mut self, model_id: &str) {
        if let Some(record) = self.records.get_mut(model_id) {
            record.empty_content_failures = 0;
            record.last_empty_content_at = None;
        }
    }

    /// v0.73.10: 是否因空正文暂时不应被优先选择（阈值 1，冷却 10 分钟）。
    ///
    /// 单次空正文就降权：真机 `Ds10`（死端点）一次调用耗 155 秒才返回
    /// 0 字符，若等「连续 2 次」耗尽 310 秒，600 秒的创世预算直接被吃掉。
    /// 10 分钟覆盖单次创世/续写 run；冷却结束后给模型一次重新置顶的机会，
    /// 避免用户修复服务后要重启应用。
    pub fn empty_content_demoted(&self, model_id: &str) -> bool {
        const THRESHOLD: u32 = 1;
        const COOLDOWN_MINUTES: i64 = 10;
        let Some(record) = self.records.get(model_id) else {
            return false;
        };
        if record.empty_content_failures < THRESHOLD {
            return false;
        }
        match record.last_empty_content_at {
            Some(ts) => {
                chrono::Utc::now().signed_duration_since(ts)
                    < chrono::Duration::minutes(COOLDOWN_MINUTES)
            }
            None => false,
        }
    }

    /// v0.99.2: 记录一次 GPU OOM 并估算该模型的实际 prompt 上限。
    ///
    /// **单位契约（v0.99.16 修复）**：`prompt_tokens_est` 必须与
    /// `prompt_limit_exceeded` 的比较值同单位（客户端估算 `chars / 2`），
    /// 不能传服务端 tokenizer 的 token 数。中文正文服务端实测约 0.71
    /// token/字，直接存服务端 tokens 会让学到的上限比闸门估算高约 40%，
    /// 容量路由永远不触发（2026-11-24 真机连续 8 次重撞 OOM）。
    pub fn record_prompt_limit_failure(
        &mut self,
        model_id: &str,
        model_name: &str,
        prompt_tokens_est: u32,
        required_mb: u64,
        available_mb: u64,
    ) {
        if required_mb == 0 || available_mb == 0 || prompt_tokens_est == 0 {
            return;
        }
        let estimate = (prompt_tokens_est as u64 * available_mb / required_mb).max(256) as u32;
        let record = self.records.entry(model_id.to_string()).or_default();
        let limit = record.prompt_limit_tokens.unwrap_or(u32::MAX).min(estimate);
        record.prompt_limit_tokens = Some(limit);
        record.last_prompt_limit_at = Some(chrono::Utc::now());
        record.snapshot.model_id = model_id.to_string();
        if record.snapshot.model_name.is_empty() {
            record.snapshot.model_name = model_name.to_string();
        }
    }

    /// v0.99.2: 该模型近期从 GPU OOM 学到的 prompt 上限（30 分钟 TTL）。
    pub fn prompt_limit_tokens(&self, model_id: &str) -> Option<u32> {
        const TTL_MINUTES: i64 = 30;
        let record = self.records.get(model_id)?;
        let limit = record.prompt_limit_tokens?;
        match record.last_prompt_limit_at {
            Some(ts)
                if chrono::Utc::now().signed_duration_since(ts).num_minutes() < TTL_MINUTES =>
            {
                Some(limit)
            }
            _ => None,
        }
    }

    /// v0.99.2: prompt 是否超过该模型近期实测上限。
    pub fn prompt_limit_exceeded(&self, model_id: &str, prompt_tokens: u32) -> bool {
        self.prompt_limit_tokens(model_id)
            .map(|limit| prompt_tokens > limit)
            .unwrap_or(false)
    }

    pub fn clear_prompt_limit(&mut self, model_id: &str) {
        if let Some(record) = self.records.get_mut(model_id) {
            record.prompt_limit_tokens = None;
            record.last_prompt_limit_at = None;
        }
    }
    /// 连续失败阈值会让模型失去强制置顶资格；若用户在设置里再次指定该模型
    /// （创作/活跃），必须给一次重新探测机会，否则表现为「设了创作模型仍用
    /// 网关打分选出的本地模型」。
    ///
    /// - 清零 `consecutive_failures`
    /// - Unhealthy/Degraded → Unknown（允许 `is_promotable_user_model`，不假装
    ///   Healthy）
    /// - 无记录时 no-op
    pub fn clear_demotion(&mut self, model_id: &str) {
        let Some(record) = self.records.get_mut(model_id) else {
            return;
        };
        record.consecutive_failures = 0;
        record.empty_content_failures = 0;
        record.last_empty_content_at = None;
        record.prompt_limit_tokens = None;
        record.last_prompt_limit_at = None;
        if matches!(
            record.snapshot.status,
            HealthStatus::Unhealthy | HealthStatus::Degraded
        ) {
            record.snapshot.status = HealthStatus::Unknown;
            record.snapshot.last_error = None;
            record.snapshot.last_checked_at = Some(chrono::Utc::now().to_rfc3339());
        }
    }

    /// 移除指定模型的健康记录（删除模型时联动清除残留快照）
    pub fn purge(&mut self, model_id: &str) -> bool {
        self.records.remove(model_id).is_some()
    }

    /// 仅保留 valid_ids 中的模型健康记录（启动时清除 config 中已不存在的模型）
    pub fn retain(&mut self, valid_ids: &[String]) {
        self.records.retain(|k, _| valid_ids.iter().any(|v| v == k));
    }

    /// 从内存最近探测记录计算成功率（替代依赖 llm_calls 历史的聚合）
    pub fn probe_success_rate(&self, model_id: &str) -> Option<f64> {
        let record = self.records.get(model_id)?;
        if record.recent_probes.is_empty() {
            return None;
        }
        let total = record.recent_probes.len();
        let success = record.recent_probes.iter().filter(|p| p.success).count();
        Some(success as f64 / total as f64)
    }

    /// 返回内存中保留的探测次数（用于健康报告的 total_calls 字段）
    pub fn probe_count(&self, model_id: &str) -> usize {
        self.records
            .get(model_id)
            .map(|r| r.recent_probes.len())
            .unwrap_or(0)
    }
}

/// 探测引擎
#[derive(Clone)]
pub struct ProbeEngine {
    registry: Arc<Mutex<HealthRegistry>>,
}

impl ProbeEngine {
    pub fn new() -> Self {
        Self {
            registry: Arc::new(Mutex::new(HealthRegistry::new())),
        }
    }

    pub fn registry(&self) -> Arc<Mutex<HealthRegistry>> {
        self.registry.clone()
    }

    /// 对单个模型执行轻量探测
    ///
    /// 实际调用由 executor 层注入，health 模块只负责记录与聚合。
    pub fn record_probe(&self, profile: &LlmProfile, result: &ProbeResult, pool: &DbPool) {
        if let Ok(mut reg) = self.registry.lock() {
            reg.apply_probe_result(profile, result, pool);
        }
    }
}

impl Default for ProbeEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model_gateway::types::HealthStatus;

    fn make_snapshot(id: &str, status: HealthStatus) -> ModelHealthSnapshot {
        ModelHealthSnapshot {
            model_id: id.to_string(),
            model_name: format!("Model {}", id),
            status,
            ttfb_ms: Some(100),
            tps: Some(10.0),
            success_rate_24h: None,
            avg_latency_ms: None,
            last_error: None,
            last_checked_at: None,
            enabled: true,
            is_primary: false,
            is_fallback: false,
        }
    }

    #[test]
    fn test_purge_removes_entry() {
        let mut registry = HealthRegistry::new();
        registry.update(make_snapshot("model-a", HealthStatus::Healthy));
        registry.update(make_snapshot("model-b", HealthStatus::Unhealthy));

        assert!(registry.get("model-a").is_some());
        assert!(registry.purge("model-a"));
        assert!(registry.get("model-a").is_none());
        assert!(registry.get("model-b").is_some());
    }

    #[test]
    fn test_purge_returns_false_for_missing() {
        let mut registry = HealthRegistry::new();
        assert!(!registry.purge("nonexistent"));
    }

    #[test]
    fn test_retain_keeps_only_valid_ids() {
        let mut registry = HealthRegistry::new();
        registry.update(make_snapshot("model-a", HealthStatus::Healthy));
        registry.update(make_snapshot("model-b", HealthStatus::Healthy));
        registry.update(make_snapshot("model-c", HealthStatus::Unhealthy));

        registry.retain(&["model-a".to_string(), "model-c".to_string()]);

        assert!(registry.get("model-a").is_some());
        assert!(registry.get("model-b").is_none());
        assert!(registry.get("model-c").is_some());
    }

    #[test]
    fn test_retain_with_empty_ids_clears_all() {
        let mut registry = HealthRegistry::new();
        registry.update(make_snapshot("model-a", HealthStatus::Healthy));
        registry.retain(&[]);
        assert!(registry.get("model-a").is_none());
        assert!(registry.all().is_empty());
    }

    #[test]
    fn test_probe_success_rate_none_when_no_probes() {
        let registry = HealthRegistry::new();
        // 没有 recent_probes 时返回 None
        assert_eq!(registry.probe_success_rate("model-a"), None);
    }

    #[test]
    fn test_probe_count_zero_when_missing() {
        let registry = HealthRegistry::new();
        assert_eq!(registry.probe_count("nonexistent"), 0);
    }

    #[test]
    fn test_probe_count_zero_when_no_probes() {
        let mut registry = HealthRegistry::new();
        registry.update(make_snapshot("model-a", HealthStatus::Healthy));
        // 有快照但无探测记录时返回 0
        assert_eq!(registry.probe_count("model-a"), 0);
    }

    // v0.23.59: 连续失败计数与降级测试

    #[test]
    fn test_record_failure_increments_consecutive_count() {
        let mut registry = HealthRegistry::new();
        registry.update(make_snapshot("model-a", HealthStatus::Healthy));

        registry.record_failure(
            "model-a",
            "Model A",
            HealthStatus::Degraded,
            Some("e1".into()),
        );
        assert_eq!(registry.consecutive_failures("model-a"), 1);
        assert_eq!(
            registry.get("model-a").unwrap().status,
            HealthStatus::Degraded
        );

        registry.record_failure(
            "model-a",
            "Model A",
            HealthStatus::Degraded,
            Some("e2".into()),
        );
        assert_eq!(registry.consecutive_failures("model-a"), 2);
    }

    #[test]
    fn test_record_success_resets_consecutive_count() {
        let mut registry = HealthRegistry::new();
        registry.update(make_snapshot("model-a", HealthStatus::Degraded));

        registry.record_failure(
            "model-a",
            "Model A",
            HealthStatus::Degraded,
            Some("e1".into()),
        );
        registry.record_failure(
            "model-a",
            "Model A",
            HealthStatus::Degraded,
            Some("e2".into()),
        );
        assert_eq!(registry.consecutive_failures("model-a"), 2);

        registry.record_success("model-a", "Model A");
        assert_eq!(registry.consecutive_failures("model-a"), 0);
        assert_eq!(
            registry.get("model-a").unwrap().status,
            HealthStatus::Healthy
        );
        assert!(registry.get("model-a").unwrap().last_error.is_none());
    }

    #[test]
    fn test_consecutive_failures_zero_for_missing_model() {
        let registry = HealthRegistry::new();
        assert_eq!(registry.consecutive_failures("nonexistent"), 0);
        assert!(registry.last_real_activity("nonexistent").is_none());
    }

    #[test]
    fn real_activity_only_tracks_real_calls() {
        // v0.99.26：保活调度器靠 last_real_activity 区分「活跃」与「闲置」。
        // 健康快照更新（探测/报告回填）不得被当成真实活动。
        let mut registry = HealthRegistry::new();
        registry.update(make_snapshot("model-a", HealthStatus::Healthy));
        assert!(registry.last_real_activity("model-a").is_none());

        registry.record_success("model-a", "Model A");
        assert!(registry.last_real_activity("model-a").is_some());

        // 另一个模型：真实失败也算活动
        registry.record_failure(
            "model-b",
            "Model B",
            HealthStatus::Degraded,
            Some("boom".into()),
        );
        assert!(registry.last_real_activity("model-b").is_some());

        // 空正文（推理模型 CoT-only）同样是真实调用
        registry.record_empty_content("model-c", "Model C");
        assert!(registry.last_real_activity("model-c").is_some());
    }

    #[test]
    fn probe_timeout_counts_as_failure_without_real_activity() {
        // v0.99.29 回归：外层 30s guard 取消 probe_model 后必须补记失败，
        // 否则 keepalive 每轮都重打同一端点、永不退避。
        let mut registry = HealthRegistry::new();
        registry.update(make_snapshot("model-a", HealthStatus::Healthy));
        assert!(registry.last_real_activity("model-a").is_none());

        registry.record_probe_timeout("model-a", "Model A", "探测超时 (30s)".into());

        assert_eq!(registry.consecutive_failures("model-a"), 1);
        let snapshot = registry.get("model-a").unwrap();
        assert_eq!(snapshot.status, HealthStatus::Degraded);
        assert!(snapshot
            .last_error
            .as_deref()
            .unwrap_or_default()
            .contains("超时"));
        // last_checked_at 刷新后，keepalive_due 的闲置 300s 节奏才生效
        assert!(snapshot.last_checked_at.is_some());
        // 探测不是真实使用：写 last_real_activity 会触发 10s 活跃节奏
        assert!(registry.last_real_activity("model-a").is_none());

        // 已 Unhealthy 的模型不被超时记录「复活」，恢复归退避重试管
        registry.update(make_snapshot("model-b", HealthStatus::Unhealthy));
        registry.record_probe_timeout("model-b", "Model B", "探测超时 (30s)".into());
        assert_eq!(
            registry.get("model-b").unwrap().status,
            HealthStatus::Unhealthy
        );
    }

    #[test]
    fn test_record_failure_creates_record_if_missing() {
        let mut registry = HealthRegistry::new();
        // 模型从未被探测过，直接记录失败（如 generate_with_fastest 探测失败）
        registry.record_failure(
            "model-new",
            "Model New",
            HealthStatus::Unhealthy,
            Some("probe timeout".into()),
        );
        assert_eq!(registry.consecutive_failures("model-new"), 1);
        assert_eq!(
            registry.get("model-new").unwrap().status,
            HealthStatus::Unhealthy
        );
        assert_eq!(registry.get("model-new").unwrap().model_name, "Model New");
    }

    #[test]
    fn test_clear_demotion_resets_failures_and_unhealthy_to_unknown() {
        let mut registry = HealthRegistry::new();
        registry.record_failure(
            "ds",
            "Deepseek",
            HealthStatus::Unhealthy,
            Some("timeout".into()),
        );
        registry.record_failure(
            "ds",
            "Deepseek",
            HealthStatus::Unhealthy,
            Some("timeout".into()),
        );
        assert_eq!(registry.consecutive_failures("ds"), 2);
        assert_eq!(registry.get("ds").unwrap().status, HealthStatus::Unhealthy);

        registry.clear_demotion("ds");
        assert_eq!(registry.consecutive_failures("ds"), 0);
        assert_eq!(registry.get("ds").unwrap().status, HealthStatus::Unknown);
        // no-op for missing
        registry.clear_demotion("missing");
    }

    // v0.73.7: 空正文冷却测试

    #[test]
    fn empty_content_demotes_after_first_failure_and_clears_on_real_success() {
        let mut registry = HealthRegistry::new();
        registry.update(make_snapshot("m", HealthStatus::Healthy));

        registry.record_empty_content("m", "M");
        assert!(
            registry.empty_content_demoted("m"),
            "v0.73.10: 单次空正文立即进入冷却（死端点单次可能耗时 155s）"
        );

        // 探测成功（record_success）不清零空正文计数
        registry.record_success("m", "M");
        assert!(
            registry.empty_content_demoted("m"),
            "探测成功不能清空空正文冷却"
        );

        // 真实非空生成成功才清零
        registry.clear_empty_content_failures("m");
        assert!(!registry.empty_content_demoted("m"));
    }

    #[test]
    fn empty_content_failure_does_not_affect_other_models() {
        let mut registry = HealthRegistry::new();
        registry.record_empty_content("a", "A");
        registry.record_empty_content("a", "A");
        assert!(registry.empty_content_demoted("a"));
        assert!(!registry.empty_content_demoted("b"));
    }

    #[test]
    fn clear_demotion_also_resets_empty_content_streak() {
        let mut registry = HealthRegistry::new();
        registry.record_empty_content("m", "M");
        registry.record_empty_content("m", "M");
        assert!(registry.empty_content_demoted("m"));

        registry.clear_demotion("m");
        assert!(!registry.empty_content_demoted("m"));
    }
}
