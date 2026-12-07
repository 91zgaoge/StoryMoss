use std::{
    sync::atomic::{AtomicI64, Ordering},
    time::Duration,
};

use reqwest::Client;
use serde::{Deserialize, Serialize};

use super::{
    adapter::ToolCall, extract_openai_tool_calls, openai_tools_payload, GenerateRequest,
    GenerateResponse, LlmAdapter,
};

fn deserialize_null_content<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Clone)]
pub struct OpenAiAdapter {
    client: Client,
    api_key: String,
    model: String,
    api_base: String,
    default_max_tokens: i32,
    default_temperature: f32,
    generation_timeout: std::time::Duration,
    connect_timeout: std::time::Duration,
    first_chunk_timeout: std::time::Duration,
}

#[derive(Debug, Serialize)]
struct OpenAiRequest {
    model: String,
    messages: Vec<OutboundMessage>,
    max_tokens: i32,
    temperature: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frequency_penalty: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    presence_penalty: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<serde_json::Value>>,
    /// v0.99.11: 推理模型思考强度。None 时不序列化，避免本地端点拒绝未知参数。
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<String>,
}

/// 出站消息：content 既可以是字符串，也可以是 OpenAI 多模态内容数组
/// （text + image_url）。响应消息仍用 `Message`（content 为字符串）。
#[derive(Debug, Clone, Serialize)]
struct OutboundMessage {
    role: String,
    content: serde_json::Value,
}

#[derive(Debug, Serialize, Deserialize)]
struct Message {
    role: String,
    #[serde(default, deserialize_with = "deserialize_null_content")]
    content: String,
    /// v0.30.25: DeepSeek 等推理模型把思维链放在 reasoning_content 字段，
    /// content 可能为空。serde default 确保非推理模型不受影响。
    #[serde(skip_serializing, default)]
    reasoning_content: Option<String>,
    /// 原生 function calling；出站消息不序列化此字段。
    #[serde(default, skip_serializing)]
    tool_calls: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Deserialize)]
struct OpenAiResponse {
    model: String,
    usage: Usage,
    choices: Vec<Choice>,
}

