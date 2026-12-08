use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use serde::{Deserialize, Serialize};

use crate::{
    agency::{
        models::AgentRole,
        tools::{ToolContext, ToolRegistry},
    },
    error::AppError,
    llm::adapter::{ToolCall, ToolSpec},
    prompts::assembly::assemble_tool_loop_head,
    router::TaskType,
};

/// 一轮 LLM 产出：正文 + 可选原生 tool_calls。
#[derive(Debug, Clone)]
pub struct LlmTurn {
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
}

/// 工具循环所需的极简 LLM 抽象（可 mock）。
/// 生产实现见 coordinator.rs 的 AgencyLlm。
#[async_trait::async_trait]
pub trait LoopLlm: Send + Sync {
    async fn complete(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        task: TaskType,
        max_tokens: i32,
    ) -> Result<String, AppError>;

    /// 带计量的完成：返回 (content, tokens_used,
    /// cost)。默认实现不计费（mock/测试用）。
    async fn complete_metered(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        task: TaskType,
        max_tokens: i32,
    ) -> Result<(String, i32, f64), AppError> {
        self.complete(system_prompt, user_prompt, task, max_tokens)
            .await
            .map(|s| (s, 0, 0.0))
    }

    /// JSON mode 完成：请求结构化输出（OpenAI `{"type":"json_object"}` /
    /// Ollama `format:"json"`）。默认回退 complete（mock/不支持 JSON
    /// mode 的实现无需感知）。
    async fn complete_json(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        task: TaskType,
        max_tokens: i32,
    ) -> Result<String, AppError> {
        self.complete(system_prompt, user_prompt, task, max_tokens)
            .await
    }

    /// 带计量的 JSON mode 完成：返回 (content, tokens_used, cost)。
    /// 默认回退 complete_json 不计费（mock/测试用零改动）。
    async fn complete_json_metered(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        task: TaskType,
        max_tokens: i32,
    ) -> Result<(String, i32, f64), AppError> {
        self.complete_json(system_prompt, user_prompt, task, max_tokens)
            .await
            .map(|s| (s, 0, 0.0))
    }

    /// 带原生 tools 的一轮。默认走 complete_turn_metered。
    async fn complete_turn(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        task: TaskType,
        max_tokens: i32,
        tools: Option<&[ToolSpec]>,
    ) -> Result<LlmTurn, AppError> {
        let (turn, _tokens, _cost) = self
            .complete_turn_metered(system_prompt, user_prompt, task, max_tokens, tools)
            .await?;
        Ok(turn)
    }

    /// 带计量的原生 tools 一轮。默认忽略 tools、走 complete()，既有 mock
    /// 零改动。
    async fn complete_turn_metered(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        task: TaskType,
        max_tokens: i32,
        _tools: Option<&[ToolSpec]>,
    ) -> Result<(LlmTurn, i32, f64), AppError> {
        let content = self
            .complete(system_prompt, user_prompt, task, max_tokens)
            .await?;
        Ok((
            LlmTurn {
                content,
                tool_calls: Vec::new(),
            },
            0,
            0.0,
        ))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LoopAction {
    Tool {
        name: String,
        #[serde(default)]
        args: serde_json::Value,
    },
    Final {
        content: String,
    },
}

/// 原生 tool_calls 优先；否则走文本 JSON action（本地模型回退）。
pub fn resolve_loop_action(
    content: &str,
    tool_calls: &[ToolCall],
) -> Result<(LoopAction, Option<&'static str>), AppError> {
    if let Some(first) = tool_calls.first() {
        let hint = if tool_calls.len() > 1 {
            Some(MULTI_ACTION_HINT)
        } else {
            None
        };
        return Ok((
            LoopAction::Tool {
                name: first.name.clone(),
                args: first.arguments.clone(),
            },
            hint,
        ));
    }
    parse_action_full(content)
}

/// 多 action 数组截断提示：模型一次输出多个 action 时只执行第一个，
/// 该提示追加进 observation 引导其后续单 action 输出。
const MULTI_ACTION_HINT: &str =
    "（检测到多个 action，只执行了第一个。一次只输出一个 JSON action，不要数组。）";

/// action 之外还有多余内容（工具结果回显/说明文字）的提示：只执行首个
/// 可识别 action，引导模型后续只输出一个 action。
const ACTION_ECHO_HINT: &str =
    "（检测到 action 之外还有多余内容，只执行了首个 action。一次只输出一个 JSON action，不要回显工具结果或追加说明。）";

/// 解析模型输出为 action。容错策略：截取首个 '{' 与末个 '}' 之间的子串解析。
pub fn parse_action(raw: &str) -> Result<LoopAction, AppError> {
    parse_action_full(raw).map(|(action, _)| action)
}

/// 无 action 外壳的裁决 JSON 字段（EditorAuditor 真机常见：直接输出
/// `{"verdict":..,"dimension_scores":..,"blocking_issues":..}` 而不是
/// `{"type":"final","content":"..."}`）。这些字段只出现在终态裁决里，
/// 命中即按 Final 收下，交给下游 `parse_editor_verdict` 宽松解析。
const TERMINAL_VERDICT_KEYS: &[&str] = &["verdict", "dimension_scores", "blocking_issues"];

/// Value → LoopAction：先试标准反序列化，失败则启发式归类——
/// object 含 `name` 字段视为 Tool（args 缺省 {}）；无 `name` 仅 `content` 视为
/// Final；裁决字段（verdict/dimension_scores/blocking_issues）齐全视为
/// Final（保留 JSON 文本）。覆盖本地模型的
/// `{"type":"board_write","name":..,"args":..}` 变体。
fn action_from_value(v: serde_json::Value) -> Result<LoopAction, AppError> {
    // v0.99.40：扁平 args 容错。真机 2026-12-03 LeadWriter 输出
    // `{"type":"tool","name":"board_write","zone":"draft","item_type":"chapter"
    // ,   "key":"第19章","content":"..."}`——参数平铺在 action 顶层。serde
    // 因 `args` 缺省仍能解析成 args={}，工具必然校验失败，整章稿白写。
    // args 缺失/为空时把非保留字段收进 args，让动作真正执行。
    if let Some(obj) = v.as_object() {
        let is_final_tag = obj.get("type").and_then(|t| t.as_str()) == Some("final");
        if let Some(name) = obj
            .get("name")
            .and_then(|n| n.as_str())
            .filter(|_| !is_final_tag)
        {
            let args_is_empty = obj
                .get("args")
                .map(|a| a.is_null() || a.as_object().map(|m| m.is_empty()).unwrap_or(false))
                .unwrap_or(true);
            if args_is_empty {
                let mut flat = serde_json::Map::new();
                for (k, val) in obj {
                    if k != "type" && k != "name" && k != "args" {
                        flat.insert(k.clone(), val.clone());
                    }
                }
                if !flat.is_empty() {
                    return Ok(LoopAction::Tool {
                        name: name.to_string(),
                        args: serde_json::Value::Object(flat),
                    });
                }
            }
        }
    }
    if let Ok(action) = serde_json::from_value::<LoopAction>(v.clone()) {
        return Ok(action);
    }
    if let Some(obj) = v.as_object() {
        if let Some(name) = obj.get("name").and_then(|n| n.as_str()) {
            let args = obj
                .get("args")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({}));
            return Ok(LoopAction::Tool {
                name: name.to_string(),
                args,
            });
        }
        if let Some(content) = obj.get("content").and_then(|c| c.as_str()) {
            return Ok(LoopAction::Final {
                content: content.to_string(),
            });
        }
        // v0.99.30：裸裁决 JSON。此前按「缺 type」计入连续解析失败，真机
        // 2026-11-27 EditorAuditor 连续 3 轮同类输出 → 熔断 → 只能散文
        // 回退（多两轮 LLM，裁决还可能丢失）。终态字段命中即收下。
        if TERMINAL_VERDICT_KEYS
            .iter()
            .any(|key| obj.contains_key(*key))
        {
            return Ok(LoopAction::Final {
                content: v.to_string(),
            });
        }
    }
    Err(AppError::validation_failed(
        "action 形态无法识别",
        None::<String>,
    ))
}

/// parse_action 完整版：返回 (action, 附加提示)。四层容错：
/// 1) 标准解析（截取首个 '{' 至末个 '}'）并经 action_from_value 归一 （含扁平
///    args 收编）；2) 数组解包（'[' 在首个 '{' 之前时按 Vec<Value>
///    解析，单元素解包、多元素取首个并附提示）；3) 取最后一个
///    合法对象（<result> 包裹 action）；4) 按顺序逐对象取首个可识别
///    action（action 在前 + 工具结果回显）。
fn parse_action_full(raw: &str) -> Result<(LoopAction, Option<&'static str>), AppError> {
    let start = raw.find('{');
    let end = raw.rfind('}');
    match (start, end) {
        (Some(s), Some(e)) if e > s => {
            let slice = &raw[s..=e];
            // 1) 标准解析：Value → action_from_value（标准壳 + 扁平 args 归一）
            let std_err: String = match serde_json::from_str::<serde_json::Value>(slice) {
                Ok(v) => match action_from_value(v) {
                    Ok(action) => return Ok((action, None)),
                    Err(_) => "action 形态无法识别".to_string(),
                },
                Err(err) => err.to_string(),
            };
            // 2) 数组解包：'[' 位于首个 '{' 之前 → 多动作数组形态
            if let Some(b) = raw.find('[') {
                if b < s {
                    if let Some(ae) = raw.rfind(']') {
                        if ae > b {
                            if let Ok(items) =
                                serde_json::from_str::<Vec<serde_json::Value>>(&raw[b..=ae])
                            {
                                let mut iter = items.into_iter();
                                if let Some(first) = iter.next() {
                                    let hint = if iter.next().is_some() {
                                        Some(MULTI_ACTION_HINT)
                                    } else {
                                        None
                                    };
                                    if let Ok(action) = action_from_value(first) {
                                        return Ok((action, hint));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // 3) 包装容错：真机 2026-12-07 LeadWriter 输出
            //    `{\n<result>\n{"type":"tool",...}`——首个 '{' 是裸括号、 action
            //    被 <result> 包住，首尾截取必然得到非法 JSON。
            //    用平衡扫描取最后一个合法对象再试一次；仍无法识别才报错。
            if let Some(candidate) = crate::utils::json::extract_last_json_object(raw) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&candidate) {
                    if let Ok(action) = action_from_value(v) {
                        return Ok((action, None));
                    }
                }
            }
            // 4) action-first 回显容错：真机 2026-12-08 LeadWriter 输出
            //    `{"type":"tool","name":"board_read",...}\n\n<result name=…>
            //    {…工具结果…}`——action 是首个对象，层 3 只取最后一个对象
            //    会拿到结果里的目录对象。按文档顺序逐对象尝试，命中首个 可识别
            //    action 即执行（并提示模型不要回显结果）。
            for candidate in crate::utils::json::extract_json_objects(raw) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&candidate) {
                    if let Ok(action) = action_from_value(v) {
                        return Ok((action, Some(ACTION_ECHO_HINT)));
                    }
                }
            }
            Err(AppError::validation_failed(
                format!("action JSON 解析失败: {}", std_err),
                None::<String>,
            ))
        }
        _ => Err(AppError::validation_failed(
            "输出中未找到 JSON action",
            None::<String>,
        )),
    }
}

#[derive(Debug, Clone)]
pub struct LoopTurn {
    pub raw_response: String,
    pub action: Option<LoopAction>,
    pub observation: Option<String>,
}

#[derive(Debug)]
pub struct LoopResult {
    pub output: String,
    pub turns: Vec<LoopTurn>,
    pub aborted: bool,
    /// v0.30.4: 熔断主因。让 coordinator 识别 deadline 熔断后快速失败，
    /// 而非回退 legacy writer_prose_fallback（后者单调用也会顶满超时无产出）。
    pub abort_reason: Option<LoopAbortReason>,
}

/// tool_loop 熔断主因（v0.30.4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopAbortReason {
    /// run 级 deadline 剩余 <30s 或已过，熔断保产出
    Deadline,
    /// 连续解析失败（模型未按 JSON action 格式输出）
    ParseFailures,
    /// 达到最大轮数
    MaxTurns,
}

const MAX_CONSECUTIVE_PARSE_FAILURES: usize = 3;

/// 会话窗口：超预算时保留头部（工具目录+任务）与尾部最近对话（ECC
/// 注入预算模式）。
pub fn truncate_conversation(head: &str, tail: &str, budget_chars: usize) -> String {
    let marker = "\n…(早期对话已截断)…\n";
    let total = head.chars().count() + tail.chars().count();
    if total <= budget_chars {
        return format!("{}{}", head, tail);
    }
    let tail_budget = budget_chars.saturating_sub(head.chars().count() + marker.chars().count());
    let kept: String = {
        let mut chars: Vec<char> = tail.chars().collect();
        let start = chars.len().saturating_sub(tail_budget);
        chars.drain(start..).collect()
    };
    format!("{}{}{}", head, marker, kept)
}

/// LoopTurn 记录的原始响应截断（P1 终审转 P3）。
pub fn truncate_raw(raw: &str) -> String {
    if raw.chars().count() > 4000 {
        format!("{}…(已截断)", raw.chars().take(4000).collect::<String>())
    } else {
        raw.to_string()
    }
}

/// v0.99.12：是否是 LeadWriter 对**草稿区章节正文**的一次实质性写入。
/// 只有 zone=draft + item_type=chapter + content ≥1200 字才算「成稿一次」，
/// 提案/资产/大纲写入不计入上限。
fn is_chapter_draft_write(name: &str, args: &serde_json::Value) -> bool {
    name == "board_write"
        && args.get("zone").and_then(|v| v.as_str()) == Some("draft")
        && args.get("item_type").and_then(|v| v.as_str()) == Some("chapter")
        && args
            .get("content")
            .and_then(|v| v.as_str())
            .map(|content| content.chars().count() >= 1200)
            .unwrap_or(false)
}

pub struct ToolLoop {
    llm: Arc<dyn LoopLlm>,
    registry: Arc<ToolRegistry>,
    max_turns: usize,
    /// v0.30.4: run 级 deadline（smart_execute 整体超时）。每轮开始检查，
    /// 剩余 <30s 时熔断保产出，避免硬超时砍掉无结果。None 表示不限制。
    deadline: Option<std::time::Instant>,
    /// 协作式取消：每个子 agent 任务可单独停止，下一轮开始前退出。
    cancel: Option<Arc<AtomicBool>>,
}

impl ToolLoop {
    pub fn new(llm: Arc<dyn LoopLlm>, registry: Arc<ToolRegistry>) -> Self {
        Self {
            llm,
            registry,
            max_turns: 8,
            deadline: None,
            cancel: None,
        }
    }

    pub fn with_max_turns(mut self, max_turns: usize) -> Self {
        self.max_turns = max_turns;
        self
    }

    /// v0.30.4: 设置 run 级 deadline，每轮检查剩余时间。
    pub fn with_deadline(mut self, deadline: Option<std::time::Instant>) -> Self {
        self.deadline = deadline;
        self
    }

    /// 协作式取消：下一轮开始前检查，命中即返回 aborted。
    pub fn with_cancel(mut self, cancel: Option<Arc<AtomicBool>>) -> Self {
        self.cancel = cancel;
        self
    }

    /// ReAct 循环：模型每轮输出一个 JSON action（tool 调用或 final），
    /// 工具执行结果作为 observation 回灌对话，直到 final 或熔断。
    pub async fn run(
        &self,
        role: AgentRole,
        ctx: &ToolContext,
        system_prompt: &str,
        task: &str,
    ) -> Result<LoopResult, AppError> {
        // head = 工具目录 + 任务（恒定），tail =
        // 逐轮追加的对话；每轮调用前按角色预算截断
        let head = assemble_tool_loop_head(&self.registry.catalog_for_role(role), task)
            .map_err(|e| AppError::from(e.to_string()))?
            .user;
        let mut tail = String::new();
        let mut turns: Vec<LoopTurn> = Vec::new();
        let mut parse_failures = 0usize;
        // v0.99.12：LeadWriter 章节写入上限。真机批量 writer 一个 tool_loop
        // 连续 board_write 9 次（同一章 9 份 2.7–4.2k 字稿），单章耗时 7 分钟、
        // 输出 token 成倍消耗；模型并不会因为「写完立即 final」而收束。
        // 允许「初稿 + 一次自修订」两稿，第二稿成功写入即采用并结束循环；
        // 门禁与直出修订仍会在其后做定向修订。
        const MAX_LEAD_WRITER_CHAPTER_WRITES: usize = 2;
        // 10 轮全是 board_read/asset_query、正文一稿未写（真机 writer 12
        // 熔断）时，第 4 个空轮就交给 prose 兜底，别把 10 轮全耗在读取上。
        const MAX_LEAD_WRITER_EMPTY_TURNS: usize = 4;
        let mut lead_writer_chapter_writes = 0usize;
        let mut lead_writer_empty_turns = 0usize;

        for turn_idx in 0..self.max_turns {
            if let Some(cancel) = &self.cancel {
                if cancel.load(Ordering::SeqCst) {
                    log::info!(
                        "agency tool_loop: {:?} 取消命中，第 {} 轮前退出",
                        role,
                        turn_idx
                    );
                    return Ok(LoopResult {
                        output: String::new(),
                        turns,
                        aborted: true,
                        abort_reason: None,
                    });
                }
            }
            // v0.30.4: deadline 检查--剩余 <30s 时熔断保产出，避免硬超时
            // （smart_execute tokio::time::timeout）砍掉无结果。此前 writer
            // tool_loop 在第 7 轮 LLM 连接超时 60s×4 候选=240s，刚好顶满
            // 600s 整体超时，前端 CANCELLATION 杀掉后端无产出。
            if let Some(d) = self.deadline {
                let now = std::time::Instant::now();
                if now >= d {
                    log::warn!(
                        "agency tool_loop: {:?} deadline 已过，熔断保产出，总轮次 {}",
                        role,
                        turns.len()
                    );
                    return Ok(LoopResult {
                        output: "（剩余时间不足，已熔断保产出）".to_string(),
                        turns,
                        aborted: true,
                        abort_reason: Some(LoopAbortReason::Deadline),
                    });
                }
                let remaining = d.duration_since(now);
                if remaining.as_secs() < 30 {
                    log::warn!(
                        "agency tool_loop: {:?} deadline 熔断（剩余 {}s < 30s），总轮次 {}",
                        role,
                        remaining.as_secs(),
                        turns.len()
                    );
                    return Ok(LoopResult {
                        output: "（剩余时间不足，已熔断保产出）".to_string(),
                        turns,
                        aborted: true,
                        abort_reason: Some(LoopAbortReason::Deadline),
                    });
                }
            }
            let conversation = truncate_conversation(&head, &tail, ctx.max_context_chars());
            let specs = self.registry.tool_specs_for_role(role);
            let turn = self
                .llm
                .complete_turn(
                    system_prompt,
                    &conversation,
                    ctx.task_type(),
                    ctx.max_output_tokens(),
                    Some(&specs),
                )
                .await?;
            let raw = turn.content;
            match resolve_loop_action(&raw, &turn.tool_calls) {
                Ok((LoopAction::Final { content }, _)) => {
                    turns.push(LoopTurn {
                        raw_response: truncate_raw(&raw),
                        action: Some(LoopAction::Final {
                            content: content.clone(),
                        }),
                        observation: None,
                    });
                    return Ok(LoopResult {
                        output: content,
                        turns,
                        aborted: false,
                        abort_reason: None,
                    });
                }
                Ok((LoopAction::Tool { name, args }, hint)) => {
                    parse_failures = 0;
                    let mut executed_ok = false;
                    let mut observation = match self.registry.get_for_role(role, &name) {
                        Some(tool) => match tool.execute(ctx, args.clone()).await {
                            Ok(out) => {
                                executed_ok = true;
                                // observation 摘要化：防止超长工具结果爆上下文
                                if out.chars().count() > 4000 {
                                    out.chars().take(4000).collect::<String>() + "\n... (已截断)"
                                } else {
                                    out
                                }
                            }
                            Err(e) => format!("工具 {} 执行失败: {}", name, e),
                        },
                        None => format!("工具 {} 对你的角色不可用或不存在，请改用可用工具", name),
                    };
                    // 多 action 数组截断提示：引导模型后续单 action 输出
                    if let Some(hint) = hint {
                        observation.push_str(hint);
                    }
                    let chapter_write = role == AgentRole::LeadWriter
                        && executed_ok
                        && is_chapter_draft_write(&name, &args);
                    if role == AgentRole::LeadWriter {
                        if chapter_write {
                            lead_writer_empty_turns = 0;
                        } else {
                            lead_writer_empty_turns += 1;
                            if lead_writer_empty_turns == 2 {
                                observation.push_str(
                                    "\n【强制收束】资产与在途上文已注入，下一轮必须直接 \
                                     board_write 写入完整正文（item_type=chapter），\
                                     不要再 board_read/asset_query。",
                                );
                            }
                        }
                    }
                    tail.push_str(&format!(
                        "\n\n你的上一步：{}\n观察结果：{}",
                        raw, observation
                    ));
                    // 保留真实 args（P4 trace 回放需要），不再置 Null
                    turns.push(LoopTurn {
                        raw_response: truncate_raw(&raw),
                        action: Some(LoopAction::Tool {
                            name: name.clone(),
                            args: args.clone(),
                        }),
                        observation: Some(observation),
                    });
                    // v0.99.12：LeadWriter 章节写入上限（见循环头注释）。
                    if chapter_write {
                        lead_writer_chapter_writes += 1;
                        if lead_writer_chapter_writes >= MAX_LEAD_WRITER_CHAPTER_WRITES {
                            let content = args
                                .get("content")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_string();
                            log::warn!(
                                "agency tool_loop: LeadWriter 第 {} 次章节写入达到上限，\
                                 采用最新稿并结束循环（避免单章 9 稿轮询）",
                                lead_writer_chapter_writes
                            );
                            return Ok(LoopResult {
                                output: content,
                                turns,
                                aborted: false,
                                abort_reason: None,
                            });
                        }
                    }
                    // 连续空轮（只读取不写章）达到上限：提前结束，让
                    // coordinator 用黑板稿/散文兜底，而不是把 10
                    // 轮全耗在读取上。
                    if role == AgentRole::LeadWriter
                        && lead_writer_empty_turns >= MAX_LEAD_WRITER_EMPTY_TURNS
                    {
                        log::warn!(
                            "agency tool_loop: LeadWriter 连续 {} 轮未写入章节稿，\
                             提前结束（已有章节稿 {} 次）并交给兜底",
                            lead_writer_empty_turns,
                            lead_writer_chapter_writes
                        );
                        return Ok(LoopResult {
                            output: String::new(),
                            turns,
                            aborted: true,
                            abort_reason: Some(LoopAbortReason::MaxTurns),
                        });
                    }
                }
                Err(e) => {
                    parse_failures += 1;
                    // 可诊断性：记录每轮解析失败（含截断 raw），否则原始
                    // 响应只存在内存 LoopTurn 里、run 结束即丢弃，无法定位。
                    log::warn!(
                        "agency tool_loop: {:?} 第 {} 轮解析失败（连续第 {} 次）: err={}; raw(500)={}",
                        role,
                        turn_idx + 1,
                        parse_failures,
                        e,
                        raw.chars().take(500).collect::<String>()
                    );
                    let observation = format!("格式错误（{}）。请只输出一个 JSON action。", e);
                    tail.push_str(&format!(
                        "\n\n你的上一步：{}\n观察结果：{}",
                        raw, observation
                    ));
                    turns.push(LoopTurn {
                        raw_response: truncate_raw(&raw),
                        action: None,
                        observation: Some(observation),
                    });
                    if parse_failures >= MAX_CONSECUTIVE_PARSE_FAILURES {
                        log::warn!(
                            "agency tool_loop: {:?} 熔断（连续解析失败），总轮次 {}，末轮 raw(500)={}",
                            role,
                            turns.len(),
                            raw.chars().take(500).collect::<String>()
                        );
                        return Ok(LoopResult {
                            output: "（代理连续输出非法格式，已熔断）".to_string(),
                            turns,
                            aborted: true,
                            abort_reason: Some(LoopAbortReason::ParseFailures),
                        });
                    }
                }
            }
        }
        log::warn!(
            "agency tool_loop: {:?} 熔断（达到最大轮数 {}）",
            role,
            self.max_turns
        );
        Ok(LoopResult {
            output: "（达到最大轮数，已熔断）".to_string(),
            turns,
            aborted: true,
            abort_reason: Some(LoopAbortReason::MaxTurns),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::VecDeque,
        sync::{
            atomic::{AtomicBool, Ordering},
            Mutex,
        },
        time::{Duration, Instant},
    };

    use super::*;
    use crate::{
        agency::{
            board::BlackboardService, models::*, repository::AgencyRepository, tools::ToolRegistry,
        },
        db::create_test_pool,
    };

    struct MockLlm {
        responses: Mutex<VecDeque<String>>,
    }

    impl MockLlm {
        fn scripted(lines: Vec<&str>) -> Arc<Self> {
            Arc::new(Self {
                responses: Mutex::new(lines.into_iter().map(String::from).collect()),
            })
        }
    }

    #[async_trait::async_trait]
    impl LoopLlm for MockLlm {
        async fn complete(
            &self,
            _s: &str,
            _u: &str,
            _t: TaskType,
            _m: i32,
        ) -> Result<String, AppError> {
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .ok_or_else(|| AppError::validation_failed("mock exhausted", None::<String>))
        }
    }

    fn setup() -> (ToolContext, Arc<ToolRegistry>) {
        let pool = create_test_pool().unwrap();
        AgencyRepository::new(pool.clone())
            .create_run(&AgencyRun::new("r1", "前提"))
            .unwrap();
        let ctx = ToolContext {
            run_id: "r1".into(),
            story_id: "s1".into(),
            role: AgentRole::Producer,
            board: BlackboardService::new(pool.clone()),
            app_handle: None,
            pool,
        };
        (ctx, Arc::new(ToolRegistry::agency_default()))
    }

    struct CancelAfterLlm {
        cancel: Arc<AtomicBool>,
    }

    #[async_trait::async_trait]
    impl LoopLlm for CancelAfterLlm {
        async fn complete(
            &self,
            _s: &str,
            _u: &str,
            _t: TaskType,
            _m: i32,
        ) -> Result<String, AppError> {
            self.cancel.store(true, Ordering::SeqCst);
            Ok(r#"{"type":"tool","name":"board_read","args":{"zone":"asset"}}"#.to_string())
        }
    }

    #[tokio::test]
    async fn test_tool_loop_cancel_stops_next_turn() {
        let (ctx, registry) = setup();
        let cancel = Arc::new(AtomicBool::new(false));
        let result = ToolLoop::new(
            Arc::new(CancelAfterLlm {
                cancel: cancel.clone(),
            }),
            registry,
        )
        .with_max_turns(5)
        .with_cancel(Some(cancel))
        .run(AgentRole::Producer, &ctx, "system", "task")
        .await
        .unwrap();
        assert!(result.aborted);
        assert_eq!(result.turns.len(), 1);
    }

    #[test]
    fn test_parse_action_tool_and_final() {
        let tool =
            parse_action(r#"{"type":"tool","name":"board_read","args":{"zone":"asset"}}"#).unwrap();
        assert_eq!(
            tool,
            LoopAction::Tool {
                name: "board_read".into(),
                args: serde_json::json!({"zone":"asset"})
            }
        );
        let final_ = parse_action(r#"{"type":"final","content":"完成"}"#).unwrap();
        assert_eq!(
            final_,
            LoopAction::Final {
                content: "完成".into()
            }
        );
        // 容错：模型前后带解释文字
        let noisy = parse_action(
            "好的，我来调用工具。\n{\"type\":\"final\",\"content\":\"提取成功\"}\n以上",
        )
        .unwrap();
        assert_eq!(
            noisy,
            LoopAction::Final {
                content: "提取成功".into()
            }
        );
        assert!(parse_action("完全没有 JSON").is_err());
    }

    #[test]
    fn test_parse_action_single_element_array_unwrapped() {
        // 本地模型常把单个 action 包成数组
        let tool = parse_action(r#"[{"type":"tool","name":"board_read","args":{"zone":"asset"}}]"#)
            .unwrap();
        assert_eq!(
            tool,
            LoopAction::Tool {
                name: "board_read".into(),
                args: serde_json::json!({"zone":"asset"})
            }
        );
    }

    #[test]
    fn test_parse_action_multi_element_array_takes_first_with_hint() {
        let (action, hint) = parse_action_full(
            r#"[{"type":"tool","name":"board_read","args":{"zone":"asset"}},{"type":"final","content":"完成"}]"#,
        )
        .unwrap();
        assert_eq!(
            action,
            LoopAction::Tool {
                name: "board_read".into(),
                args: serde_json::json!({"zone":"asset"})
            }
        );
        assert_eq!(hint, Some(MULTI_ACTION_HINT));
    }

    #[test]
    fn test_parse_action_tool_name_as_type_variant() {
        // 变体形态：{"type":"board_write","name":"board_write","args":{...}}
        let tool = parse_action(
            r#"{"type":"board_write","name":"board_write","args":{"zone":"asset","item_type":"world","key":"世界观","content":"双星"}}"#,
        )
        .unwrap();
        assert_eq!(
            tool,
            LoopAction::Tool {
                name: "board_write".into(),
                args: serde_json::json!({"zone":"asset","item_type":"world","key":"世界观","content":"双星"})
            }
        );
        // 无 type 标签、仅 name → Tool（args 缺省 {}）
        let no_args = parse_action(r#"{"name":"board_read"}"#).unwrap();
        assert_eq!(
            no_args,
            LoopAction::Tool {
                name: "board_read".into(),
                args: serde_json::json!({})
            }
        );
        // 无 name、仅 content → Final
        let final_ = parse_action(r#"{"content":"收工"}"#).unwrap();
        assert_eq!(
            final_,
            LoopAction::Final {
                content: "收工".into()
            }
        );
    }

    #[test]
    fn test_parse_action_bare_editor_verdict_becomes_final() {
        // 真机 2026-11-27：EditorAuditor 直接输出裁决 JSON（无 type 外壳），
        // 旧逻辑记 missing field `type`，连续 3 轮后熔断进散文回退。
        let raw = r#"{"verdict":"revise","score":7.5,"dimension_scores":{"style":7,"plot":8},"blocking_issues":[{"issue":"章末断裂"}],"suggestions":["补收束"]}"#;
        let (action, hint) = parse_action_full(raw).expect("裸裁决 JSON 应按 final 收下");
        assert_eq!(hint, None);
        match action {
            LoopAction::Final { content } => {
                let value: serde_json::Value =
                    serde_json::from_str(&content).expect("Final 内容应保留合法 JSON");
                assert_eq!(value["verdict"], "revise");
                assert_eq!(value["dimension_scores"]["style"], 7);
                assert_eq!(value["blocking_issues"][0]["issue"], "章末断裂");
            }
            other => panic!("裸裁决应按 Final 收下，实际: {other:?}"),
        }
        // 非终态字段的裸对象仍按无法识别报错（不把误输出当成品）。
        assert!(parse_action(r#"{"foo":"bar"}"#).is_err());
    }

    #[test]
    fn test_parse_action_prose_wrapped_array() {
        let (action, hint) = parse_action_full(
            "我先给出两个动作：\n[{\"type\":\"tool\",\"name\":\"story_info\",\"args\":{}},{\"type\":\"final\",\"content\":\"完\"}]\n以上。",
        )
        .unwrap();
        assert_eq!(
            action,
            LoopAction::Tool {
                name: "story_info".into(),
                args: serde_json::json!({})
            }
        );
        assert_eq!(hint, Some(MULTI_ACTION_HINT));
    }

    #[test]
    fn test_parse_action_result_wrapped_tool_recovers() {
        // 真机 2026-12-07：LeadWriter 在 action 外包了 <result>，而前面还有个
        // 裸 '{'；首尾截取（首个 '{' 到末个 '}'）得到非法 JSON，白丢一轮。
        let raw = "{\n<result>\n{\"type\":\"tool\",\"name\":\"board_write\",\"args\":{\"zone\":\"draft\",\"item_type\":\"chapter\",\"key\":\"第989章\",\"summary\":\"拒叶子\",\"content\":\"正文\"}}\n</result>";
        let (action, hint) = parse_action_full(raw).expect("包裹结构应恢复出 action");
        assert_eq!(hint, None);
        match action {
            LoopAction::Tool { name, args } => {
                assert_eq!(name, "board_write");
                assert_eq!(args["key"], "第989章");
                assert_eq!(args["item_type"], "chapter");
            }
            other => panic!("应恢复为 Tool，实际: {other:?}"),
        }
        // 恢复逻辑只兜包装，不把真正的垃圾输出当成品。
        assert!(parse_action("{<result>没有 JSON</result>}").is_err());
    }

    #[test]
    fn test_parse_action_action_before_result_echo_recovers() {
        // 真机 2026-12-08：LeadWriter 先输出 action，再把工具结果回显在
        // `<result>` 里；首尾截取失败，v0.99.39 的「取最后一个对象」只会
        // 拿到结果目录对象。按对象顺序应恢复出首个 action。
        let raw = "{\"type\":\"tool\",\"name\":\"board_read\",\"args\":{\"detail\":\"catalog\"}}\n\n\
                   <result name=\"board_read\">\n{\"asset\":[{\"key\":\"第388章 场景执行大纲\"}],\"draft\":[{\"key\":\"第387章\"}]}\n</result>";
        let (action, hint) = parse_action_full(raw).expect("action-first 回显应恢复出 action");
        assert_eq!(
            action,
            LoopAction::Tool {
                name: "board_read".into(),
                args: serde_json::json!({"detail":"catalog"})
            }
        );
        assert_eq!(hint, Some(ACTION_ECHO_HINT));
    }

    #[test]
    fn test_parse_action_flat_args_collected_into_args() {
        // 真机 2026-12-03：参数平铺在 action 顶层（没有 args 外壳）。
        let flat = r#"{"type":"tool","name":"board_write","zone":"draft","item_type":"chapter","key":"第19章","summary":"摘要","content":"正文"}"#;
        let (action, hint) = parse_action_full(flat).expect("扁平参数应恢复为 Tool");
        assert_eq!(hint, None);
        match action {
            LoopAction::Tool { name, args } => {
                assert_eq!(name, "board_write");
                assert_eq!(args["zone"], "draft");
                assert_eq!(args["item_type"], "chapter");
                assert_eq!(args["key"], "第19章");
                assert_eq!(args["content"], "正文");
                assert!(!args.as_object().unwrap().contains_key("type"));
                assert!(!args.as_object().unwrap().contains_key("name"));
            }
            other => panic!("应恢复为 Tool，实际: {other:?}"),
        }
        // 扁平参数 + 尾部回显（同时触发层 4 的顺序恢复）。
        let messy = format!("{flat}\n\n<result name=\"board_write\">{{}}</result>");
        let (action, hint) = parse_action_full(&messy).expect("尾部回显不应阻止恢复");
        assert_eq!(hint, Some(ACTION_ECHO_HINT));
        match action {
            LoopAction::Tool { name, args } => {
                assert_eq!(name, "board_write");
                assert_eq!(args["key"], "第19章");
                assert_eq!(args["zone"], "draft");
            }
            other => panic!("应恢复为 Tool，实际: {other:?}"),
        }
        // args 已显式给出时不得被顶层其它字段覆盖。
        let explicit =
            r#"{"type":"tool","name":"board_read","args":{"detail":"full"},"detail":"catalog"}"#;
        let (action, _) = parse_action_full(explicit).unwrap();
        assert_eq!(
            action,
            LoopAction::Tool {
                name: "board_read".into(),
                args: serde_json::json!({"detail":"full"})
            }
        );
    }

    #[test]
    fn test_parse_action_non_json_still_errors() {
        assert!(parse_action("完全没有 JSON").is_err());
        assert!(parse_action("{不是合法 json}").is_err());
    }

    #[tokio::test]
    async fn test_loop_multi_action_array_hint_in_observation() {
        let (ctx, registry) = setup();
        let llm = MockLlm::scripted(vec![
            r#"[{"type":"tool","name":"board_write","args":{"zone":"asset","item_type":"world","key":"世界观","content":"双星","summary":"双星"}},{"type":"tool","name":"board_read","args":{}}]"#,
            r#"{"type":"final","content":"done"}"#,
        ]);
        let lp = ToolLoop::new(llm, registry);
        let result = lp
            .run(AgentRole::Producer, &ctx, "系统", "任务")
            .await
            .unwrap();
        assert!(!result.aborted);
        // 多 action 数组：只执行第一个，observation 带截断提示
        let obs = result.turns[0].observation.as_ref().unwrap();
        assert!(
            obs.contains("只执行了第一个"),
            "observation 应含提示: {}",
            obs
        );
        // 数组首元素的 board_write 确实生效
        let snap = ctx.board.snapshot("r1").unwrap();
        assert_eq!(snap.assets.len(), 1);
    }

    #[tokio::test]
    async fn test_conversation_window_truncation() {
        let (ctx, registry) = setup();
        let big_observation = "x".repeat(30_000); // 工具结果超长（observation
                                                  // 截断 4000 仍累计）
        let llm = MockLlm::scripted(vec![
            &format!(r#"{{"type":"tool","name":"story_info","args":{{}}}}"#),
            r#"{"type":"final","content":"done"}"#,
        ]);
        let lp = ToolLoop::new(llm, registry).with_max_turns(4);
        let result = lp
            .run(AgentRole::EditorAuditor, &ctx, "系统", "任务")
            .await
            .unwrap();
        assert!(!result.aborted);
        // 会话窗口逻辑存在性验证：EditorAuditor 预算 10000
        // 字符，截断函数行为单测
        let windowed = truncate_conversation("头部任务\n", &"中".repeat(20000), 10000);
        assert!(windowed.chars().count() <= 10050);
        assert!(windowed.contains("头部任务"));
        assert!(windowed.contains("…(早期对话已截断)…"));
        let _ = big_observation;
        let _ = result;
    }

    #[test]
    fn test_raw_response_truncated_in_turns() {
        // parse/记录层：LoopTurn.raw_response 超 4000 字符被截断
        let raw = format!("{}...", "y".repeat(5000));
        let truncated = truncate_raw(&raw);
        assert_eq!(
            truncated.chars().count(),
            4000 + "…(已截断)".chars().count()
        );
    }

    #[tokio::test]
    async fn test_loop_tool_then_final() {
        let (ctx, registry) = setup();
        let llm = MockLlm::scripted(vec![
            r#"{"type":"tool","name":"board_write","args":{"zone":"asset","item_type":"world","key":"世界观","content":"双星","summary":"双星"}}"#,
            r#"{"type":"final","content":"资产已写入"}"#,
        ]);
        let lp = ToolLoop::new(llm, registry);
        let result = lp
            .run(AgentRole::Producer, &ctx, "系统", "生产世界观")
            .await
            .unwrap();
        assert!(!result.aborted);
        assert_eq!(result.output, "资产已写入");
        assert_eq!(result.turns.len(), 2);
        // 黑板确实被写入
        let snap = ctx.board.snapshot("r1").unwrap();
        assert_eq!(snap.assets.len(), 1);
    }

    #[tokio::test]
    async fn test_loop_aborts_on_repeated_parse_failure() {
        let (ctx, registry) = setup();
        let llm = MockLlm::scripted(vec!["不是 JSON", "还不是", "依然不是"]);
        let lp = ToolLoop::new(llm, registry);
        let result = lp
            .run(AgentRole::Producer, &ctx, "系统", "任务")
            .await
            .unwrap();
        assert!(result.aborted);
    }

    #[tokio::test]
    async fn test_loop_rejects_unwhitelisted_tool_then_recovers() {
        let (ctx, registry) = setup();
        let llm = MockLlm::scripted(vec![
            r#"{"type":"tool","name":"delete_story","args":{}}"#,
            r#"{"type":"final","content":"改用合法路径"}"#,
        ]);
        let lp = ToolLoop::new(llm, registry);
        let result = lp
            .run(AgentRole::Producer, &ctx, "系统", "任务")
            .await
            .unwrap();
        assert!(!result.aborted);
        assert_eq!(result.output, "改用合法路径");
        assert!(result.turns[0]
            .observation
            .as_ref()
            .unwrap()
            .contains("不可用"));
    }

    #[tokio::test]
    async fn test_loop_max_turns() {
        let (ctx, registry) = setup();
        let llm = MockLlm::scripted(vec![
            r#"{"type":"tool","name":"story_info","args":{}}"#,
            r#"{"type":"tool","name":"story_info","args":{}}"#,
            r#"{"type":"tool","name":"story_info","args":{}}"#,
        ]);
        let lp = ToolLoop::new(llm, registry).with_max_turns(2);
        let result = lp
            .run(AgentRole::Producer, &ctx, "系统", "任务")
            .await
            .unwrap();
        assert!(result.aborted);
        assert_eq!(result.turns.len(), 2);
        // v0.30.4: 达到最大轮数 -> MaxTurns 主因
        assert_eq!(result.abort_reason, Some(LoopAbortReason::MaxTurns));
    }

    /// v0.30.4: deadline 已过 -> 第 1 轮即熔断保产出，aborted + Deadline 主因，
    /// 未消耗任何 LLM 响应（turns 空）。
    #[tokio::test]
    async fn test_loop_deadline_already_past_aborts_immediately() {
        let (ctx, registry) = setup();
        let llm = MockLlm::scripted(vec![r#"{"type":"final","content":"不应到达"}"#]);
        let lp = ToolLoop::new(llm, registry)
            .with_max_turns(4)
            .with_deadline(Some(Instant::now() - Duration::from_secs(1)));
        let result = lp
            .run(AgentRole::LeadWriter, &ctx, "系统", "任务")
            .await
            .unwrap();
        assert!(result.aborted);
        assert_eq!(result.abort_reason, Some(LoopAbortReason::Deadline));
        assert!(result.turns.is_empty(), "deadline 已过应在调用 LLM 前熔断");
        assert!(result.output.contains("剩余时间不足"));
    }

    /// v0.30.4: deadline 剩余 <30s -> 第 1 轮即熔断（<30s 阈值，不调用 LLM）。
    #[tokio::test]
    async fn test_loop_deadline_under_30s_aborts() {
        let (ctx, registry) = setup();
        let llm = MockLlm::scripted(vec![r#"{"type":"final","content":"不应到达"}"#]);
        let lp = ToolLoop::new(llm, registry)
            .with_max_turns(4)
            .with_deadline(Some(Instant::now() + Duration::from_secs(10)));
        let result = lp
            .run(AgentRole::LeadWriter, &ctx, "系统", "任务")
            .await
            .unwrap();
        assert!(result.aborted);
        assert_eq!(result.abort_reason, Some(LoopAbortReason::Deadline));
        assert!(result.turns.is_empty());
    }

    /// v0.30.4: deadline 剩余充裕（60s）-> 不触发 deadline 熔断，正常跑到
    /// max_turns（MaxTurns 主因）。证明 deadline 检查未误杀正常路径。
    #[tokio::test]
    async fn test_loop_deadline_ample_does_not_abort() {
        let (ctx, registry) = setup();
        let llm = MockLlm::scripted(vec![
            r#"{"type":"tool","name":"story_info","args":{}}"#,
            r#"{"type":"tool","name":"story_info","args":{}}"#,
            r#"{"type":"tool","name":"story_info","args":{}}"#,
        ]);
        let lp = ToolLoop::new(llm, registry)
            .with_max_turns(2)
            .with_deadline(Some(Instant::now() + Duration::from_secs(60)));
        let result = lp
            .run(AgentRole::Producer, &ctx, "系统", "任务")
            .await
            .unwrap();
        assert!(result.aborted);
        // 跑满 2 轮 -> MaxTurns，而非 Deadline
        assert_eq!(result.abort_reason, Some(LoopAbortReason::MaxTurns));
        assert_eq!(result.turns.len(), 2);
    }

    /// v0.30.4: 连续解析失败 -> ParseFailures 主因（供 circuit_break_reason
    /// 识别）。
    #[tokio::test]
    async fn test_loop_parse_failures_sets_abort_reason() {
        let (ctx, registry) = setup();
        let llm = MockLlm::scripted(vec!["不是 JSON", "还不是", "依然不是"]);
        let lp = ToolLoop::new(llm, registry);
        let result = lp
            .run(AgentRole::Producer, &ctx, "系统", "任务")
            .await
            .unwrap();
        assert!(result.aborted);
        assert_eq!(result.abort_reason, Some(LoopAbortReason::ParseFailures));
    }

    #[test]
    fn native_tool_calls_preferred_over_text_json() {
        let calls = vec![crate::llm::adapter::ToolCall {
            id: "call_1".into(),
            name: "board_read".into(),
            arguments: serde_json::json!({"zone": "asset"}),
        }];
        let (action, hint) =
            resolve_loop_action(r#"{"type":"final","content":"不该走这段"}"#, &calls).unwrap();
        assert_eq!(
            action,
            LoopAction::Tool {
                name: "board_read".into(),
                args: serde_json::json!({"zone": "asset"}),
            }
        );
        assert!(hint.is_none());
    }

    #[test]
    fn text_json_action_still_parses_when_tool_calls_empty() {
        let (action, _) = resolve_loop_action(r#"{"type":"final","content":"完成"}"#, &[]).unwrap();
        assert_eq!(
            action,
            LoopAction::Final {
                content: "完成".into()
            }
        );
    }

    #[test]
    fn multiple_native_tool_calls_take_first_with_hint() {
        let calls = vec![
            crate::llm::adapter::ToolCall {
                id: "a".into(),
                name: "board_read".into(),
                arguments: serde_json::json!({}),
            },
            crate::llm::adapter::ToolCall {
                id: "b".into(),
                name: "story_info".into(),
                arguments: serde_json::json!({}),
            },
        ];
        let (action, hint) = resolve_loop_action("", &calls).unwrap();
        assert_eq!(
            action,
            LoopAction::Tool {
                name: "board_read".into(),
                args: serde_json::json!({}),
            }
        );
        assert_eq!(hint, Some(MULTI_ACTION_HINT));
    }

    struct NativeToolMock;

    #[async_trait::async_trait]
    impl LoopLlm for NativeToolMock {
        async fn complete(
            &self,
            _s: &str,
            _u: &str,
            _t: TaskType,
            _m: i32,
        ) -> Result<String, AppError> {
            Ok(String::new())
        }

        async fn complete_turn(
            &self,
            _s: &str,
            _u: &str,
            _t: TaskType,
            _m: i32,
            tools: Option<&[crate::llm::adapter::ToolSpec]>,
        ) -> Result<LlmTurn, AppError> {
            assert!(
                tools.map(|t| !t.is_empty()).unwrap_or(false),
                "ToolLoop 必须把角色工具集传给 complete_turn"
            );
            Ok(LlmTurn {
                content: String::new(),
                tool_calls: vec![crate::llm::adapter::ToolCall {
                    id: "n1".into(),
                    name: "story_info".into(),
                    arguments: serde_json::json!({}),
                }],
            })
        }
    }

    #[tokio::test]
    async fn native_tool_call_executes_without_text_json() {
        let (ctx, registry) = setup();
        let lp = ToolLoop::new(Arc::new(NativeToolMock), registry).with_max_turns(1);
        let result = lp
            .run(AgentRole::Producer, &ctx, "系统", "任务")
            .await
            .unwrap();
        assert_eq!(result.turns.len(), 1);
        match &result.turns[0].action {
            Some(LoopAction::Tool { name, .. }) => assert_eq!(name, "story_info"),
            other => panic!("expected native tool, got {other:?}"),
        }
        assert!(result.turns[0]
            .observation
            .as_ref()
            .is_some_and(|o| !o.contains("格式错误")));
    }

    /// v0.30.4: 正常 final 完成 -> aborted=false + abort_reason=None。
    #[tokio::test]
    async fn test_loop_final_success_has_no_abort_reason() {
        let (ctx, registry) = setup();
        let llm = MockLlm::scripted(vec![r#"{"type":"final","content":"完成"}"#]);
        let lp = ToolLoop::new(llm, registry);
        let result = lp
            .run(AgentRole::Producer, &ctx, "系统", "任务")
            .await
            .unwrap();
        assert!(!result.aborted);
        assert_eq!(result.abort_reason, None);
    }

    #[test]
    fn chapter_draft_write_detection_limits_leadwriter_rewrites() {
        // v0.99.12：只有 zone=draft + item_type=chapter + ≥1200 字才算
        // 「一次成稿」；提案/资产/大纲写入不占用两稿上限。
        let long = "正文".repeat(700);
        let args = serde_json::json!({"zone":"draft","item_type":"chapter","content":long});
        assert!(is_chapter_draft_write("board_write", &args));
        let short = serde_json::json!({"zone":"draft","item_type":"chapter","content":"短稿"});
        assert!(!is_chapter_draft_write("board_write", &short));
        let proposal = serde_json::json!({"zone":"draft","item_type":"chapter","status":"proposed","content":"正文".repeat(700)});
        assert!(is_chapter_draft_write("board_write", &proposal));
        let asset =
            serde_json::json!({"zone":"asset","item_type":"world","content":"正文".repeat(700)});
        assert!(!is_chapter_draft_write("board_write", &asset));
        assert!(!is_chapter_draft_write("board_read", &args));
    }

    #[tokio::test]
    async fn lead_writer_aborts_after_four_read_only_turns() {
        // v0.99.12：LeadWriter 连续 4 轮只读（story_info/board_read）不写章稿
        // 时提前结束，交给 coordinator 的黑板稿/散文兜底；不能把 10
        // 轮全耗在读取。
        let (ctx, registry) = setup();
        let actions = vec![r#"{"type":"tool","name":"story_info","args":{}}"#; 6];
        let llm = MockLlm::scripted(actions);
        let lp = ToolLoop::new(llm, registry).with_max_turns(10);
        let result = lp
            .run(AgentRole::LeadWriter, &ctx, "system", "task")
            .await
            .unwrap();
        assert!(result.aborted);
        assert_eq!(result.turns.len(), 4);
        assert!(result.output.is_empty());
    }
}