#[derive(Debug, Serialize)]
struct OpenAiStreamRequest {
    model: String,
    messages: Vec<OutboundMessage>,
    max_tokens: i32,
    temperature: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frequency_penalty: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    presence_penalty: Option<f32>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<serde_json::Value>,
    /// v0.99.11: 推理模型思考强度（与同步路径一致）。
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAiStreamChoice {
    delta: OpenAiDelta,
}

#[derive(Debug, Deserialize, Default)]
struct OpenAiDelta {
    content: Option<String>,
    /// v0.30.25: 推理模型流式响应的 reasoning_content delta
    #[serde(default)]
    reasoning_content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAiStreamResponse {
    choices: Vec<OpenAiStreamChoice>,
}

/// OpenAI 兼容 API 要求 `top_p` 落在 `(0, 1.0]`；`0` 或不合法值会被服务端拒绝。
/// 过滤后返回 `None` 可使字段不被序列化，让服务端使用默认值。
fn sanitize_top_p(top_p: Option<f32>) -> Option<f32> {
    top_p.filter(|v| *v > 0.0 && *v <= 1.0)
}

#[derive(Debug, Deserialize)]
struct Usage {
    total_tokens: i32,
    /// v0.99.11: 仅供空正文诊断；老网关可能不返回，保持 Option。
    #[serde(default)]
    completion_tokens: Option<i32>,
    #[serde(default)]
    completion_tokens_details: Option<CompletionTokensDetails>,
}

#[derive(Debug, Deserialize, Default)]
struct CompletionTokensDetails {
    #[serde(default)]
    reasoning_tokens: Option<i32>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: Message,
    /// v0.99.11: `length` 表示撞 max_tokens（推理模型常见：CoT 吃满额度）。
    /// 老网关缺省时按 `None` 处理。
    #[serde(default)]
    finish_reason: Option<String>,
}

/// v0.30.45: 推理模型（DeepSeek 等）的 reasoning_content 是**思维链**（CoT），
/// 不是正文。v0.30.25 的回退假设是错误的--它把 CoT 当正文返回，导致用户看到
/// "这是一个小说续写任务，需要我以专业作者身份..."等推理过程而非小说正文。
/// 现在当 content 为空时不再回退到 reasoning_content，而是返回空字符串，
/// 让调用方处理（重试或报错）。
///
/// v0.98.3：结构化任务（请求带 JSON mode）例外——CoT 末尾常含完整 JSON
/// 答案（真机：资产重建 content 空、reasoning_content 7770 字）。仅在这种
/// 场景下提取最后一个 JSON 对象；创作类请求仍严格不转发 CoT。
/// v0.99.11: 空正文告警节流（毫秒时间戳）。
///
/// 健康探测每 10s 打一次模型，推理模型对「Respond with exactly the word OK」
/// 也可能返回空 content（CoT-only）。旧行为每次探测都写一条 WARN，真机一天
/// 2,377 条把真正的生成失败埋掉。这里按全局 60s 节流：首条 WARN 保留证据，
/// 其余降级 debug。
static LAST_EMPTY_CONTENT_WARN_MS: AtomicI64 = AtomicI64::new(0);

fn should_log_empty_content_warning() -> bool {
    let now = chrono::Utc::now().timestamp_millis();
    let last = LAST_EMPTY_CONTENT_WARN_MS.load(Ordering::Relaxed);
    if now.saturating_sub(last) < 60_000 {
        return false;
    }
    LAST_EMPTY_CONTENT_WARN_MS.store(now, Ordering::Relaxed);
    true
}

/// v0.99.11: 空正文是否因撞 max_tokens（推理模型 CoT 吃满额度）。
///
/// 只有「finish_reason=length + 确实有 reasoning + 没有任何正文/工具调用」
/// 才值得放大额度重试一次；模型真的拒绝回答（stop 且空）不重试，避免把
/// 一次空响应放大成两次成本。
fn should_retry_truncated_empty(
    content_is_empty: bool,
    has_tool_calls: bool,
    finish_reason: Option<&str>,
    reasoning_chars: usize,
    max_tokens: i32,
    cap: i32,
) -> bool {
    content_is_empty
        && !has_tool_calls
        && reasoning_chars > 0
        && finish_reason == Some("length")
        // v0.99.21：封顶时也允许重试一次——不放大 tokens，而是降 effort。
        && max_tokens <= cap
}

/// v0.99.37：JSON mode 下正文被 max_tokens 截断（`finish_reason=length`）。
///
/// v0.99.11 的放大重试只覆盖「content 为空」；JSON 在字段中途被截断时
/// content 非空，旧实现把半截 JSON 原样交给调用方 → 解析失败/只能 salvage
/// （真机：编审直连裁决解析失败、资产重建「JSON 被截断，已补全括号」）。
/// 只有 content 确实是一个可补全的截断 JSON 时才重试；完整 JSON、围栏包裹
/// 的完整 JSON、散文都不重试，避免无意义翻倍。
fn should_retry_truncated_json(
    json_mode: bool,
    content: &str,
    finish_reason: Option<&str>,
    max_tokens: i32,
    cap: i32,
) -> bool {
    let content = content.trim();
    json_mode
        && finish_reason == Some("length")
        && max_tokens <= cap
        && !content.is_empty()
        && crate::utils::json::complete_truncated_json(content).is_some()
}

/// v0.99.35：`finish_reason=stop` + 空正文 + 有 reasoning 也是空响应的一种。
///
/// v0.99.11 只重试 `length`（CoT 吃满额度）。真机 2026-12-04 01:11 第 16 章
/// 大纲：模型思考 11,713 字符后正常 `stop`，`content` 为空，`llm.complete`
/// 拿到空串，章节大纲被跳过（0 字符）。这种响应不是「模型拒绝回答」（拒绝
/// 通常有正文），而是答案没有落到 content；给一次重试并降 effort。健康探测
/// （max_tokens=64）不重试，避免每 10s 的探测成本翻倍。
fn should_retry_stop_empty_content(
    content_is_empty: bool,
    has_tool_calls: bool,
    finish_reason: Option<&str>,
    reasoning_chars: usize,
    max_tokens: i32,
) -> bool {
    content_is_empty
        && !has_tool_calls
        && reasoning_chars > 0
        && finish_reason == Some("stop")
        // 探测/极小工具调用除外；真实生成（大纲 2048 起）才值得重试。
        && max_tokens > 128
}

/// v0.99.11: 撞额度后重试的放大值（×4，封顶 32k）。
/// writer 真机请求 8192，推理模型 CoT 常在 8k–20k；一次放大到 32768 足以
/// 覆盖，又不会把普通模型单次成本抬到失控。
const TRUNCATION_RETRY_CAP: i32 = 32_768;

fn next_truncation_retry_budget(max_tokens: i32) -> i32 {
    max_tokens
        .saturating_mul(4)
        .clamp(1_024, TRUNCATION_RETRY_CAP)
}

fn resolve_content(content: &str, reasoning_content: &Option<String>) -> String {
    resolve_content_with_options(content, reasoning_content, false, false)
}

fn resolve_content_with_options(
    content: &str,
    reasoning_content: &Option<String>,
    allow_reasoning_json: bool,
    has_tool_calls: bool,
) -> String {
    if content.is_empty() {
        // v0.99.39：原生 tool_calls 响应按 OpenAI 规范 content 可以为空，这不是
        // CoT 吃满额度，也不是失败。旧实现仍打「调用方应处理空 content」WARN，
        // 真机 12-07 训练因此留下 26 条误导告警（同批 gateway
        // 一条「返回空内容」 都没有，因为 gateway 已按 tool_calls
        // 排除）。也不能把 reasoning_content
        // 兜成正文/参数：工具调用路径的正文由 args 承载。
        if has_tool_calls {
            return String::new();
        }
        if let Some(ref rc) = reasoning_content {
            if !rc.is_empty() {
                if allow_reasoning_json {
                    if let Some(json) = crate::utils::json::extract_last_json_object(rc) {
                        log::info!(
                            "[OpenAI] 结构化请求（JSON mode）已从 reasoning_content 提取最终 JSON（{} 字符）",
                            json.chars().count()
                        );
                        return json;
                    }
                    // v0.99.2：推理模型常在 JSON 中途撞 max_tokens；从
                    // reasoning 中找可补全的最长合法
                    // JSON（嵌套 `{` 可能是内层对象，不能只取最后一个）。
                    if let Some(fixed) = complete_json_from_reasoning(rc) {
                        log::info!(
                            "[OpenAI] JSON mode 已补全 reasoning_content 中的截断 JSON（{} 字符）",
                            fixed.chars().count()
                        );
                        return fixed;
                    }
                    // 仍没有完整 JSON：仅当 reasoning 含 JSON 片段时交给
                    // JSON-mode 调用方 salvage；纯 CoT
                    // 散文仍保持空 content（v0.30.45）。
                    if rc.contains('{') {
                        log::warn!(
                            "[OpenAI] JSON mode content 为空，未找到完整 JSON；返回 reasoning 供调用方 salvage（{} 字符）",
                            rc.chars().count()
                        );
                        return rc.trim().to_string();
                    }
                }
                let msg = format!(
                    "[OpenAI] content 为空但 reasoning_content 有 {} 字符（思维链/CoT）。\
                     不回退到 reasoning_content--它是模型的推理过程而非正文。\
                     调用方应处理空 content（重试或报错）。",
                    rc.chars().count()
                );
                // v0.99.11: 健康探测每 10s 一次，同一现象刷屏会埋掉真正的
                // 生成失败；60s 内只保留首条 WARN。
                if should_log_empty_content_warning() {
                    log::warn!("{}", msg);
                } else {
                    log::debug!("{}", msg);
                }
            }
        }
    }
    content.to_string()
}

fn complete_json_from_reasoning(reasoning: &str) -> Option<String> {
    // 取最后 12 个 `{` 候选；嵌套对象可能也是合法 JSON，因此取补全后
    // 字符最长的有效对象（外层对象包含更多字段）。
    let positions: Vec<usize> = reasoning
        .match_indices('{')
        .map(|(idx, _)| idx)
        .rev()
        .take(12)
        .collect();
    let mut best: Option<String> = None;
    for idx in positions {
        let fragment = reasoning[idx..].trim();
        if fragment.chars().count() < 2 {
            continue;
        }
        let Some(fixed) = crate::utils::json::complete_truncated_json(fragment) else {
            continue;
        };
        if serde_json::from_str::<serde_json::Value>(&fixed).is_err() {
            continue;
        }
        if best
            .as_ref()
            .map(|prev| fixed.chars().count() > prev.chars().count())
            .unwrap_or(true)
        {
            best = Some(fixed);
        }
    }
    best
}

/// 已解析的 chat completion（`resolve_content` 与 tool_calls 提取均已应用）。
#[derive(Debug)]
struct ParsedCompletion {
    content: String,
    model: String,
    total_tokens: i32,
    tool_calls: Vec<ToolCall>,
    /// v0.99.11: 供「撞额度重试」判定；老网关缺省为 None。
    finish_reason: Option<String>,
    /// v0.99.11: CoT 字符数（空正文时判断是否真的在思考）。
    reasoning_chars: usize,
    /// v0.99.11: 仅诊断日志用（老网关缺省 0）。
    completion_tokens: i32,
}

/// 解析 OpenAI 兼容网关 `/chat/completions` 的响应体。
///
/// 纯函数（无网络、无 &self）：`generate()` 与故障注入测试共用同一条解析
/// 路径。测试直接喂网关真实返回形状的原始 JSON（`reasoning_content`、
/// `content: null`、`finish_reason: "length"`、截断体、空体等），断言行为。
///
/// 关键不变量（v0.30.45）：`content` 为空时**不得**回退到
/// `reasoning_content`——那是思维链（CoT）不是正文。
fn parse_chat_completion_bytes(bytes: &[u8]) -> Result<ParsedCompletion, serde_json::Error> {
    parse_chat_completion_bytes_with_options(bytes, false)
}

/// v0.98.3：JSON mode 的结构化请求允许从 reasoning_content 提取最终 JSON
/// （仅当 content 为空时）；其余请求保持 v0.30.45 语义，绝不转发 CoT。
fn parse_chat_completion_bytes_with_options(
    bytes: &[u8],
    allow_reasoning_json: bool,
) -> Result<ParsedCompletion, serde_json::Error> {
    let resp: OpenAiResponse = serde_json::from_slice(bytes)?;
    let first = resp.choices.first();
    let tool_calls = first
        .map(|c| {
            extract_openai_tool_calls(&serde_json::json!({
                "tool_calls": c.message.tool_calls,
            }))
        })
        .unwrap_or_default();
    let content = first
        .map(|c| {
            resolve_content_with_options(
                &c.message.content,
                &c.message.reasoning_content,
                allow_reasoning_json,
                !tool_calls.is_empty(),
            )
        })
        .unwrap_or_default();
    Ok(ParsedCompletion {
        content,
        model: resp.model,
        total_tokens: resp.usage.total_tokens,
        tool_calls,
        finish_reason: first.and_then(|c| c.finish_reason.clone()),
        reasoning_chars: first
            .and_then(|c| c.message.reasoning_content.as_ref())
            .map(|rc| rc.chars().count())
            .unwrap_or(0),
        completion_tokens: resp.usage.completion_tokens.unwrap_or(0),
    })
}

/// 单行 SSE 的分类（`generate_stream` 读取循环的纯函数核心）。
#[derive(Debug, PartialEq, Eq)]
enum SseLine<'a> {
    /// 非数据行（空行、`event:`/`id:` 字段、注释）——跳过，不算错误。
    Ignore,
    /// `data: [DONE]`——流正常结束。
    Done,
    /// `data: {...}` JSON 负载。
    Data(&'a str),
}

/// 判定单行 SSE 的语义。与网关约定一致：只认带空格前缀的 `data: `。
fn classify_sse_line(line: &str) -> SseLine<'_> {
    if line.is_empty() || !line.starts_with("data: ") {
        return SseLine::Ignore;
    }
    let data = &line[6..];
    if data == "[DONE]" {
        return SseLine::Done;
    }
    SseLine::Data(data)
}

/// 从单个 SSE `data:` 负载提取正文增量。
///
/// - `Ok(Some(text))`：正文增量。
/// - `Ok(None)`：无正文增量（空 delta、`choices` 为空、或**只有
///   `reasoning_content`**——思维链不得当作正文转发）。
/// - `Err`：负载不是合法 JSON（截断/半包）；调用方发错误并终止流。
fn content_delta_from_sse_payload(data: &str) -> Result<Option<String>, serde_json::Error> {
    let parsed: OpenAiStreamResponse = serde_json::from_str(data)?;
    Ok(parsed
        .choices
        .first()
        .and_then(|choice| choice.delta.content.as_ref())
        .filter(|c| !c.is_empty())
        .cloned())
}

impl OpenAiAdapter {
    pub fn new(
        api_key: String,
        model: String,
        api_base: Option<String>,
        max_tokens: i32,
        temperature: f32,
        timeout_seconds: u64,
        connect_timeout_seconds: u64,
        first_chunk_timeout_seconds: u64,
    ) -> Self {
        let generation_timeout = if timeout_seconds > 0 {
            Duration::from_secs(timeout_seconds)
        } else {
            Duration::from_secs(300)
        };
        let connect_timeout = if connect_timeout_seconds > 0 {
            Duration::from_secs(connect_timeout_seconds)
        } else {
            Duration::from_secs(10)
        };
        let first_chunk_timeout = if first_chunk_timeout_seconds > 0 {
            Duration::from_secs(first_chunk_timeout_seconds)
        } else {
            Duration::from_secs(60)
        };
        // v0.11.8: 不再设置 reqwest 全局 timeout；由 generate 内部分阶段控制
        // 连接超时与生成超时，并在读取流时按 chunk 刷新计时器。
        let client = Client::builder()
            .connect_timeout(connect_timeout)
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            client,
            api_key,
            model,
            api_base: api_base.unwrap_or_else(|| "https://api.openai.com/v1".to_string()),
            default_max_tokens: max_tokens,
            default_temperature: temperature,
            generation_timeout,
            connect_timeout,
            first_chunk_timeout,
        }
    }

    fn calculate_cost(&self, model: &str, tokens: i32) -> f64 {
        // Pricing per 1K tokens (as of 2024)
        let rate = match model {
            "gpt-4" => 0.03,
            "gpt-4-turbo" => 0.01,
            "gpt-3.5-turbo" => 0.002,
            _ => 0.002,
        };
        (tokens as f64 / 1000.0) * rate
    }

    fn build_messages(
        &self,
        prompt: String,
        system_prompt: Option<&str>,
        images: &[String],
    ) -> Vec<OutboundMessage> {
        let system_content = system_prompt
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("You are a professional creative writing assistant.");
        let user_content = if images.is_empty() {
            serde_json::Value::String(prompt)
        } else {
            let mut parts = vec![serde_json::json!({"type": "text", "text": prompt})];
            for url in images {
                parts.push(serde_json::json!({
                    "type": "image_url",
                    "image_url": {"url": url}
                }));
            }
            serde_json::Value::Array(parts)
        };
        vec![
            OutboundMessage {
                role: "system".to_string(),
                content: serde_json::Value::String(system_content.to_string()),
            },
            OutboundMessage {
                role: "user".to_string(),
                content: user_content,
            },
        ]
    }
}

impl OpenAiAdapter {
    async fn generate_inner(
        &self,
        request: GenerateRequest,
        images: Vec<String>,
    ) -> Result<GenerateResponse, Box<dyn std::error::Error>> {
        use super::adapter::{read_body_with_generation_timeout_ex, send_with_response_timeout};

        let json_mode = request.response_format.is_some();
        let messages = self.build_messages(
            request.prompt.clone(),
            request.system_prompt.as_deref(),
            &images,
        );
        let mut max_tokens = request.max_tokens.unwrap_or(self.default_max_tokens);
        let mut truncation_retried = false;
        // v0.99.35：stop + 空正文只补一次，避免死循环。
        let mut stop_empty_retried = false;
        // v0.99.21：空正文重试时临时把思考强度降为 low——保留首次调用的
        // 模型/显式 effort（质量优先），只有撞额度空稿才降智止血。
        let mut reasoning_effort = request.reasoning_effort.clone();
        let primary_url = format!("{}/chat/completions", self.api_base);
        let fallback_url = format!("{}/v1/chat/completions", self.api_base);

        loop {
            let openai_req = OpenAiRequest {
                model: self.model.clone(),
                messages: messages.clone(),
                max_tokens,
                temperature: request.temperature.unwrap_or(self.default_temperature),
                top_p: sanitize_top_p(request.top_p),
                frequency_penalty: request.frequency_penalty,
                presence_penalty: request.presence_penalty,
                response_format: request.response_format.as_ref().map(|f| f.openai_value()),
                tools: request
                    .tools
                    .as_ref()
                    .filter(|s| !s.is_empty())
                    .map(|s| openai_tools_payload(s)),
                reasoning_effort: reasoning_effort.clone(),
            };

            let mut response = send_with_response_timeout(
                self.client
                    .post(&primary_url)
                    .header("Authorization", format!("Bearer {}", self.api_key))
                    .header("Content-Type", "application/json")
                    .json(&openai_req),
                self.first_chunk_timeout,
            )
            .await?;

            // Ollama 等本地服务的 OpenAI 兼容 API 使用 /v1/chat/completions
            if response.status() == reqwest::StatusCode::NOT_FOUND {
                response = send_with_response_timeout(
                    self.client
                        .post(&fallback_url)
                        .header("Authorization", format!("Bearer {}", self.api_key))
                        .header("Content-Type", "application/json")
                        .json(&openai_req),
                    self.first_chunk_timeout,
                )
                .await?;
            }

            if !response.status().is_success() {
                let error_text = response.text().await?;
                return Err(format!("OpenAI API error: {}", error_text).into());
            }

            // v0.11.8: 流式读取响应体，每收到 chunk 刷新一次生成超时计时器。
            let bytes = read_body_with_generation_timeout_ex(
                response,
                self.generation_timeout,
                self.first_chunk_timeout,
            )
            .await?;

            // 将同步 JSON 反序列化隔离到 blocking 线程池，避免大响应阻塞 async
            // runtime。
            let parsed = tokio::task::spawn_blocking(move || {
                parse_chat_completion_bytes_with_options(&bytes, json_mode)
            })
            .await
            .map_err(|e| format!("deserialization task panicked: {}", e))?
            .map_err(|e| format!("OpenAI response parse error: {}", e))?;

            // v0.99.11: 推理模型把 max_tokens 全烧在 CoT 上（真机 writer
            // 8192 申请、content 为空、finish_reason=length）。放大额度重试
            // 一次，避免空正文一路冒泡成「主创熔断」。
            if !truncation_retried
                && should_retry_truncated_empty(
                    parsed.content.trim().is_empty(),
                    !parsed.tool_calls.is_empty(),
                    parsed.finish_reason.as_deref(),
                    parsed.reasoning_chars,
                    max_tokens,
                    TRUNCATION_RETRY_CAP,
                )
            {
                let next = next_truncation_retry_budget(max_tokens);
                if next > max_tokens || max_tokens >= TRUNCATION_RETRY_CAP {
                    let retry_tokens = next.max(max_tokens);
                    log::warn!(
                        "[OpenAI] 空正文撞额度：finish_reason=length，reasoning={} 字符，\
                         completion_tokens={}，max_tokens={} → 重试 max_tokens={} 并降 reasoning_effort=low",
                        parsed.reasoning_chars,
                        parsed.completion_tokens,
                        max_tokens,
                        retry_tokens
                    );
                    max_tokens = retry_tokens;
                    reasoning_effort = Some("low".to_string());
                    truncation_retried = true;
                    continue;
                }
            }

            // v0.99.37：JSON mode 正文被截断时也放大额度重试一次。旧实现只
            // 处理「content 为空」，半截 JSON 会原样返回给调用方（编审裁决
            // 解析失败、资产重建只能 salvage）。与空正文重试共用
            // truncation_retried，最多一次。
            if !truncation_retried
                && should_retry_truncated_json(
                    json_mode,
                    &parsed.content,
                    parsed.finish_reason.as_deref(),
                    max_tokens,
                    TRUNCATION_RETRY_CAP,
                )
            {
                let next = next_truncation_retry_budget(max_tokens);
                if next > max_tokens || max_tokens >= TRUNCATION_RETRY_CAP {
                    let retry_tokens = next.max(max_tokens);
                    log::warn!(
                        "[OpenAI] JSON 正文撞额度被截断：finish_reason=length，\
                         content={} 字符，completion_tokens={}，max_tokens={} → \
                         重试 max_tokens={} 并降 reasoning_effort=low",
                        parsed.content.chars().count(),
                        parsed.completion_tokens,
                        max_tokens,
                        retry_tokens
                    );
                    max_tokens = retry_tokens;
                    reasoning_effort = Some("low".to_string());
                    truncation_retried = true;
                    continue;
                }
            }

            // v0.99.35: stop + 空正文（CoT-only）补一次。v0.99.11 只覆盖
            // finish_reason=length；真机章节大纲 69s 后正常 stop、content 空，
            // 直接冒泡成「大纲生成过短（0 字符）」。
            if !stop_empty_retried
                && should_retry_stop_empty_content(
                    parsed.content.trim().is_empty(),
                    !parsed.tool_calls.is_empty(),
                    parsed.finish_reason.as_deref(),
                    parsed.reasoning_chars,
                    max_tokens,
                )
            {
                log::warn!(
                    "[OpenAI] 空正文（finish_reason=stop，reasoning={} 字符）\
                     → 重试一次并降 reasoning_effort=low",
                    parsed.reasoning_chars
                );
                reasoning_effort = Some("low".to_string());
                stop_empty_retried = true;
                continue;
            }

            let cost = self.calculate_cost(&parsed.model, parsed.total_tokens);

            return Ok(GenerateResponse {
                content: parsed.content,
                model: parsed.model,
                tokens_used: parsed.total_tokens,
                cost,
                tool_calls: parsed.tool_calls,
            });
        }
    }
}

#[async_trait::async_trait]
impl LlmAdapter for OpenAiAdapter {
    async fn generate(
        &self,
        request: GenerateRequest,
    ) -> Result<GenerateResponse, Box<dyn std::error::Error>> {
        self.generate_inner(request, Vec::new()).await
    }

    async fn generate_with_images(
        &self,
        request: GenerateRequest,
        images: Vec<String>,
    ) -> Result<GenerateResponse, Box<dyn std::error::Error>> {
        self.generate_inner(request, images).await
    }

    async fn generate_stream(
        &self,
        request: GenerateRequest,
    ) -> Result<
        tokio::sync::mpsc::Receiver<Result<String, Box<dyn std::error::Error + Send + Sync>>>,
        Box<dyn std::error::Error + Send + Sync>,
    > {
        let openai_req = OpenAiStreamRequest {
            model: self.model.clone(),
            messages: self.build_messages(request.prompt, request.system_prompt.as_deref(), &[]),
            max_tokens: request.max_tokens.unwrap_or(self.default_max_tokens),
            temperature: request.temperature.unwrap_or(self.default_temperature),
            top_p: sanitize_top_p(request.top_p),
            frequency_penalty: request.frequency_penalty,
            presence_penalty: request.presence_penalty,
            stream: true,
            response_format: request.response_format.as_ref().map(|f| f.openai_value()),
            reasoning_effort: request.reasoning_effort,
        };

        let mut response = match super::adapter::send_with_response_timeout(
            self.client
                .post(format!("{}/chat/completions", self.api_base))
                .header("Authorization", format!("Bearer {}", self.api_key))
                .header("Content-Type", "application/json")
                .json(&openai_req),
            self.first_chunk_timeout,
        )
        .await
        {
            Ok(r) => r,
            Err(e) => return Err(e.to_string().into()),
        };

        // Ollama 等本地服务的 OpenAI 兼容 API 使用 /v1/chat/completions
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            response = match super::adapter::send_with_response_timeout(
                self.client
                    .post(format!("{}/v1/chat/completions", self.api_base))
                    .header("Authorization", format!("Bearer {}", self.api_key))
                    .header("Content-Type", "application/json")
                    .json(&openai_req),
                self.first_chunk_timeout,
            )
            .await
            {
                Ok(r) => r,
                Err(e) => return Err(e.to_string().into()),
            };
        }

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(format!("OpenAI API error: {}", error_text).into());
        }

        let (tx, rx) = tokio::sync::mpsc::channel::<
            Result<String, Box<dyn std::error::Error + Send + Sync>>,
        >(128);

        tokio::spawn(async move {
            use futures_util::StreamExt;
            use tokio::io::AsyncBufReadExt;

            let stream = response.bytes_stream().map(|result| {
                result.map_err(|err| std::io::Error::new(std::io::ErrorKind::Other, err))
            });
            let reader = tokio_util::io::StreamReader::new(stream);
            let mut lines = reader.lines();

            while let Ok(Some(line)) = lines.next_line().await {
                // v0.30.45: 只转发 content delta，不回退 reasoning_content。
                // reasoning_content 是思维链（CoT），不是正文。
                match classify_sse_line(&line) {
                    SseLine::Ignore => continue,
                    SseLine::Done => break,
                    SseLine::Data(data) => match content_delta_from_sse_payload(data) {
                        Ok(Some(content)) => {
                            if tx.send(Ok(content)).await.is_err() {
                                break;
                            }
                        }
                        Ok(None) => {}
                        Err(e) => {
                            let _ = tx.send(Err(format!("SSE parse error: {}", e).into())).await;
                            break;
                        }
                    },
                }
            }
        });

        Ok(rx)
    }

    fn model_name(&self) -> String {
        self.model.clone()
    }

    fn box_clone(&self) -> Box<dyn super::LlmAdapter> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        classify_sse_line, content_delta_from_sse_payload, next_truncation_retry_budget,
        parse_chat_completion_bytes, parse_chat_completion_bytes_with_options, resolve_content,
        resolve_content_with_options, sanitize_top_p, should_retry_stop_empty_content,
        should_retry_truncated_empty, should_retry_truncated_json, OpenAiAdapter, OutboundMessage,
        SseLine, TRUNCATION_RETRY_CAP,
    };

    #[test]
    fn sanitize_top_p_keeps_valid_values() {
        assert_eq!(sanitize_top_p(None), None);
        assert_eq!(sanitize_top_p(Some(0.0)), None);
        assert_eq!(sanitize_top_p(Some(-0.1)), None);
        assert_eq!(sanitize_top_p(Some(1.1)), None);
        assert_eq!(sanitize_top_p(Some(0.1)), Some(0.1));
        assert_eq!(sanitize_top_p(Some(0.5)), Some(0.5));
        assert_eq!(sanitize_top_p(Some(1.0)), Some(1.0));
    }

    // ===== v0.30.45: reasoning_content 不再回退（它是 CoT 不是正文）=====

    #[test]
    fn resolve_content_uses_content_when_nonempty() {
        let rc = Some("思维链内容".to_string());
        assert_eq!(resolve_content("实际回答", &rc), "实际回答");
        assert_eq!(resolve_content("实际回答", &None), "实际回答");
    }

    #[test]
    fn resolve_content_does_not_fall_back_to_reasoning() {
        // v0.30.45: content 为空时不再回退到 reasoning_content
        // reasoning_content 是思维链（CoT），不是正文
        let rc = Some("这是推理模型的思维链".to_string());
        assert_eq!(resolve_content("", &rc), "");
    }

    #[test]
    fn resolve_content_returns_empty_when_both_empty() {
        assert_eq!(resolve_content("", &None), "");
        assert_eq!(resolve_content("", &Some("".to_string())), "");
    }

    #[test]
    fn resolve_content_json_mode_salvages_json_from_reasoning() {
        let rc =
            Some("先列草稿 {\"a\":1}，再给最终答案 {\"verdict\":\"pass\",\"score\":4}".to_string());
        // v0.98.3: 结构化请求允许从 CoT 提取最后一个 JSON 对象。
        assert_eq!(
            resolve_content_with_options("", &rc, true, false),
            r#"{"verdict":"pass","score":4}"#
        );
        // 非结构化请求保持 v0.30.45 语义：不转发 CoT。
        assert_eq!(resolve_content_with_options("", &rc, false, false), "");
        // CoT 里没有 JSON → 仍为空，不得把散文当答案。
        let prose = Some("这是一段纯思维链，没有 JSON".to_string());
        assert_eq!(resolve_content_with_options("", &prose, true, false), "");
    }

    /// v0.99.39：真机 2026-12-07 训练 26 条「content 为空但 reasoning_content」
    /// WARN 全部来自原生 tool_calls 响应（gateway 零「返回空内容」）。模型走
    /// 工具调用时 content 本就允许为空，不能再当成 CoT-only 失败告警，更不能
    /// 从 reasoning 里捞 JSON 混进工具路径。
    #[test]
    fn resolve_content_keeps_tool_call_responses_empty_without_salvage() {
        let rc = Some("先想一想 {\"verdict\":\"pass\"}".to_string());
        assert_eq!(resolve_content_with_options("", &rc, true, true), "");
        assert_eq!(resolve_content_with_options("", &rc, false, true), "");
        // 有正文时保持原样（tool_calls 与 content 可同时存在）。
        assert_eq!(
            resolve_content_with_options("正文", &rc, true, true),
            "正文"
        );
        // 解析入口也要把 tool_calls 传进来：content 为空不再触发 CoT 告警路径。
        let body = serde_json::json!({
            "model": "deepseek-v4",
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": "",
                    "reasoning_content": "思考中",
                    "tool_calls": [{
                        "id": "call_1",
                        "type": "function",
                        "function": {"name": "board_write", "arguments": "{\"key\":\"第1章\"}"}
                    }]
                },
                "finish_reason": "tool_calls"
            }],
            "usage": {"total_tokens": 10}
        });
        let parsed =
            parse_chat_completion_bytes(serde_json::to_string(&body).unwrap().as_bytes()).unwrap();
        assert!(parsed.content.is_empty());
        assert_eq!(parsed.tool_calls.len(), 1);
    }

    #[test]
    fn resolve_content_json_mode_completes_truncated_json_from_reasoning() {
        let rc =
            Some("先梳理字段，最终输出 {\"verdict\":\"pass\",\"scores\":{\"style\":8".to_string());
        let out = resolve_content_with_options("", &rc, true, false);
        let value: serde_json::Value = serde_json::from_str(&out).expect("补全后应可解析");
        assert_eq!(value["verdict"], "pass");
        assert_eq!(value["scores"]["style"], 8);
    }

    #[test]
    fn build_messages_emits_image_url_content_array() {
        let adapter = OpenAiAdapter::new(
            "key".into(),
            "deepseek-4.1-flash".into(),
            None,
            1024,
            0.7,
            60,
            60,
            300,
        );
        let msgs = adapter.build_messages(
            "看图".into(),
            Some("你是助手".into()),
            &["data:image/png;base64,AAA".into()],
        );
        assert_eq!(msgs.len(), 2);
        let v = serde_json::to_value(&msgs[1]).unwrap();
        assert_eq!(v["content"][0]["type"], "text");
        assert_eq!(v["content"][0]["text"], "看图");
        assert_eq!(v["content"][1]["type"], "image_url");
        assert_eq!(
            v["content"][1]["image_url"]["url"],
            "data:image/png;base64,AAA"
        );

        let text_only = adapter.build_messages("纯文本".into(), None, &[]);
        let tv = serde_json::to_value(&text_only[1]).unwrap();
        assert_eq!(tv["content"], "纯文本");
    }

    #[test]
    fn message_deserializes_with_reasoning_content() {
        use super::Message;
        let json = r#"{"role":"assistant","content":"","reasoning_content":"推理内容"}"#;
        let msg: Message = serde_json::from_str(json).unwrap();
        assert_eq!(msg.content, "");
        assert_eq!(msg.reasoning_content.as_deref(), Some("推理内容"));
    }

    #[test]
    fn message_deserializes_without_reasoning_content() {
        use super::Message;
        // 非推理模型不返回 reasoning_content，serde default 确保不受影响
        let json = r#"{"role":"assistant","content":"正常回答"}"#;
        let msg: Message = serde_json::from_str(json).unwrap();
        assert_eq!(msg.content, "正常回答");
        assert!(msg.reasoning_content.is_none());
    }

    #[test]
    fn message_deserializes_null_content_with_tool_calls() {
        use super::Message;
        let json = r#"{"role":"assistant","content":null,"tool_calls":[{"id":"c1","type":"function","function":{"name":"board_read","arguments":"{\"zone\":\"asset\"}"}}]}"#;
        let msg: Message = serde_json::from_str(json).unwrap();
        assert_eq!(msg.content, "");
        assert!(msg.tool_calls.as_ref().is_some_and(|c| !c.is_empty()));
    }

    // ===== 故障注入：真实网关 payload 形状（无网络，纯解析路径）=====
    //
    // 覆盖历史真机故障（AGENTS.md v0.30.45 / v0.51.3；executor v0.30.51）：
    //   1) 推理模型把思维链放 `reasoning_content`，`content` 为空
    //   2) markdown 围栏 JSON（严格 serde_json::from_str 会失败）
    //   3) 截断/空响应体（200 但 body 不完整）
    //   4) 空正文候选回退（网关层 `content.trim().is_empty()` 视为失败）

    /// 组装与 OpenAI 兼容网关一致形状的响应体（含 `id`/`object`/`created`/
    /// `finish_reason`/`usage.prompt_tokens` 等生产字段）。
    fn gateway_payload(message_json: &str, finish_reason: &str) -> String {
        format!(
            r#"{{"id":"chatcmpl-9xYz","object":"chat.completion","created":1730000000,"model":"deepseek-v4","choices":[{{"index":0,"message":{message_json},"finish_reason":"{finish_reason}"}}],"usage":{{"prompt_tokens":1200,"completion_tokens":2048,"total_tokens":3248}}}}"#
        )
    }

    #[test]
    fn payload_json_mode_extracts_answer_from_reasoning_when_content_empty() {
        // v0.98.3 真机：资产重建 content 为空、reasoning_content 7770 字，
        // 最终 JSON 在思维链里。JSON mode 请求允许提取。
        let raw = gateway_payload(
            r#"{"role":"assistant","content":"","reasoning_content":"先梳理前文……最终输出：{\"world\":{\"concept\":\"民国江湖\"}}"}"#,
            "length",
        );
        let parsed = parse_chat_completion_bytes_with_options(raw.as_bytes(), true).unwrap();
        assert_eq!(parsed.content, r#"{"world":{"concept":"民国江湖"}}"#);
        // 同一响应在非 JSON mode 下仍返回空（不得把 CoT 当正文）。
        let parsed = parse_chat_completion_bytes_with_options(raw.as_bytes(), false).unwrap();
        assert!(parsed.content.is_empty());
    }

    #[test]
    fn payload_reasoning_only_never_returns_cot_as_prose() {
        // 真机故障 1：200 + usage 正常，但 content 为空、思维链在
        // reasoning_content（token 全烧在推理上，finish_reason=length）。
        let raw = gateway_payload(
            r#"{"role":"assistant","content":"","reasoning_content":"这是一个小说续写任务，需要我以专业作者身份完成。让我先梳理节拍卡与状态网……"}"#,
            "length",
        );
        let parsed = parse_chat_completion_bytes(raw.as_bytes()).unwrap();
        assert!(
            parsed.content.is_empty(),
            "content 为空时不得回退思维链，实际: {}",
            parsed.content
        );
        assert!(!parsed.content.contains("小说续写任务"));
        // 元数据仍可用，调用方可据此归因（推理模型烧完 token）。
        assert_eq!(parsed.model, "deepseek-v4");
        assert_eq!(parsed.total_tokens, 3248);
        assert!(parsed.tool_calls.is_empty());
    }

    #[test]
    fn payload_null_content_with_finish_reason_length_yields_empty() {
        // 网关偶发把 content 序列化为 null（deserialize_null_content
        // 归一空串）。
        let raw = gateway_payload(
            r#"{"role":"assistant","content":null,"reasoning_content":"先思考再输出正文"}"#,
            "length",
        );
        let parsed = parse_chat_completion_bytes(raw.as_bytes()).unwrap();
        assert_eq!(parsed.content, "");
    }

    #[test]
    fn payload_whitespace_only_content_is_not_backfilled_with_reasoning() {
        // 只有空白字符的 content 同样不得被思维链顶替；空白本身原样返回，
        // 由网关层（executor: content.trim().is_empty()）判为候选失败。
        let raw = gateway_payload(
            r#"{"role":"assistant","content":"  \n\t ","reasoning_content":"思维链正文"}"#,
            "stop",
        );
        let parsed = parse_chat_completion_bytes(raw.as_bytes()).unwrap();
        assert_eq!(parsed.content, "  \n\t ");
        assert!(parsed.content.trim().is_empty());
        assert!(!parsed.content.contains("思维链"));
    }

    #[test]
    fn payload_content_wins_over_reasoning_when_both_present() {
        let raw = gateway_payload(
            r#"{"role":"assistant","content":"血雾还没落尽，苏会山向西跨院踉跄。","reasoning_content":"我需要让读者感到压迫……"}"#,
            "stop",
        );
        let parsed = parse_chat_completion_bytes(raw.as_bytes()).unwrap();
        assert_eq!(parsed.content, "血雾还没落尽，苏会山向西跨院踉跄。");
        assert!(!parsed.content.contains("我需要让读者"));
    }

    #[test]
    fn payload_empty_choices_yields_empty_content_without_panic() {
        let raw = r#"{"id":"c","object":"chat.completion","created":1,"model":"m","choices":[],"usage":{"prompt_tokens":1,"completion_tokens":0,"total_tokens":1}}"#;
        let parsed = parse_chat_completion_bytes(raw.as_bytes()).unwrap();
        assert_eq!(parsed.content, "");
        assert!(parsed.tool_calls.is_empty());
    }

    #[test]
    fn payload_tool_calls_survive_null_content() {
        let raw = gateway_payload(
            r#"{"role":"assistant","content":null,"tool_calls":[{"id":"call_1","type":"function","function":{"name":"board_read","arguments":"{\"zone\":\"asset\"}"}}]}"#,
            "tool_calls",
        );
        let parsed = parse_chat_completion_bytes(raw.as_bytes()).unwrap();
        assert_eq!(parsed.content, "");
        assert_eq!(parsed.tool_calls.len(), 1);
        assert_eq!(parsed.tool_calls[0].name, "board_read");
        assert_eq!(parsed.tool_calls[0].arguments["zone"], "asset");
    }

    #[test]
    fn payload_truncated_json_fails_without_panic() {
        // 真机故障 3：连接中断/超时导致响应体被截断（字符串中间截断）。
        let full = gateway_payload(
            r#"{"role":"assistant","content":"风声穿过回廊，烛火摇晃。"}"#,
            "stop",
        );
        let cut = full.len() * 3 / 4;
        let truncated = full[..cut].to_string();
        let err = parse_chat_completion_bytes(truncated.as_bytes())
            .expect_err("截断体必须返回 Err 而不是 panic");
        assert!(!err.to_string().is_empty());
    }

    #[test]
    fn payload_empty_body_fails_without_panic() {
        assert!(parse_chat_completion_bytes(b"").is_err());
        assert!(parse_chat_completion_bytes(b"   ").is_err());
        assert!(parse_chat_completion_bytes(b"<html>502 Bad Gateway</html>").is_err());
    }

    #[test]
    fn payload_fenced_json_content_is_recoverable_for_callers() {
        // 真机故障 2：模型把 JSON 包在 ```json 围栏里、字符串值内裸换行。
        // 适配器只负责取出 content（不解析业务 JSON）；调用方的
        // extract_and_sanitize_json 必须能恢复（含 `, ]` / `, }`
        // 同行尾随逗号）。
        let raw = gateway_payload(
            r#"{"role":"assistant","content":"```json\n{\n  \"story_outline\": \"第一幕：雨夜对决\n第二幕：真相浮现\",\n  \"scene_outline\": \"钟楼对峙\",\n  \"characters\": [\"苏亦铁\",]\n}\n```\n以上是设定。"}"#,
            "stop",
        );
        let parsed = parse_chat_completion_bytes(raw.as_bytes()).unwrap();
        assert!(parsed.content.contains("story_outline"));
        let json = crate::narrative::extract_and_sanitize_json(&parsed.content)
            .expect("围栏 JSON 必须能被 extract_and_sanitize_json 恢复");
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["scene_outline"], "钟楼对峙");
    }

    #[test]
    fn payload_truncated_fenced_json_fails_gracefully() {
        let raw = gateway_payload(
            r#"{"role":"assistant","content":"```json\n{\"story_outline\": \"第一幕：雨夜对"}"#,
            "length",
        );
        let parsed = parse_chat_completion_bytes(raw.as_bytes()).unwrap();
        assert!(
            crate::narrative::extract_and_sanitize_json(&parsed.content).is_err(),
            "截断的围栏 JSON 必须返回 Err（调用方走 salvage/重试），不得 panic"
        );
    }

    // ===== SSE 故障注入（generate_stream 的纯函数核心）=====

    #[test]
    fn sse_line_classification_pins_gateway_framing() {
        assert_eq!(classify_sse_line(""), SseLine::Ignore);
        assert_eq!(classify_sse_line(": keep-alive"), SseLine::Ignore);
        assert_eq!(classify_sse_line("event: message"), SseLine::Ignore);
        // 无空格前缀不是合法 data 行（与生产实现一致，不得被当成负载）。
        assert_eq!(classify_sse_line("data:{\"choices\":[]}"), SseLine::Ignore);
        assert_eq!(classify_sse_line("data: [DONE]"), SseLine::Done);
        assert_eq!(
            classify_sse_line("data: {\"choices\":[]}"),
            SseLine::Data("{\"choices\":[]}")
        );
    }

    #[test]
    fn sse_reasoning_only_delta_is_not_forwarded() {
        // 真机故障 1 的流式形态：reasoning_content delta 一个接一个，
        // content delta 从不出现 → 零正文增量（调用方最终看到空内容）。
        let line = r#"{"choices":[{"index":0,"delta":{"reasoning_content":"我需要先梳理剧情推进方向……"}}]}"#;
        assert_eq!(content_delta_from_sse_payload(line).unwrap(), None);
    }

    #[test]
    fn sse_content_delta_and_empty_delta() {
        let line = r#"{"choices":[{"index":0,"delta":{"content":"血雾还没落尽"}}]}"#;
        assert_eq!(
            content_delta_from_sse_payload(line).unwrap(),
            Some("血雾还没落尽".to_string())
        );
        // finish 帧：delta 为空对象，无正文增量。
        assert_eq!(
            content_delta_from_sse_payload(r#"{"choices":[{"index":0,"delta":{}}]}"#).unwrap(),
            None
        );
        // 空 choices（部分网关的心跳帧）。
        assert_eq!(
            content_delta_from_sse_payload(r#"{"choices":[]}"#).unwrap(),
            None
        );
        // 空字符串 delta 不得被转发（会污染拼装结果）。
        assert_eq!(
            content_delta_from_sse_payload(r#"{"choices":[{"index":0,"delta":{"content":""}}]}"#)
                .unwrap(),
            None
        );
    }

    #[test]
    fn sse_partial_or_truncated_payload_is_error_not_panic() {
        // 半包/截断的 SSE 负载：返回 Err，由调用方发 "SSE parse error"
        // 并终止流。
        assert!(
            content_delta_from_sse_payload(r#"{"choices":[{"delta":{"content":"血雾"#).is_err()
        );
        assert!(content_delta_from_sse_payload("").is_err());
        assert!(content_delta_from_sse_payload("<html>").is_err());
    }

    #[test]
    fn openai_request_omits_tools_when_none() {
        use super::OpenAiRequest;
        let req = OpenAiRequest {
            model: "gpt".into(),
            messages: vec![OutboundMessage {
                role: "user".into(),
                content: serde_json::Value::String("hi".into()),
            }],
            max_tokens: 16,
            temperature: 0.2,
            top_p: None,
            frequency_penalty: None,
            presence_penalty: None,
            response_format: None,
            tools: None,
            reasoning_effort: None,
        };
        let json = serde_json::to_value(&req).unwrap();
        assert!(json.get("tools").is_none());
        assert!(json.get("reasoning_effort").is_none());
    }

    // ===== v0.99.11: 撞额度空正文的重试判定 =====

    #[test]
    fn should_retry_truncated_empty_requires_length_and_reasoning() {
        // 典型推理模型：CoT 吃满额度、content 为空、finish_reason=length
        assert!(should_retry_truncated_empty(
            true,
            false,
            Some("length"),
            1200,
            8192,
            TRUNCATION_RETRY_CAP
        ));
        // stop 且空：模型真的没给正文，重试只会再烧一次
        assert!(!should_retry_truncated_empty(
            true,
            false,
            Some("stop"),
            1200,
            8192,
            TRUNCATION_RETRY_CAP
        ));
        // 没有 reasoning：不是 CoT 吃额度
        assert!(!should_retry_truncated_empty(
            true,
            false,
            Some("length"),
            0,
            8192,
            TRUNCATION_RETRY_CAP
        ));
        // 已有正文：正常输出
        assert!(!should_retry_truncated_empty(
            false,
            false,
            Some("length"),
            1200,
            8192,
            TRUNCATION_RETRY_CAP
        ));
        // 只有 tool_calls：合法工具回合
        assert!(!should_retry_truncated_empty(
            true,
            true,
            Some("length"),
            1200,
            8192,
            TRUNCATION_RETRY_CAP
        ));
        // 已在封顶：仍重试一次（降 effort，不再放大 tokens）
        assert!(should_retry_truncated_empty(
            true,
            false,
            Some("length"),
            1200,
            TRUNCATION_RETRY_CAP,
            TRUNCATION_RETRY_CAP
        ));
    }

    #[test]
    fn next_truncation_retry_budget_quadruples_and_caps() {
        assert_eq!(next_truncation_retry_budget(8192), 32_768);
        assert_eq!(next_truncation_retry_budget(4096), 16_384);
        assert_eq!(next_truncation_retry_budget(20_000), 32_768);
        assert_eq!(next_truncation_retry_budget(64), 1_024);
    }

    // ===== v0.99.35: stop + 空正文（CoT-only）的重试判定 =====

    #[test]
    fn should_retry_stop_empty_content_requires_stop_reasoning_and_real_budget() {
        // 真机 2026-12-04 第 16 章大纲：reasoning 11,713 字符、stop、content 空
        assert!(should_retry_stop_empty_content(
            true,
            false,
            Some("stop"),
            11_713,
            2_048
        ));
        // 已有正文：正常输出
        assert!(!should_retry_stop_empty_content(
            false,
            false,
            Some("stop"),
            500,
            2_048
        ));
        // 只有 tool_calls：合法工具回合
        assert!(!should_retry_stop_empty_content(
            true,
            true,
            Some("stop"),
            500,
            2_048
        ));
        // 没有 reasoning：不是 CoT-only，可能是真空响应，不重试
        assert!(!should_retry_stop_empty_content(
            true,
            false,
            Some("stop"),
            0,
            2_048
        ));
        // length 归 should_retry_truncated_empty 管
        assert!(!should_retry_stop_empty_content(
            true,
            false,
            Some("length"),
            500,
            2_048
        ));
        // 健康探测（64 tokens）不重试
        assert!(!should_retry_stop_empty_content(
            true,
            false,
            Some("stop"),
            500,
            64
        ));
    }

    // ===== v0.99.37: JSON mode 截断输出的重试判定 =====

    #[test]
    fn should_retry_truncated_json_only_for_truncated_json_content() {
        let truncated = r#"{"verdict":"pass","blocking_issues":[],"suggestions":["开头病"#;
        let complete = r#"{"verdict":"pass","blocking_issues":[],"suggestions":[]}"#;
        // 真机：编审直连裁决在 suggestions 中途被 max_tokens 截断
        assert!(should_retry_truncated_json(
            true,
            truncated,
            Some("length"),
            4_096,
            TRUNCATION_RETRY_CAP
        ));
        // 完整 JSON 不重试（即使 finish_reason=length）
        assert!(!should_retry_truncated_json(
            true,
            complete,
            Some("length"),
            4_096,
            TRUNCATION_RETRY_CAP
        ));
        // 围栏/散文中已有完整 JSON：调用方可提取，不重试
        assert!(!should_retry_truncated_json(
            true,
            &format!("```json\n{complete}\n```"),
            Some("length"),
            4_096,
            TRUNCATION_RETRY_CAP
        ));
        // 非 JSON mode / 非 length / 空正文 / 超封顶都不重试
        assert!(!should_retry_truncated_json(
            false,
            truncated,
            Some("length"),
            4_096,
            TRUNCATION_RETRY_CAP
        ));
        assert!(!should_retry_truncated_json(
            true,
            truncated,
            Some("stop"),
            4_096,
            TRUNCATION_RETRY_CAP
        ));
        assert!(!should_retry_truncated_json(
            true,
            "",
            Some("length"),
            4_096,
            TRUNCATION_RETRY_CAP
        ));
        assert!(!should_retry_truncated_json(
            true,
            truncated,
            Some("length"),
            TRUNCATION_RETRY_CAP + 1,
            TRUNCATION_RETRY_CAP
        ));
        // 纯散文（没有 JSON 片段）不重试
        assert!(!should_retry_truncated_json(
            true,
            "这段裁决我写不完了",
            Some("length"),
            4_096,
            TRUNCATION_RETRY_CAP
        ));
    }

    #[test]
    fn parse_chat_completion_exposes_finish_reason_and_reasoning_tokens() {
        let body = r#"{"model":"m","usage":{"total_tokens":105,"completion_tokens":100,
            "completion_tokens_details":{"reasoning_tokens":90}},
            "choices":[{"finish_reason":"length","message":{"role":"assistant",
            "content":"","reasoning_content":"我在想这一章怎么接"}}]}"#;
        let parsed = parse_chat_completion_bytes(body.as_bytes()).unwrap();
        assert_eq!(parsed.finish_reason.as_deref(), Some("length"));
        assert_eq!(parsed.reasoning_chars, "我在想这一章怎么接".chars().count());
        assert_eq!(parsed.completion_tokens, 100);
        assert!(parsed.content.is_empty());
    }
}
