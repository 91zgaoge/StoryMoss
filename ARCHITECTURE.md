# StoryMoss v0.99.41 架构文档

> **v0.99.41**：**推理模型编审额度与预调用探测语义**——①`task_system::continuation_training` 新增 `REVIEW_JSON_OUTPUT_TOKENS=12_288`、`REVIEW_SHORT_OUTPUT_TOKENS=8_192` 与 `review_attempt_output_tokens(attempt)`：逐章编审（JSON mode + Proofreading）前两轮给足 reasoning 预算，第三轮短采样 + Creative 路由保持 8192。真机 2026-12-09 10/10 章在 3200 上被 reasoning 吃满（9.4k–14.4k 字符、content 空），只能靠适配器 ×4 重试到 12800；JSON 裁决约 1–2k tokens，其余预算应留给 CoT。②`model_gateway::executor` 新增 `probe_timeout_health_status()`：预调用探测（30s/64 tokens）超时只说明端点忙，记 `Degraded`（-20、保留候选资格）而非 `Unhealthy`（-1000、被 `is_model_available` 过滤），与 v0.99.29 保活探测超时同一语义；日志/错误文案由「5s」统一为 30s，并修正 `is_health_fresh`/`mark_unhealthy`/活跃模型置顶等旧注释。

> **v0.99.40**：**主创无稿兜底与动作解析加固**——①`agency::coordinator::write_chapter` 非 aborted 分支：主创正常 final 但黑板无本章稿、且本轮从未尝试写章节时不再报「草稿区缺少第N章」，改为与熔断/修订路径一致的 `writer_prose_fallback` 散文直出（写错 key 仍大声失败）（真机 2026-12-08 第 388 章因此中断整批，后 6 章丢失）。②`utils::json::extract_json_objects` 按文档顺序返回所有顶层合法对象（`extract_last_json_object` 语义不变）；`agency::tool_loop::parse_action_full` 第 4 层在「取最后一个对象」失败后按顺序取首个可识别 action，覆盖 `action + <result> 结果回显`（真机 12-08 `board_read` 目录回显）；命中附 `ACTION_ECHO_HINT` 引导模型只输出一个 action。③`action_from_value` 扁平 args 收编：`args` 缺失/为空时把 `type`/`name`/`args` 之外的顶层字段收进 `args`（`type:"final"` 除外），修复真机 12-03 `board_write` 参数平铺导致 `args={}`、整章稿白写。**工具调用空正文与动作解析收口**——①`llm::openai` 先提取 native `tool_calls`，再解析正文：工具调用响应（OpenAI 规范允许 content 为空）不再打「content 为空但 reasoning_content 有 N 字符」WARN，也不从 reasoning 捞 JSON。真机 2026-12-07 训练 26 条该类 WARN 全部来自 writer 的 `board_write` 工具轮次，gateway 同日零「返回空内容」可证。②`llm::service::response_is_empty_failure`：只有「既无正文也无工具调用」才计失败，`llm_calls` 中 `agency_writer` 23 次 `empty content` 假失败不再拉低成功率。③`agency::tool_loop::parse_action_full` 增加第 4 层兜底：标准/数组/启发式失败后用 `extract_last_json_object` 平衡扫描最后一个合法对象，恢复 `<result>` 包裹与裸 `{` 前导造成的非法截取（真机 `key must be a string at line 3 column 1`）；垃圾输出仍报错。

> **v0.99.39**：**工具调用空正文与动作解析收口**——①`llm::openai` 先提取 native `tool_calls`，再解析正文：工具调用响应（OpenAI 规范允许 content 为空）不再打「content 为空但 reasoning_content 有 N 字符」WARN，也不从 reasoning 捞 JSON。真机 2026-12-07 训练 26 条该类 WARN 全部来自 writer 的 `board_write` 工具轮次，gateway 同日零「返回空内容」可证。②`llm::service::response_is_empty_failure`：只有「既无正文也无工具调用」才计失败，`llm_calls` 中 `agency_writer` 23 次 `empty content` 假失败不再拉低成功率。③`agency::tool_loop::parse_action_full` 增加第 4 层兜底：标准/数组/启发式失败后用 `extract_last_json_object` 平衡扫描最后一个合法对象，恢复 `<result>` 包裹与裸 `{` 前导造成的非法截取（真机 `key must be a string at line 3 column 1`）；垃圾输出仍报错。

> **v0.99.38**：**构建稳定性（测试时序）**——`FrontstageApp.split-auto-switch.test.tsx` 在 v0.99.25/v0.99.30/v0.99.37 的 tag 构建中三次因 CI 高负载下异步链超时失败（分章链路：重载章节列表 → 拉新章 → 取 scene；本机同文件 1.4–1.6s）。测试配置改为 `configure({ asyncUtilTimeout: 15000 })`，6 条用例统一 `{ timeout: 30000, retry: 1 }`（Vitest 4 的 options 必须作为第二个参数，旧第三参数签名已移除），显式 `waitFor` 上界 5s/10s→15s。无生产代码变更。

> **v0.99.37**：**JSON 截断重试 / 后台分析器额度 / 生产探针状态变化证据**——`llm::openai` 新增 `should_retry_truncated_json`：JSON mode 且 `finish_reason=length`、content 非空但被 `complete_truncated_json` 识别为截断 JSON 时，放大额度（×4、封顶 32768）并降 `reasoning_effort=low` 重试一次；v0.99.11 只覆盖「content 为空」，半截 JSON 会原样交给调用方（编审直连裁决解析失败、资产重建只能 salvage）。与 `should_retry_truncated_empty` 共用 `truncation_retried`，一份请求最多一次重试；完整 JSON/围栏完整 JSON/散文不重试。`agency::learning::ANALYZER_MAX_TOKENS` 1500→4800：后台学习分析器真机 reasoning 3,227–3,420 字符吃满 1500、content 空，放大到 6000 才出 YAML。`agency::training_rules::run_production_probes` 的 `plot_state_delta` 改为复用 `narrative_contract::compile::axis_keywords` 五轴证据（信息/关系/目标/风险/情绪），替换自维护的 20 个抽象词；真机 12-06 第 82/84/85/87 章事件明确却零命中（4/10 误报），纯静态描写仍判缺失。

> **v0.99.36**：**生产探针复用叙事契约钩子证据 / 工具型调用额度防空**——`agency::narrative_contract::verify` 抽出 `pub(crate) HOOK_EVIDENCE_MARKERS` 与 `tail_has_hook`（问号 + 36 个未决压力词，新增「回来」），场末契约核对与 `training_rules::run_production_probes` 的 `hook_ending` 共用同一份证据；旧生产探针只认 15 个关键词，真机 12-05 训练 10/10 章「章末无强钩」全误报，共用后真机 10 章命中 9/10。`agency::chapter_title::TITLE_MAX_OUTPUT_TOKENS` 256→2048、`agency::training_assets::SUMMARY_OUTPUT_TOKENS` 1200→4800：推理模型 CoT 与正文共享 `max_tokens`，256/1200 会被思维链吃满后白烧一轮（真机单日 20 次取名 + 4–10 次摘要），放大只是上限、模型写完即停。

> **v0.99.35**：**推理模型的 stop-空正文重试与后台摘要卫生**——`llm::openai` 新增 `should_retry_stop_empty_content`：`finish_reason=stop` + `content` 为空 + `reasoning_chars>0` 且 `max_tokens>128` 时重试一次（降 `reasoning_effort=low`），与 `should_retry_truncated_empty`（length）互补，最多两次重试；健康探测（64 tokens）不参与，避免每 10s 探测成本翻倍。`story_system::segment_summary` 的 `SegmentRefreshReport::debt_details` 改为 `Vec<(Option<i32>, String)>`：分段级失败把质量债锚定到段起始章，`ON CONFLICT(story_id, chapter_number, detail)` 每段只保留一条（部分回填书不再每章新增两行）；`refresh_summaries` 把逐段「数据不足」合并为一条 warning。`chapter_summary::CHAPTER_SUMMARY_MAX_TOKENS` 400→1024，仍留在 `UTILITY_TOKEN_BUDGET` 内（推理模型 low effort），避免 CoT 吃光预算后的白烧重试。

> **v0.99.34**：**叙述人称按原文判定（第三人称原著不再整批改写为第一人称）**——`agency::style_probe` 新增 `NarrationPov` 与 `detect_narration_pov`：先剥离对白（对白中的「我」不代表叙述人称；真机《从姑获鸟开始》第 1 章只有对白「我叫李阎」），再按逐章叙述第一人称密度投票（≥10/千字=第一人称、≤4/千字=第三人称、不足 2 票=Unknown）。`StyleProfile` 携带 `narration` / `narration_first_person_per_k` / `narration_chars`；`build_exemplar` 第三人称样本显式禁止「叙述改成第一人称『我』」；`pov_drift_issue` 在第三人称原著出现第一人称叙述时生成硬修订问题，`pov_report` 逐章输出改换人称证据。训练侧 `training_redlines` 第 2/7 条、`build_roster_block` 主角标识、`StoryBrief::render`（新增 serde 默认 `narration_pov`）、报告改进与逐章/cross-chapter 编审 prompt 全部按 POV 生成；旧报告中的「第一人称」指令在第三人称训练中被过滤。`evaluate_gate_impl` 新增 `pov_issue`：非空时即使 editor 判 pass 也强制 `RevisionRequired`（人称是结构错误，不受 v0.99.21 文风建议化影响）；生产红线同为 POV-neutral。

> **v0.99.33**：**续写训练 MCP 源的随机起点**——`task_system::continuation_training::fetch_chapters` 的 MCP 分支此前直接 `payload.start_chapter.unwrap_or(1)`，忽略 `strategy`（只有文件源调用 `pick_start`）。现在先 `resolve_mcp_book_meta`：一次 `get_book` 同时解析 `book_url` 与 `total_chapter_num`（legado 目录含「内容简介」，index 0 = 简介、index N = 第 N 章），再由 `pick_start(payload, Some(total))` 计算起点；上界优先级 `est_total_chapters`（与源总章数取小）→ 源总章数 → 配置起点，`window = upper - (context+continuation+1)` 保证不越界。`find_book_total_chapter_num` 兼容 `book`/`candidates`/直接数组；`pick_start_rolled` 为确定性内核（单测注入 roll）。真机每日 cron（random、est=0、源 1497 章）此前永远从第 1 章训练。

> **v0.99.32**：**日志上传的直连优先与系统代理兜底**——`server_client` 新增 `direct_client`（`ClientBuilder::no_proxy()`）与系统代理客户端（reqwest 默认 `auto_sys_proxy`），二者 `connect_timeout=8s` / `timeout=60s`；`upload_log_package` 按 `UPLOAD_ROUTES = [直连, 系统代理]` 尝试，纯函数 `upload_should_try_fallback` 只在传输层错误与 5xx 时换路（409 幂等重复、401/其它 4xx 是确定性结果，直接返回）；`join_failures` 保留前序路线原因、`error_chain` 拼 reqwest source chain、错误体按字符边界截断 200 字节。背景：reqwest 默认走 macOS 系统代理，系统代理节点故障时上传悬挂 50–82s（真机 12-03 两次），直连官网一直可用。

> **v0.99.31**：**Ingest 缺省字段宽容 + 工具型调用的思考强度 + 同 scene CAS 基线刷新**——`memory::ingest::ContentAnalysis.sentiment` 是结构里唯一没有 `serde(default)` 的字段，模型漏项会让整份 1.7 万字符分析按解析失败重跑（真机 12-02 两次 ~100s）；给 `SentimentAnalysis` 加 `Default`（中性/0.5/空弧线）并补 `#[serde(default)]`。`llm::service` 新增 `UTILITY_TOKEN_BUDGET=1024` / `is_utility_token_budget` / `structured_for_reasoning_effort`：输出预算 ≤1024 的标题、契约核对、提交摘要等工具型调用按结构化任务给 Reasoning 模型 `reasoning_effort=low`，避免 CoT 先烧穿 256/400 预算后靠适配器 ×4 重试兜底；创作长文（32,768）与未声明预算仍保持模型/显式 effort。`frontstage/useScenePersistence.persistSceneContent` 在 `await prev` 之后重新取基线：仅当基线仍跟踪同一 scene 时用最新指纹（本 scene 自己上一笔成功写入），否则退回入口指纹或 null；跨 scene 永不使用其他 scene 的指纹（v0.99.13 不变量）。

> **v0.99.30**：**编辑裁决裸 JSON 的收口 + 导入书分层摘要降噪**——`agency::tool_loop::action_from_value` 增加终态裁决识别：对象含 `verdict` / `dimension_scores` / `blocking_issues` 任一字段即按 `LoopAction::Final` 收下（保留 JSON 文本），交给 `coordinator::parse_editor_verdict` 宽松解析；此前 EditorAuditor 直接输出裁决对象（无 `type` 外壳）被按「missing field `type`」计连续解析失败，3 轮即熔断进散文回退（真机 2026-11-27 两次）。`story_system::segment_summary::refresh_summaries` 新增 `has_any_chapter_summary` 前置判断：全书没有任何非空逐章摘要（导入书/旧书尚未回填）时只记一条告警并跳过，不再每段 WARN + 每段写质量债（真机同一故事每次 commit 18–19 条、按章无限累积）；回填后下次 commit 自动恢复逐段判断。

> **v0.99.29**：**保活探测超时的记账**——`model_gateway::health::HealthRegistry::record_probe_timeout`：`run_keepalive_probe` 的 `tokio::time::timeout(30s, probe_model)` 外层 guard 会先于 `probe_model` 内部的 30s 超时触发，取消 future 时内部的 `apply_probe_result` 不会执行（失败计数与 `last_checked_at` 都不更新）。新增方法在取消分支补记：`consecutive_failures +1`、`last_error`、`last_checked_at=now`，状态记 `Degraded`（已 Unhealthy 保持），且不写 `last_real_activity_at`。这样 `keepalive_due` 的闲置 300s 节奏恢复生效，连续 3 次超时后交给退避重试，不再每 30s 重打慢端点。

> **v0.99.28**：**任务调度/心跳/关系图谱三处入口语义**——①`task_system::scheduler::normalize_cron_pattern`：`cron` crate 要求 6/7 字段（秒在最前），前端标准 5 字段在解析前补 `0` 秒；`parse_cron_schedule` 的错误信息继续回报用户原始表达式。此前 UI 创建的定时任务全部注册失败（任务行 `enabled=1` 但无 timer）。②`llm::service` 的生成心跳在 spawn 后先消费 `tokio::time::interval` 的立即首个 tick，再开始计时；否则每次调用都 emit `elapsed=0s` 进度并写 WARN。③`memory::ingest::normalize_relation_type`：Step2 关系类型先按分隔符拆词匹配英文枚举/同义词，再按核心后缀识别英文复合词（`PotentialEnemy`→Enemy），再按中文关键词映射（`敌对/控制`→Enemy、`同伙分账/推诿`→Ally、`同门师兄妹`→Ally），仍无法识别才降级 `RelatedTo`；Step2 prompt 改为显式枚举且禁止组合/自造。原 v0.99.25 的宽容解析只保证整段知识 JSON 不失败。

> **v0.99.27**：**任务心跳与 finish 的落库顺序**——`agency::reporter::TaskReporter` 新增 `pending_heartbeats`（`Arc<Mutex<Vec<JoinHandle<()>>>>`）：`heartbeat` 仍以 `spawn_blocking` fire-and-forget，但会登记句柄并清理已完成项；`finish` 在写完成状态前 `drain_heartbeats()`（逐个 await，每个上限 5s，超时 warn）。原因：`TaskRepository::heartbeat` 的 `UPDATE … WHERE status IN ('running','waiting')` 在完成之后到达会静默丢弃，`turn_count` 少计（v0.99.26 tag 构建 macOS `test_reporting_llm_heartbeats_and_finish` 0≠1 的真实根因）。

> **v0.99.26**：**保活探测闲置降频 + 探测提示词缓存**——`model_gateway::scheduler::run_keepalive_probe` 改用纯函数 `keepalive_due` 决定本轮是否探测：只保活 Healthy/Degraded，连续失败 ≥3 的死模型交给退避重试，闲置模型（最近 2 分钟无真实生成）5 分钟一次、活跃模型 10s 一次（真机 v0.99.25 单日 15,584 次探测 vs 45 次真实生成）。`health::HealthRecord` 新增 `last_real_activity_at`（只由 `record_success`/`record_failure`/`record_empty_content` 写入，探测与快照回填不写），`HealthRegistry::last_real_activity` 供调度器读取。`model_gateway::executor::GatewayExecutor` 新增 `ProbePromptCache`（60s TTL、`Arc` 跨 clone 共享），探测提示词解析不再每次查 SQLite/AppConfig（DB 忙时旧路径会新建连接池并打印 `[AppConfig] Loaded from SQLite`）。

> **v0.99.25**：**日志巡检修复**——`model_gateway::scheduler` 按 `ProbeResult.success` 判定探测结果（`probe_model` 对调用失败返回 `Ok(success=false)`，旧实现只判 `Err` 导致退避每次重置、死模型永久 30s 探测），新增 `next_retry_backoff` 保证失败 30→60→…→3600s、成功重置；`log_report::count_recent_errors` 增加行级时间过滤（tracing `timestamp` / 工作流 `ts` / legacy compact），只统计窗口内新 ERROR；`memory::ingest` 的 `RelationProfile.relation_type` 使用 `de_relation_type_lenient`，枚举外类型 warn 后降级 `RelatedTo`。

> **v0.99.24**：**训练报告通用规则提升层 + 生产回归探针**——新增 `agency::training_rules`：从 `scores_json`/`improvement_md` 提取 8 类通用规则（不含书名/人名/情节），`train_rule_promotions` 按 key 去重累计（V165）；`ProductionStatic` 加载 active 规则并注入 writer/修订/genesis/auto_write/gate；`run_production_probes` 在批量/单章/genesis 装配后核对文风漂移/AI 腔/主线/承接/推进/口吻/节奏/钩子，写入 `[ProductionProbes]`；旧报告升级时从最近 8 份幂等补齐。

> **v0.99.23**：**续写训练能力全量复用**——新增 `agency::production_context`：`StoryPlanInputs`/`from_story_plan` 从故事大纲 `【下一节点】`（兼容 `推进方向：`）、CHAPTER 合同 `goal/must_cover_nodes`、卷纲 `goal/climax`、Blueprint 逐章目的派生 `MainlineProjection`（`MainlineSource::StoryPlan`）；`build_static` 从前文 scene 抽 `style_probe` 语体样本/基线，无前文退到 corpus/StyleDNA，并确定性构建 `StoryBrief`（逐章事实/人物态/伏笔/白名单）。`AgencyCoordinator` 新增 `production_capabilities`/静态缓存/整批主线缓存；`write_chapter`、`write_beat_once`、`write_revision_chapter`、`generate_chapter_outline`、`revision_prose_direct`、`GateRunner`、`evaluate_gate`、genesis fastpath、`spawn_editor_qc` 全部接入；批量主线只有首章用「下一节点」，后续章用合同/卷纲 beat；生产默认直连编审 JSON；genesis 按题材推荐风格 DNA 自动绑定 `stories.style_dna_id`。生产写作红线 9 条；训练显式字段优先，不覆盖训练 LLM brief。

> **v0.99.22**：**v0.99.21 真机验证结果**——10 章训练报告 `018e787e`：加权 0.734、style 7.01、plot 7.67、voice 7.11、pacing 7.17、hooks 7.28、承接 8.9、`reference_gap` 7.07、编审 6 pass/4 revise/0 unavailable、主线探针 9/10 ✓。架构不变（v0.99.21 的创作 effort/封顶空稿重试/建议性文风门禁已验证）。仍未根治：146 小梅诊室试探替换、149 考据压缩、147 荤腔纯情化、148/152/153 格言/预告腔；下一轮按报告改进项继续。

> **v0.99.21**：**创作 effort 回滚 + 封顶空稿降 effort 重试 + 文风门禁建议化**——`default_reasoning_effort` 回到 v0.99.11 语义（结构化 low、创作保持模型/显式 effort），避免 v0.99.20 低 effort 压低 voice/style；`llm/openai.rs` 的 `should_retry_truncated_empty` 改为封顶仍允许重试（`max_tokens <= cap`），重试时 `reasoning_effort=low`（首次保留原 effort），解决 writer 32768 封顶时永不重试。`evaluate_gate_impl` 的 `style_issue`（文风/AI 腔）改为建议性：只在 editor 已判 `RevisionRequired` 且 `dimension_scores.style < 7` 时并入 issues，不再把 `Passed` 强制改修订；文风漂移仍在报告与下一轮改进中提示。

> **v0.99.20**：**推理模型创作调用默认 low**——`llm::service::default_reasoning_effort` 改为 profile 显式值优先；声明 `Reasoning` 能力的模型，无论 JSON/结构化还是创作散文调用，默认 `reasoning_effort=low`；未声明 Reasoning 的本地端点（Qwren127）仍不发未知参数。v0.99.19 真机训练 12:05–12:08 连续 5 次 writer 空 content（prompt 37,899 tokens、completion 29,773–31,978、`finish_reason=length`），writer 32768 已是上限，×4 重放无效；默认 low 给正文留额度。profile 显式 high 仍覆盖。

> **v0.99.19**：**训练二次收敛**——`narrative_contract::verify` 的 POV 核对接受第一人称：正文「我」≥3 次且未出现 POV 姓名时视为 POV 在场（第一人称续写不会写「周成」）；钩子证据词扩到关门/把门/锁/插上/威胁/刀/枪/脚步声/来人/纸条/短信/电话等动作与悬念词。`agency::style_probe::build_exemplar` 样本权重改为 1 段口语 + 2 段叙述（compact 1+1），叙述长句占多数样本位；`severe_drift_issue` 阈值收紧到句长 <0.75×基线、口语词 <0.65×基线、比喻 >3/千字且 >1.5×基线。gate `style_issue` 仍与 `mainline_missing` 同语义强制修订一次；普通续写参数仍为 None。

> **v0.99.18**：**训练「声音」修复**——`MainlineBeat` 新增 `key_turn`（真实章最大转折，必须写出机制）与 `voice_cues`（真实章关键对白，≤3 条/40 字，truth_hints 教学信号）；`render_beat_block` 把「本章关键转折」「本章关键对白语感」注入章纲 `scene_info` 与 writer task。`term_matches` 增加场景类型同义词（夜总会↔包厢/吧台/门厅/场子/会所，医院↔病房/走廊/诊室，道观↔三清殿等），避免 146 类正确章因地点名未出现被判主线缺失。`style_probe::ai_ism_issue` 单章统计「咯噔≥2、后脊梁/脊背+发麻/发凉、后槽牙、心里一紧≥2、不是…而是≥2、比喻密度>4/千字」，`AgencyCoordinator` 的 `style_issue` 在 `severe_drift_issue` 之后 `or_else(ai_ism_issue)`，训练 gate 即使 editor 放行也强制修订一次。`build_exemplar` 改为全章节按得分取最高 2 段口语 + 1 段叙述（compact 1+1），不再只看首/中/尾章。训练红线语体边界改「每章至少 3 处市井碎嘴/语气词/自嘲，比喻每章不超过 3 处，同章身体反应套语不得重复」。`narrative_contract` 的 risk 证据词扩到刀/枪/逼/命/死/追/动手/翻脸等，emotion 证据词扩到给/送/赠/护/让/面子/人情等，减少正确章被规则复检误判 revise。

> **v0.99.17**：**训练文风硬核对**——`agency::style_probe::build_exemplar` 在口语样本外新增「叙述样本」：按段落统计平均句长，优先选不低于原文基线、对白占比 <25% 的段落（首/中/尾章各一段；full 最多 4 段/1800 字，compact 2 段/900 字），提示词明确要求口语与叙述两类都模仿。新增 `severe_drift_issue(baseline, draft)`：句长 <0.65×基线且口语词 <0.6×基线（或对白低 20pt、比喻密度 >2.5×基线）时生成带具体指标的问题。`AgencyCoordinator` 新增 `style_baseline: Option<Arc<StyleProfile>>` 与 `with_style_baseline`；`evaluate_gate_impl` 新增 `style_issue` 参数，训练中即使 editor 判 pass 也强制 `RevisionRequired` 一次（editor 已判 revise 时并入 issues），与 `mainline_missing` 同语义；`revision_prose_direct` 已带原文语体样本，修订有可模仿的长句/口语目标。普通续写 `style_baseline`/`style_issue` 均为 None，writer/gate 提示词逐字不变。

> **v0.99.16**：**日志巡检三处收口**——①`HealthRegistry::record_prompt_limit_failure` 的参数改为客户端估算 `prompt_tokens_est`（`prompt_chars/2`），GPU OOM 学习与候选容量闸门同单位；`executor::estimate_prompt_tokens` 把 `system_prompt` 计入估算，`resolve_role_model`/候选打分/候选循环共用。旧实现存服务端 tokenizer 计数（中文约 0.71 token/字），学到的上限比闸门估算高约 40%，容量路由不触发（11-24 连续 8 次 Qwren OOM）。②`task_system::continuation_training::suspect_new_terms` 增加首字介词/动词/数词过滤、时间词停用、称谓后缀与器物收尾，记忆探针不再把跨词短语当新专名。③`tracing::sweep_interrupted_traces` 在 `TraceStore::new`（State 就绪前、窗口创建前）同步清理 mtime 超 30 分钟仍 `running` 的 trace：`close_open_steps("failed")` + `finish("failed", 中断原因)`，读写/解析失败跳过，多实例阈值防误伤。
>
> **v0.99.15**：**续写训练原著主线投影 + 原文语体样本常驻**——新增 `agency::mainline`：truth_hints 模式用 `training_assets::summarize_chapters` 对本轮真实后续章逐章摘要（小 prompt/并发 3/V163 缓存），生成 `MainlineProjection`（`MainlineBeat {chapter_number, title, goal, cast, location, key_terms, must_terms}`）；`apply_mainline_projection` 删除沙盒故事大纲旧 `【下一节点】` 并追加逐章主线块，`continue_assets::condense_story_outline_impl` 把 `【原著主线投影】` 排在 core 之后、转折点之前（避免 1200 字上限先截掉主线）。coordinator 新增 `with_mainline_projection`/`with_style_exemplar`：`generate_chapter_outline` 的 `scene_info` 注入「本章原著主线任务」，writer task 首段与资产区同步注入，`SceneBeatCard::align_to_mainline` 覆盖 cast/conflict parties/location/next_node；`evaluate_gate_impl` 新增 `mainline_block`/`mainline_missing`/`style_reference` 参数，gate 把编辑核对块并入参照资产，`mainline_missing` 非空时即使 editor 判 pass 也强制 `RevisionRequired` 一次（editor 已判 revise 时并入 issues）。新增 `agency::style_probe`：`build_exemplar` 从上下文章抽首/中/尾三段（对白密集/第一人称碎嘴/口语词优先；compact 2 段/900 字）+ 量化基线（句长/对白/第一人称/口语词/比喻/短句占比），每章注入 writer/修订 prompt；`drift_report`/`ai_ism_report` 输出报告探针；`TrainingStage::Mainline`（37%，逐章 36–39）承载摘要进度；批量 `premise` 在 count>1 时改为「续写《标题》」，避免 editor 直连 JSON 在「第144章起 vs 草稿第152章」之间纠结。

> **v0.99.14**：**续写训练沙盒章号沿用原书**——训练沙盒的 `scenes.sequence_number` / `chapters.chapter_number` 直接使用原书真实章号（如 134–143），不再从 1 连续编号；`ContinuationTrainingExecutor::sandbox_continuation_start` 取真实后续基准首章作为续写起点（143 章后起续写 → 第 144 章，缺基准退化为上下文末章 +1）。训练指令、`build_report` 区间、编审总评的沙盒章号均由真实章号派生；旧实现 `context_n + 1 + i` 会把 10 章上下文后的续写首章写成第 11 章，与原文第 144 章对比错位。

> **v0.99.13**：**幕前 CAS 基线 scene 绑定 + 更新检查多源裁决**——`useScenePersistence` 的 CAS 基线由裸正文改为 `SceneBaseline{sceneId, content}`：`persistSceneContent` 在保存入口同步捕获本 scene 基线（旧实现在 `await prev` 之后才读共享 ref，切章已把 ref 换成新章 DB 正文，上一章在途保存拿新章指纹校验旧 scene → 后端判 `scene_conflict`、前端误报「另一窗口更新」并停止重试，真机 10/10 次冲突均在切章后 10–50ms）；跨 scene 保存不发送 `expected_content_hash`（null），成功回写只在本 scene 仍被跟踪时进行，避免在途保存覆盖新章基线；视觉空稿（`<p></p>`/`<p><br></p>`/`<p>&nbsp;</p>`）跳过写库（后端 v0.93.16 忽略正文但仍返回命中 1 行，旧实现会把基线写成空稿导致之后永久冲突）。`updater::decide_update_check` 取代 `conclude_update_checks`：至少一个源明确返回「无更新」即判已是最新并附 `CheckUpdateResult.warning`（可选、缺省不序列化，前端只记 warn 日志），所有源都失败才整体报错；`install_update` 无可用更新时返回 `No update available`。

> **v0.99.12**：**续写训练闭环收尾**——`logging::cleanup_old_logs` 修正保留条件反转（旧代码把 `mtime < cutoff` 当作「未过期」继续保留，启动时反而删掉当日 tracing）；`agency::story_brief` 新增 `protagonist` 字段、`detect_protagonist_name`（只认 `我叫X/我姓X/以X身份/X这个身份/X自报/自称X`，不足以判定时不标注）与 `canonicalize_protagonist`（把「我/主角/主人公/本人/阴脉先生」并入权威姓名、合并人物态、cast 去重）；训练 roster 按识别结果标注主角而非假定角色表第一项。`agency::coordinator::handle_gate` 的修订完成判定改为「拿到与首稿不同、≥300 字、非工具 JSON 的新稿」；训练批量（`direct_gate_json`）跳过 ReAct tool_loop，以 `build_direct_revision_task`（完整正文+逐条问题）直出修订稿并写回本章 key，再走第二轮 gate，熔断/失败才保留首稿。`continuation_training::suspect_new_terms` 采用长串优先的重叠窗口收敛，并过滤称谓后缀与器物收尾字。红线新增主角身份/配角互动/禁用「不是…而是…」排比与比喻堆叠。

> **v0.99.11**：**模型调度止血**——`llm::openai` 现在解析 `finish_reason`/`usage.completion_tokens`/`completion_tokens_details.reasoning_tokens`；当响应 `content` 为空、无 tool_calls、`finish_reason=length` 且 reasoning 非空时，把 `max_tokens` ×4（封顶 32768）重试一次，解决 writer 申请 8192 被 CoT 吃满后返回空正文。`agency/roles` 的 `LeadWriter`/`Writer` 输出上限同步提升到 `CREATIVE_MAX_OUTPUT_TOKENS=32768`（只是上限），首章、散文回退、修订直出与节拍重试的创作调用同用该常量，避免每章先撞额度再重试。`GenerateRequest` 新增 `reasoning_effort` 并序列化到 OpenAI 同步/流式请求体；`LlmService::default_reasoning_effort` 的优先级为 profile 显式值 > JSON/结构化任务对 `Reasoning` 能力模型默认 `low` > 不发送（未声明 reasoning 的本地端点不接收未知参数）。网关新增 `filter_cooled_candidates_or_restore`：全部候选处于空正文冷却期时恢复原候选兜底，不再直接返回「所有候选模型都因连续空正文进入冷却」。`model_gateway` 的 keepalive 超时 5s→30s（`MissedTickBehavior::Delay` 防堆积）、pre-call 探测 5s/4 tokens→30s/64 tokens；空正文 WARN 60s 全局节流，避免 10 秒一次的探测刷屏埋掉真实生成失败。

> **v0.99.10**：**报告口径与并发写锁收尾**——`render_gate_line` 仅在 `degraded > 0` 时追加「编辑审计未完成，已放行保产出」，修复真机「0 章质检降级（…）」自相矛盾。`agency::chapter_title::apply_title` 的事务从 Deferred 改为 `TransactionBehavior::Immediate`：先 `SELECT title` 再 `UPDATE` 的 Deferred 事务在其它连接提交写入后会以 `SQLITE_BUSY_SNAPSHOT` 升级失败，该错误不调用 busy handler（`PRAGMA busy_timeout=5000` 不生效），真机训练并发落库时章节标题写回被丢弃；Immediate 先取写锁，由 busy_timeout 正常排队。`continuation_training::suspect_new_terms` 增加三类噪声过滤：白名单长词按子串排除（宏达投资 → 宏达投/达投资）、重叠窗口只保留更长串（深蓝夹克 → 深蓝夹/蓝夹克）、方位字收尾（上下里外边前后）与「是/有/像/声/缕」等虚词字符窗口（条案上/像是有/缕青烟）直接丢弃。

> **v0.99.9**：**编审裁决与训练报告健壮性**——`EditorVerdict` 的三个字段改为宽容反序列化：`suggestions` 接受字符串/对象/单值（对象按 issue→suggestion→text→fix→impact 取首个非空字段），`score` 接受数字或数字字符串，`dimension_scores` 忽略 null/非数字项。此前模型把 `suggestions` 写成 `[{issue,evidence,impact}]` 时 serde 整份裁决失败，直连 JSON 判定解析失败后回退 tool_loop，最终质检降级。训练报告新增 `is_corrective_dimension`：`reference_gap`（原书差距，诊断维度）只保留在五维均值行，不进入短板、确定性跨章阈值句与下一轮修正指令。记忆探针（`memory_probes_line`）线索标签改用 12 字描述而非内部 ID；`suspect_new_terms` 过滤含代词/虚词的跨词窗口并新增普通名词子串停用词，收敛「你脸上/把钥匙/周成把/老头儿」类误报。

> **v0.99.8**：**章节标题统一**——新增 `utils::chapter_title` 纯函数：中文数字转换（1..99,999,999）、`第N章` 前缀解析（阿拉伯/中文/空格/`第12章修订`）、`format_chapter_title`、`source_chapter_title`、`normalize_existing_chapter_title`。`agency::graders::parse_chapter_number`、`db::chapter_split::canonical/is_generic`、训练 `seed_scenes`、自动取名 `apply_title`、幕前 `displayChapterTitle` 全部走同一规则，输出「第二章 铜钱与脚印」。V164 迁移归一旧库 chapters/scenes.title：占位标题优先从正文首行恢复原书标题，裸标题补章号；训练沙盒上下文「第 134 章」保留源章号。

> **v0.99.7**：**续写训练质检/门禁/进度/资产收口**——训练 coordinator 新增 `with_direct_gate_json(true)`，批量 `GateRunner` 把 `prefer_direct_json` 传给 `evaluate_gate_impl`：优先 `editor_verdict_direct_json`（参照资产内嵌 + JSON mode + reasoning JSON 提取 + 2 次重试），成功跳过 ReAct tool_loop，失败回退旧路径。`persist_gate_row` 统一 Passed/RevisionRequired/Failed 三类落 `editor_gate_records`（旧失败分支提前 return 导致 9/10 章无记录）。`batch_deadline_seconds` 改为 600s/章 + 600s、上限 4h。`AgencyContinueResult.chapter_chars` 承载实际装配字数，批量进度 sink 不再读恒空的 `increment`。资产聚合缺 world/characters 时，`deterministic_world_from_brief`/`deterministic_characters_from_cast` 用逐章事实与 grounded cast 兜底；确定性摘要裁掉首行章名。编审第三次改 2500 字短采样 + `CreativeWriting` 路由。

> **v0.99.6**：**批量 trace 终态收尾**——v0.96.1 的 `RunTraceGuard::finish` 只接在创世/续写/单角色入口；`run_continue_batch_body`（批量续写/导演分批/续写训练共用）启动 trace 后从未收尾，11-17/18 的 250/530 步训练 trace 在结束 1 天后仍为 `running`。批量路径在 `run_batch_inner` 返回后调用 `batch_trace_terminal_status`（纯函数）→ `guard.finish`，写 completed / failed / cancelled，与 `agency_runs` 终态同源；单测锁定三态。

> **v0.99.5**：**数据洞察统计链路修复**——`LlmCallRepository::get_stats`/`get_usage_by_purpose` 不再查询 `llm_calls.cost`（V062/V089 建表从未包含该列，真机必报 `no such column: cost`），只聚合 `COUNT`/`SUM(total_tokens)`，IPC 层 `total_cost` 保留恒 0；`get_llm_call_stats('global')` 与 `get_llm_usage_by_role` 对齐为跨故事汇总（`None` 过滤）。新增 `commands::anti_ai::get_feature_usage_stats` 命令并注册到 `generate_handler!`（`days` 默认 30、限幅 1–365），修复前端 `loggedInvoke` 的 `Command not found`；IPC 注册表契约测试同步覆盖。

> **v0.99.4**：**官网 Release 保留策略 5→3**——`upload-releases-ftp.mjs` 默认 `RELEASE_RETENTION_COUNT` 改为 3（每版约 660MB，5 版约 3.3GB 触发 552 Disk full）；`cleanup-releases.yml` keep 默认 3；上传前 cleanup + `--cleanup-only` 应急入口保留。v0.99.2 上传失败在 macOS `.app.tar.gz.sig`；Cleanup keep=3 释放空间后重跑上传。

> **v0.99.3**：**训练 compact/blind/probes + brief 预览 + 模型 GPU 诊断**——`ContinueAssetsInput.compact`（预算 6000/brief 2200/ledger 600/progress 900）与 coordinator `with_compact_prompt`；TrainingPayload `prompt_mode`/`feedback_mode=blind`（训练页勾选）；`summarize_chapters` 接收 AssetProgress，训练任务逐章写 assets progress/log/heartbeat；`memory_probes_line`（人物留存/线索未推进/地点跳切/疑似新专名）进报告；V163 摘要缓存 30 天 TTL；`training_get_story_brief` IPC + TrainingLab 报告详情《前情提要》预览；`ModelHealthReport.prompt_limit_tokens` 模型页显示 GPU 实测 prompt 上限。

> **v0.99.2**：**训练资产两阶段 + 网关容量路由 + 进度/评分口径**——资产重建从「单次 26k prompt + 8192 tokens 全资产 JSON」改为 `summarize_chapters`（逐章小 prompt，JSON mode 1200 tokens，并发 3，V163 `continuation_training_chapter_briefs` 缓存）→ `aggregate_brief`（只喂结构化摘要，≤12k chars）；聚合失败确定性拼装，逐章 `key_terms`/cast 兜底 brief。`llm/openai.rs` JSON mode 从 reasoning 提取/补全截断 JSON（取最长合法对象）；空 content 的 HTTP 200 不再记 success。Gateway 从 GPU OOM 解析 `Prompt(N tokens) requires ~XMB ... only ~YMB` 学习 `prompt_limit_tokens≈N*Y/X`，`resolve_role_model`/候选打分/候选循环按 prompt 大小跳过本地小模型。`deterministic_chapter_summaries` 改事件句抽取（首句 + 中段冲突/引号/专名句 + 尾句），`progress_lines` 复用；`run_continue_batch` 加 per-chapter progress sink，训练任务每章写 progress/log/heartbeat；judge `continuity` 只对上一沙盒章，新增 `reference_gap`（原书差距诊断）并分列报告；payload `feedback_mode=blind` 过滤真实后续节点。

> **v0.99.1**：**续写长程记忆层**——新增 `agency/story_brief.rs`（`StoryBrief`：逐章事实/未结线索/人物当前态/设定白名单）与 V162 `story_briefs`。训练资产重建落库时同时写 `scenes.outline_content` 与 brief；模型漏返回时用原文首尾窗口确定性兜底；训练续写前 `ensure_story_brief` + `ensure_deterministic_outline`（替换被「下一拍规划」污染的伪大纲）。`render_continue_assets` 把前情提要放 protected 稳定区最前（红线后、大纲前），有 brief/账本时资产预算 6000→9000；`progress_lines_from_parts` 改为全量逐章梗概（最近 12 章/1600 字）+ outcomes 补充，不再 `take(3)` 或整体替换上下文；`generate_chapter_outline` 单独注入 brief + 上一章结尾；`run_batch_inner` 维护本批滚动账本（gate∥writer 并发时在途 n-1 先入账）；编审参照资产同样注入前情提要；训练 coordinator `with_assets_seeded(true)` 跳过 `ensure_assets`；通用 `ensure_story_outline` 改逐章摘要归纳并拒绝执行规划。

> **v0.99.0**：**并行批量草稿归属单一化 + 训练写作红线**——`run_batch_inner` 的 gate(n)∥writer(n+1) 并发下，黑板最新草稿通常是下一章；`handle_gate` 修订熔断后按任意 key 兜底、`revision_draft_with_fallback` 第 2 层任意 key 兜底都会把 n+1 正文装进 n 章（真机 13/14、16/17、19/20 字节相同，draft11/15/18 未装配）。新增 `draft_chapter_number`（严格解析 `第N章`/`第N章修订`，禁止前缀误匹配）与 `latest_draft_for_chapter`（仅 `item_type=chapter` + 同章号），两处兜底统一改用；`assemble_next_chapter` 落库前经 `TextUtils::strip_leading_chapter_heading` 裁掉正文首行章名。训练侧新增 `TRAINING_REDLINES`（设定/语体/推进/承接/设定白名单，前部注入章纲规划可见 + 锚点后压轴提醒）；资产重建 JSON 字段顺序把 `story_outline`/`chapter_outlines` 前置，缺失逐章梗概时用原文首尾窗口确定性兜底；训练读取 scene 后 `duplicates_previous_chapter` 拦截整章复制/开头 120 字复述，判分前转「不可用」并在编审行写明；`render_gate_line` 每章单归类并显式「判修订未完成」计数。
>
> **v0.98.9**：**任务进度/日志单一刷新源**——任务列表 `useTasks` 每 5 秒轮询，`useTaskLogs` 只在 `task-status-changed`（完成/失败/取消）时失效；运行中的 `task-progress` 没有任何全局消费者，导致展开的日志面板停在展开时刻的进度（头部 40% / 日志 5%）。新增 `hooks/useTaskProgressSync.ts` 在 App 顶层订阅 `task-progress`，每个事件同时失效 `['tasks']` 与该任务的 `['task_logs', task_id]`；后端 `TaskExecutionContext::update_progress` 本就以同一个 `now` 写 `tasks.progress`、`last_heartbeat_at` 与 `task_logs`（v0.93.14），两份查询刷新后展示同批数据。

> **v0.98.8**：**日志自动上传提议链路根修**——诊断日志的实际布局是 `app_data/logs/`（`tracing_appender::rolling::daily` 生成 `storymoss.YYYY-MM-DD`，生产为 JSON `"level":"ERROR"`；`workflow_logger` 写 `logs/creative_workflow.log`），但 `maybe_propose_log_upload` 过去把 `app_data` 根目录传给 `count_recent_errors`、按 legacy `storymoss.log` 前缀与纯文本 ` ERROR ` 匹配，三处叠加使错误计数恒为 0，授权弹窗永不出现。新增 `log_scan_dir(app_dir) -> app_data/logs` 作为唯一扫描目录契约；`count_recent_errors` 识别 `storymoss.*`（daily rolling + legacy `storymoss.log*`），按 `"level":"ERROR"` 或 ` ERROR ` 计数（兼容生产 JSON / 开发 compact），`storymoss-startup-trace.log` 与 `traces/` 子目录不计入。

> **v0.98.7**：**续写训练质量闭环修复**——`run_batch_inner` 在 gate(n-1)∥writer(n) 并发时把在途上一章 `PriorChapterContext`（正文+章纲）显式传入 `write_chapter` 与 `generate_chapter_outline`，修复 DB latest=n-2 的承接断裂；`roles.rs` 编辑审计 max_turns 6→8、max_output_tokens 2048→4096，`evaluate_gate_impl` 内嵌资产/草稿并直裁 final JSON，`parse_editor_verdict` 支持截断修复；批量 run deadline 按章数放大。`continue_assets::render_continue_assets` 新增 StyleDNA/style_slice 稳定前缀块。训练沙盒 `with_asset_ingest_enabled(false)` 阻断生成正文反灌 character/story_outline；`build_roster_block` + 上下文接地过滤上一轮建议，`extract_truth_beats` 从编审 comments 提取真实后续节点；编审/总评走 JSON mode + `complete_truncated_json`。报告区分 gate 降级/编审判裁并修复重复承接列。

> **v0.98.6**：**docs-guard 重跑比较修复**——`.github/workflows/build.yml` 的 `PREV` 只选稳定 tag（`^vX.Y.Z$`），排除 `vX.Y.Z-nightly`；nightly 与稳定 tag 指向同一 commit 时不会再产生空 diff 误判「8 份文档未更新」。Apple Developer Program 协议续签后恢复 macOS 签名/公证与官网同步。

> **v0.98.5**：**训练源章节缓存**——V161 新增 `continuation_training_chapter_cache`（`server_id + book_ref + chapter_index` 唯一，含 content/char_count/fetched_at）。`ContinuationTrainingExecutor::fetch_chapters` 的 MCP 分支先查缓存，命中跳过 MCP 调用，未命中取章后回写；日志记录命中/新读计数。**配套栗子读书 v0.14.26**：`MCPHTTPServer.configure` 在 accept 后清除客户端 socket 继承的 `O_NONBLOCK`（监听 socket 设置了该标志），header/body 分次到达不再立即 `EAGAIN` 误判「请求不完整」，读超时由 `SO_RCVTIMEO`（180s）承担。

> **v0.98.4**：**Legado 回环 HTTP「请求不完整」重试**——`HttpTransport::send_raw_http` 把 400/-32600「请求不完整」判定为 JSON-RPC 尚未解析、工具未执行（`is_request_not_executed_error`），对 `tools/call` 也安全重发一次，避免 connect 与 write 之间 ≥1ms 调度延迟触发 Legado 的极短读超时；`McpClient::call_tool` 把同类 400 纳入只读工具瞬时故障分类并保留 150/400ms 退避重试，写/隐私工具仍不重发。

> **v0.98.3**：**推理模型结构化输出的 JSON 容错**——`utils/json.rs` 新增 `extract_last_json_object`（从 `reasoning_content` 取最后一个完整 JSON）与 `complete_truncated_json`（补全未闭合括号/截断键名）。OpenAI 适配器仅在请求带 JSON mode 时启用 CoT JSON 提取，普通创作路径保持 v0.30.45「不转发思维链」。`StyleAnalyzer::analyze_with_llm` 改 JSON mode + 4096→8192 两次尝试，两次均不完整时采用补全后的部分字段；`training_assets::parse_bundle` 支持截断修复并拒绝空 bundle。

> **v0.98.2**：**agency run 级 token 硬熔断暂停**——`run_continue_batch_body` 此前整批只创建一个 `AgencyBudget(300_000)`，writer/gate/修订/装配共用；10 章批量训练累计 314,545 时在编审阶段报「运行 token 预算耗尽」并判死整批。现 `AgencyBudget::check()` 恒放行，`BudgetedLlm` 仍逐次 `record_usage`，`tokens_used()` 继续供 run 检查点与成本观测；恢复限制只需在 `check()` 内比较 `token_budget`，所有调用方不变。

> **v0.98.1**：**本地书籍训练源取章边界修复**——`fetch_chapters` 的 `file` 分支把 1-based `start_chapter` 直接当 0-based 切片索引（`parsed.chapters[start..end]`），跳过指定章并整体错一位；新增 `ContinuationTrainingExecutor::file_slice_bounds(start, total_want, total)` 做 `start-1` 转换与边界收敛，越界给可操作错误，章号标签改 `start + i`。MCP 源与默认第 1 章起不受影响。

> **v0.98.0**：**续写训练多章化 + 编审 Agent 全面对比**——`TrainingPayload.chapter_count`（上下文，默认 10）+ `continuation_chapters`（续写章数，默认 10）；`ContinuationTrainingExecutor::execute` 取「上下文 N + 原书真实基准 M」两段切片，沙盒灌 N 章后一次批量续写 M 章（同 `run_continue_batch_with_cancel` gate/装配管线）。`review_chapter` 对每对续写/真实章调用编审 Agent（`agency_editor_auditor_system` via PromptRegistry，支持用户覆盖），输出五维 + continuity + verdict；`review_synthesis` 做跨章总评；`build_report` 确定性排版《续写质量分析报告》。`load_training_feedback` 读同书同区间上一轮报告维度均分，`correction_block` 把低分维度落成本轮硬性修正（承接锚点 900→1400 字、强制风格锚点等），`improvement_md` 下一轮自动注入。V160 扩报告表 `continuation_chapters`/`truth_chapters_json`/`chapter_reviews_json`。

> **v0.97.0**：**Gate 单一权威 + 导航单一 registry**——V159 为 `editor_gate_records` 加 `run_id`；`persist_gate_record` 在 `evaluate_gate_impl` 内 await 落库；`apply_gate_records_to_run` 读取 run+chapter 最新裁决回填 `agency_runs.result_json`（batch 逐章；QC 先于/晚于 finish 均幂等）。前端 `navigation/views.ts` 统一 NAV_GROUPS/label/icon/impact/fullHeight，FULL_HEIGHT 从分组派生；`navigation/viewComponents.tsx` 用 `Record<ViewType, ComponentType>` 穷举页面映射；App 删除 renderView switch，Sidebar 迁出 NAV 并兼容导出。

> **v0.96.1**：**观测收尾**——`agency/coordinator.rs` 的 `RunTraceGuard` 携带 TraceStore 句柄并新增 `finish(status, error)`：genesis/continue 在结果后按「Ok→completed / Err+cancel→cancelled / Err→failed」调 `finish_trace`，role 任务按 completed/failed 收尾（此前 guard 只在 drop 摘注册，trace 永久停在 running）。`scene_commands::map_scene_update_error` 把仓储 `QueryReturnedNoRows`（id 既非 scene 也非 chapter，防丢稿拒绝）映射为可操作 validation 文案，其余错误保持 `AppError::from`。
>
> **v0.96.0**：**未尽状态机债务收口**——`LeaseGuard` 后台续期（ttl/3）+ Drop 释放，`LeaseManager::acquire` 前置全局过期回收；agency 子任务依赖等待落 `waiting`，dispatch 前 `reap_stale(600)`；V158 迁移清理历史未知状态并为 tasks/agency_runs/agency_agent_tasks/agency_chat_messages/agency_director_actions/editor_gate_records 建 INSERT/UPDATE 触发器；`update_scene` 新增 `expected_content_hash`（FNV-1a 64 UTF-8，Rust/TS 同构）做正文 CAS；Request/Smart 共享入口 ref 锁并在生成开始后释放；`TrainingStage` 8 阶段枚举；删除 auth/oauth/session；`WindowVisibility{Visible,Hidden,Closed}` + toggle 锁；`AutomationLifecycle` AtomicU8 + processor_started；Falling 叙事阶段可达；前端 `navigation/views.ts` 单源布局。

> **v0.95.0**：**隐式状态机治理**——新增 `src-tauri/src/lifecycle/`：`EntityKind`/`LifecycleState`/`LifecycleEvent` 单一转移表、终态集合、RAII `CancelHub/CancelScope`；任务进度/完成/失败只允许 running 来源写入，取消后迟到结果不复活终态；agency `finish_run` 返回写入行数，完成事件只在真实写入后发送；导演取消同时落 DB；聊天占位成功回填 done；审批动作复用同一行。前端 `state/generation.ts` 唯一解析 generation-status（后端 phase 改 snake_case + label），`backendActivityStore` 单一优先级表并读当前 store；FrontstageApp 章节选择 epoch、幽灵 Esc/Tab、保存态、切书失败恢复。审计文档 `docs/plans/2026-11-10-implicit-state-machine-audit.md`。

> **v0.94.0**：**续写训练资产重建 + 编审/对比闭环**——新增 `agency/training_assets.rs`：`ContinuationTrainingExecutor` 在续写前从上下文章（不含末位真实基准章）调用资产分析 LLM，重建 `world_buildings`（concept/history/rules）、`story_outlines`（核心冲突/转折点/下一节点）、`characters`（含情感四字段）、`character_relationships` 与 `scenes.outline_content` 逐章梗概；复用 `CharacterRepository`/`WorldBuildingRepository`/`StoryOutlineRepository`/`SceneRepository`/`materialize::upsert_seed_relationship`，未接地人名跳过，JSON 失败复用 `asset_refresh::parse_refresh_payload` salvage。资产就绪后仍走 `run_continue_batch_with_cancel`（writer→gate/revision→assembly）；`compare_and_report`/`judge_prompt` 新增上一章结尾衔接基准，报告固定记录「资产重建→编审→对比」三段流程。

> **v0.93.16**：**续写训练连贯性与空稿守卫**——`task_system/continuation_training.rs` 新增 `context_chapters`/`build_continuity_anchor`：文风锚点与承接锚点只取上下文章，末位真实基准章禁止泄漏；训练指令注入上一章结尾原文 900 字（同地点/同批人物/同时代承接、未完结事件先落地、禁新主角/新委托/新场景），`inject_director_directive` 上限 1200→4096；`load_prior_insights` 按承接区间过滤跨区间建议；`agency/coordinator.rs` 的 batch/revision writer prompt 追加「资产缺失兜底」硬规则，`writer_prose_fallback` 在有前文时改用 `assemble_continue_prose_fallback`（带【前文】的续写 prompt，不再复用创世开篇）；`validate_generated_prose` 拒绝 `<p></p>`/空白、<300 字与拒绝话术，判分输入统一 `content_to_plain_text`；`SceneRepository::update_in_tx` 把视觉空 HTML 视为 None，幕前切书空文档不再覆盖已有正文。

> **v0.93.15**：**续写训练网络韧性 + 判官评分闸门**——`mcp/client.rs::McpClient::call_tool` 对 Read/Network 权限工具在 `TransportError`（ECONNRESET/拒绝/断开）或 `Timeout` 时重试两次（150/400ms），Write/Private 绝不重发；`task_system/continuation_training.rs::compare_and_report` 以 `parse_judge_report` 校验五维数值（数字/数字字符串/`7/10`），判官缺失评分时重试一次，仍不可用则降级落 `{"scores":null,"overall":null,"judge_error":...}` 报告（趋势跳过、不落假 0.00）；overall 缺失按五维均值折算；报告标清沙盒/真实章号对应，闭环提示词修正「上一1轮」文案。

> **v0.93.14**：**任务时间口径统一**——`TaskRepository::record_progress` 用同一个 `now` 同时写 `tasks.progress/updated_at/last_heartbeat_at` 与 `task_logs.created_at`（进度日志同条落库）；`TaskProgressEvent`/`TaskStatusChangedEvent` 增 `timestamp`；前端 `utils/datetime.ts` 统一本地时间格式化（SQLite 本地串归一、UTC ISO 经 Date 转本地），Tasks/TrainingLab/AgencyLearning/AgencyEval/Maintenance 全部改用，禁止 raw slice。

> **v0.93.13**：**CI 外部工具预热**——Ubuntu tauri-build 在打包前用 curl（`--retry 5` × 5 轮）预热 `~/.cache/tauri`：`AppRun-x86_64`、`linuxdeploy-x86_64.AppImage`、gtk/gstreamer 插件脚本（770 权限）；`tauri-bundler` 命中缓存后跳过 GitHub Releases 下载，504 抖动不再让 AppImage 打包失败。

> **v0.93.12**：**修订熔断兜底 + 任务状态链路**——`agency/coordinator.rs::handle_gate` 在修订轮调用失败/熔断时保留首轮草稿并采用首道 gate 裁决继续装配（黑板有新稿优先采用；取稿失败回退原稿），不再整轮失败；`domain/style.rs::SyntaxProfile.avg_sentence_length` 宽容反序列化（小数四舍五入/数字字符串/负数回退 0）；前端 `App` 顶层监听 `task-created`/`task-status-changed` → `utils/taskToast` 弹带「查看任务」的 toast → `appStore.pendingTaskFocusId` → Tasks 页展开/高亮/滚动到目标行；TrainingLab 新增常驻训练状态横幅（`training-status-card`）与失败就地重试。

> **v0.93.11**：**CI 外部依赖韧性**——`rust-check` 与 `tauri-build` 的 protoc 安装（`arduino/setup-protoc@v3`）外层补两次重试：首步 `continue-on-error`、按 `outcome == 'failure'` 触发 retry 1/2，末尾 `protoc --version` 兜底验证；GitHub Release 504 不再一次抖动就让 tag 构建红。

> **v0.93.10**：**发布门禁链路**——`docs-guard` 在 tag 推送时校验 tag 版本与 `Cargo.toml`/`tauri.conf.json`/`package.json`/`landing FALLBACK_VERSION` 一致，并校验 8 份必需文档相对上一 tag 有更新；`tauri-build` 的 `needs` 加入 docs-guard（非 tag skipped 放行），`upload-to-website`/`verify-updater-manifest` 仅在 docs-guard success 时执行，门禁失败不再产出/发布安装包。

> **v0.93.9**：**幕后侧栏 IA 调整**——`NAV_GROUPS` 五组扩为六组（创作/任务/故事资产/运维/分析/系统），「任务」提升为一级组并收纳全部任务/拆书/指导书提炼/续写训练；新增 `ViewType='guidebook-distillation'`，`App.renderView` 渲染 `<BookDeconstruction initialTab="guidebooks" />`，拆书页内页签切换同步 `appStore.currentView`，侧栏高亮与页签状态双向一致。

> **v0.93.7**：**StyleDNA 宽容解析**——`domain/style.rs` 的 `StyleDNA` 与七个子 profile 加容器级 `#[serde(default)]`：LLM 返回缺字段/缺整块 profile 回退默认而非整份解析报废（真机根因：缺 `temporal_quality` → `missing field` → 风格 DNA 静默失效）；训练「立即跑」按书名+调度类型双向复用任务行。

> **v0.93.5**：**续写承接与风格锚点**——`coordinator.rs::CONTINUITY_HARD_RULE` 注入三处续写 writer 指令（紧接【前文】末尾现场/未完结事件先落地/禁止跳切）；`continuation_training.rs::build_style_anchor` 在风格 DNA 失败时取真实章节末尾节选做 few-shot 锚点；src-server 日志上传限流 SQL `COALESCE(...) AS "n: i64"` 修 sqlx 可空推断（本地无 PG 编译不到，CI Docker 暴露）。

> **v0.93.4**：**agency 可观测与修订兜底 + 日志上传免登录**——agency 失败链（run 终态/对话派发/导演回合）补 `log::error`、派发动作补 `log::info`；`write_revision_chapter` 新增 `revision_draft_with_fallback` 三层兜底（精确 key → 任意 key → `revision_prose_fallback` prose 直出）；`AppError::LlmRequestFailed`（severity Retry）替代网络发送失败的 Internal 包装，网关 per-candidate 退避得以生效；`upload_log_report`/`/api/logs/upload` 双端免登录（`Option<AuthClaims>` + 全局限流）；新增日志自动授权上传（后台 24h 检查新 ERROR → `log-upload-requested` 事件 → 幕后 confirmDialog 同意才传）。

> **v0.93.3**：**导出格式修复与切书加固**——`export` 模块新增 `content.rs` 作为唯一正文清洗入口（tiptap HTML 块级切段、行内剥壳、实体解码、markdown 围栏清理），MD/HTML/TXT/EPUB/PDF/模板上下文统一走规范化段落；PDF 改为内嵌 Noto Serif SC（`src-tauri/assets/fonts/`，printpdf `font_subsetting` 子集化）并按显示宽度折行；EPUB 样式对齐幕前 `.ProseMirror` 阅读排版。幕后切书：flush 旧章保存 5s 超时、失败降级继续、`selectStory` 返回落地结果（未落地同 seq 重试一次）、`selectChapter` 懒加载两跳皆败按空正文应用元数据。上一版（v0.93.2）：`task_system::executor::spawn_cancel_monitor` 统一取消监听（修协程泄漏）、执行锁全路径互斥、训练「立即跑」upsert+trigger。

> **v0.93.1**：CI 稳定性补丁——`FrontstageApp.split-auto-switch.test.tsx` 分章用例显式 20s 测试超时（内部 waitFor 上界 10s，Vitest 默认 5s 在 CI 负载下提前超时）；功能架构同 v0.93.0。
>
> **v0.93.0**：**MCP 自动连接与工具目录**——`commands/mcp.rs` 新增 `McpConnectionStatus` 与 `ensure_saved_server_connections`：启动/页面挂载自动连接 enabled 保存服务器（HTTP/stdio），单台失败隔离，重连前释放旧 transport；IPC `mcp_ensure_connections`。前端 MCP 页改为状态 + 工具目录，配置表单入 Modal；续写训练自动选首个 enabled 服务器、工具 Select 默认 `get_chapter_content`、参数模板按 schema 生成；后端空工具/空模板兜底，`$book` 经 MCP `get_book` 解析 `book_url`，`$index` 数值化。设计文档 `docs/plans/2026-11-08-mcp-auto-connect-ui-design.md`。
>
> **v0.92.0**：**学习与数据闭合**——`learning.rs::render_instinct_block`（promoted top3/600 字）注入单拍+批量 writer；`ToolContext.app_handle` + `SkillExecuteTool`（白名单 `learned.*`）；`load_continue_context_parts` 增 strategy 参数（AppConfig 覆盖，与 time_sliced 同口径）；`continue_assets` 新增叙事节奏块与追读债块；`CrewSnapshot.insights` + 导演 Insights 区块；修订装配后 `spawn_scene_ingest` 重采。
>
> **v0.91.1**：**MCP 映射契约 v1**——`mcp/mapping.rs`（`mcp-mapping/1.0.0`）：协议白名单 `2024-11-05`/`2025-03-26`/`2025-06-18`，Legado 源版本门 `0.14.x`，10 个基础读工具 + Network/Write/Private 权限快照；`McpTool` 以 serde alias 兼容标准 `inputSchema`，`McpResource` 兼容 `mimeType`；单工具 schema drift 隔离，基础工具缺失/全漂移整体失效，权限撤销查询返回 `MCP_PERMISSION_DENIED`/`MCP_PERMISSION_CHANGED`。回环 `http://` 走单次 write 的原生 HTTP/1（JSON/SSE、Content-Length/chunked），绕开 reqwest 分次写与 macOS 系统代理；非回环继续 reqwest。契约文档 `docs/plans/2026-11-08-mcp-mapping-contract.md`。
>
> **v0.91.0**：**调度闭合**——`CrewSnapshot.debts`（open top5）+ 导演 prompt Debts 区块；`record_debt` 真实写台账；CascadeCenter/Tasks/SceneEditor/ExecutionPanel 通过 sessionStorage handoff 预填导演聊天（不自动发送），Tasks 代理任务直接复用 `agency_crew_retry_task`/`agency_crew_cancel_task`。
>
> **v0.90.0**：**主工作流观测闭合**——`agency/coordinator.rs` 新增 run 级 trace 注册表（`RUN_TRACES` + `RunTraceGuard`），四个 run 入口（genesis/continue/role_task/batch_body）登记 trace，`AgencyLlm` 每调用记录角色 step 并透传 trace_id 至模型网关；导演回合开 `director.plan` 短 trace。仪表盘改用 `AgencyRunsPanel`（`agency_list_runs` + `agency_start_genesis`）；`get_llm_usage_by_role` 按 `llm_calls.purpose` 聚合角色用量。
>
> **v0.89.9**：**IPC 参数绑定契约**——前端统一以 snake_case 传参（`loggedInvoke`），命令层必须显式 `#[tauri::command(rename_all = "snake_case")]`；task_system（9）、`set_story_style_dna`、narrative（4）已补齐，与级联命令保持一致。E2E 的 mock-tauri 会拦截 invoke，无法暴露此类契约错配——以真机日志 `invalid args 'taskId' … missing required key taskId` 为准绳。
>
> **v0.89.0**：**日志上传与运维闭环**——桌面 `log_report.rs`：近 3 天日志收集（mtime 过滤、traces 限额 50、20MB 字节预算从大丢弃）+ `manifest.json`（版本/平台/文件清单）→ zip Deflated → SHA-256 命名/判重（本机 `log_upload_history.json`）；`ServerClient::upload_log_package`（reqwest multipart，409=幂等成功）。src-server：`log_packages` 表（sha256 UNIQUE）、`/api/logs/upload`（AuthClaims + actix-multipart + 服务端重算哈希）、`/api/logs/packages[/download]`（`LOG_OPS_TOKEN` bearer）、`retention_sweep` 每小时删 >72h 文件与行。前端日志页两步授权（打包不上传 → 确认才传），无静默上传。
>
> **v0.88.0**：**MCP HTTP 传输与训练闭环**——`mcp/transport.rs` 新增 `HttpTransport`（Streamable HTTP：POST JSON-RPC、Accept JSON+SSE 双格式、`Mcp-Session-Id` 会话头保持、SSE `data:` 解析、通知 202、DELETE 会话），`McpClient::connect` 按 `McpServerConfig.url` 分流，HTTP 补发 `notifications/initialized`；`tools/list` 按规范解 `{tools:[...]}`。V156 `mcp_server_configs` 持久化，启动 `auto_connect_saved_servers` 重连 HTTP 型。`task_system/continuation_training.rs` 执行器（`TaskType::ContinuationTraining`，12h 墙钟豁免）：取章（MCP 显式工具+模板 / `parse_book`）→ 独立沙盒故事 → `SceneRepository` 逐章灌稿 → `StyleAnalyzer` 风格 DNA → 上轮 improvement 注入 → `run_continue_batch_with_cancel` 续写 → 真实后续章 LLM 五维对比 → V157 `continuation_training_reports` 落库 → 同书保留 3 个沙盒级联清理。前端新增「续写训练」页（ViewType `training-lab`）。
>
> **v0.87.0**：**统一对话与人设注入**——前端 `components/agency/ChatPanel.tsx` 为幕后 AgencyStudio 与幕前 `FrontstageChatOverlay` 共享聊天组件（同 react-query 缓存键 `['agency-chat', sessionId]`，双窗口会话同步）；`utils/agentMention.ts` 统一解析 `@角色` 起始提及并覆盖 target_role；`WritingIntentClassification` 新增 `is_chat`（serde default false + alias `is_chat_intent`），幕前 `handleSmartGeneration` 在 `is_chat && confidence≥0.6` 且已有故事时转入对话浮层，其余保持生成管线。工作室人设编辑走既有 prompt 资产体系：`PersonaEditModal` 写 `prompt_overrides` 表，运行时经 `resolve_role_prompt_with_pool`（三角色 ToolLoop/质量门/复核兜底）与 `resolve_director_prompt`（导演）单点注入，保存即生效。
>
> **v0.86.0**：**导演派发可靠性**——`render_director_user_prompt` 输出完整 task/run UUID；`DirectorExecutor` 新增 `resolve_task_target`/`resolve_run_target`（全等→唯一前缀解析）并把每个动作 arm 包成 async 块收集失败（单动作失败不再炸整回合，全部失败才判回合死，部分失败追加系统消息）。`is_retriable_error` 认可 reqwest 「error sending request」。新增 `DirectorActionSpec.target_end_chapter`：`AgencyRepository::peek_next_chapter`（与原子分配同口径只读预览）换算批量章数，`run_directed_chapter_task` 走既有批量管线，`directed_batch_count` 单次上限 5 章、越界/超限给可操作错误。
>
> **v0.85.2**：**Scenes 行高契约**——中屏 Grid 使用 `lg:grid-rows-[100%_auto]`，故事线/正文第一行占满工作区，执行面板第二行跨两列且 `h-auto`；宽屏使用 `xl:grid-rows-[minmax(0,1fr)]` 与三栏 `h-full/min-h-0`。新增九场景五档几何探针，验证面板矩形、正文归属、滚动返回与缩放。
>
> **v0.85.1**：**双源 updater**——`updater/mod.rs` 以单源 builder 按 GitHub → 官网检查清单；清单 20s 总超时，下载经 `configure_client` 使用 10s 连接/30s 读取超时且无总时长上限；`download` 验签后才发完成事件并调用 `install`。仅 Reqwest/Network 错误可换源，备用源版本必须一致；Minisign/IO/安装错误不重试。pubkey、IPC 与发布产物不变。
>
> **v0.85.0**：**幕后布局契约重建**——App 以 `h-dvh/min-w-0/min-h-0` 和视图模板划分页面/面板滚动；Panel 展开不再固定限高；CreationPathGuide 与设置/Agent 表单使用容器查询；Scenes 按预览/编辑匹配 Grid 轨道，SceneEditor 管线窄态转入正常文档流；幕前入口归入双导航普通布局。设计见 `docs/plans/2026-11-06-backstage-studio-refinement-design.md`。
>
> **v0.84.2**：**V155 匹配扩展**——计划线程关键词加入收后叙事专名（仅 3 字以上）并过滤人称/亲属用字；碎片窗口继承覆盖沈国栋/沈字/抄诗/练习本/笔迹等线程，本机模拟命中约 19/126。
>
> **v0.84.1**：**弹窗壳收尾 + 伏笔窗口**——StyleDnaModal/ExportDialog 迁共享 `Modal`（xl/testid 契约）；`plan_line_summaries` 支持卷号与 12 条；V155 迁移把碎片命中清单数值线程时继承 `target_start/end`（通用词过滤、幂等、卷号不伪造）。
>
> **v0.84.0**：**字体零外部依赖**——public/fonts/cinzel-400/600.ttf + index.css @font-face；配合 v0.83.8 的本地 LXGW，幕后字体不依赖 Google Fonts。
>
> **v0.83.9**：**Login 迁移**——LoginModal 外壳迁共享 `Modal`，邀请码改 `Input`，stone/bg-white 全改 ai-ink/cinema 令牌；OAuth 按钮与法律声明保留。
>
> **v0.83.8**：**启动可靠性**——index.html 移除 Google Fonts 外链（离线/网络挂起会阻塞 DCL 与 load），index.css 使用本地 LXGW @font-face；loading 屏改为 MutationObserver 在 React 挂载首个节点时隐藏，load + 8s 兜底。
>
> **v0.83.7**：**设置控件组件化完成**——13 面板标准文本/数字/下拉/多行控件全部迁 `Input/Select/Textarea`；滑块/复选框/文件输入/提示词代码 textarea 保留原生。
>
> **v0.83.6**：**GeneralSettings 控件组件化**——9 个输入/下拉/多行控件迁 `Input/Select/Textarea`；滑块与开关保留原生。剩余大面板仍走 `.settings-panel-scope`。
>
> **v0.83.5**：**设置控件组件化继续**——AgentConfig（模型下拉/约束输入）、RouteSimulator（token 输入/模型下拉）、PromptsPanel（场景组合/分类下拉）迁 `Input/Select`；checkbox 与提示词代码 textarea 保留原生。
>
> **v0.83.4**：**设置控件组件化样板**——`settings/ModelModal` 13 个控件迁 `Input/Select/Textarea`（controlClass）；checkbox 豁免；其余面板仍走 `.settings-panel-scope` 作用域样式。
>
> **v0.83.3**：**专用弹窗壳迁 Modal**——UpgradeModal、CharacterEditModal、settings/ModelModal 迁共享 Modal；StyleDnaModal/ExportDialog/Login 因自带布局与 testid 契约保持原壳。
>
> **v0.83.2**：**伏笔清单摘要**——`plan_line_summaries` 将「伏笔清单」blob 行压成 `F1 代签笔迹（埋第1章 → 收第12章）`（≤6 条），替代 240 字截断原文；`chapter_after_marker` 解析埋/收章号。
>
> **v0.83.1**：**弹窗视口探针**——`e2e/backstage-modal-viewport.spec.ts` 在 800×600 下打开 Dashboard/Stories/Characters 三个 Modal，断言 boundingBox 不超过视口且内容区存在独立滚动容器。
>
> **v0.83.0**：**弹窗统一完成**——体裁模板、角色添加/AI 扩展、世界观规则/文化/AI 生成全部迁入共享 `Modal`；表单校验与约束文案逐字保留。进度弹窗与专用组件（StyleDnaModal/ExportDialog/Login/UpgradeModal/CharacterEditModal）保持自带壳。
>
> **v0.82.9**：**弹窗统一收尾**——Dashboard 新建故事、Stories 新建故事与风格样例迁移到共享 `Modal`（统一 Esc/遮罩关闭、85dvh 内滚、footer 操作区）；字段/校验/约束提示逐字保留。
>
> **v0.82.8**：**真机探针**——`real_machine_probe_director_scene_target`（CrewSnapshot scenes → 导演 prompt Scenes → 真实模型 target_scene）与 `real_machine_probe_foreshadow_hint_usage`（V154 副本 → bundle hints → 资产伏笔块 → 真实模型实际使用），均 `#[ignore]` 真机跑。
>
> **v0.82.7**：**仓库完整性修复**——补交此前 `git add -u` 遗漏的 10 个 ui 组件（Modal/ConfirmDialog/PageHeader/Field/Table/EmptyState/Skeleton/confirm/controls/layers）、5 个单测与 V154 迁移，使推送仓库可构建。
>
> **v0.82.6**：**V154 伏笔计划回填**——`db/migrations/V154__backfill_foreshadow_payoff_windows` 扫描 `target_end_scene IS NULL AND status='setup'` 的伏笔，从 content 解析「收/回收：第N章」（阿拉伯/中文数字），取最早计划章号回填 `target_end_scene`；幂等、无计划不写。
>
> **v0.82.5**：**伏笔计划解析补齐**——`parse_chapter_number` 支持中文数字；`parse_planned_payoff_chapters` 收集全部「收：第N章」，`get_writing_hints` 优先逾期（≤当前场）最小的一条，否则取最近未来窗口。
>
> **v0.82.4**：**伏笔文本回收计划解析**——`ForeshadowingServiceImpl::get_writing_hints` 在 `target_end_scene` 为空时调用 `parse_planned_payoff_chapter(content)`，解析「收/回收：第N章」作为计划窗口并按逾期/临期/远期分档。
>
> **v0.82.3**：**导演场景调度可用化**——`CrewSnapshot.scenes: Vec<CrewScene>`（最近 24 场：sequence_number/chapter_number/title/word_count）；`render_director_user_prompt` 输出 Scenes 区块并标注可作 target_scene；`AgencyStudio.actionSummary` 显示 `场景N`（优先于 `第N章`）。
>
> **v0.82.2**：**导演场景级调度**——`DirectorActionSpec.target_scene`（`scenes.sequence_number`，仅 dispatch lead_writer，与 target_chapter 互斥）；执行器写 meta，`TaskScheduler` 校验场景存在并映射章号，调用 `run_revise_scene_with_cancel`；`run_batch_inner` 接受显式 scene override，`write_revision_chapter` 以目标场景正文为基底（key「第N章场景修订」），gate 后 `assemble_existing_chapter` 只更新该 scene。
>
> **v0.82.1**：**续写主路径伏笔限额**——`WriteTimeBundle::load_sync` 调用 `snapshot.pending_foreshadowings(8)` / `overdue_foreshadowings(2)`（此前 3/1 在 bundle 层二次截断，v0.82.0 扩容对真实续写不生效）。
>
> **v0.82.0**：**伏笔接入续写热路径**——`ForeshadowingServiceImpl::get_writing_hints` 按「逾期/已入窗口 > 临期 > 未来窗口 > 无窗口 + importance/created_at」排序并去重截断（普通 60 / 计划清单 240）；限额 pending 8 / overdue 2 同步到 CreativeAssetSnapshot、Adapter、continue_assets、chapter_contract；`render_continue_assets` 把伏笔块前置为动态区首位（预算裁剪最后触及）并在文案中加「本拍正文必须至少推进其中 1 条」硬指令。
>
> **v0.81.6**：**设置控件作用域统一与页面级错误边界**——`Settings` 内容区 `.settings-panel-scope`，`index.css` 作用域选择器（input/select/textarea，豁免 range/checkbox/radio/color/file）统一走 controlClass 视觉；`App.tsx` 每个视图包 `<ErrorBoundary key={currentView}>`，单页崩溃不整屏空白。
>
> **v0.81.5**：**弹窗与圆角契约收尾**——8 处手写弹窗补 `max-h-[85dvh] overflow-y-auto` 与遮罩 p-4；`Card` 默认圆角 `rounded-2xl → rounded-xl`，幕后 `rounded-2xl` 清零（幕前保持原样）。
>
> **v0.81.4**：**全局确认入口**——`components/ui/confirm.tsx` 提供 `confirmDialog(opts): Promise<boolean>` 与根节点 `<ConfirmPortal/>`（挂 `App.tsx`），全站 20 处 `confirm()` 统一迁移到 ConfirmDialog（危险文案原样保留）；未挂载 Portal 时回退 `window.confirm` 以保持组件隔离单测。UserMenu 暗色令牌化；Agency 三页页头对齐；视口探针 23 视图。
>
> **v0.81.3**：**P2 数据诊断页模板化**——Logs/Tasks/Corpus/Maintenance/CascadeCenter/Skills/StorySystem/TracingPanel/NarrativeAnalysis/IntentionGraphDiagnostics 接 `PageHeader`；Logs 撤 `calc(100vh-320px)`、TracingPanel 撤 `calc(100%-5rem)`，高度关系改 `h-full/flex-1/min-h-0` 链；`backstage-viewport-acceptance.spec.ts` 覆盖全部 21 个导航视图 ×2 档视口。
>
> **v0.81.2**：**核心页模板化**——Characters/Stories/WorldBuilding/Foreshadowing 接 `PageHeader`（新增 `meta` 状态行插槽）；Scenes 双栏改 `grid lg:grid-cols-[minmax(280px,360px)_minmax(0,1fr)]`（<lg 堆叠，右栏 70dvh 保底），消除 800px 最小窗口横向溢出；空态统一 `EmptyState`；`e2e/backstage-viewport-acceptance.spec.ts` 为常驻视口验收门。
>
> **v0.81.1**：**侧边导航重组**——`Sidebar.tsx` 的 `NAV_GROUPS` 五组调整为创作（dashboard/stories/agency-studio/skills/book-deconstruction）、故事资产（7 项不变）、运维（tasks/maintenance/cascade-center/logs/tracing，默认折叠）、分析（usage-stats/narrative-analysis/agency-eval/agency-learning/intention-graph，默认折叠）、系统；条目 label/view key/impact 不变。Sidebar 与 `StudioNavRail` 统一 active 契约：左 2px 金条 + `bg-cinema-gold/10` + `aria-current`；Sidebar 灰阶全部走 `--ai-ink-*`。
>
> **v0.81.0**：**幕后 UI 重设计 P0 基建**——`components/ui/` 新增共享组件层：`Modal`（限高 85dvh、Esc/遮罩关闭、danger 变体）、`ConfirmDialog`、`PageHeader`、`Field`、`Input/Select/Textarea`（`controlClass` 单一来源）、`Table`（横滚+吸顶表头+骨架/空态插槽）、`EmptyState`、`Skeleton`、`layers`（z-index 契约 nav40/status45/overlay50/modal60/toast70，与 tokens.css `--z-*` 同源）。`Button` 收敛为 primary/secondary/ghost/danger，`paper/cinema/cinema-outline` 为兼容别名。设计总案见 `docs/plans/2026-11-04-backstage-ui-redesign-design.md`（P0→P3）。
>
> **v0.80.8**：**幕后窗口关闭白屏修复**——`lib.rs::run` 的 `on_window_event` 对 `backstage` 的 `CloseRequested` 补 `api.prevent_close()` 后再 `hide()`，避免窗口按默认行为销毁；`commands/sync.rs::show_backstage` 在窗口缺失时用 `tauri.conf.json` 的 backstage 配置 `WebviewWindowBuilder::from_config` 重建（与启动路径一致），配置缺失才回退手写 builder，并记录 warn 日志。
>
> **v0.80.7**：**章节名可改**——`FrontstageHeader` 章节下拉每行新增铅笔，`onRenameChapterById` 支持任意章节就地改名（Enter/失焦保存、Esc 取消、不切换当前章）；`FrontstageApp::handleRenameChapterById` 对当前章优先 `update_scene`、其他章走 `update_chapter`（后端 `ChapterRepository::update` 同步关联 scene 标题），统一由 `applyChapterTitleLocally` 刷新章节列表/场景/store；`EditableChapterTitle` 大标题旁新增铅笔（双击手势保留）。`displayChapterTitle` 只把阿拉伯数字占位标题（`第2章`）跟随 `chapter_number`，作者手写的 `第一章`/`第八章` 原样显示。
>
> **v0.80.6**：**导演修订既有章（target_chapter）**——`DirectorActionSpec.target_chapter` 仅 lead_writer 可用且 ≥1；`TaskScheduler::run_directed_chapter_task` 在存在目标章时跳过 `allocate_chapter_numbers`，调用 `AgencyCoordinator::run_revise_chapter_with_cancel`。修订管线仍走 `run_batch_inner` 的 GateRunner/handle_gate，但 `write_revision_chapter` 以目标章现有正文为修订基底（board key `第N章修订`），`handle_gate` 收到 `existing_scene_id` 后走 `assemble_existing_chapter`：只更新原 scene 的 content/outline，不创建新 scene、不推进 beat、不分配章号；gate 失败不覆盖原正文。
>
> **v0.80.5**：**导演派发 LeadWriter 接入质量门与装配**——`DirectorExecutor` 对 lead_writer dispatch 写入 `directed_chapter=true`；`TaskScheduler::dispatch_sub_agent` 识别后走 `run_directed_chapter_task`：write lane 上限检查 → `AgencyRepository::allocate_chapter_numbers` 原子分配下一章 → `run_continue_batch_with_cancel`（count=1）→ `run_batch_inner` 内 GateRunner/handle_gate/装配。`run_continue_batch_with_instruction`/`with_cancel` 与 `write_chapter` 的 `directive` 参数把导演指令注入 writer task（章契约/情感块之后），不得覆盖世界观/本章大纲/情感契约；空指令时普通批量 prompt 逐字不变。任务摘要带章号/scene/verdict，成功追加聊天 follow-up，失败/取消回填占位消息。
>
> **v0.80.4**：**多代理熔断语义与工具回合修复**——`agency/coordinator.rs::run_role_task_reported` 在 LeadWriter/Writer 的 MaxTurns/Deadline/ParseFailures 熔断后从黑板 Draft 区取回 ≥200 字 active 草稿，标 completed 并回报聊天；`agency/scheduler.rs::run_task` 只在 cancel 令牌命中时标 cancelled，自动熔断落 failed 并带 `circuit_break_reason`，失败/取消回填聊天占位消息；`run_role_task`（auto_write/auto_revise）熔断时取回完整草稿，取不到返回 Err，避免把占位串拼进正文；`model_gateway/executor.rs::gateway_content_is_empty` 认可「空 content + 非空 tool_calls」的原生 function calling 回合；`db/models.rs::RelationType::Ally` 加 `Companion` 别名，`memory/ingest.rs` 的 `importance`/`age` 接受浮点与数字字符串。
>
> **v0.74.3**：**稳定前缀拆分与超时校准**——`agency/continue_assets.rs` 的 `render_continue_assets` 拆 stable pack（红线 → 故事大纲 → 世界观 → Logline → 本章大纲，全部 protected）与 dynamic tail（`【下一节点】`、角色卡/名册/关系/冲突/目标、进度、前文、张力、伏笔、检索块）；新增 `condense_story_outline_stable`（不注入/不按 `next_node` 筛选转折点）与 `condense_world_setting_stable`（原文规则顺序，不按地点/在场角色重排）。`llm/service.rs::large_prompt_limits` 从「>10k 总 token 一律 900s」改为按 `tokens / 2,500` 的冷预填充预算触发：仅当预计首字节或总超时会撞线才放大（40 万 → 190s/310s，100 万 → 430s/550s），上限 600s/900s，只放大不缩小；`is_large` 仅用于 >1 万警示。适配器首字节 cap 仍纳入缓存键；幕前徽章/看门狗保留，文案改为冷缓存预估。**更正**：Ds10 不是死端点，慢是 2×4090 冷预填充算力上限。
>
> **v0.74.2**：**大提示词与前缀缓存治理**——`agency/beat_card.rs::render_writer_user_prompt_with_technique` 改为稳定资产/文档（`bundle`）在前、节拍卡/状态/指令/末句锚点在后，保证 Ds10 类模型 prefix cache 可复用；`llm/service.rs` 新增 `large_prompt_limits`（按 user+system 的 `chars/2` 估算，>10k token 时生成超时下限 900s、首字节 cap 下限 600s，只放大不缩小），`create_adapter_with_first_chunk_timeout` 把首字节 cap 纳入适配器缓存键，`sent`/心跳文案追加警示；`corpus/service.rs::prepare_distill_source` 对 >12k 字符文档按 12k 分段、逐段 `Summarization` 提炼后再汇总，>8 段均匀抽样并保留首尾，单段失败回退 2k 字符原文；幕前 `FrontstageBottomBar` 新增 `largePromptTokens` 警示徽章，`FrontstageApp` 看门狗在大提示词时延长至 960s。
>
> **v0.74.1**：**日志驱动修复**——导演角色从 ToolLoop 路径剔除（`TaskScheduler::dispatch_sub_agent`、`AgencyCoordinator::run_role_task(_reported)`、`DirectorExecutor` 均拒绝 Director；导演只走 `DirectorPlanner`）；`DirectorPlanner` 新增 `validate_action`（dispatch 校验 role/instruction；retry/cancel 校验 task_id；cancel_run/resume/materialize/recheck 校验 run_id），不合格动作不进审批卡；网关在候选链执行前用 `drop_empty_content_demoted` 剔除空正文冷却模型，全冷却时快速返回可操作错误；`planner/executor.rs` 新增 `canonical_capability_id` 归一化意图图旧 id（agent_writer/agent_rewriter→writer、agent_inspector→inspector、skill_*→builtin.*）；`asset_bridge`/`materialize` 的角色名解析增加 `character_aliases` 回退。
>
> **v0.74.0**：**语料资产 + 导演 Agent + 幕后剧组对话 + lane/task/lease 并发底座**——新增 `corpus` 模块（`corpus_items/corpus_links`，文本/链接/文件/图片导入、AI 提炼、转资产草稿、`corpus_search/corpus_read` 工具）；新增 `AgentRole::Director` + `resources/prompts/agency/agency_director_system.md` + `BoardZone::Direction`，导演执行 inspect→plan→异步 dispatch→follow-up，覆盖手写/取消/续写需确认；代理工作室改三栏（`AgencyStudio` + `crew/director/chat` 后端），会话/消息落 `agency_chat_sessions/messages`，子 agent 任务落 `agency_agent_tasks`，写库提交点用 `story_resource_leases`（`TaskScheduler`/`TaskReporter`/`LeaseManager`）；V149 把 V109 的单 story 活跃 run 索引升级为 `(story_id, lane)`，对话/巡检用 `chat:<session>` 分组键、不建 write run；`AGENCY_GLOBAL_LLM_SEM` 3→4、新增 `DIRECTOR_LLM_SEM`。语料删除随故事清 `app_data_dir/corpus/<story_id>/`，orphan 检查覆盖新表。
>
> **v0.73.14**：**角色身份一致性 + 风格弹窗组件化**——`commands/character.rs::update_character` 的编辑后 ingest 从逐条 `create_entity`（重新生成 UUID）改为 `KnowledgeGraphRepository::save_entities_batch`（按 `link_entities` 对齐的 id upsert）；`CharacterRepository::update` 在 kg id 未命中时按旧名回退更新 legacy `characters` 行，`get_by_story` 的 legacy 兜底按名字排除已有 kg 实体的行；改名登记 `character_aliases` 并调用 `character_identity::rename_scene_character_refs` 改写场景出场/冲突 token；`IngestPipeline::link_entities` 增加别称→规范名解析；新增 Rust 迁移 **V148** 合并 `kg_entities` 中同名 Character 实体。前端新增 `components/style/StyleDnaModal.tsx`（限高/滚动/固定操作区/先选后确认），Stories 只负责开关。
>
> **v0.73.13**：**新增一条 IPC 命令**——`canonical_state/commands.rs::get_canonical_state`（`#[tauri::command(rename_all = "snake_case")]`，内部 `spawn_blocking` 调 `CanonicalStateManager::get_snapshot_sync`，同步 rusqlite 聚合不占 tokio worker），注册进 `handlers.rs` 的 `generate_handler![]`；`verify-ipc-manifest.py` 白名单移除该命令，并跳过 `__tests__`/`*.test|spec.*`。
>
> **v0.73.12**：**无架构变更**——幕前文思活跃图标加 `wensi-flame` 类与 `wensi-flame-flicker` CSS 动画（缩放/旋转/暖光），被动与关闭态保持静态；`prefers-reduced-motion` 下停用。
>
> **v0.73.11**：**无架构变更**——`record_beat_technique_log` 从 fire-and-forget `spawn_blocking` 改为 `async fn` + await（单行 INSERT），消除续写返回后立即读取 `beat_technique_log` 的竞态；Append/NextChapter 两条路径同步 `.await`。
>
> **v0.73.10**：**空正文冷却阈值 2 → 1**——`HealthRegistry::empty_content_demoted` 单次真实空正文即进入 10 分钟冷却（探测成功不清零、真实非空生成才清零），避免死端点单次 155 秒的调用被重复置顶。
>
> **v0.73.9**：**故事切换事件补全**——新增命令 `notify_frontstage_story_selected`（仅 `StateSync::emit_story_selected`，不显示/聚焦窗口）；幕后故事卡片点击、Stories/Sidebar 的「开幕前」、`FrontstageLauncher` 均携带 `currentStory`（无选中时退回 `show_frontstage`）；幕前 `onStorySelected` 在生成中改为 toast 提示。
>
> **v0.73.8**：**续写跨档兜底**——`AgencyCoordinator::write_beat_once` 在创作档两次未产出正文（<200 字符）后，按 `AgentRole::EditorAuditor`（后台档）→ `AgentRole::Producer`（工具档）各调用一次同一 system/user prompt，接受 ≥200 字符的正文；`writer_retry_has_time` 不足时跳过。避免推理模型只输出思考时整轮续写 Fatal。
>
> **v0.73.7**：**模型配置与网关韧性**——①`model_gateway::health::HealthRecord` 新增 `empty_content_failures/last_empty_content_at`，连续 2 次空正文后 10 分钟冷却（探测成功不清零）；`GatewayExecutor::select_candidates` 对冷却模型 -1000 并跳过显式角色置顶，`resolve_role_model` 同样跳过；②`AppConfig::remove_llm_profile` 允许删除默认模型（提升剩余启用模型为默认、清空 active/角色引用），`load` 自愈失效角色引用；③新增 `config::commands::detect_model_context`（OpenAI 兼容 /models → Ollama /api/show → 内置目录），`catalog_context_length` 提供离线参考值；`update_model` 持久化 `max_context_length`；④日志页/诊断卡片本地时间。
>
> **v0.73.6**：**超时语义拆分**——`llm/adapter` 新增 `send_with_response_timeout`：TCP/TLS 建连由 `ClientBuilder::connect_timeout` 负责，响应头等待改用「首字节超时」（`llm_first_chunk_timeout_secs`，默认 180s），超时映射为 `RESPONSE_HEADERS_TIMEOUT_MARKER`；`AppError` 新增 `LlmResponseTimeout`（code `LLM_RESPONSE_TIMEOUT`，severity Retry，仅额外重试 1 次）。OpenAI/Anthropic/Ollama 的非流式与流式请求全部接入；后端默认连接超时 15→60、服务层兜底 60/180。正文读取仍走 per-chunk + 绝对截止时间。
>
> **v0.73.5**：**无架构变更**——`FrontstageLauncher` 定位从右上（`top-4 right-4`）改为右下（`bottom-6 right-6`），避免遮挡页头操作按钮与右上角通知；无数据/接口变化。
>
> **v0.73.4**：**无架构变更**——CI 的 `e2e-check` 固定 `ubuntu-24.04`（`ubuntu-latest` 升级到 26.04 后 Playwright 不支持）；应用代码零改动。
>
> **v0.73.3**：**创世编排韧性（无数据层/外部依赖变化）**——legacy genesis 的 Producer 熔断从「直接 Err」改为 salvage：黑板已有资产先 `materialize_assets` 落库，首章继续，`spawn_producer_resume` 后台补齐世界/大纲/关系；黑板无可用资产时走 `producer_direct_fallback`（单调用 JSON，不走 tool_loop，复用 `agency_producer_system`）。Producer `max_turns` 12→16。熔断日志记录逐轮 action 便于诊断。
>
> **v0.73.2**：**无架构变更**——CI 与 pre-commit 的 rustfmt 固定到 `nightly-2026-10-05`（nightly 漂移会改变中文注释换行，导致 Windows 构建误报格式失败）；应用代码零改动。
>
> **v0.73.1**：**无架构变更**（设置页信息架构微调 + 健壮性修复）——超时面板从 `GeneralSettings` 的 `writing` 区段拆为独立 `timeouts` 区段（`GeneralSection` 新增成员），由设置页「模型」页签新增的「超时」子页签渲染（`timeout`/`timeouts` 深链在 `normalizeSettingsTab` 归一）；`WorkflowSettings` 对 `list_workflows` 返回值加 `Array.isArray` 兜底，避免非数组数据触发 ErrorBoundary 整页降级；后端、数据层与 LLM 链路零改动。
>
> **v0.73.0**：**后台 LLM 链条效率改造**（无外部依赖变化）——①`memory/ingest` 增加「同故事 + 正文指纹」结果缓存（`ingest_result_cache_lookup/store`，TTL 900s/16 条/仅成功写），`ingest_with_cancel` 入口命中即整链跳过：同一正文被「资产回流」与「30s 提交」两条路径各跑一次的重复链（最长 9 次串行 LLM）降为 0；②该链 Step2/Step3 改 `tokio::join!` 并发（错误类型在 join 内收敛为 String 以保 Send）；③新增窄接口 `IngestLlm`（`LlmService<R>` 全运行时实现，IngestPipeline 持有 `Arc<dyn IngestLlm>`）；④提交链合并调用：新资产 `chapter_commit_digest` +`chapter_summary::{build_digest_prompt, parse_commit_digest, summarize_and_review_chapter}`（`auto_commit` happy path 每章 2 次 LLM → 1 次，失败回退旧两步，连续失败 3 次熔断）；⑤`life_status::refresh_after_text` 扫描备忘（故事/章/指纹 300s；`revive` 失效备忘）。
>
> **v0.72.3**：**无架构变更**——真机探针工具链修正（`ProbeLlm` 三档路由：`CreativeWriting`→创作 / `WorldBuilding|Analysis`→工具 / `Proofreading|Editing`→编辑；连接超时 10s→60s 对齐生产；gate 记录读取加 10s 轮询；新增换模矩阵探针与两个档位 env 覆盖）；`editor_verdict_prose_fallback` 提为 `pub(crate)`（探针复用生产函数，行为不变）；`e2e/mock-tauri.ts` 补 `check_update`/`get_current_version`（修既有 flake）。归因修正与换模结论见 `docs/audits/2026-10-14-real-machine-probe-report.md` §五/§5.6。
>
> **v0.72.2**：**无架构变更**——新增真机功能探针 `agency::real_machine_probes`（`#[cfg(test)]`，全 `#[ignore]`）：真机库/向量库副本 + 真机 AppConfig 构造真实适配器（写作档 `creative_model_id` / 编辑档 `background_model_id`，按 `TaskType` 路由，与生产 `llm_for_run(role)` 同构），三项探针覆盖续写检索/手法/质量门、卷纲 + 章纲注入、重规划预览；`life_status` 真机探针加数据形态守卫。结论与四个发现见 `docs/audits/2026-10-14-real-machine-probe-report.md`；官网三张截图换真机实拍。
>
> **v0.72.1**：**无架构变更**——文档与官网同步：新增/更新专题文档（`docs/FEATURES.md` 新功能补充、`docs/CREATION_FLOW_AND_ASSETS_REFERENCE.md` 增补与更正、`docs/MODULE_CHARTER.md` 关键子模块登记、`docs/TROUBLESHOOTING.md` 新功能排查、`docs/audits/*` 落地状态补记与历史快照横幅）；官网 `landing/` 新增「长篇」区块（按需检索 / 卷纲 / 改稿不漂 / 跨拍守卫），并修正「五维审查→八维」「模式卡→已学模式」「四级评分者→三级加权 + 修改率独立信号」等过时文案。
>
> **v0.72.0**：**人类语料校准**——`resources/voice_corpus/`（6 部 Project Gutenberg 公版中文小说，各取正文前 2 万字符）+ `human_voice::corpus_calibration` 探针（`#[ignore]`，`STORYMOSS_VOICE_CORPUS`/`STORYMOSS_VOICE_OUT`）；据证据把 `FLAT_RUN_LEN` 3→4（人类语料 5/6 篇命中「恰好 3 句」、机器腔样本该规则零命中），并把句长离散度指标与发现门解耦（新增 `SD_MIN_PARAGRAPH_SENTENCES`，防指标随门漂移）；报告 `docs/audits/2026-10-14-human-voice-corpus-calibration.md`。
>
> **v0.71.0**：**长篇稳定性回归门 + 创世概念体检**——`agency::serial_harness`（`#[cfg(test)]`，确定性 MockLlm、随 `cargo test` 进 CI）：同场景四拍串联验证跨拍状态约束（死亡落库 / 死亡重演被拦 / 物品归属被拦 / 知识越界被拦；违规稿不得落库、合规重试稿落库、死亡状态仍在），守卫 `tests/serial_harness_guard.rs`；`agency_problem_logline` 增三问（张力/赌注/心理）与「首行 logline + 三行诊断」格式，`coordinator::split_logline_diagnostics` 切分（advisory 只记日志、旧格式不误伤，契约 `problem_logline_carries_three_checks`）。
>
> **v0.70.0**：**卷/弧中层计划（VOLUME 合同）**——`story_system::volume_plan`（卷纲存 `story_contracts` 的 VOLUME 合同：同卷号原地更新 / version 递增；`volume_overview` 状态机 no_plan/in_volume/past_end；`render_volume_block_for_chapter` 注入块）+ `AgencyCoordinator::generate_volume_plan`（Producer 一次 JSON 调用 + 资产 `agency_volume_planner_system.md`；作者在维护页显式触发）+ `generate_chapter_outline` 注入 `volume` 变量（`scene_outline.md` 的 `{{#if volume}}` 条件块，无卷纲时 prompt 逐字不变）+ 指南针规模接卷 + 命令 `volume_plan_overview` / `generate_volume_plan` + 维护页「卷纲」页签与合同页展示。
>
> **v0.69.0**：**作者裁决回灌手法池**——手法池加稳定 id（`Technique{id,label,text}`）；V147 `beat_technique_log` 每拍落一行（Append 与 NextChapter 两条落库路径，拍序号取 `read_beat_counters().append_beats`）；`agency::technique_feedback` 按时间窗（≤1 小时、`agent_type=writer`）把 Tab/Esc 归因到最近一拍的手法，产出 `TechniqueStat` 并可重置；`human_voice::choose_technique_index`（纯函数）在基准轮换之上优选已被接受 / 避开已被证明不佳（`render_writer_user_prompt_with_technique` 注入，旧函数保留 `None` 包装）；`agency_learning_overview` 增统计 + 命令 `agency_reset_technique_stats` + 学习中心「章法偏好」。
>
> **v0.68.0**：**判官一致率**——V146 `editor_gate_records`（`evaluate_gate_impl` 三条调用路径共用写入，findings_json 原样保留含 evidence 的结构）+ `agency::editor_agreement`（引用幸存判定：归一后 char-bigram 包含率 ≥0.8、引用 ≥6 字才可判；每章取最新 gate 记录，配 `human_signals` 修改率对照）+ `agency_eval_overview` 新段 + AgencyEval「判官一致率」卡（只报不改）。
>
> **v0.67.0**：**纲层失效与局部重规划**——`recompute::KIND_CHAPTER_OUTLINE`（**不入 `ALL_KINDS`**，`should_auto_recompute` 过滤以防空转）+ `mark_stale_kind`/`clear_stale_kind`；`agency::outline_replan`（候选复用 `chapter_plan_from_scene_outline`；`mark_outline_stale_for_edit` 确有下游才标记；`preview` ≤3 章不落库；`apply` 只落库作者勾选条目并推进失效标记）；`update_scene` 覆盖已有正文时标记；命令 `preview/apply_chapter_outline_replans` + `dismiss_stale_material` + 维护页新旧章纲对照对话框（默认全不勾选）。
>
> **v0.66.0**：**续写检索接线**——`agency::retrieval`（节拍卡 → ≤200 字查询 → `embed_text_async` + `ports::VectorStore::search` → 【前文相关原文（检索）】只读块：排除当前章及以后、score 降序同章去重、≤4 条 × ≤240 字、块 ≤1200 字、摘录「【】」降级「「」」；失败静默降级）；注入点在 `write_beat_once` 的 continuity_blocks 生成后、`render_parts` 前（Bundle 区受保护段）；`AgencyCoordinator` 生产 `try_state` 取库 + `#[cfg(test)] for_test_with_store` 注入；开关 `AppConfig::continue_retrieval_enabled`（默认开）。
>
> **v0.65.4**：**无架构变更**——v0.65.3 的 CI 收尾（测试用例隔离：幕前 `useFrontstageStore` 为模块级单例，`FrontstageApp.latest-chapter.test.tsx` 的 `beforeEach` 复位 store 并等候选出，消除 Linux 上的 flaky）。
>
> **v0.65.3**：**幕前切章链路三处缺陷修复**（真机《帝国的烟火》第 2→3 章自动分章）——①`FrontstageApp.selectChapter` 的懒加载守卫 `lazyLoadingChapterIdsRef` 语义由「已尝试即永久封锁」改为「在途去重 + 可重试」（`finally` 释放；`opts.lazyLoadRetried` 仅用于中止递归重入，v0.26.6 防死循环契约不变）；②`RichTextEditor` 外部内容同步引入**文档身份（章 id）**：`chapterId` 变化时优先于「编辑器有焦点不强制 setContent」（W2-F1）与「Tab 接受后 30s 禁外部 setContent」（v0.24.9）两道守卫，并豁免 1s/3 次同步熔断计数——同章后台同步仍照旧让位于守卫；③`selectChapter` 不再无条件 `setGeneratedText('')`，改用纯函数 `isGhostDeliveredInContent`（`utils/textCleanup`）判定未确认幽灵续文是否已随新章正文呈现（整体/前缀或幽灵结尾），未呈现则保留 + 顶栏提示。契约：`RichTextEditor 切章正文同步` / 懒加载可重开 / 分章幽灵保留与清空 / `isGhostDeliveredInContent` 5 用例。
>
> **v0.65.2**：**主续写 system 提示词的文笔准则**——主续写路径的 system prompt 是 `prompts::assembly::CONTINUE_BEAT_SYSTEM`（内联常量，用户不可覆盖），非 `agency_lead_writer_system`；补第 7 条「文笔（人类文笔基线）」与对照示例，`DRAMA_BEAT_SYSTEM` 按剧本语域补「情绪用可见动作与台词演、台词允许语气词与重复『说』」（sepia 的按体裁校准）；契约 `continue_beat_system_carries_human_voice_doctrine` / `drama_beat_system_bans_unfilmable_interiority`。
>
> **v0.65.1**：**v0.65.0 收尾**——叙事架构层写入 `agency_outline_planner_system`（回声测试 / 因果松动一次 / 不要预支答案 / 不做「理解+接受+成长」三脚架收束 / 关系网稀疏 / 主题不直说 / 至多一条斜向次线），改写纪律写入 `writer_rewrite`（删优于加：不得更长更华丽、保留具体细节）；契约测试 `test_v0650_human_voice_doctrine_in_prompts` 锁定六个提示词的文笔基线要素。
>
> **v0.65.0**：**人类文笔基线**——`story_system::human_voice`（纯函数、0 LLM）把「AI 写多了 / 人写少了」的分布偏移量化为 `VoiceMetrics` + `VoiceFinding`（excess/deficit 两组）：`flat-rhythm`（段内连续 ≥3 句近等长，唯一跨语言方向一致的句法指标）、`mood-particle-absent`（有对话零语气词，中文人类密度 5 倍）、`embodied-only`（具身化 ≥3 且零平直命名）、`connective-stack` / `disyllabic-padding` / `fancy-speech-tags` / `abstract-wrapper` / `uniform-paragraphs`；**方向矛盾项不入规则**（标点密度、平均句长、段落数、词汇多样性）。注入三处：`agency::beat_card::render_writer_user_prompt`（`render_guidance_block_for_progress`：7 条固定准则 + 8 条手法池按已写篇幅轮换，置于末句锚点之前）、`agents::service::render_writer_system_from_bundle`（常驻准则追加，不受用户模板覆盖影响）、`agency::coordinator` 编辑器资产（`render_audit_block`，与 `prose_lint` 并列）。叙事架构层写入 `agency_outline_planner_system`（回声测试 / 不要预支答案 / 不做三脚架收束 / 关系稀疏 / 主题不直说），改写纪律写入 `writer_rewrite`（删优于加）。记录：`story_system::commit_service::auto_commit` 把发现并入 `review_result.issues`。校准：`prose_lint::lint_text` 的 `not-x-but-y` 改为聚集（≥2 处）才 blocking；`anti_ai::{check_emotion, check_dialogue, check_syntax, check_narrative}` 按实测方向重写（平直命名情绪不是缺陷、重复「说/道」是常态、感官密度低不是 AI 指纹、句法看离散度），并修复对话提取只认弯引号导致「」体例失效。
>
> **v0.64.12**：**自动后台重算 + 指纹感知**——V145 `scene_commits.summary_source_hash` + `chapter_summary::content_fingerprint`（剥标记后的 FNV-1a）；`recompute::{recompute_scoped, recompute_after_commit, should_auto_recompute, spawn_auto_recompute_if_stale}`（后台闸门 + 同故事并发去重 + 单轮章数上限 + `AppConfig::auto_recompute_after_edit` 开关），挂载点 `story_system::scene_service::schedule_commit_and_split` 的 auto_commit 成功分支；`SceneCommitRepository::set_summary_source_hash` 在 `auto_commit` 落库。
>
> **v0.64.11**：**物料失效重算 / 关系归一 / 摘要可见**——V143 `story_material_staleness` + `story_system::recompute::{mark_stale, list_stale, recompute_from}`（章节摘要按当前正文、分层摘要与全书纲要删旧重建、快照重写、`relation_retract::audit_unsupported_relations` 入质量债），`update_scene` 编辑即标记；`db::relation_kind::RelationClass`（受控词表 + 位标志）+ V144 两列回填，接入 `beat_card::compile_conflict` 与 `continue_director::{rel_is_kin, rel_is_spouse}`；`story_system::relation_retract::retract_relations_for_scene` 按 `kg_relations.evidence` 摘证据/删行；`chapter_summary::summarize_chapter_with_quality` 与 `segment_summary::SegmentRefreshReport` 把总结类失败并入质量债。
>
> **v0.64.10**：**冲突阶梯**——`agency::beat_card::{ConflictStage, conflict_line, previous_conflict_line}` 四阶梯（加压→升级→结账→余波），`compile_beat_card_located_prev(pool, story_id, content, loc, previous_outline)` 以当前场景的 `outline_content`（上一拍卡块）为阶梯依据，Append / observe / 批量三条路径接入；`ConflictMove.stage` 驱动 `compile_change_delta` 的必须改变项；`agency::beat_state::{conflict_outcome_landed, conflict_repeats_prior}` 两条探针缺口（升级未兑现 / 对峙原地复述，后者用新增的 `utils::text::TextUtils::char_bigram_similarity`）。
>
> **v0.64.9**：**续写不重演 + 投影恢复**——`agency::continue_assets::chapter_plan_from_scene_outline` （只剥节拍卡块形态，保留手写/刷新出的场景大纲）与 `chapter_plan_missing`；`agency::prose_ground::is_generic_next_node`（方法论兜底句不落库、不被下一拍采信）；`agency::persist::scene_fields_from_facts` 改为 `merge_current_scene_outline`（章纲前缀保留，卡块并入）；`agency::observe::set_chapter_plan_prefix`（Append 新章补章纲落库为前缀，coordinator `needs_plan` 触发 `generate_chapter_outline`）；`story_system::projection_writers::normalize_delta_items`（state/index 兼容 KG 实体/关系视图等四种 delta 形态，替代无生产者的历史反序列化目标）。
>
> **v0.64.7**：**角色生死状态持久化（死人不复活）**——`utils::death_text`（纯文本判定，`name_is_dead_in_text`/`dead_names_in_text`，含否定句豁免；从 agency 下沉为叶子模块，db 与 story_system 共用）+ `db::character_life`（`characters.life_status`/`death_chapter` 列读写、`mark_dead_on`/`revive_on`、`backfill_story` 存量回填、`annotate_physical_state` 标记）+ `story_system::life_status`（`refresh_after_text` 整章扫描、`dead_names`/`dead_marker_map` 供注入路径、`revive` 作者改判）。接入点：`commit_service::auto_commit` 与 `scene_commands::update_scene` 即时刷新；`agency::beat_card`（cast 排除 + 下一拍候选）与 `creative_engine::write_time_bundle`（角色卡「已死」标记）消费；`post_process` 单调守卫。V142 迁移加列并回填。
>
> **v0.64.6**：**人物称呼归一**——V140 `character_aliases`（UNIQUE(story_id, alias)）登记「称呼 → 人物」；`db::character_identity::{resolve_character_id, record_aliases, merge_characters}` 提供建行前解析（精确名 → 别称 → 称号形态）、同名幻影行自愈与合并（改线 character_states / character_relationships / scene_characters / scene_character_actions / character_knowledge_log / item_holdings，关系与场景关联去重，改写 scenes/scene_versions 的 `characters_present`/`character_conflicts` 名字 token，补齐保留行空字段）；`continue_director` 称号词表扩充 + `same_person` 新增「称号+名」形态；抽取 prompt 增「人物称呼归并」段与 `aliases`；V141 迁移按形态合并存量。

> **v0.64.5**：**一章一条 commit 的 UPSERT**——`SceneCommitRepository::upsert_pending`（配 `get_by_story_chapter`）取代 `init_commit` 里的裸 INSERT：同章已有 commit 时复用该行（保留 id，投影按 story+chapter 幂等重跑）、重置 `pending`、`COALESCE` 刷新 scene/chapter 挂载、清空派生字段（摘要 / review / 状态增量 / 投影状态），避免重新提交窗口内旧摘要被下游当当前章事实。修复真机 `UNIQUE constraint failed: scene_commits.story_id, scene_commits.chapter_number`。

> **v0.64.4**：**模型失败可见性与探测韧性**——`agency::coordinator::write_beat_once` 的模型调用失败不再降级成空文本（此前被「过短」分支接管，真实原因丢失），改为立即带原因失败；`model_gateway::executor` 新增 `should_attempt_after_probe_timeout`——起跑前 5s 探测超时的候选若已是**最后一个**则不再跳过、真打一次（自带 60s 超时与重试），后面还有候选时保持快速回退（单槽推理服务在忙时探测会排在生成后面，超时≠不可用）。`components/StreamOutput.tsx` 渲染前合并悬挂闭合引号。

> **v0.64.3**（未上传安装包，内容并入 v0.64.4）：**段首收尾符修复**——`format.ts::splitChineseSentences` 让句末标点后紧跟的收尾符归属本句（段首孤引号的源头）；新增段落级 `mergeLeadingClosingPunctParagraphs`（前端）与 `TextUtils::merge_leading_closing_punct_paragraphs`（Rust，供 V139 迁移），把段首闭合标点并回上一段，只认有方向的收尾符（ASCII `"` `'` 可能是开引号，保持原样）。`autoFormatText` 三条路径与 `textToParagraphsHtml` 统一走「孤段 + 段首」合并。

> **v0.64.2**：**关系不变量守卫**——`agency::continue_director::{sanitize_relations, sanitize_bundle_relations}` 在注入前拦下矛盾关系行（同一对人物既是血亲又判夫妻；单人被写成 ≥3 人配偶），人物锁【本拍人物关系】与关系表【角色情感关系】两条注入路径共用同一判定，`DirectorLock.relations_dropped` 承载被拦下的行并计入质量债（`continue_relations`）。配套修掉配偶启发式的整串匹配 bug（改为逐段匹配对方姓名 + 配偶信号）与落库覆盖策略（只允许修脏 / 填空，不覆盖既有的父子 / 兄妹 / 同僚）。探针遗留缺口改入质量债（`continue_probe`）。

> **v0.64.1**：无架构变更（landing 兜底版本与测试加固；发布流程修正为 GitHub + Cursor 代理双 remote 推送）。

> **v0.64.0**：**声明式投影路由表**（P3-F）——`projection_writers::{CommitArtifact, ProjectionWriterKind, PROJECTION_ROUTES}` 把「提交产物 → 投影 writer」变成纯数据表；`get_projection_writers` 按表构造（漏接线告警）、`projection_status_keys()` 派生 commit 状态键（新增 writer 自动进 pending 初始化）、`route_summary` 记录每次提交的路由摘要（on/off + 激活 writer）供审计。异步 writer（vector / kg）在表内以 `deferred` 声明，执行仍由 `apply_commit` 的 future 完成——行为保持的重构。前端新增「运行维护」页（`pages/Maintenance.tsx` + `hooks/useMaintenance.ts`）：质量债 / 待确认 / 文风偏好 / 成本四 Tab，配套命令 `list_style_preferences` / `set_style_preference_status`。修复 `llm::cost` 的 deny 级 clippy 问题（曾阻塞 v0.63.0 发布）。

> **v0.63.0**（P3 工程纪律）：**V138** 三表——`quality_debts`（UNIQUE(story,chapter,detail) 幂等；`story_system::quality_debt`，coordinator 的 spawn_editor_qc 在 RevisionRequired/salvage/异常降级时记账）、`story_checkpoints`（UNIQUE(story,chapter)；`story_system::checkpoint` 在段摘要刷新的 10 章边界写快照，`query_as_of` 用 append-only 知情流水 + `reveal_chapter` 做「截至第 N 章」回溯，物品账本标注 current_only）、`pending_reviews`（UNIQUE(story,kind,subject)；ingest 对 importance ≥7 的世界规则入队，确认前不作硬约束）。`story_system::compass` 确定性派生终局方向/活跃长线/进度并经 continuity_blocks 注入。命令：list/resolve_quality_debts、query_story_as_of、list/resolve_pending_reviews。组合契约见 `tests::three_rulers_contract_test`。**未实施**：P3-F 声明式投影路由表。

> **v0.62.0**（P2 文本质量与成本）：`story_system::prose_lint`（纯规则引擎，blocking/advisory 两档）在 `auto_commit` 并入 review 记录、在 editor_qc 预注入核对块。**V137**：`foreshadowing_tracker` 增 `evidence/strength/subtlety/related_foreshadow_ids`（`ForeshadowingRecord` 同步暴露 target_start/end 与 evidence，注入话术按计划窗口分档）；新表 `style_preferences`（UNIQUE(story_id, pattern)）承载作者文风偏好——`story_system::style_learning` 在 `update_scene` 人类编辑后防抖 120s、单故事单处理器（PENDING/RUNNING 两个进程内表）提炼（资产 `style_delta_extraction`，标签「后台风格提炼」），`render_style_block` 经 continuity_blocks 进入续写资产。`llm::cost` 按故事聚合 llm_calls 并提供零增量计费盲区检测，命令 `get_story_cost_summary`。

> **v0.61.0**（P1 记忆质量）：**V136** `story_segment_summaries`（level segment/book，UNIQUE(story_id,level,segment_index)）承载段摘要与全书纲要；`story_system::chapter_summary` 把 commit 摘要升级为 LLM 语义摘要（`parse_summary_response` 形态校验，失败回退截断，标签 `background-summary`）；`story_system::segment_summary` 负责段数学（`completed_segment_count` / `segment_bounds`）、区间章摘要收集、段/书摘要生成与 `spawn_refresh_after_commit` 后台补齐（挂接 `schedule_commit_and_split` 的 commit 成功分支）。`memory::orchestrator::adaptive_summary_window`（10/5/3）替换写死的 3 章窗口，工作记忆按书长注入最近段摘要与全书纲要；`render_story_so_far_block` 经 `write_beat_once` 的 continuity_blocks 进入续写资产【故事纲要】。

> **v0.60.0**：P0「三把尺子」。**V135** 四张表：`story_timeline_events`（objective_fact / reader_knowledge / reveal_status 三层信息分离）、`character_knowledge_log`（知情变更审计）、`item_holdings`（物品归属账本）、`cascade_impacts`（改稿影响，batch 分组 + decision/stale 状态）。**知识边界**：ingest 新增 `knowledge_updates`/`timeline_events` 抽取并落库（`memory::continuity::persist_*`），secrets 不再是 COALESCE 冻结值；续写侧 `render_continuity_blocks` 注入【本拍信息差】【未公开真相】（`planned_text_for_card` 豁免计划内揭示），`detect_knowledge_leaks` 经 `continuity_probe_gaps` 接入 `write_beat_once` 探针，editor_qc 预注入疑点清单；`domain::asset_snapshot::CharacterStateSnapshot` 保留 secrets，adapter 不再丢弃。**物品归属**：`persist_item_holdings` 按 (story,item) upsert；`detect_possession_conflicts` 探针（使用动词窗口 + 当场转手豁免 + 遗失物再现）。**级联**：`creative_engine::cascade_rewriter::impact_report`——`compute_mention_impacts`（下游 + 无处不在实体过滤，`score = Σconf × √count`）→ `persist_impacts` → `scan_conflicts_with_llm`（提示词资产 `cascade_conflict_scan`，label「后台级联扫描」静默）→ `SyncEvent::CascadeImpactDetected`；`SceneIngestor::spawn_ingest_now` 完成后自动 spawn，四命令（list/ignore/reanalyze/trigger_for_impact）经 handlers 注册；前端「级联中心」页只呈现与决策，**不自动改写后文**。

> **v0.59.4**：无架构变更，修正发布纪律：发布 tag 增加「必需文档已更新」门禁；landing 兜底版本回退到网站上真实存在的版本（Apple 公证协议未签署 → 0.59.x 尚未发布，兜底不得指向 404）。

> **v0.59.3**：`story_outlines` 加 `source`（V134）。作者手写/确认（`user_created`）时：创世 `materialize` upsert 带 `WHERE source <> 'user_created'` 不覆盖；资产回流 `sync_story_delta` 跳过不追加；`StoryOutlineRepository::update` 仅在带内容时打标。存量行 `unknown`（机器仍可精炼）。删死模块 `memory/hybrid_search.rs` 与 capability 死权限 `http:default`。

> **v0.59.2**：`useScenePersistence` 增加载入期空写保护（`markSceneContentLoaded` + `isEmptyEditorHtml`）：后端非空正文载入后，编辑器自带空文档（`<p></p>`）不得落库覆盖；首次非空保存自动解除。`narrative::strip_whitespace_trailing_commas` 修 `,` + 换行 + 闭合括号。E2E 提升为阻塞门。

> **v0.59.1**：无架构变更（对齐新版 nightly rustfmt，106 文件纯折行）。

> **v0.59.0**：迁移框架记内容校验和 + 集合水位线（`schema_migrations.checksum`，V132）；迁移目录只在源码树取（构建产物路径被剔除）。后台资产回流/质检注册 run 级附属取消标志并入 run 预算（`AGENCY_ANCILLARY_FLAGS`）。续写质检结果事件带 `mode`/`chapter_number`，幕前可一键走 `auto_revise(revision_type=editor_qc)` 修订本章。删故事级联清理 `agency_*`/`ingest_jobs`/`llm_calls`；`agency_activity_log` 30 天保留。`FrontstageApp` 保存链抽为 `useScenePersistence`。v0.58.0 的戏剧工艺与短剧格式不变量不变。

> **v0.58.0**：戏剧工艺来自 AI-drama-pound（MIT），不嵌对方进程。`SceneBeatCard.change_delta` 0 LLM 编译。`assemble_continue_beat_for` 按 `stories.story_format` 选 `CONTINUE_BEAT_SYSTEM` 或 `DRAMA_BEAT_SYSTEM`。`probe_increment_ex` 复述近文 + 未兑现改变项才 gap。`CreateStoryRequest` 不加字段；创世后 `update_story_format`。续写 `tools=None`、`scenes.content` 真相源不变。v0.56.2 孤引号 / fail-open 不变量不变。
>
> **v0.56.2**：`mergeHangingClosingPunct` / `merge_hanging_closing_punct` 跳过换行与闭合标点之间的空白/全角缩进/零宽字符。`autoFormatText` 空行路径也跑 `mergeLoneClosingPunctParagraphs`。后台 `editor_qc_done_detail` 固定「后台审查」，不合格走 toast。v0.56.1 探针不变量不变。
>
> **v0.56.1**：`subject_split_gaps` 改为同一人 ≥2 个称呼独立出现即缺口（不再只认「则/蜷缩」）。`dead_acting_gaps`：锁里已死之人点名后 80 字内眼睛/锁定/审视则缺口，尸体窗口除外。续写 `tools=None` 不变。v0.56.0 导演锁不变量不变。
>
> **v0.56.0**：续写 `write_beat_once` 在 `complete()` 前编译 `DirectorLock`（Rust 必跑，Producer enrich 可选、失败回退 Rust）。主创 `tools=None`。冻结快照含锁。`probe_increment` 拦拆身/亲缘写反，不罚沉默在场。`materialize_assets` 先角色后关系、同对 upsert。`ensure_assets` 在 ≥2 角色且关系表空时 `ensure_relationships`。不 DELETE 角色行。v0.55.0 短合同 / 冻结不变量不变。
>
> **v0.55.0**：`catalog_for_role` 只注入工具名+一行，JSON Schema 仍走 `GenerateRequest.tools`。`asset_read` 按名取本故事全卡。`ContinueFreezeMap` 在一次 `write_beat_once` 内冻结节拍卡/user。`CONTINUE_BEAT_SYSTEM` 为 11 行操作合同 + 三条对错范例。续写 `tools=None` 不变量不变。v0.54.0 原生 tool_calls 不变量不变。
>
> **v0.54.0**：Agency ToolLoop 原生 function calling。`GenerateRequest.tools` 经网关透传到 OpenAI / Ollama `/api/chat` / Anthropic；`resolve_loop_action` 原生优先、文本 JSON 回退。续写 `write_beat_once` 的 `tools=None`，适配器请求体不含 `tools` 字段。不改 PersistMode / 三档路由 / `scenes.content` 真相源。v0.53.6 高潮不重演不变量不变。
>
> **v0.53.6**：近文死亡检测把已死之人移出节拍卡行动阵容；`compile_next_node` 跳过已在正文完成的行刺高潮；`probe_increment` 拦把已死者再刺一次。不改 PersistMode / Agency 唯一续写路径。v0.53.5 大纲确认框不变量不变。
>
> **v0.53.5**：含大纲的 `asset_refresh` 返回 `asset_refresh_draft`，确认前不写 `story_outlines` / `scenes.outline_content`。`confirm_asset_refresh` 按手改落库。重写再走 `smart_execute`。纸面只读不变量不变。v0.53.4 写/生成宾语是大纲的形状检测不变。

> **v0.53.4**：`looks_like_asset_refresh_shape` 在写/生成的宾语是大纲时成立，不再要求出现「正文」。`apply_asset_refresh_override` 仍盖掉续写兜底。「写后续」「按照故事大纲写后续」「根据正文重新生成下一章」不进本作业。v0.53.3 幕前弹窗与纸面只读不变量不变。
>
> **v0.53.3**：`summarize` 把落库大纲正文带回 `final_content`；幕前 `result_kind=asset_refresh` 弹「已按正文重写设定」，仍不 `appendAiContent`。`build_refresh_prompts` 对「后续」要求从章末下一拍写，禁止复述开场。v0.53.2 键值散文解析不变量不变。
>
> **v0.53.2**：`parse_refresh_payload` 在 JSON 失败后解析无花括号键值散文（`story_outline:` / `scene_outline：`）。salvage 覆盖仅场景大纲。`looks_like_asset_refresh_shape` 认「重新生成」且须点名资产。v0.53.1 对象大纲不变量不变。
>
> **v0.53.1**：`parse_refresh_payload` 不再要求 `story_outline` 为字符串。对象走 `normalize_outline`；中文键别名；仅故事大纲时散文 salvage。解析失败打 warn 预览。v0.53.0 路由与纸面只读不变量不变。
>
> **v0.53.0**：幕前「按正文重写设定」在 `smart_execute` 判断 Agency Append **之前**走 `agency/asset_refresh.rs`。`AssetTaskType::AssetRefresh`；Producer `complete_json`（WorldBuilding/Tool 档），无 writer、无 tool_loop、不创建挡住续写的 run。落库只写点名靶：`story_outlines` 整份替换 + cap；角色/世界观源感知合并；场景大纲 `merge_current_scene_outline`。禁止 `update_scene.content`。前端 `result_kind=asset_refresh` 不 `appendAiContent`。v0.52.0 拍级分层不变量不变。
>
> **v0.52.0**：拍级编译器引进 OpenViking 式分层与轨迹，不嵌其运行时。`PRIOR_CAST_CHAR_CAP=1500`；任务文案点名准入；在场/冲突 L2、其余准入 L1；`story_outlines` 回流封顶。不改 `WriteTimeBundle::to_prompt()`。
>
> **v0.51.6**：`GatewayExecutor::generate` 在 `select_candidates` 角色置顶之后，不再把当前活跃/创作模型抬回工具档、后台档链头。创作档仍置顶。主创→Creative，管理→Tool，编辑审计与资产回流→Background。无落库变更。
>
> **v0.51.5**：进行中的 Agency 续写（`active_run`）不是 UserAction 中断。`AgentInterruptionModal` 对此错误不渲染；二次点击不盖纸面。无路由/落库变更。
>
> **v0.51.3**：`condense_story_outline` 切断规划提纲后再注入续写；`write_beat_once` 过短重试受剩余 deadline（90s）约束；网关 `CANCELLATION` 终止候选链。v0.51.2 节拍卡切断不变量不变。
>
> **v0.51.2**：`detect_and_strip_bare_cot` 增加节拍卡/约束清单强切断（全文扫描，从首个命中行切到文末）。续写 `CONTINUE_BEAT_SYSTEM` 禁止输出任务分析。sanitize 清空后既有 write_beat 过短重试仍生效。无路由/落库契约变更。v0.51.1 墨纸按钮不变量不变。
>
> **v0.51.1**：幕前取消键 / 发射键卸掉 macOS WKWebView Aqua 原生按钮外观（`appearance-none` + flush CSS 双杀）。无架构/生成链路变更。v0.51.0 观察不变量不变。
>
> **v0.51.0**：手写/粘贴正文触发三角色观察。`agency/observe.rs` 与自动分章同一 30s 空闲窗口；`decide_post_commit_work` 分流 Observe / Ingest / Skip。观察 run id=`observe-{story_id}`，status=`observing`/`idle`（不用 pending/running，以免撞 V109）。主创不写 `scenes.content`、不加续写拍数。编辑 `bg-observe-editor` 静默且不发 `genesis-qc-result`。禁止 `observe` → `story_system`（由 scene_service 调观察）。验证：`cargo test --lib` 1463 passed / 2 ignored（+9）；`npx vitest run` 592 passed / 3 skipped（+1）。v0.50.2 分章标题/Append 前缀守卫不变量不变。
>
> **v0.50.2**：自动分章重排后派生标题跟随 `chapter_number`（`is_generic_chapter_title`）；幕前 `displayChapterTitle` 对「第N章 / 第一章」按章号显示。`append_base_content`：DB 为客户端前缀且多出 ≥200 字时用截断后的 DB，避免把溢出写回。V130 修存量标题。不自动删除已重复正文。验证：`cargo test --lib` 1454 passed / 2 ignored（+4）；`npx vitest run` 591 passed / 3 skipped（+1）。
>
> **v0.50.1**：自动分章后幕前 `sceneId` 曾回落 `chapter.id`，Agency Append 在 scenes 表找不到并误报「请先打开一个章节」。分章切章补拉 `get_chapter_scenes`；`resolve_append_scene_id` 与 `update_scene` heal 同口径（id 是 scene 原样，id 是 chapter 则取该章关联 scene），贯穿 `run_continue_inner` 与 `persist_append`。禁止猜最新有内容场景。验证：`cargo test --lib` 1450 passed / 2 ignored（+1）；`npx vitest run` 590 passed / 3 skipped。v0.50.0 三角色闭环不变量不变。
>
> **v0.50.0**：续写三角色闭环。`agency/continue_loop.rs` 把后台活动写入 `agency_activity_log`（spawn 即 start，退出必 done）；Append 后把 BeatCard 投影到当前 run Asset 区，ingest 再补正文接地的角色/故事/世界观。`scenes.outline_content` 写成 `【当前场大纲】`，`compile_next_node` 优先读 `下一拍`；ingest 见该标记不覆盖。`load_open_review_issues` 跨 run 取最多 2 条 `gate:revise` 进节拍卡。不改 `WriteTimeBundle::to_prompt()`，不接 ContextPrioritizer，不 DELETE 脏角色行，不自动改写已落库章节。验证：`cargo test --lib` 1449 passed / 2 ignored（+13）；`npx vitest run` 590 passed / 3 skipped（+2）。真机未跑，不得宣称唱反调已修复。
>
> **v0.49.1**：卸掉幕前划词浮条。`RichTextEditor` 不再挂载 `AiSelectionActions`；组件从 `components/ui/ai/` 删除。选区只服务右键菜单与 `insertText` 当前选区替换。底部 `AiPromptBar` 仍是改写入口。v0.49.0 续写正文真相源不变量不变。验证：`npx vitest run` 588 passed / 3 skipped（−17）。无 Rust 逻辑变更。
>
> **v0.49.0**：有实质正文时资产真相源是 `scenes.content`，不是书名。`agency/prose_ground.rs` 姓名门闩 / `outline_is_grounded` / 默认 `scene_structure`。`ensure_assets` 跳过标题发明 Producer tool_loop；`producer_out.aborted` 不 Err。`ensure_story_outline` 有正文走方法论归纳。`compile_next_node` 未接地当空。`probe_increment` 拦场外开篇。不改 `WriteTimeBundle::to_prompt()`，不接 ContextPrioritizer，不 DELETE 脏角色行。验证：`cargo test --lib` 1436 passed / 2 ignored（+18）。真机未跑，不得宣称唱反调已修复。
>
> **v0.48.1**：划词浮条 `AiSelectionActions` 改为 ≥4 字且 `mouseup` 后才挂载；idle 默认无 `<input>`（点「指令」才展开）。Esc 塌选区。写作主路径不再被改写条挡住。v0.48.0 续写镜头/落库不变量不变。
>
> **v0.48.0**：续写按镜头在场。`PRIOR_CAST_CHAR_CAP=500` 与散文近文 1800 分离；`compile_beat_card` 不再按角色表补位；`compile_next_node` 吃当前正文，跳过不点名本拍在场者的书大纲句；`persist_append_inner` 底稿取 DB 与客户端更长者；`probe_increment` 在 `NewScene` 时不罚丢掉已在场者；幕前连续续写先 `appendAiContent` 未确认幽灵。验证：`cargo test --lib` 1418 passed / 2 ignored（+5）。v0.47.0 债务兑现 / 节点不回绕 / 事实写回不变量仍成立。
>
> **v0.47.0**：续写质量闭合。`touch_refresh_beats` 只在正文兑现冲突/阵容/地点时刷新；`compile_next_node` 禁止回绕大纲首句；`compile_conflict` 只点名本拍 cast；`persist` 写回增量点名（`match_character_names` 含别名）；`write_beat_once` 过短回退复用 `assemble_continue_beat`，不调用创世 `writer_prose_fallback`。新增 `agency/beat_state.rs`：状态网头尾双锚、末句锚点降权、探针至多一次 `complete()`。`render_continue_assets` 拼接 `active_conflicts`/`character_goals`。NextChapter 装配先算 `SceneUpdate` 再开写事务（避免持 tx 时 `pool.get()` 读 scenes 触发 SQLite unlock_notify 死锁）。不改 `WriteTimeBundle::to_prompt()`、`ExpansionDebt::quota_text()` 原文、`PersistMode`。验证：`cargo test --lib` 1413 passed / 2 ignored（+22）。v0.46.0 传统色不变量不变。

> **v0.46.0**：传统色主题。12 id（`zhuqing`…`hanxiulv`）各一份亮纸（幕前）+ 一份暗机械（幕后）。存储 `storymoss-color-theme-front` / `-back`；事件 `{ surface, id }`。不变量：幕前 `gold === terracotta`；幕后 `--cinema-gold` 为该色暗面 brand，印色只进 `--cinema-velvet`；改幕前不写 back、不 `applyBackstageTheme`。`--ai-accent-tint` / `--ai-on-accent` 跟随当前窗。不引入 `--dsw-*`。验证：`npx vitest run` 601 passed / 3 skipped（+11）。v0.45.1 续写前文双窗不变量不变。

> **v0.45.1**：续写前文窗口。`slice_prior_prose` 先 `strip_editor_markup`；短章全文，长章开篇 600 + 近文 1800。`compile_beat_card`「末段已在场」改看 `prior_tail_for_cast`。`ending_anchor` 用纯正文。`apply_asset_budget` 裁【前文】从尾截。不叠更早几章正文。验证：`cargo test --lib` 1391 passed / 2 ignored（+6）。v0.45.0 组装器不变量不变。

> **v0.45.0**：提示词运行时组装。`prompts/assembly.rs` 的 `assemble()` 只按槽位拼接 `Layer` 文本，不依赖 `agency`。创世 `writer_first_chapter` / `writer_prose_fallback`、续写 `write_beat_once`、`ToolLoop::run` 的 head 经工厂接线；上下文仍由 BeatCard / `render_writer_user_prompt` 编译。`WriteTimeBundle::to_prompt()` 不动。场景预览默认 `agency_continue`，`timesliced`/`trishot_call3` 映射热路径。architecture_guard：`prompts` ↛ `agency`。验证：`cargo test --lib` 1385 passed / 2 ignored（+18）；`npx vitest run` 590 passed / 3 skipped。v0.44.1 输入无原生描边不变量不变。

> **v0.44.1**：幕前 flush 输入去掉 WKWebView `<textarea>` 原生 inset 边（`appearance-none border-0 shadow-none` + CSS 双杀）。v0.44.0 只拆了外壳卡片，测试未锁输入框本身。验证：`npx vitest run` 590 passed / 3 skipped（+1）。无 Rust 逻辑变更。

> **v0.44.0**：墨纸 / 机械视觉定向进化补齐。幕前输入壳去掉顶边与毛玻璃；霞鹜 Medium 独立 woff2（v1.250 Bold 映射 CSS 500）；纸 `--parchment*` hue 95；选区陶土 22%；顶栏图标按钮 press/淡彩。幕后 warm cinema 850–500 三方同色相；Panel inset 顶高光；`--transition-spring` 0.5s，接线带 `motion-reduce`；侧栏选中无金框。纯前端，`--ai-*` 17 变量名不变。验证：`npx vitest run` 589 passed / 3 skipped（+11）。v0.43.0 flush / 本地 Regular / 陶土发射不变量不变。

> **v0.43.0**：墨纸 / 机械视觉定向进化。幕前 `AiPromptBar` 增加 `flush` 变体（底栏一层纸面、陶土淡彩发射、取消无 pulse）；霞鹜文楷 `@font-face` 本地 woff2，去掉 HTML 字体 CDN。幕后 token / `backstageThemes` 对比与阴影收软；`--transition-press`；空态 `EmptyHint`。纯前端，`--ai-*` 17 变量名不变。验证：`npx vitest run` 578 passed / 3 skipped（+22）。v0.42.0 续写资产选取不变量不变。

> **v0.42.0**：续写按拍选取资产。Agency 热路径不再调用 `WriteTimeBundle::to_prompt()` 全量倾倒；新增 `agency/continue_assets.rs`（0 LLM）按 SceneBeatCard 准入名单渲染完整卡（≤8）、未上场一行名单、大纲去重、前文 800 字、资料预算 6000。`to_prompt()` 仍供改写 Full 路径使用。验证：`cargo test --lib` 1367 passed / 2 ignored（+13）。v0.41.2 超窗跳过与单章不回落 tool_loop 不变量不变。

> **v0.41.2**：续写超时止血。`GatewayExecutor::generate` 候选循环用 `candidate_fits_prompt`（`prompt_chars/2` + 256 token 补全预留）跳过装不下当前提示的模型，补上路由器 `estimated_input_tokens==0` 与活跃模型插回首位后的漏洞。`write_beat_once` 散文回退失败直接返回，单章不再回落 `write_chapter` tool_loop（批量续写仍走该路径）。验证：`cargo test --lib` 1354 passed / 2 ignored（+4）。v0.41.1 核验不变量不变。

> **v0.41.1**：对照设计核验后的续写加固。`write_beat_once` 在单次 `complete()` 后走 `sanitize_novel_output`，自重复 ≥8% 再 complete 一次；`execute_writer` 经 `resolve_rewrite_generation_mode` 只选 Fast/Full，历史 time_sliced/tri_shot 映射过去，永不选 TimeSliced/TriShot；`should_agency_append_continue` 在有划词选区时禁止 Append。测试环境 `finalize_session` 跳过 LLM 摘要。验证：`cargo test --lib` 1350 passed / 2 ignored（+5）；`npx vitest run` 556 passed / 3 skipped。v0.41.0 路径不变量不变（创世/续写只走 Agency；幕前 Append；幕后 NextChapter）。
> **v0.40.0**：AI 原生组件库 P3（数据展示）+ P4（收尾），设计文档 P1-P4 四阶段全部收官。①P3：6 个数据展示组件（AiSearchList/AiCodeBlock/AiDiffTable/AiFilterTable/AiRecordsTable/AiInsightCards）适配为受控组件入库 `src-frontend/src/components/ui/ai/`，逐点替换幕后落点（PromptsPanel 搜索计数区与分组列表、UsageStats 分组筛选/最近调用表/统计卡、AgencyEval 检查点对比/双表/统计卡、Logs 级别筛选、TracingPanel/Mcp/Skills/IntentionGraphDiagnostics 裸 pre/JSON 块）；沿用 P1 令牌桥零扩令牌，liveline 以组件内嵌 SVG MiniLineChart 静态快照替代；「AiChat」经勘察关闭（ChatComposer 为 AiPromptBar 严格子集、无多轮对话场景）。②P4：删除 P1-P3 替换残留 TS 13 处与 frontstage 死 CSS 约 40 类、历史死件 8 件；新增第 17 个语义令牌 `--ai-on-accent`（替换四组件 text-white 直写），`/N` 透明度修饰符失效 13 处改 color-mix 内联；AgencyEval/AgencyStudio/AgencyLearning 浅色页令牌化（gray 映射固化为约定）。纯前端，无后端改动。验证：`cargo test --lib` 1328 passed / 2 ignored（不变）；`npx vitest run` 556 passed / 3 skipped（+33）。
> **v0.39.0**：AI 原生组件库 P1+P2 共 10 组件 + 保存 UNIQUE 修复。①P1 生成体验五件套（AiLoading/AiThinking/AiStreamingText/AiPromptBar/AiApprovalCard）与 P2 代理与任务五件套（AiContextCards/AiToolChips/AiRecommendationCard/AiTaskRows/AiSelectionActions）适配为受控组件入库 `src-frontend/src/components/ui/ai/`，逐点接入幕后/幕前落点；全部组件只引用 `--ai-*` 语义令牌（幕后 tokens.css / 幕前 frontstage.css 各自定义），不引新依赖，纯前端无后端改动。②保存修复：幕前自动分章等场景持过期 `chapter.id` 作 sceneId，自愈补建逻辑盲目 INSERT 撞 `UNIQUE(story_id, sequence_number)`；改为章节已有关联 scene 时重定向 update、序号被占时取 MAX+1 补建（`scene_repository.rs::heal_missing_scene_in_tx`）。验证：`cargo test --lib` 1328 passed / 2 ignored（+2）；`npx vitest run` 523 passed / 3 skipped（+68）。
> **v0.38.2**：代理工作室实时动态持久化 + 前端轮询。v0.38.0 将 agency 事件监听提升到常驻 `App.tsx` 顶层 + 全局 `agencyActivityStore`（Zustand，cap 200，无 persist），接线正确但用户仍看不到实时动态。根因：活动事件（`agency-agent-activity` / `agency-run-progress`）纯内存，macOS 隐藏 WKWebView 窗口事件送达不可靠，事件丢失即永久丢失。修复：①新增 `agency_activity_log` 表（V129 迁移），`emit_activity` / `emit_progress` 在 `app.emit()` 后 `tokio::task::spawn_blocking` fire-and-forget 写 DB（不阻塞创世流程，失败仅 `log::warn!`）；②新增 `agency_list_activities` Tauri 命令（`run_id` -> 按 `id ASC` 返回 `Vec<AgencyActivityLogEntry>`，limit 200）；③前端 `AgencyStudio.tsx` 新增 `useQuery(['agency-activities', runId], listActivities, { refetchInterval: 3000 })` 3s 轮询，DB 活动事件为主源，live store 事件补充轮询间隔内新事件（按业务键 `role|action|detail` / `phase|status|message` 去重）；④`App.tsx` 事件监听 + `agencyActivityStore` 保留不变（双保险）。验证：`cargo test --lib` 1326 passed / 2 ignored（+1）；`npx vitest run` 455 passed / 3 skipped。
> **v0.38.1**：修复续写伏笔账本多字节中文切片 panic（文思活跃模式）。`foreshadowing_service.rs` 构造伏笔账本 title 预览时 `&content[..30]` 按字节切片，中文 content 的 byte 30 落在三字节字符内部 -> Rust UTF-8 panic -> 续写 bundle 加载失败（文思活跃连续续写读伏笔账本，每次必炸）。改为按字符数截取（`chars().take(30)`）；同类 `post_process.rs` 两处 `&draft_content[..8000/6000]` + `intent.rs` `&content[..min(200)]` 改 `floor_char_boundary`（保留字节预算，切点回退最近字符边界）。验证：`cargo test --lib` 1325 passed / 2 ignored（+1）；纯 Rust 修复。
> **v0.38.0**：代理工作室实时显示修复与三 Agent 完善。①修复幕后 AgencyStudio 未打开时创世/续写事件丢失、打开后空白等待：agency 事件监听从条件挂载的页面提升到常驻 `App.tsx` 顶层，新增全局前端 store `src-frontend/src/stores/agencyActivityStore.ts`（对标 backendActivityStore 的单例无 persist 模式，activities/progress cap 200），页面未开不再丢实时动态，打开即见；跨故事切换时 activeRunId 按 storyId 校正。②三 Agent（主创/管理/编辑审计）事件信号补齐（`agency/coordinator.rs`）：概念/资产/首章/资产补齐/装配 start/done 全路径配对（含 legacy 与快速路径单点覆盖）；修复 legacy 概念完成信号角色标注（LeadWriter→Producer）；后台质检黑板写入实时推 `agency-board-changed`。③前端打磨：幕前动词映射补全；幕后时间线去重改业务键。④续写熔断不丢稿：行为已由 65d90b5（v0.30.30）实现，本档补齐流程级测试。验证：`cargo test --lib` 1306 passed / 2 ignored（+5）；`npx vitest run` 421 passed / 3 skipped（+17）。
> **v0.37.0**：资产回流——后台资产 agent（IngestPipeline）对已生成正文生效。此前提取结果只写 kg 记忆层，续写 writer 只读生产资产表，两不相通。①提取 prompt（`resources/prompts/memory/memory_content_analysis.md`）升级为写作级字段并与 schema 严格对齐（角色情感画像 / 双向情感关系 / 世界观增量 / 场景大纲 / 故事增量）。②新增**资产桥** `memory/asset_bridge.rs`——memory 层 → 生产资产表的单向桥：提取结果 upsert 进 characters / character_relationships / world_buildings / scenes.outline_content / story_outlines，新登场角色自动注册；源感知合并——只精炼机器来源（ingest/agency/auto_placeholder），用户手工编辑（user_created/manual）永不覆盖。③Agency 续写路径接入：每章正文落库后后台 `spawn_asset_ingest` 自动跑提取（含 KG 持久化）；orchestrator/TriShot 路径经 `run_ingest` 自动生效。④并发安全：per-story 进程内锁 + `BACKGROUND_LLM_SEMAPHORE` 后台串行化；提取失败不致命，绝不影响正文落库。验证：`cargo test --lib` 1301 passed / 2 ignored（+14）；`npx vitest run` 404 passed / 3 skipped（无前端逻辑变更）。
> **v0.30.46-48**：创世持久化链路审计修复 + issue #13/#14/#15 批量修复。**v0.30.46**（创世正文未即时保存与资产缺失）：前端两条创世路径补 `setTimeout(flushSceneSave, 0)` 补偿保存；`agency/coordinator.rs` 场景装配 create+update 合成单事务 + 空正文校验；`generate_chapter_outline` 写黑板身份 Producer→LeadWriter；`orchestrator.rs` 创世成功臂回读空正文即报错；`scene_repository.rs` 空串 content 归一 None 防覆盖；`agency/materialize.rs` 新增 foreshadowing 落库 + item_type 别名归一化 + characters upsert。**v0.30.47**（issue #13/#14 角色谱静默失败）：`agents/novel_creation.rs` 角色谱/文风/首场景改 `extract_and_sanitize_json` 健壮解析 + 去 unwrap + warn 日志；`llm/service.rs` `prompt[..200]` 字节切 UTF-8 panic（llm_calls 永不落库根因）改 `chars().take(200)`；向导三卡片 `isGenerating` 防重入；拆书页 4 处 toast 改 `extractMessage`。**v0.30.48**（issue #15）：向导策略加载中误显失败文案改转圈动画；快速创作简介为空先确认。验证：`cargo test --lib` 1098 passed / 2 ignored；`npx vitest run` 352 passed / 3 skipped；`tsc`/`fmt` 全绿。
> **v0.30.45**：修复文思活跃模式续写提示词泄露（LLM 思维链泄露到正文）。根因四层叠加：①`llm/openai.rs` 的 `resolve_content`（v0.30.25 引入，当时为修复 DeepSeek 推理模型空 content 静默失败而加的 `reasoning_content` fallback：`Message`/`OpenAiDelta` 结构体加 `reasoning_content: Option<String>` 字段，非流式/流式在 `content` 为空时 fallback 到 `reasoning_content`）在 `content` 为空时错误回退到 `reasoning_content`（CoT），把思维链当正文返回--当推理模型把全部 token 预算花在 CoT 上时 `content` 恒为空，fallback 恰好把 CoT 当作"正文"投递给前端；②`max_tokens: 2048` 对推理模型过小，CoT 耗尽全部 token 预算导致 `content` 恒为空、整段被 CoT 占据；③`sanitize_novel_output`（v0.23.36 引入，逐行去 markdown/截断尾部元评论/剥离前导过渡语/去整行小节标题批注）无法识别裸 CoT 思维链（无固定围栏/标记，纯推理行）；④writer 提示词从未显式禁止推理输出。修复：①移除 `resolve_content` 的 `reasoning_content` 回退（`content` 为空即返回空，不再用 CoT 兜底--v0.30.25 的 fallback 本是为避免"空 content 静默失败"，但推理模型空 content 多因 CoT 耗尽预算，fallback 反而把 CoT 当正文，弊大于利）；②`max_tokens` 2048 -> 4096，给推理模型留足正文预算；③新增 `detect_and_strip_bare_cot`（检测 ≥3 条 CoT 信号行触发剥离），接入 `sanitize_novel_output` 后处理；④writer 提示词新增反推理指令（禁止输出思考过程/推理链）。验证：`cargo test --lib` 1091 passed / 2 ignored（+4）；`npx vitest run` 352 passed / 3 skipped；`cargo clippy --lib` 539（零新增）；`tsc`/`fmt`/`architecture_guard`/`format:check` 全绿。
> **v0.30.44**：修复文思活跃模式续写报"生成过程异常结束，未收到有效内容"。根因：`smartExecuteInFlightRef.current = false` 在 smartExecute resolve 后、内容处理前被提前清除（`handleRequestGeneration` line ~3231 + `handleSmartGeneration` line ~4194）--后台活动同步回调（`useBackendActivityStore` 订阅，100ms 防抖，`startTransition` 包裹 `setIsGenerating`）在内容处理期间（isAlreadyPresent 检查 / active mode 追加 / appendAiContent 同步步骤）把 `isGenerating` 置 false，触发安全网 effect（`!isGenerating && smartExecuteNeedDiagnosticRef.current && !lastGenerationCancelledRef.current` -> `captureDiagnosticInfo('生成过程异常结束，未收到有效内容')`）误报。`handleRequestGeneration` 活跃模式分支还错误地走了打字机幽灵文本（`requestAnimationFrame` 3 字符/帧），而非直接 `appendAiContent` 追加到编辑器正文。修复：①移除两处 smartExecute resolve 后的提前 `smartExecuteInFlightRef.current = false`；改为在各内容交付退出路径（active mode append / isFirstChapterReady / ghost text / aborted / isAlreadyPresent / isBootstrapCompleted&&delivered / 打字机完成 / displayText 空 bail / background bootstrap / genesis 首章）统一清除 `smartExecuteInFlightRef` + `smartExecuteNeedDiagnosticRef`；`handleSmartGeneration` 的 `finally` 块在 `setIsGenerating(false)` 之后兜底清除 flight 标志防泄漏（确保 `setIsGenerating` 触发安全网检查时 flight 仍为 true）。②`handleRequestGeneration` 活跃模式分支在打字机之前直接 `appendAiContent(displayText, 'auto')` + 清除两标志 + `setIsGenerating(false)`，绕过打字机（与 `handleSmartGeneration` 活跃模式行为一致）。纯前端修复（`FrontstageApp.tsx`），无 Rust 变更。验证：`npx vitest run` 352 passed / 3 skipped（+2）；`tsc`/`fmt`/`clippy`（538 零新增）/`architecture_guard`/`format:check` 全绿。
> **v0.30.43**：修复续写内容丢失根因--flushSceneSave 读取滞后的 latestContentRef（RichTextEditor 200ms HTML 防抖窗口）而非编辑器实际 HTML，关闭/切章时最后 200ms 的输入丢失；onChapterUpdated 用 DB 旧内容覆写编辑器但不更新 latestContentRef，用户未保存输入被覆写后不可逆丢失。修复：flushSceneSave 改为直接读 editorRef.getHTML()（编辑器实际内容），回写 latestContentRef 保持一致；onChapterUpdated 新增守卫--latestContentRef 与 DB 内容不同时跳过覆写，覆写后同步 latestContentRef。纯前端修复（FrontstageApp.tsx），无 Rust 变更。验证：cargo test --lib 1087 passed；npx vitest run 350 passed / 3 skipped（+1）；tsc/fmt/clippy（538 零新增）/architecture_guard/format:check 全绿。
> **v0.30.42**：修复世界观生成失败（LLM 返回 markdown 代码块包裹的 JSON + 未转义引号 + 静默失败 + prompt 字段名不匹配）。根因（issue #14）：用户报告"世界观生成失败，请重试"，但日志显示 LLM API 调用成功返回内容（7636 字符），失败发生在下游 JSON 解析且完全无错误日志。模型将 JSON 包裹在 ` ```json ... ``` ` 代码块中、或在字符串值内直接换行/使用裸双引号，`serde_json::from_str` 静默失败。①`agents/novel_creation.rs:118` 用严格 `serde_json::from_str` 解析全量响应（含围栏）直接失败；②`agency/coordinator.rs::parse_lenient` 用 `rfind('}')` 会被尾部杂散 `}` 误导且无法修复字符串内裸换行；③`novel_creation_world_options.md` prompt 要求"concepts 数组"但代码读 `parsed["world_buildings"]`，即使解析成功也找不到数组；prompt 缺少格式约束。三层修复：①`parse_lenient` 改为先调 `crate::narrative::extract_and_sanitize_json`（剥离 markdown 围栏 / 推理链、括号深度匹配跳过尾部杂散 `}`、修复字符串内未转义换行、移除 BOM/注释/尾随逗号），失败回退旧首尾花括号截取--覆盖 agency 全部 JSON 解析路径（concept_pack / producer_depth_assets 世界观 / editor 裁决 / retrieval plan）；`extract_and_sanitize_json` 已存在于 `narrative` 且被 memory/analysis 等模块使用，`agents` 已有 `crate::narrative::strip_reasoning_blocks` 先例，无新跨层依赖（architecture_guard 仅约束 db/domain，agency→narrative 无环）。②`novel_creation.rs` 提取 `parse_world_options_response` 纯函数先剥离围栏再 `serde_json::from_str`；失败时 `log::warn!` 记录错误 + raw 长度 + 200 字片段（此前完全静默）；元素反序列化 `unwrap` 改 `map_err` 不再 panic。③两份 prompt 修正字段名（`concepts` -> `world_buildings`）+ 补全 schema + 新增格式约束（禁 markdown 围栏、引号转义、JSON 外无文字）。验证：`cargo test --lib` 1087 passed / 2 ignored（+5）；`npx vitest run` 349 passed / 3 skipped；`tsc`/`fmt`/`clippy`（538 零新增）/`architecture_guard`/`format:check` 全绿。

> **v0.30.41**：修复续写内容被假阳性去重静默丢弃（模型回显指令 + 短文本假阳性 + 内容丢失）。根因：用户诊断报告显示续写生成时 LLM（deepseek-v4）成功返回 2511 字符，但前端仅显示 6 字符（"续写\n黑暗。"），随后报"生成过程异常结束，未收到有效内容"。根因链：①模型在生成内容开头回显用户指令"续写"（非正文）；②打字机动画首帧仅 3 字符（"续写\n"），归一化后 2 字符"续写"几乎必然出现在 9656 字已有正文中；③`isTextDuplicate`（`src-frontend/src/utils/textCleanup.ts`）假阳性返回 true，`setGeneratedText` 跳过赋值并 `markAccepted` 存入 2 字符指纹；④生成内容被静默丢弃。两层修复：①`isTextDuplicate` 新增最小长度守卫--归一化后 < 30 字符的生成文本直接返回 false，不进行去重检查（短文本几乎必然是已有正文的子串，去重无意义且会误杀首帧）；②新增 `stripInstructionEcho(generated, userInput)`（`textCleanup.ts`）剥离模型回显的用户指令前缀（按归一化前缀匹配 + 换行/标点边界剥离），在 `handleRequestGeneration` 和 `handleSmartGeneration` 的 `sanitizeContinuationOutput` 后调用。纯前端修复，无 Rust 变更。验证：`npx vitest run` 349 passed / 3 skipped（+13）；`tsc`/`format:check`/`architecture_guard` 全绿。

> **v0.30.40**：修复代理工作室不显示活动记录数据（`activeRunId` 仅从事件捕获 + 无 `list_runs` 命令）。根因：`AgencyStudio.tsx`（幕后代理工作室页面）的 `activeRunId` **仅从实时事件捕获**（`agency-agent-activity` / `agency-run-progress` / `agency-board-changed` 三个 `listen` 回调），IPC 查询 `getRun`/`listBoard` 的 `enabled: !!activeRunId`。用户在 run 启动后或完成后才打开页面时，无事件到达，`activeRunId` 恒 null，页面永远显示"暂无活动"。且 `agency_runs` 表虽有持久化数据（`idx_agency_runs_story` 索引），但**无 `list_runs` 命令**供前端发现已有 run；`agency-agent-activity` / `agency-run-progress` 事件 fire-and-forget（`app.emit` only，不写 DB），时间线数据页面卸载即丢失。修复三层：①后端新增 `AgencyRepository::list_runs_for_story(story_id, limit)` + `agency_list_runs` Tauri 命令（`commands.rs`，limit=20，注册到 `handlers.rs`），按 `created_at DESC` 列出 story 的全部 run；②前端 `AgencyStudio.tsx` 新增 `useQuery(['agency-runs', storyId], listRuns)` + `useEffect` 在 runs 到达且 `!activeRunId` 时取 `runs[0].id` 水合（实时事件仍可覆盖）；③时间线从仅 live 事件改为三源合并（live 事件 + board items 历史重建 + run 生命周期），`board items` 的 `created_at`/`producer`/`zone`/`key`/`summary` 生成历史时间线条目，`run` 的 `created_at`/`updated_at` 生成生命周期条目，`(at, text)` 去重排序截断 100 条，无需新表/迁移。附带：新增 run 选择器 `<select>` 下拉框（option `[status] phase - premise(时间)`，切换 `setActiveRunId` -> react-query 自动刷新）；`agency/repository.rs` 两处 `Ok(rows.collect::<Result<Vec<_>, _>>()?)` -> `rows.collect::<Result<Vec<_>, _>>()`（clippy `needless_question_mark`）。

> **v0.30.39**：修复续写不按故事大纲推进剧情（TimeSliced 路径缺失 `build_progression_anchor`）。根因：v0.30.31 引入的 `build_progression_anchor`（确定性注入剧情推进方向锚点：本次创作指令 + 故事大纲硬约束 + 本章场景大纲硬约束 + 已推进进度指针 + 世界观规则硬约束 + 显式调和指令）**只在 TriShot 路径（`execute_trishot`）的 `!synthesis.is_fallback` 分支调用，从未移植到 TimeSliced 路径（`execute_time_sliced`）**。而 TimeSliced 是默认续写路径（`generation_mode = "auto"` 路由续写到 TimeSliced 而非 TriShot）。TimeSliced writer 通过 `bundle.to_prompt()` 得到完整故事大纲，但缺少"已推进进度"指针（最近 3 章 `scenes.outline_content`），无法判断当前在故事大纲哪个节点，导致续写偏离大纲、原地踏步或仅复述设定。修复（`agents/orchestrator.rs` `execute_time_sliced`）：在 prompt 模板渲染后（line ~1013）、`ending_anchor` 注入前（line ~1014），插入 `build_progression_anchor(&bundle, pool.inner(), &task.context.story.story_id, chapter_number, &user_instruction)` 调用，与 TriShot 路径完全对齐。注意 `story_id` 在 `spawn_blocking` 闭包（line 910 `move ||`）中被 move，改用 `&task.context.story.story_id`（`task` 参数仍在作用域内）。`build_progression_anchor` 函数本身不变（line 3716-3803），已由 v0.30.31 测试覆盖。

> **v0.30.38**：修复续写输出被编辑器元评论污染（is_prose_request 被 serde 默认 false 导致 sanitize 跳过）。根因：分类提示词"继续写"示例省略 `is_prose` 字段，LLM 若遵循示例返回合法 JSON 但缺该字段，`WritingIntentClassification` 的 `#[serde(default)]` 填 `is_prose_request = false`。serde 默认值（false）与 LLM 失败兜底值（true）相反--partial-but-valid JSON 走 `parse_classification_json` 成功解析、`is_fallback=false` 被缓存，后续相同"续写"输入持续返回毒化 false。`sanitize_plan_for_prose_request`（`planner/mod.rs`）门控 `Some(c) if c.is_prose_request => c, _ => return`--false 时跳过全部净化（移除 builtin.* 技能 / 续写塌缩单 writer / 弹出尾部非 writer），SING 多步计划 `[writer, inspector, builtin.style_enhancer]` 未拦截：writer 产出正文、inspector 产出问题列表+评分、style_enhancer 收到 inspector 输出后产出编辑器元评论，`execute_plan` 的 `final_content` = 最后产出 content 的步骤 = style_enhancer 元评论覆盖 writer 正文。三层修复：①`intent.rs` `parse_classification_json` 后置不变量--`is_continuation || is_new_novel` 但 `is_prose_request=false` 时强制设 `true`（续写/创世本质是 prose，逻辑必然）；②`intent.rs` `build_classification_prompt` "继续写"示例补 `is_prose=true`；③`planner/mod.rs` `sanitize_plan_for_prose_request` 门控从 `is_prose_request` 扩展为 `is_prose_request || is_continuation`（纵深防御）。+4 回归测试。

> **v0.30.37**：修复创作生成失败时 toast 显示 "[object Object]"（issue #12）。根因与 issue #11（v0.30.31 修复的"获取模型列表"路径）同源：后端 `AppError` 自定义 `Serialize` 实现产出普通 JSON 对象 `{ code, message, severity, data? }`，Tauri v2.4 将其作为**普通对象**（非 JS `Error` 实例）投递到前端 `catch` 块；前端用 `String(err)` 或 `err instanceof Error ? err.message : String(err)` 转字符串，对普通对象产出 `[object Object]`，可读的 `message` 字段被丢弃。v0.30.31 引入的 `extractMessage` helper（`src/utils/errorHandler.ts`）只覆盖了"获取模型列表"一条路径，创作/生成相关错误路径未迁移。修复：将 10 个前端文件共 36 处 catch 块统一替换为 `extractMessage(err)`--`FrontstageApp.tsx`（5 处：smart_execute 主 catch 用 `structured?.message ?? extractMessage(error)` 复用已计算 `structured` + 第二 smart_execute catch + 修稿/审稿/定稿）/ `SceneEditor.tsx`（2 处：生成大纲/草稿）/ `Stories.tsx`（4 处：快速创作/向导创作/风格保存/风格生成）/ `RichTextEditor.tsx`（2 处：文思内联建议/智能排版）/ `WenSiPanel.tsx`（2 处：自动续写/修改）/ `usePipeline.ts`（6 处）/ `CharacterStatePanel.tsx`（1 处）/ `Skills.tsx`（7 处）/ `PromptsPanel.tsx`（5 处）/ `useUpdater.ts`（2 处）。`extractMessage` 依次尝试：①结构化 AppError 普通对象取 `.message`；②`Error.message` 内嵌 JSON 解析取 `.message`；③普通 `Error` 取 `.message`；④字符串原样返回；⑤带 `.message` 字段的对象取之；⑥兜底 `'Unknown error'`。不动 `main.tsx`/`ErrorBoundary.tsx`（两者已优先取 `.message`，`String()` 仅作最后兜底，对带 `.message` 的 AppError 对象不会产出 `[object Object]`）。新增 `src/utils/__tests__/errorHandler.test.ts`（+8 回归）。纯前端修复，无 Rust 变更。

> **v0.30.36**：修复首次创世指令不保存到输入历史（按↑调取不到）。根因：`handleInputSubmit` 保存输入历史时 `sid = currentStory?.id`，首次创世（无已有故事）时 `currentStory=null` -> `if (sid) saveInputHistory(...)` 跳过；isBootstrap 分支 `setCurrentStory(null)` 触发 `useEffect[currentStory?.id]` 清空 `inputHistory`，创世成功后 `setCurrentStory(新故事)` 再次触发 useEffect 从 localStorage 加载（空）。新故事历史始终为空，按↑无响应。v0.30.23 修复意图分类后创世指令正确走 isBootstrap 路径，暴露了此前被续写误分类掩盖的缺陷。修复（`FrontstageApp.tsx` `handleSmartGeneration` story_created 块）：`setCurrentStory(targetStory)` 之后同步 `loadInputHistory(storyId)` 读取新故事现有历史，若不含 `userInput` 则 `saveInputHistory(storyId, [userInput, ...existing].slice(0, MAX))` 持久化。关键时序：此写入在 `setCurrentStory` 触发 useEffect 之前同步执行（同一同步块无 await），useEffect 随后 `loadInputHistory(storyId)` 即可读到创世指令。纯前端修复。

> **v0.30.35**：editor 质检后台异步化--首章立即显示 + 后台质检 + toast 反馈。根因：editor 质检（`review_and_assemble` 的 `evaluate_gate`）在 Scene 装配落库**之前**同步执行，被 `tokio::time::timeout(600s)` 包裹；producer（深度资产 ~30-60s）+ writer（tool_loop ~4-5min）花约9分钟后 editor 仅剩约1分钟，其 `editor_verdict_prose_fallback` 用固定 300s timeout 发起 LLM 调用，34s 后被硬 600s 砍掉，既未完成质检也无法走 `salvage_failed_gate` 保产出，整 run 超时无首章返回。修复（`agency/coordinator.rs`）：①新增 `assemble_only`（pub(crate)）从 `review_and_assemble` 提取纯装配部分（`cleanup_prose_for_persist` 抗重复三件套 + `SceneRepository::create/update` 落库 + `emit_activity`），不含 editor 质检与修订，返回 `(BoardItem, scene_id)`；②新增 `spawn_editor_qc`--测试环境 `app_handle=None` 时 no-op，生产环境 `tokio::spawn` 后台任务，构造全新 `AgencyLlm(EditorAuditor)`/`AgencyBudget`/`BlackboardService`/`ToolRegistry`，用 `Some(Instant::now() + 300s)` 独立 deadline（不受 smart_execute 600s 限制）调 `evaluate_gate_impl`，结果三态分支（`Passed`->{passed,salvaged:false}；`RevisionRequired`->{passed:false,issues}；`Failed`->先 `salvage_failed_gate` 保产出->{passed:true,salvaged:true}或{passed:false,issues}；`Err`->降级放行{passed:true,salvaged:true}），emit `genesis-qc-result` 事件 + `emit_activity(EditorAuditor,"后台审查")`；③`genesis_fastpath` / `run_genesis_legacy_inner` Phase C 由 `review_and_assemble` 改为 `assemble_only` + `spawn_editor_qc`，返回 `revised:false, verdict:EditorVerdict::pending()`；④删除无用 `review_and_assemble`（helper `build_revision_task`/`evaluate_gate` 仍被续写路径复用）；⑤`EditorVerdict` 新增 `pending()`；⑥新增 `EVENT_GENESIS_QC_RESULT`。前端 `FrontstageApp.tsx` `setupEventListeners` 新增 `genesis-qc-result` 监听三态 toast（通过/降级放行/不合格建议重新创世），后台 editor 不影响 `isGenerating`。producer 深度资产保持前台（单次 `complete_json` ~30-60s，非瓶颈，保障首章不脱节）。修复后流程：concept -> producer -> writer -> 装配 -> 立即返回显示首章（~5-6min 可见），editor 后台 300s 独立质检 -> toast 反馈。

> **v0.30.34**：修复续写内容丢失根因--序列化场景持久化 + 修稿 bypass 修复 + 关闭超时提升。v0.30.33 的关闭前 flush + AI 追加立即落库仍未能完全解决续写内容丢失。三个收敛根因：①`flushSceneSave` 无序列化--文思活跃连续续写时多次 `void flushSceneSave()` 并发 fire-and-forget，`update_scene` 全量覆写在 `spawn_blocking` 线程池上 SQLite 写锁获取顺序非 FIFO，较早的小内容可能在较晚的大内容之后提交，静默覆写（编辑器显示正确但 DB 回退，重启才发现）；②close-flush 3s 超时 < SQLite `busy_timeout` 5s，写锁竞争下 close-flush 被 kill；③`handlePipelineRefine` `setContent` / `onReviseResult` `insertText` 绕过 `appendAiContent` 不更新 `latestContentRef`，关闭时 flush 保存旧内容。修复：①新增 `saveChainRef`（Promise 链）+ `persistSceneContent(sceneId, content, title)` 序列化所有 `update_scene`（`flushSceneSave` / `handleContentChange` saveFn / 保护性保存统一走此函数）；②`CloseRequested` 超时 3s -> 6s；③`setContent`/`insertText` 后补 `getHTML -> store.setContent -> latestContentRef = html -> void flushSceneSave()`。

> **v0.30.33**：修复关闭应用时续写内容丢失。根因：幕前续写 `appendAiContent` 追加 AI 内容后仅调度 2000ms 防抖保存（`scheduleAutoSave(..., 2000)`），文思活跃连续续写时每次 `cancelAutoSave()` 重置定时器导致永不出火；关闭应用时后端 `CloseRequested`（`lib.rs`）直接 `graceful_shutdown -> std::process::exit(0)` 不给前端 flush 机会。三层修复：①关闭前 flush 协调--后端 `CloseRequested` 改为 `api.prevent_close()` + emit `frontstage-flush-requested` 事件 + 3s 超时兜底线程；前端 `FrontstageApp.tsx` `useEffect` 监听该事件 -> `await flushSceneSaveRef.current()`（取消防抖 + 立即 `update_scene` 落库 `latestContentRef.current`）-> `invoke('graceful_quit')` 命令触发优雅关闭（WAL checkpoint 确保落盘）；`graceful_shutdown` 加 `AtomicBool` 幂等守卫防 flush 完成与超时兜底竞争。②AI 追加立即落库--`appendAiContent` 的 `scheduleAutoSave(..., 2000)` 替换为 `void flushSceneSave()`（立即 fire-and-forget 落库），消除防抖窗口丢失风险，即使崩溃内容也已落库。③章节切换前 flush--`selectChapter` 的 `cancelAutoSave()` 替换为 `void flushSceneSaveRef.current()`。提取 `flushSceneSave` 共享 `update_scene` 落库逻辑（cancelAutoSave -> 读 store sceneId/title + latestContentRef -> loggedInvoke -> setIsSaved + justSavedRef），通过 `flushSceneSaveRef` 暴露给 effect 监听器与 selectChapter。

> **v0.30.31**：续写链路修复--世界观/故事大纲/场景大纲注入与剧情推进方向。幕前续写走 Legacy TriShot，但 `final_prompt = Call1 LLM 合成的 synthesized_prompt`，manifest 不含 story_outline、synthesizer 不透传 bundle_prompt 关键段，导致故事大纲/场景大纲 outline_content/world_buildings 三者均不到达 writer（v0.30.15 注释声称修了 TimeSliced/TriShot，实际只修了 TimeSliced）。`orchestrator.rs` 新增 `build_progression_anchor` 在 `final_prompt` 后确定性注入【剧情推进方向（最高优先级）】段（故事大纲1200+场景大纲800+已推进进度+世界观600+推进约束），`!is_fallback` 时注入（fallback 时 synthesized_prompt=to_prompt 已含这些段，避免重复）。`write_time_bundle.rs` load_sync 读 world_buildings 表（concept+rules前5+history+cultures前3，截断2000）为新增 `world_setting: Option<String>` 字段，`to_prompt` 增【世界观设定】段；`manifest.rs` build 增加 story_outline/world_setting 清单项（hard_constraint）、scene_outline one_line 纳入 outline_content 摘要。进度指针用现有 `scenes.outline_content` 回读最近 3 章作为"已推进到哪"，无 DB 迁移、无 schema 变更。`scene_outline.md` 修"按序号定位节点"伪前提为"按已推进进度定位"，Legacy（`creation_commands.rs generate_scene_outline` 加载 world_buildings+最近3章 outline_content 注入 task.parameters，`service.rs build_outline_prompt` 读取注入 vars）与 Agency（`generate_chapter_outline` vars 注入 world+progress）双路径注入。Agency `build_continue_writer_context` 世界观全字段（此前只 concept+history 且超6000整段丢弃，现截断降级注入）+ 前文保底（阈值倒挂修复 >8000->>12000 且保底最近1场正文1500字）+ 进度指针；`write_chapter` 三分支加推进约束+点名世界观。`ensure_world_building` concept 存全文（此前截500）+ prompt 增"正文末尾用【核心规则】列出3-5条世界规则"best-effort 解析存 rules；history 不再冗余存储（concept 全文已含）。`evaluate_gate_impl` editor task 预注入参照资产（世界观红线+世界观设定+故事大纲），使"合同兑现/连续性/世界观一致性/推进方向"维度可校验。

> **v0.30.30**：Agency 创作链路结构性优化--抗重复闭环 + 质量门宽松度 + 熔断不丢稿。`agency/coordinator.rs` 五点修复：①D1 抗重复提示词补齐（`agency_lead_writer_system.md` 创作红线 + `agency_editor_auditor_system.md` 新增"重复与复述"审查维度 + 内联 writer prompts 各加禁止重复指令）+ 抽取共享 helper `cleanup_prose_for_persist`（`trim_self_repetition` -> `strip_existing_overlap` -> `trim_dangling_tail`），创世 `review_and_assemble` 装配接入（此前写 RAW 正文），续写 `handle_gate` 内联块替换为调此 helper 去重；②D2 失效 prompt_id 核查结论 by-design（`roles.rs` 占位 ID 运行时回退 `default_role_prompt`，仅加注释）；③E1 `ModelGraderReport::from_verdict` scoreless pass 兜底 0.85 -> 0.7（Gate v2 加权 `0.2*code+0.3*rule+0.5*model` 阈值 0.75，editor 不给数值分时不再单凭 model 项过门）；④E2 `salvage_failed_gate` helper（草稿 ≥600 字符降级放行保产出），4 个 GateOutcome::Failed arm 不再直接 `return Err` 丢稿；⑤E3 writer MaxTurns/Deadline 熔断先 `latest_draft`/`latest_draft_by_key` 取黑板已产出草稿（`>=200` 字符），取不到才散文回退。把"熔断不等于丢稿"哲学（v0.30.19 salvage + 散文回退）补齐到 writer 与 gate Failed 两个剩余缺口。

> **v0.30.29**：内容质量根因修复--强模型返回的结构化整书大纲对象不再被 `parse_lenient` 丢弃。`agency/coordinator.rs` 五点修复：①`DepthAssets.outline` 由 `String` 改为 `serde_json::Value` + 新增 `normalize_outline` 将结构化对象（core_conflict/three_act_structure/turning_points）渲染为可读文本落库（实证根因：serde `String` 类型不匹配 -> `parse_lenient` 返回 `None` -> 散文兜底 outline=空 -> 大纲不写 `story_outlines` 表，模型越强大纲越完整越被丢弃）；②创世 Phase B 由 `tokio::join!(writer, producer)` 并行改串行 producer-first，新增 `build_assets_ctx_brief` 注入首章；③续写 `build_continue_writer_context` 最前注入 MASTER_SETTING 红线；④`handle_gate` 落库前接入抗重复三件套（trim_self_repetition/strip_existing_overlap/trim_dangling_tail）；⑤`generate_chapter_outline` 改用 DB-backed `scene_outline.md` 提示词。

> **v0.30.26**：统一 Logline 增强提示为内联幽灵文本并修复分时预检缺少角色。`FrontstageBottomBar.tsx` 将 v0.30.24 的独立 `.frontstage-logline-hint` 建议条改为输入框内跟在已输入内容后的幽灵后缀（前缀 `visibility:hidden` 占位，后缀灰色透明），`FrontstageApp.tsx` 按 `→` 追加后缀、Enter 提交“原输入 + 增强后缀”组合文本；新增 `resources/prompts/agency/agency_logline_suffix.md` 让后端 `generate_logline_hint` 只返回追加后缀；简化 `handleSmartGeneration` 恢复只接收 `userInput`，移除 `originalInputForLoglineRef` / `intentClassificationInput` 透传。修复分时预检缺少角色：`intent.rs` 兜底路径按输入文本判断创世意图；`story_system/preflight.rs` 的 `QuickPreflightChecker` 在角色表为空时自动创建占位主角（仅一次 DB 写入，不触发 LLM），避免空角色表阻塞生成。
>
> **v0.30.25**：修复续写 600s 超时（三层根因叠加）。①前端 `FrontstageApp.tsx` 续写请求不再阻塞 `autoCreateMissingContracts`--`handleSmartGeneration` 中 `classification.is_continuation` 与 `handleRequestGeneration` 改为后台 fire-and-forget（新增 `fireAutoContractInBackground` helper + `autoContractInProgressRef` 防并发 + 非阻塞 toast），非续写保持阻塞 await；v0.26.22 `is_silent_background` 只隐藏了 `isAnyBackendActive` 但 `await` 仍阻塞触发 600s 看门狗，后端 TimeSliced 续写路径本已跳过 auto_contract 但前端从未调用到。②`openai.rs` `Message`/`OpenAiDelta` 结构体加 `reasoning_content: Option<String>` 字段（`#[serde(skip_serializing, default)]`），非流式/流式在 `content` 为空时 fallback 到 `reasoning_content`，修复 DeepSeek 推理模型空 content 静默失败（`content=""` 但 `tokens=2643`）；提取纯函数 `resolve_content` 供单测。③`auto_contract.rs` 的 4 个 `build_*` LLM 调用各包 `tokio::time::timeout(30s)`，总上限 120s 远低于 600s 看门狗。
>
> **v0.30.24**：Logline 幽灵提示--用户输入简单创世指令时实时生成增强版 logline。`commands/orchestrator.rs` 新增 `generate_logline_hint` 命令（复用 v0.30.22 `agency_problem_logline` prompt 资产 + `LlmService` + 15s 超时 + 静默降级），提取纯函数 `should_skip_logline_generation` / `is_valid_logline` 供单测。`FrontstageApp.tsx` 新增 `loglineHint` / `loglineHintLoading` state + 1.5s 防抖 effect（请求 ID 防竞态）+ `->` / `Esc` 键盘处理。`FrontstageBottomBar.tsx` 新增 `.frontstage-logline-hint` 建议条（loading 旋转图标 / 就绪 Lightbulb + logline + "按 -> 使用" / 点击接受）。与现有 `ghostHint` 互斥（ghost hint 仅空输入时显示，logline hint 仅非空输入时显示）。
>
> **v0.30.23**：意图分类 Bug 修复--LLM 分类去偏 + 失败兜底上下文化。`intent.rs` `build_classification_prompt` 移除 `已有故事={story}` 上下文注入行（偏差来源，使 LLM 倾向续写），改为基于用户输入本身判定意图；新增 3 个正例（"写一部科幻小说" -> is_new_novel=true）；新增 `conservative_fallback_with_context(has_existing_story)`--LLM 失败时无故事返回创世（不可能续写不存在的作品），有故事返回续写；仅缓存 LLM 成功结果不缓存兜底；缓存键简化为仅 `user_input`。`FrontstageApp.tsx` 两处 LLM 失败兜底从硬编码 `is_new_novel: false` 改为 `stories.length === 0`。设计原则：LLM 是意图判断的唯一权威，不回到硬编码关键词匹配，不用 `|| !has_existing_story` 覆盖 LLM 结果。
>
> **v0.30.22**：PROBLEM 七元素框架集成（Logline 生成 + 故事大纲增强）--引入 Erik Bork 的 PROBLEM 七元素作为后端创作资产。`coordinator.rs` 新增 `generate_logline`（简单 premise < 100 字触发 PROBLEM logline 生成）；`run_genesis_inner` 在 concept_pack 前新增一次 Producer LLM 调用产出 logline，经 `StoryRepository::update_logline` 持久化至 `stories.logline`（V114 迁移 `ALTER TABLE stories ADD COLUMN logline TEXT`，Story 模型加 `logline: Option<String>`）；`ensure_story_outline` 改用注册表 PROBLEM outline 提示词、`build_continue_writer_context` 注入【故事Logline】，两者均从 DB 读 logline；`producer_depth_assets` 增强 PROBLEM 指导。提示词资产 `resources/prompts/agency/agency_problem_logline.md` / `agency_problem_outline.md` 经 WalkDir 自动注册。
>
> **v0.30.21**：续写资产层级生成--`ensure_assets`（`coordinator.rs`）角色检查后追加 world_buildings / story_outlines 检查，缺失时调 `ensure_world_building` / `ensure_story_outline` 单次 Producer LLM 调用生成并落库（不抢主创 LLM，失败不阻断续写）。`build_continue_writer_context` 注入故事大纲（`StoryOutlineRepository`）。`generate_chapter_outline` 在 writer tool_loop 前生成章节大纲（服从故事大纲），写入黑板 Draft 区；strict writer task 含故事大纲 + 本章大纲 + 写作要求（起伏/转折/冲突）。`handle_gate` 装配时从黑板读取章节大纲存入 `scenes.outline_content`。形成"世界观 -> 故事大纲 -> 章节大纲 -> 正文"层级约束链。**v0.30.20**：修复质量门编辑审计 Agent 熔断--`evaluate_gate_impl`（`coordinator.rs`）中 editor_auditor 的 ReAct tool_loop 在本地模型（Qwen 3.6）不遵从 JSON action 格式时连续解析失败/达最大轮数（6 轮）熔断，原实现 `if editor_out.aborted` 直接返回 `GateOutcome::Failed` 导致整 run 失败。Fix（两层兜底）：①salvage--熔断时仍先 `parse_lenient::<EditorVerdict>` 尝试从末轮输出提取裁决 JSON；②散文回退--新增 `editor_verdict_prose_fallback` 自由函数，单次 `llm.complete()` 直接请求裁决 JSON（不经 tool_loop/工具），复用 editor 系统提示词审查标准 + 追加「直接输出 JSON、不走工具循环」强约束，与 `writer_prose_fallback`（v0.30.3）同理。**v0.30.18**：修复幕前意图分类 null 崩溃--`handleSmartGeneration`（FrontstageApp.tsx）调 `classifyIntent` 后直接读 `classification.is_new_novel`，但 `classifyIntent` resolve 为 null 时不抛异常（catch 只拦抛出异常），E2E mock 对未注册命令返回 null 触发 `null.is_new_novel` PAGEERROR（v0.30.16 CI E2E 根因）。Fix：catch 后新增 post-catch null 兜底（续写语义）+ 不缓存 null。**v0.30.17**：幕前顶部创世状态显示三 Agent 动作/进度--新增 `useAgencyAgentActivity` hook 订阅后端已有的 `agency-agent-activity` 事件（此前仅幕后 `AgencyStudio` 消费），`FrontstageHeader` 顶部状态栏在 `orchestratorStatus` 之后渲染 主创/管理/编辑审计 各角色进度（进行中琥珀 `saving`、已完成绿色 `saved`），run 结束自动清空；底部 LLM 连接状态未改动。附带：`AGENTS.md` 强制构建规则 #2 改为「本地构建仅在用户明确要求时执行」。**v0.30.16**：故事资产手动编辑--故事大纲（Stories.tsx 查看/编辑）、故事摘要（KnowledgeGraph.tsx SummaryCard 编辑）、伏笔内容编辑+删除（ForeshadowingTracker update/delete 方法+命令+注册 + hook + UI）、角色关系编辑（hook + RelationshipCard 编辑表单）。**v0.26.57**：自动划分章节——`chapter_splitter` 在 `SceneService` 的 `auto_commit` 防抖窗口内按 `chapter_split_mode`（`word_count`/`plot`）与 `chapter_split_max_chars`（默认 3000 字）仅切分故事最新章；导出以 `scenes.content` 为真相源通过 `assemble_export_chapters` 聚合，并走系统保存对话框落盘；提示词注册表支持「打开目录」与原生 textarea 编辑。**v0.26.56**：executor 写 config 契约测试串行化（mock app_data_dir 锁）。**v0.26.55**：幕后模型列表开启/关闭——`update_model(enabled)` + 列表开关；禁用模型不进 `UnifiedModelRegistry`/`get_gateway_status`/probe；`is_promotable_user_model` 要求仍在注册表。**v0.26.54**：创作模型粘性降级绕过——显式 `creative`/`tool`/`background` 角色不受连续失败 demotion 拦截；粘性 Unhealthy 在 `resolve_role_model` 清一次→Unknown 再探；`set_active_model`/`save_settings` 调 `clear_model_demotion`；`generate()` 再提升用 `is_promotable_user_model`。**v0.26.53**：幕前故事名取消单击→回幕后；回幕后入口为 Header 设置按钮。**v0.26.52**：模型配置热同步——`gateway-status` 失效；`is_promotable_user_model`；`sync_creative_to_active_llm`。**v0.26.51**：幕前顶部故事名/章节名内联编辑——`displayStoryTitle`/`displayChapterTitle` 纯函数管展示；无故事有正文时 `ensureUntitledStory` 建「未命名」+ scene（不走 `selectStory`）；章节改名优先 `update_scene`（title 回写 chapter）。**v0.26.50**：幕前自动保存 → AutoIngest 改为 30s 防抖并受 `BACKGROUND_LLM_SEMAPHORE` 约束；`contract-auto-progress` 不再驱动 `isGenerating`；`isGenerating` 超时看门狗强制诊断。**v0.26.49**：续写连贯——`build_ending_anchor` 将正文末 2 句硬锚点追加到 Call3/TimeSliced prompt **最末尾**（在 `NOVEL_OUTPUT_DISCIPLINE` 之后），覆盖 WriteTimeBundle「开场建立处境」等开篇指令，抗 Lost-in-the-Middle。
>
> **v0.26.48**：自动更新闭环——`bundle.createUpdaterArtifacts=true` 产出签名更新包；端点仍为 GitHub `releases/latest/download/latest.json`；Linux 需 AppImage（deb 仅手动安装）；CI `verify-updater-manifest` 门禁。
>
> **v0.26.47**：无架构变更；Rust fmt 热修复。
>
> **v0.26.46**：创世 background 五步恢复 `strategy_section` 注入（修复 v0.26.28 外部化断链）；`build_strategy_notes_for_genesis_step` 分步注入；ContractSeeding 后 `methodology_step` 推进（雪花→4、HDWB→2）；`normalize_methodology_id` 统一 HDWB 别名；quick phase `EnsureGenreProfileStep` match-or-create；拆书 StoryArc/作者/伏笔持久化 + chunker 墙钟止血。
>
> **v0.26.45**：Genesis 人物卡（`ProtagonistCard`）双重注入 first_scene + TriShot Call3；规则探针真名/欲望/阻力；与 8% 自重复共享一次软重试。
>
> **v0.26.44**：Genesis quick_phase 四步「概念 → 策略 → 开篇骨架 → 撰写开篇」。`OpeningSkeletonStep` 在写正文前填充戏剧槽位（≤10s fail-open）；概念字段加厚；策略选择后启发式注入叙事四元组；TriShot 占位角色取自骨架。
>
> **v0.26.43**：幕前底部状态栏用 `StatusIcon`（Lucide）渲染阶段图标，不再嵌入 emoji（WebView 缺字会显示 □□）。

> **v0.26.42**：续写幽灵渲染锁——Tab 接受后的 `hideGhostUntil` / `postAcceptHideUntilRef` 必须在新续写开始时清零，否则只见 Tab 条不见幽灵正文。

> **v0.26.36**：`save_settings` 热重载 LLM 并广播 `app_settings`；字体/主题经 Tauri 事件跨窗口同步；`llm_first_chunk_timeout_secs` 接入适配器。


> 本文档反映 v0.26.34 最新架构状态（2026-07-09）
> **v0.26.41 债清偿**：`drafts.scene_id` + finalize 直写场景；`story_memory_facts` VIEW 统一 KG/记忆读面；`memory_items.kg_entity_id` 可选链接。物理表不 DROP。
> **v0.26.40 资产闭环**：侧栏 impact 徽章；诊断组默认折叠；MCP→Settings「扩展」；`WriteTimeBundle.related_entity_summaries`（MemoryFacade top-5）；`prompt_coverage` 写入 TraceStore；SceneEditor 内嵌 Pipeline 轨。quality_gate **永不热路径 LLM**。
> **v0.26.39 幕后信息架构**：侧栏五组；`Insights` 三 Tab；Settings 七→八 Tab（+扩展）；拆书设置就近。
> **v0.26.38 提示词组合智能化**：`FrameworkSelections` methodology/injectors 回灌；`preview_prompt_composition`；quality_gate 仅日志。
> **v0.26.34 提示词注册表可观测性**：`prompts/registry.rs` 新增 `get_prompts_directory()` 暴露当前 prompts 资源目录路径；`prompts/commands.rs` 新增 `get_prompts_directory` Tauri 命令；前端 `PromptsPanel` 新增「打开目录」「刷新」按钮，支持在系统文件管理器中打开 prompts 资源目录并重新加载列表；修复批量导入时 `promptId` → `prompt_id` 参数命名不匹配问题。
> **v0.26.28 Phase 4 架构债务与工程体验**：知识图谱手动 CRUD UI、世界构建 AI 生成、角色 AI 扩展、叙事分析图表；`genesis.rs` 策略选择步骤从后台阶段前移至 Quick Phase（v0.26.44 起 quick_phase 为四步，含开篇骨架）；`background_steps` 为 5 步；`prompts/registry.rs` 中 95 个内置提示词外部化至 `resources/prompts/{category}/{id}.md`，运行时从 Tauri 资源目录加载；`db/connection.rs` 中 ~2,650 行 inline `run_migrations` 拆分为 `src/db/migrations/V028__*.rs` … `V099__*.rs` 共 70 个编号 Rust 迁移文件，`MigrationRunner` 新增 `RustMigration` trait 统一执行 SQL 与 Rust 迁移。
> **v0.26.27 依赖解耦与文档补全**：前端 `components ↔ stores ↔ hooks ↔ frontstage` 通过新增 `types/editor.ts`、`stores/contracts/*` 解耦（`hooks/contracts/*` 仍待补齐），`appStore.ts` 不再依赖 `components/*` / `hooks/*`；Tauri `creative_engine ↔ llm` 已无互相 import，`model_gateway ↔ router` 仍有少量直接 import（后续继续向 `ports/` 迁移）；`USER_GUIDE.md` 补全 L4 诊断页（生成链路 / 意图图 / 日志）并修正 Phase 1–3 实现漂移。
> **v0.26.24 续写后处理**：TriShot 续写路径新增三层后处理（`trim_self_repetition` → `strip_existing_overlap` → `trim_dangling_tail`）+ 8% 自重复重试闸门；前端 `sanitizeContinuationOutput` 对齐。
> **v0.26.19 创世流程审计与测试加固**：对照文档全面审计「智能创作流程-创世」，分 Phase 1–4 执行。
> - **Phase 1（P0）**：修复 Gap B（空 finalContent 不锁 delivered）、P0-2（角色世界观上下文闭包捕获竞态——character 提示词读取 `bundle.world_building` 恒为空，改为先 await world 拿真实 `world_concept`）、P0-3（ChapterSwitch delivered 时序——懒加载失败不标记 delivered）。
> - **Phase 2（P1）**：后台错误可观测性（`GenesisContext.errors` 共享集合 → `genesis_runs.steps_json` + `genesis-warnings` 事件 → 前端 toast）；mutex 中毒锁加固（`unwrap_or_else(|e| e.into_inner())`）；策略移入 quick phase 经评估暂缓（已于 v0.26.28 完成）；`window/mod.rs` 与 `FrontstageEvent.ts` 注释对齐 auto-accept 真实路径。
> - **Phase 3（测试）**：8% 重试闸门 + ChapterSwitch payload 提取纯函数 + 契约测试；前端 Gap C + 状态机端点测试；**跨层共享 trim golden fixture**（`tests/fixtures/trim_golden.json`，Rust + TS 双跑锁定 `trim_self_repetition`/`trimSelfRepetition` 跨层一致性）。
> - **Phase 4（整洁）**：`*_future` → `*_gen` 重命名（澄清顺序 await）；`AppConfig::load` 去重；`appendAiContent` skip 路径不 `markAccepted`；Gap C 重复入站也跳过 setContent；`isGenesisSettingUpRef` 合并评估——不合并（覆盖窗口不同）。
> **v0.26.18 稳定性补丁**：加固 Genesis 第一章重复的三个残留竞态缺口（ChapterSwitch 空内容、delivered 误锁、selectChapter 咽喉点缺守卫）。
> **v0.26.17 稳定性补丁**：Issue #4 一级根因加固——生产包打包 SQL 迁移；`init_db` 启动前确保 app data 目录并增强失败诊断。
> **v0.26.16 稳定性补丁**：根治 Genesis 新小说第一章内容重复，并修复 init_db 失败时启动 panic。
> - 生成侧验证闸门：`genesis.rs` 检测 LLM 输出自重复比例，≥8% 时用更强 anti-repeat 指令重试；prompt 模板新增「结构纪律」段。
> - 前端单写者状态机：`FrontstageApp` 将 `genesisAutoAcceptedRef` 布尔替换为 `idle → generating → delivered` 三态状态机，`generating` 态阻塞外部内容投递，`delivered` 态阻塞幽灵文本恢复。
> - Issue #4：`GatewayExecutor::new` 显式接收 `pool`，`setup` 仅在 pool 可用时初始化网关，避免 `state::<DbPool>()` 在启动时 panic。
> **v0.26.14 稳定性补丁**：修复 Genesis 新小说第一章模型输出自重复并降低幕前诊断日志压力。日志证实 v0.26.13 数据层与渲染层均未重复追加内容，用户看到的「首尾段落相同」来自 LLM 生成的正文自身循环。新增 `trimSelfRepetition` 工具，在 `appendAiContent` 与 `smart_execute.finalContent` 进入编辑器/幽灵文本前做段落级与 KMP border 级自重复清理；同时 `RichTextEditor` 的 `frontstage:rich_editor_diag` 渲染日志从每帧记录改为前 20 帧 + 幽灵状态变化 + 200ms IPC 节流，减少长时间写作或文思活跃模式下的 IPC 与日志开销。
> **v0.26.13 稳定性补丁**：修复 Genesis 新小说第一章渲染层视觉重复。数据层已确保只追加一次，但 `RichTextEditor` 的幽灵树条件 `!!(generatedText || isGenerating)` 会在 `generatedText` 为空但 `isGenerating=true` 时渲染空幽灵容器；该容器若残留旧内容或 React 复用 DOM 节点异常，就会造成「正文 + 幽灵文本」同框的虚假重复。改为 `!!generatedText` 后幽灵树只在有实际幽灵文本时渲染；`FrontstageApp` Genesis 自动接受路径先 `setIsGenerating(false)` 确保幽灵树立即卸载；诊断日志增加 `isGenerating`、`isHidingGhost`、`bodyHidingGhost`、`generatedTextLen`。
> **v0.26.12 稳定性补丁**：修复 `RichTextEditor` 角色点击 effect 在 `characters` 为 `null` 时访问 `.length` 导致的幕前白屏崩溃；加固 `useSubscription` 对 `null` 订阅状态的兼容；新增 Playwright E2E 回归测试覆盖「已有故事 + 新写末世小说」完整流程；`frontstage/main.tsx` 与 `ErrorBoundary` 增强崩溃诊断输出。
> **v0.26.11 稳定性补丁**：修复 Genesis 自动接受第一章后 store-editor 失步问题。`appendAiContent` 追加后立即用 `editorRef.getHTML()` 同步 store 与 `latestContentRef`；`RichTextEditor.appendText` 空文档分支标记外部同步并更新 `lastExternalContentRef`，防止 content prop 被外部同步 effect 再次 setContent；`RichTextEditorRef` 新增 `getHTML()`。同时确认 `tauri.conf.json` `devUrl` 指向 dev server，避免开发模式加载陈旧 dist 崩溃。
> **v0.26.9 稳定性补丁**：在 v0.26.8 基础上进一步根治 Genesis 新小说第一章内容重复问题。重复检测与前缀去重统一改用 `latestContentRef.current`（React state 同步快照），避免 TipTap DOM 滞后导致已有正文被再次追加或恢复为幽灵文本；`RichTextEditor` 幽灵文本直接包含检测剥离 HTML 标签，覆盖 ContentUpdate/AppendContent 路径。
> **v0.26.8 稳定性补丁**：在 v0.26.7 基础上彻底修复 Genesis 新小说第一章内容重复问题。新增 `isTextDuplicate` 归一化去重工具与 `isTextAlreadyInEditor` helper，覆盖 pipeline-complete / ChapterSwitch / smart_execute 等多条竞态路径，确保 DB 正文不会与幽灵文本叠加。
> **v0.26.7 稳定性补丁**：修复 `FrontstageApp` pipeline-complete effect 无限循环（React #185）与 Genesis 新小说第一章内容重复问题，核心回调全部稳定化。
> **v0.26.0 重大变更**：数据飞轮 + Harness 可观测性 + 子代理协作。`WorkspaceService` 初始化 `.storymoss/` 工作空间并自动 Git 提交；`PreferencePairExporter` 把用户接受/拒绝反馈导出为 RLHF 成对数据；`TraceStore` 为每次生成请求建立 `trace_id`，在 `GatewayRequest` / `GenerateRequest` / `LlmGeneratingProgress` 全链路透传，前端新增「生成链路」面板；`Subagent` trait 与 `ContinuityAgent` / `StyleAgent` / `WorldAgent` 提供异步协作审查。
> **v0.25.0 重大变更**：Context Rot 显式防御 + 四级错误分类与恢复。`ContextPrioritizer` 按 Critical/High/Normal/Background 排序系统提示词并双重锚定关键约束；`ErrorSeverity` 把错误分为 Fatal/Retry/Degraded/UserAction，后端支持指数退避重试与降级回退，前端 `AgentInterruptionModal` 显式中断 Fatal/UserAction 错误。
> **v0.23.74 重大变更**：场景优先架构迁移完成——`scenes.content` 为唯一叙事真相源，`chapters.content` 为只读聚合投影。创世提示词场景化，幕前编辑器纯正文无缝拼接。

## 架构理念

StoryMoss 采用创新的**剧院式双界面架构 + 场景化叙事 + 增强记忆系统**：

- **幕前 (Frontstage)**: 沉浸式写作界面，如同登台演出
- **幕后 (Backstage)**: 专业工作室，如同后台准备
- **场景 (Scene)**: 戏剧冲突驱动的叙事单位，取代传统章节
- **记忆 (Memory)**: 基于 llm_wiki 的知识图谱，真正的"越写越懂"

---

## 系统架构图

```
┌─────────────────────────────────────────────────────────────────────────┐
│                        StoryMoss (草苔) v0.23.13                          │
│              Tauri 2.4 + React 18 + TypeScript 5.8 + Vite 6              │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                         │
│  ┌─────────────────────────┐        ┌─────────────────────────┐         │
│  │     🎭 幕前 Frontstage   │        │     🎬 幕后 Backstage    │         │
│  │    (沉浸式写作界面)      │        │    (专业工作室)          │         │
│  ├─────────────────────────┤        ├─────────────────────────┤         │
│  │                         │        │                         │         │
│  │  • 极简阅读写作界面      │◄──────►│  • 故事/场景/角色管理     │         │
│  │  • TipTap 富文本编辑器   │        │  • LLM 模型配置中心       │         │
│  │  • 场景大纲侧边栏        │        │  • 技能系统               │         │
│  │  • AI 续写辅助          │        │  • 知识图谱浏览          │         │
│  │  • 写作风格切换          │        │  • 工作室配置管理        │         │
│  │  • 禅模式全屏           │        │  • 数据导出/分析          │         │
│  │  • 角色卡片弹窗          │        │                         │         │
│  │                         │        │                         │         │
│  │  暖色调 (#f5f4ed)        │        │  深色主题 (Cinema)       │         │
│  │  Claude 阅读体验设计     │        │  电影感专业界面          │         │
│  │                         │        │                         │         │
│  └──────────┬──────────────┘        └──────────┬──────────────┘         │
│             │                                   │                        │
│             └───────────────┬───────────────────┘                        │
│                             ▼                                          │
│  ┌─────────────────────────────────────────────────────────────────┐   │
│  │                    Tauri Bridge (IPC)                            │   │
│  │           Commands + Events + Window Management                  │   │
│  └─────────────────────────────────────────────────────────────────┘   │
│                             │                                          │
│  ┌──────────────────────────┴──────────────────────────────────────┐   │
│  │                      Backend (Rust) - v0.23.13 Core                │   │
│  ├─────────────────────────────────────────────────────────────────┤   │
│  │                                                                  │   │
│  │  🎪 SCENE SYSTEM (场景化叙事)                                     │   │
│  │  ┌─────────────────────────────────────────────────────────┐   │   │
│  │  │  • Scene: 戏剧目标、外部压迫、冲突类型、角色冲突         │   │   │
│  │  │  • StoryTimeline: 可视化场景序列、拖拽排序              │   │   │
│  │  │  • SceneGenerator: AI 场景生成建议                      │   │   │
│  │  └─────────────────────────────────────────────────────────┘   │   │
│  │                                                                  │   │
│  │  🧠 MEMORY SYSTEM (增强记忆系统)                                  │   │
│  │  ┌─────────────────────────────────────────────────────────┐   │   │
│  │  │  Layer 4: Multi-Agent Sessions (世界观/人物/文风助手)    │   │   │
│  │  │  Layer 3: Knowledge Graph (带权实体关系图谱)             │   │   │
│  │  │  Layer 2: Vector Store (CJK分词语义检索)                 │   │   │
│  │  │  Layer 1: Raw Sources (场景正文、角色设定)               │   │   │
│  │  └─────────────────────────────────────────────────────────┘   │   │
│  │                                                                  │   │
│  │  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐ │   │
│  │  │   Agents    │  │   Skills    │  │      LLM Adapter        │ │   │
│  │  │  ├─ Writer  │  │  ├─ Loader  │  │  ├─ OpenAI             │ │   │
│  │  │  ├─ NovelCreation│ ├─ Executor│ │  ├─ Anthropic         │ │   │
│  │  │  ├─ Planner │  │  ├─ Registry│  │  ├─ Ollama (本地)      │ │   │
│  │  │  ├─ Style   │  │  └─ Builtin │  │  └─ Azure/DeepSeek...  │ │   │
│  │  │  └─ Plot    │  │             │  │                         │ │   │
│  │  └─────────────┘  └─────────────┘  └─────────────────────────┘ │   │
│  │                                                                  │   │
│  │  📦 STUDIO SYSTEM (工作室配置)                                    │   │
│  │  ┌─────────────────────────────────────────────────────────┐   │   │
│  │  │  • StudioConfig: 每部小说独立配置                        │   │   │
│  │  │  • Import/Export: ZIP格式导入导出                        │   │   │
│  │  │  • Theme System: 幕前暖色/幕后暗色默认主题              │   │   │
│  │  └─────────────────────────────────────────────────────────┘   │   │
│  │                                                                  │   │
│  └─────────────────────────────────────────────────────────────────┘   │
│                             │                                          │
│  ┌──────────────────────────┴──────────────────────────────────────┐   │
│  │                      Data Layer                                   │   │
│  ├─────────────────────────────────────────────────────────────────┤   │
│  │                                                                  │   │
│  │  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐ │   │
│  │  │   SQLite    │  │  LanceDB    │  │    File System          │ │   │
│  │  │  (r2d2池)   │  │  (向量检索)  │  │  • 技能库               │ │   │
│  │  │  • Stories  │  │  • 场景嵌入  │  │  • 导出文件             │ │   │
│  │  │  • Scenes*  │  │  • 实体向量  │  │  • 工作室配置           │ │   │
│  │  │  • Chapters │  │  • 语义搜索  │  │                         │ │   │
│  │  │  • Characters│ │             │  │  *Scene 为内容真相源     │ │   │
│  │  │  • KG Entities│ └─────────────┘  └─────────────────────────┘ │   │
│  │  │  • KG Relations                                                 │
│  │  │  • WorldBuilding                                                │
│  │  └─────────────┘                                                  │   │
│  │                                                                  │   │
│  └─────────────────────────────────────────────────────────────────┘   │
│                                                                         │
└─────────────────────────────────────────────────────────────────────────┘
```

---

## 核心系统详解

### 🛡️ 上下文健康与错误恢复 (v0.25.0)

v0.25.0 在原有智能创作链路之上增加了两道防御性基础设施：

#### 1. Context Rot 显式防御

长系统提示词容易出现 "Lost in the Middle"——模型对中间段落的约束记忆衰减。`ContextPrioritizer` 把系统提示词拆分为带优先级的 `ContextChunk`：

- **Critical**：合同红线、在世作者保护、反 AI 陈词滥调等绝对不能违反的约束
- **High**：角色核心、伏笔、四元组等强信号上下文
- **Normal**：写作风格、方法论、世界设定等常规上下文
- **Background**：历史参考、弱关联记忆等辅助信息

排序后 Critical 信息同时出现在提示词开头和结尾的轻量摘要中，实现双重锚定。`ContextHealthMetrics` 记录各类别的 token 数与预算使用率，供诊断卡片实时查看。

#### 2. 四级错误分类与恢复

后端错误统一注入 `ErrorSeverity`：

| Severity       | 含义         | 典型场景              | 恢复策略                                    |
| -------------- | ------------ | --------------------- | ------------------------------------------- |
| **Fatal**      | 无法自动恢复 | 未知内部 panic        | 记录并终止，前端弹 `AgentInterruptionModal` |
| **Retry**      | 瞬态错误     | 模型连接超时、DB 锁定 | 指数退避重试，或切换候选模型                |
| **Degraded**   | 可降级继续   | 上下文缺失            | 执行简化路径并提示用户                      |
| **UserAction** | 需要用户处理 | 订阅、校验、模型禁用  | 前端弹 `AgentInterruptionModal` 引导设置。例外：`active_run`（该故事已有进行中的创作任务）不中断纸面，只留底栏。 |

`error_recovery.rs` 提供 `retry_with_backoff` 与 `with_degraded_fallback`；`GatewayExecutor` 与 `smart_execute` 的 DB 加载已接入重试。前端 `errorHandler.ts` 按 `severity` 兜底推荐动作，`AgentInterruptionModal` 对 Fatal/UserAction 直接中断当前流程。

### 🏗️ 分层架构 (v0.23.6)

v0.23.6 在 v0.19.0 分层基础上进一步完成 **全局单例清零**（14 个 `static`/缓存改为 Tauri State 注入）与 **模块循环依赖斩断**，并新增 **PromptSynthesis 提示词合成层** 支撑 TriShot 三击生成管线。当前核心调用链为：

```
Frontend (React)
      │ invoke / listen
      ▼
Tauri Command Layer (commands/*.rs)   ← 薄层：参数校验 + EmitSync
      │
      ├─ DTO (db/dto.rs)              ← 请求/响应序列化对象
      │
      ├─ Domain Service                 ← 业务编排（story_system/*_service.rs）
      │
      ▼
Repository Layer (db/repositories*.rs) ← 数据访问
      │
      ▼
SQLite / LanceDB / File System
```

#### Command 层 (`src-tauri/src/commands/`)

- 按领域拆分为 20 个文件：`story.rs`、`chapter.rs`、`scene_commands.rs`、`character.rs`、`memory.rs`、`story_system.rs`、`pipeline.rs` 等
- 统一使用 `State<'_, DbPool>` 注入，返回 `Result<T, AppError>`
- 通过 `commands/utils.rs` 的 `EmitSync` trait 在变更后发射 `sync-event`

#### DTO 层 (`src-tauri/src/db/dto.rs`)

- v0.9.0 新增：将 18+ 个请求/响应结构体从 `models.rs` 迁出
- 包括：`CreateSceneRequest`、`UpdateSceneRequest`、`CreateStoryRequest`、`UpdateStoryRequest`、`CreateCharacterRequest`、`CreateChapterRequest`、`CreateAiOperationRequest`、`StudioExportRequest` 等
- 原则：贫血模型（`models.rs`）只保留数据库实体，DTO 只承担序列化/反序列化职责

#### 领域服务层 (`src-tauri/src/story_system/`)

- `chapter_service.rs`：章节变更后的伏笔检测、自动化触发（v0.23.74: `ChapterCommitDebouncer` 已由 `SceneCommitDebouncer` 接替）
- `scene_service.rs`：场景内容变更后的 KG Ingest、向量索引、world_building 刷新、**SceneCommitDebouncer**（30s 防抖 auto_commit + 分章 + v0.51.0 观察/Ingest 同窗分流）
- `commit_service.rs`：`SceneCommitService` — 场景级 commit，驱动 5 个 Projection Writer
- `mod.rs`：`StorySystemEngine`、ContractTree / RuntimeContract

#### Repository 层 (`src-tauri/src/db/repositories*.rs`)

- `repositories.rs`：Story / Scene / Chapter / Character 通用仓库
- `repositories_story_system.rs`：StoryContract / SceneCommit / MemoryItem / ReadingPower 等专用仓库
- `repositories_narrative.rs` / `repositories_pipeline.rs` / `repositories_export.rs`：各垂直域仓库

#### PromptRegistry 层 (`src-tauri/src/prompts/`)

- v0.19.0 新增：统一 LLM 提示词注册表，所有硬编码提示词提取为可配置项
- `registry.rs`：35+ 内置 prompt，15 个 `PromptCategory` 分类，支持 `resolve_prompt()` 运行时读取覆盖
- `commands.rs`：IPC 命令（`list_prompt_entries`、`save_prompt_override`、`reset_prompt_override`、`reset_all_prompt_overrides`、`resolve_prompt_content`）
- 消费者：Writer/Inspector/Commentator/Planner/Analyzer/Probe/Memory/Knowledge/Skill/Methodology 等全部模块

---

### 🗄️ 数据库与迁移框架 (v0.19.0)

#### 数据层组件

| 组件                        | 路径                             | 职责                                             |
| --------------------------- | -------------------------------- | ------------------------------------------------ |
| `connection.rs`             | `src-tauri/src/db/connection.rs` | `DbPool`、初始 Schema、`init_db()`、遗留内联迁移 |
| `migrations.rs`             | `src-tauri/src/db/migrations.rs` | 自定义 `MigrationRunner`，扫描 `.sql` 文件       |
| `migrations/V007~V027*.sql` | `src-tauri/src/db/migrations/`   | 21 个版本化 SQL 迁移                             |
| `dto.rs`                    | `src-tauri/src/db/dto.rs`        | 请求/响应 DTO                                    |
| `models.rs`                 | `src-tauri/src/db/models.rs`     | 数据库实体模型                                   |
| `traits.rs`                 | `src-tauri/src/db/traits.rs`     | 仓库 trait 抽象                                  |

#### MigrationRunner 设计

- 因项目使用 rusqlite 0.39，**自定义实现** `MigrationRunner`（未使用 refinery 默认 rusqlite 特性）
- 扫描 `V{version}__{description}.sql` 文件名，按版本排序
- 通过 `schema_migrations` 表追踪已应用版本
- 每个迁移在独立事务中执行；自动忽略 SQL 中的 `BEGIN/COMMIT/ROLLBACK`
- 对 `duplicate column name` / `already exists` 等错误幂等跳过
- `run_with_legacy()` 先跑 SQL 迁移，再跑遗留 Rust inline 迁移，保证平滑升级

---

### 🎪 场景化叙事系统 (Scene System)

#### 场景模型

```rust
pub struct Scene {
    pub id: String,
    pub story_id: String,
    pub sequence_number: i32,      // 场景序号
    pub title: String,

    // 戏剧结构
    pub dramatic_goal: String,      // 戏剧目标
    pub external_pressure: String,  // 外部压迫
    pub conflict_type: ConflictType, // 冲突类型

    // 角色参与
    pub characters_present: Vec<String>,
    pub character_conflicts: Vec<CharacterConflict>,

    // 内容
    pub content: String,
    pub setting: Setting,

    // 关联
    pub previous_scene_id: Option<String>,
    pub next_scene_id: Option<String>,
}

pub enum ConflictType {
    ManVsMan,        // 人与人
    ManVsSelf,       // 人与自我
    ManVsSociety,    // 人与社会
    ManVsNature,     // 人与自然
    ManVsTechnology, // 人与科技
    ManVsFate,       // 人与命运
}
```

#### 场景 vs 章节

| 特性     | 章节 (Chapter) | 场景 (Scene)    |
| -------- | -------------- | --------------- |
| 驱动方式 | 时间/长度驱动  | 戏剧冲突驱动    |
| 结构     | 线性序列       | 网络化关联      |
| AI 理解  | 文本内容       | 戏剧目标 + 冲突 |
| reorder  | 简单排序       | 依赖关系维护    |

---

### 🧠 增强记忆系统 (Memory System)

基于 [karpathy/llm_wiki](https://github.com/karpathy/llm_wiki) 方法论实现。

#### 四层架构

```
┌─────────────────────────────────────────┐
│  Layer 4: Multi-Agent Sessions          │
│  - WorldBuilding Agent (世界观助手)      │
│  - Character Agent (人物助手)            │
│  - WritingStyle Agent (文风助手)         │
│  - Plot Agent (情节助手)                 │
│  - Scene Agent (场景助手)                │
│  - Memory Agent (记忆助手)               │
├─────────────────────────────────────────┤
│  Layer 3: Knowledge Graph               │
│  - Entity (实体)                        │
│  - Relation (关系，带 strength 0-1)      │
│  - 关系强度动态计算                      │
├─────────────────────────────────────────┤
│  Layer 2: Vector Store                  │
│  - CJK Bigram Tokenizer                 │
│  - 语义检索                              │
│  - 相似度搜索                            │
├─────────────────────────────────────────┤
│  Layer 1: Raw Sources                   │
│  - 场景正文                              │
│  - 角色设定                              │
│  - 世界设定                              │
└─────────────────────────────────────────┘
```

#### 两步思维链 Ingest

```rust
impl IngestPipeline {
    pub async fn ingest(&self, content: &IngestContent) -> Result<(), Error> {
        // Step 1: 分析阶段
        let analysis = self.analyze_content(content).await?;
        // 提取：实体、关系、事件、情感、伏笔

        // Step 2: 生成阶段
        let knowledge = self.generate_knowledge(&analysis).await?;
        // 生成：实体档案、关系强度、事件重要性

        // 保存
        self.save_to_graph(&knowledge).await?;
        self.save_to_vector_store(&knowledge).await?;

        Ok(())
    }
}
```

#### 四阶段查询检索

```rust
impl QueryPipeline {
    pub async fn query(&self, query: &str) -> Result<QueryResult, Error> {
        // Stage 1: CJK二元组分词搜索
        let search_results = self.token_search(query).await?;

        // Stage 2: 图谱扩展（基于关系强度）
        let graph_expansion = self.graph_expansion(&search_results).await?;

        // Stage 3: 预算控制（4K-1M tokens可配）
        let selected = self.budget_control(
            &search_results,
            &graph_expansion
        ).await?;

        // Stage 4: 带引用编号的上下文组装
        let context = self.assemble_context(&selected).await?;

        Ok(QueryResult { context, citations })
    }
}
```

---

### 🤖 AI 智能生成系统

#### NovelCreationAgent

```rust
pub struct NovelCreationAgent {
    llm_adapter: Arc<dyn LlmAdapter>,
}

impl NovelCreationAgent {
    /// 根据用户输入生成世界观选项（3个）
    async fn generate_world_building_options(
        &self,
        user_input: &str,
    ) -> Result<Vec<WorldBuilding>, Error>;

    /// 根据世界观生成角色谱选项
    async fn generate_character_profiles(
        &self,
        world_building: &WorldBuilding,
    ) -> Result<Vec<Vec<CharacterProfile>>, Error>;

    /// 生成文字风格选项
    async fn generate_writing_styles(
        &self,
        genre: &str,
        world_building: &WorldBuilding,
    ) -> Result<Vec<WritingStyle>, Error>;

    /// 生成首个场景
    async fn generate_first_scene(
        &self,
        story_context: &StoryContext,
    ) -> Result<Scene, Error>;
}
```

#### 引导式创建流程

```
用户输入类型 → AI生成世界观选项 → 用户选择/编辑 →
AI生成角色谱选项 → 用户选择/编辑 →
AI生成文字风格选项 → 用户选择/编辑 →
AI生成首个场景 → 开始创作
```

---

### 📦 工作室配置系统

#### 配置架构

```
~/.config/storymoss/
├── config.json              # 全局配置
└── studios/
    └── {story_id}/
        ├── studio.json          # 工作室主配置
        ├── llm_config.json      # LLM配置
        ├── ui_config.json       # 界面配置
        ├── agent_bots.json      # Agent配置
        └── ...
```

#### 导入/导出

```rust
pub struct StudioManager;

impl StudioManager {
    /// 导出工作室配置到 .storymoss ZIP
    pub async fn export_studio(
        &self,
        story_id: &str,
        output_path: &Path,
    ) -> Result<()>;

    /// 从 .storymoss ZIP 导入工作室配置
    pub async fn import_studio(
        &self,
        import_path: &Path,
        options: ImportOptions,
    ) -> Result<ImportResult>;
}
```

---

### 📜 场景版本系统 (Phase 3.x)

**版本管理架构**

```
┌─────────────────────────────────────────┐
│         Scene Version System            │
├─────────────────────────────────────────┤
│                                         │
│  SceneVersionRepository                 │
│  ├─ create_version()     # 创建快照     │
│  ├─ get_versions()       # 获取历史     │
│  ├─ get_version()        # 获取特定版本 │
│  └─ delete_version()     # 删除版本     │
│                                         │
│  SceneVersionService                    │
│  ├─ compare_versions()   # 版本对比     │
│  ├─ restore_version()    # 恢复版本     │
│  ├─ get_version_chain()  # 版本链       │
│  └─ get_version_stats()  # 统计信息     │
│                                         │
│  VersionTimeline (React)                │
│  ├─ VersionCard          # 版本卡片     │
│  ├─ DiffViewer           # 差异查看     │
│  └─ ConfidenceIndicator  # 置信度指示   │
│                                         │
└─────────────────────────────────────────┘
```

**版本模型**

```rust
pub struct SceneVersion {
    pub id: String,
    pub scene_id: String,
    pub version_number: i32,        // 版本号 (v1, v2, ...)

    // 内容快照
    pub title: Option<String>,
    pub content: Option<String>,
    pub dramatic_goal: Option<String>,
    pub conflict_type: Option<ConflictType>,

    // 版本元数据
    pub word_count: i32,
    pub change_summary: String,
    pub created_by: CreatorType,    // user/ai/system
    pub confidence_score: Option<f32>,

    // 版本链
    pub previous_version_id: Option<String>,
    pub superseded_by: Option<String>,
}
```

### 🔍 混合搜索系统 (Phase 1.3)

**RRF 融合排序**

```
┌─────────────────────────────────────────┐
│          Hybrid Search                  │
├─────────────────────────────────────────┤
│                                         │
│  Query: "主角与反派的冲突"               │
│                                         │
│  ┌─────────────┐    ┌─────────────┐    │
│  │ BM25 Search │    │Vector Search│    │
│  │  (CJK分词)  │    │(余弦相似度) │    │
│  └──────┬──────┘    └──────┬──────┘    │
│         │                   │           │
│         ▼                   ▼           │
│  ┌─────────────────────────────────┐   │
│  │    RRF Fusion (k=60)            │   │
│  │    score = Σ(1/(k+r))           │   │
│  └─────────────────────────────────┘   │
│                    │                    │
│                    ▼                    │
│         ┌──────────────────┐            │
│         │  Hybrid Results  │            │
│         └──────────────────┘            │
│                                         │
└─────────────────────────────────────────┘
```

### 🧠 记忆保留系统 (Phase 1.4)

**艾宾浩斯遗忘曲线**

```
R(t) = R₀ × e^(-λt) + Σ(强化奖励)

其中:
- R₀: 初始置信度
- λ: 衰减率 (架构级 0.01, 默认 0.05, 瞬态 0.1)
- t: 距离上次访问的天数
- Σ(强化): 每次访问增加的奖励
```

**优先级分级**

```rust
pub enum PriorityLevel {
    Critical,    // > 0.8  - 必须保留
    High,        // 0.6-0.8 - 优先保留
    Medium,      // 0.4-0.6 - 正常保留
    Low,         // 0.2-0.4 - 可压缩
    Forgotten,   // < 0.2  - 可归档
}
```

---

### 🏛️ Story System 合同驱动体系 (v6.0.0)

**四级合同架构**

```
┌─────────────────────────────────────────┐
│           Story System                  │
├─────────────────────────────────────────┤
│                                         │
│  MASTER_SETTING (故事级全局设定)          │
│  └─ Volume (卷级设定)                    │
│     └─ Chapter (章节级设定与预期)         │
│        └─ Review (审阅与修订合同)         │
│                                         │
│  SCENE_COMMIT (写后真源)                 │
│  ├─ state_deltas_json                   │
│  ├─ entity_deltas_json                  │
│  ├─ accepted_events_json                │
│  └─ projection_status_json              │
│                                         │
│  5 Projection Writers                   │
│  ├─ StateProjectionWriter               │
│  ├─ IndexProjectionWriter               │
│  ├─ SummaryProjectionWriter             │
│  ├─ MemoryProjectionWriter              │
│  └─ VectorProjectionWriter              │
│                                         │
│  ContractTree / RuntimeContract         │
│  └─ 动态合并上层合同 → 运行时约束         │
│                                         │
└─────────────────────────────────────────┘
```

**领域服务下沉 (v0.9.0)**

- `story_system/chapter_service.rs`：`ChapterService` 统一处理 `on_chapter_updated` / `on_chapter_created`
  - `ChapterCommitDebouncer`：30 秒 debounce 后调用 `SceneCommitService::auto_commit`
  - `PayoffDetector`：检测逾期伏笔并发射 `PayoffOverdue` 事件
  - `AutomationTrigger`：触发 `ChapterContentUpdated` / `ChapterCreated` 自动化事件
- `story_system/scene_service.rs`：`SceneService` 统一处理 `on_scene_updated` / `on_scene_created` / `on_scene_deleted`
  - `SceneIngestor`：后台 KG Ingest + 向量索引更新
  - `SceneAutomationTrigger`：触发 `SceneContentUpdated` / `SceneCreated`
- 原 `commands/chapter.rs` 与 `scene_commands.rs` 只保留薄封装：参数校验 → 调用 Service → 发射同步事件

**防幻觉三定律**

1. 合同即法律 — 所有生成内容受合同约束
2. 设定即物理 — 世界观设定如物理定律般不可违背
3. 发明需识别 — 新实体必须被明确识别并记录

---

### 🧠 三层记忆编排器 (v6.0.0)

**MemoryOrchestrator 架构**

```
┌─────────────────────────────────────────┐
│      MemoryOrchestrator                 │
├─────────────────────────────────────────┤
│                                         │
│  Working Memory (50% budget for write)  │
│  ├─ 最近 5 章正文摘要                    │
│  ├─ 活跃角色（出场 > 3 次）               │
│  └─ 开放伏笔（未回收）                    │
│                                         │
│  Episodic Memory (30% budget)           │
│  ├─ state_changes 时间线                 │
│  └─ relationships 演变                   │
│                                         │
│  Semantic Memory (20% budget)           │
│  ├─ 长期事实（按优先级过滤）              │
│  │   Critical > High > Medium > Low     │
│  └─ 源章节窗口过滤（最近 30 章）          │
│                                         │
│  MemoryPack 组装                        │
│  └─ 按任务类型分配预算权重               │
│      write: 50/30/20                    │
│      plan:  20/30/50                    │
│      review: 30/40/30                   │
│                                         │
└─────────────────────────────────────────┘
```

---

### 📈 追读力评估系统 (v6.0.0)

**ReadingPowerEvaluator 五维评估**

```rust
pub struct ReadingPowerEvaluation {
    pub overall_score: f32,        // 0-100
    pub hook_count: i32,           // 悬念/冲突/转折
    pub coolpoint_count: i32,      // 打脸/收获/揭秘
    pub micropayoff_count: i32,    // 小承诺兑现
    pub debt_count: i32,           // 未兑现承诺
    pub trend: Vec<f32>,           // 最近 N 章趋势
}
```

**DebtManager 债务追踪**

- 创建债务 → 逾期计息（每日 5%）→ 覆盖合同跳过 → 兑现销账

---

### 📚 体裁模板库 (v6.0.0)

**GenreProfile 外部化**

- 启动时优先读取 `{app_data_dir}/templates/genres.json`
- 内置 37 个网文体裁模板，支持自定义编辑
- 模板五要素：核心基调、节奏策略、反模式清单、参考数据表、典型结构

---

### 🔍 Anti-AI 五维审查 (v6.0.0)

**AntiAiReviewer 架构**

- 词汇维度：Cliché 检测 + 重复用词
- 语法维度：句式多样性 + 被动语态
- 叙事维度：段落均匀度 + 感官密度
- 情感维度：标签化检测 + 展示 vs 告知
- 对话维度：说明性对话 + 标签单调性
- 输出：overall_score + issues + suggestions + flagged_passages

---

### ⏱️ 分时介入架构 (v0.13.0)

**解决的核心矛盾**：AI 长篇小说创作中"质量与速度不可兼得"——强化专业资产介入导致生成过慢，放松则质量低劣。

**根因诊断（B + E）**：

- **B（资产被错误同步化）**：合同、伏笔、Inspector、记忆各有最佳发力时机，却全压在"Writer 一次 LLM 调用"那个点上
- **E（写与审被错误耦合）**：写（快）和审（深）被焊死在一条同步链路，用户全程干等

**第一性原理**：把大灾难变成即时可见的小债务。蚂蚁搬家，不积巨石。

**三条时间线**：

```
┌─────────────────────────────────────────────────────────────┐
│  时间线 1：写作时刻（热路径，< 15s，用户等待）                │
│  QuickPreflightChecker → WriteTimeBundle（红线突出+题材自适应）│
│  → generate_for_task 直连 LLM → 立即返回正文                  │
│  代码：execute_time_sliced (agents/orchestrator.rs)          │
└─────────────────────────────────────────────────────────────┘
          │ 正文已返回，spawn 后台（不阻塞）
          ▼
┌─────────────────────────────────────────────────────────────┐
│  时间线 2：审计时刻（温路径，30-90s，后台异步）                │
│  AuditExecutor → Inspector 7 维审计（memory 优先）            │
│  → create_annotation_with_meta（type=ai_audit）              │
│  → emit SyncEvent::AnnotationCreated → 前端自动渲染标注       │
│  代码：task_system/audit_executor.rs                          │
└─────────────────────────────────────────────────────────────┘
          │ 每 5 段条件触发
          ▼
┌─────────────────────────────────────────────────────────────┐
│  时间线 3：洞察时刻（冷路径，分钟级，跨章节深度）              │
│  InsightExecutor → 追读力趋势 + 债务汇总 + annotation 盘点    │
│  → 整体健康度评分 → story_summaries → NarrativeAnalysis 页    │
│  代码：task_system/insight_executor.rs                        │
└─────────────────────────────────────────────────────────────┘
```

**GenerationMode 三值**（v0.41.0 起仅约束**改写**路径；幕前续写固定 Agency Append，不再读 TimeSliced/TriShot）：

- `Fast`：Ghost Text 等实时补全（原有，不变）
- `TimeSliced`：历史默认三时间线；**续写已切断**（`execute_time_sliced` 不再是续写入口），设置 UI 已移除该选项
- `Full`：同步审计+Rewrite 闭环（划词改写 / Planner / Workflow）

**Phase 0 实测验证**（qwen3.6-35b，3 场景 A/B 盲测）：

- 最小约束 vs 全量资产平均质量差距 **7.9%**（< 30% 阈值）→ 架构成立
- prompt 长 160% 仅耗时多 7% → 证实"慢在同步链路而非 Writer 本身"
- 三条实证改进：红线突出注入、题材自适应 bundle、memory 维度优先审计

**前端可见物**：

- 顶栏 **DebtIndicator**（债务指示器）：未处理 annotation 计数，超阈值红色警告
- 编辑器内 **TextAnnotationMark**：ai_audit 类型按 severity 动态着色（high=红/medium=琥珀/low=蓝）
- 叙事分析页 **深度洞察 section**：健康度仪表盘 + 追读力趋势柱状图

**设计文档**：[`docs/plans/2026-06-14-time-sliced-intervention-design.md`](./docs/plans/2026-06-14-time-sliced-intervention-design.md)

---

### 📊 可观测性系统 (v6.0.0)

**Ingest 作业追踪**

- `ingest_jobs` 表：pending → running → completed/failed
- `ingest-job-updated` Tauri 事件推送状态变更
- 幕前顶栏 🧠 图标实时显示最近 Ingest 健康状态

**功能使用度量**

- `feature_usage_logs` 表：feature_id / action / story_id / metadata
- `telemetry/mod.rs`：本地 SQLite 记录，零网络传输
- Settings 页面「数据统计」标签：30 天柱状图

**Projection 健康检查**

- 解析 `scene_commits.projection_status_json`
- 逐 Writer 展示成功/失败状态与错误原因

---

### 🔒 类型安全基座 (v6.0.0)

**ts-rs 自动生成**

- Rust `SyncEvent` / `FrontstageEvent` / `BackstageEvent` 添加 `#[derive(TS)]`
- 编译时生成 TypeScript 绑定到 `src-frontend/src/generated/`

**前端穷尽匹配**

```typescript
function assertUnreachable(x: never): never {
  throw new Error(`Unhandled case: ${x}`);
}
// default case 中使用，新增 variant 时编译失败
```

**IPC 一致性检查**

- `scripts/verify-ipc-manifest.py` 解析 `generate_handler![]` 与前端 `loggedInvoke`
- 前端调用未注册命令时报 ERROR

---

### 🤝 Agency 多代理创作框架（创世 2.0）

**职责**：多代理创作框架的创世 2.0 实现——黑板模型 + ReAct 工具循环 + 三角色（主创 Writer / 管理 Producer / 编辑审计 Editor），端到端从一句话 premise 生成新故事（世界观/角色/大纲/首章草稿），并支持逐章续写的并行稳态循环。

**模块**：`src-tauri/src/agency/`

- `board.rs`：BlackboardService（资产区/草稿区/审查区分区读写）
- `tool_loop.rs`：ReAct 工具循环（原生 `tool_calls` 优先，文本 JSON action 回退）
- `tools.rs`：工具注册表（按角色白名单，内置黑板/故事工具）
- `roles.rs`：三角色 spec 与系统提示词
- `coordinator.rs`：创世/续写协调器——质量门判定（`evaluate_gate`）、并行稳态循环（编辑审第 N 章与主创写第 N+1 章并发）、request_id 定点取消
- `continue_loop.rs`：续写后台回流/活动日志；`run_asset_ingest` 供续写与观察共用
- `observe.rs`：手写/粘贴正文观察编排（设计 `docs/plans/2026-08-17-prose-observe-agency-design.md`）
- `outline_replan.rs`：章纲重规划（v0.67.0，P0-2）——编辑旧章后下游章纲失效标记、按当前正文预览新纲（≤3 章不落库）、只落库作者勾选条目（`mark_outline_stale_for_edit` / `preview` / `apply`）
- `editor_agreement.rs`：判官一致率（v0.68.0，P1-4）——gate 判定落 `editor_gate_records`、引用幸存判定（成稿中是否留存）、每章采纳率与修改率对照（只读聚合）
- `technique_feedback.rs`：手法回灌（v0.69.0，P1-5）——每拍手法落库（V147 `beat_technique_log`）、作者反馈按时间窗归因、统计/重置（供 `human_voice::choose_technique_index` 与学习中心消费）
- `story_system::volume_plan`（v0.70.0，P1-3）：卷/弧中层计划——VOLUME 合同存取（同卷号原地更新）、卷纲状态机（no_plan/in_volume/past_end）、章纲注入块渲染与指南针规模接卷
- `serial_harness.rs`（`#[cfg(test)]`，v0.71.0，P2-6）：长篇稳定性回归门——同场景四拍串联（死亡落库 / 死亡重演被拦 / 物品归属被拦 / 知识越界被拦），确定性 MockLlm、随 `cargo test` 进 CI
- `human_voice::corpus_calibration`（`#[cfg(test)]`，v0.72.0，P2-7）：人类语料校准探针——公版语料（`resources/voice_corpus/`）逐篇跑规则与指标分布；`FLAT_RUN_LEN` 据校准从 3 提到 4，`SD_MIN_PARAGRAPH_SENTENCES` 把句长离散度指标与发现门解耦
- `retrieval.rs`：续写检索门（v0.66.0，P0-1 检索接线）——以节拍卡为查询源做一次向量检索，把前文相关原文摘录作为只读块注入 writer prompt（`build_retrieval_query` / `render_retrieval_block` / `fetch_retrieval_block`；失败静默降级）
- `gate.rs`：质量门规则复检（规则问题归并 + 复检上下文构建）；门径为编辑裁决 + 规则复检 + 至多 1 轮修订，未过门不装配
- `budget.rs`：AgencyBudget——按角色并发信号量（writer/producer/editor）+ run 级 token 预算硬上限（默认 30 万 tokens）+ agency 全局 LLM 并发闸门（跨 run 在途上限 3，request_id RAII 注册，锁序：先 run 级角色预算后全局闸门）
- `materialize.rs`：创作资产自动落库（characters / world_buildings / story_outlines）
- `session.rs`：SessionService——`agency_sessions` 会话快照（机械提取 + Background 档五段摘要双层）与跨会话恢复支撑
- `repository.rs` / `models.rs`：`agency_runs` / `agency_board_items` 持久化
- `bus.rs`：消息总线（P2 已接线，协调器回收代理消息）
- `commands.rs`：IPC 命令

**IPC**：`agency_start_genesis`（立即返回 run_id，进度经 `agency-run-progress` 事件推送）/ `agency_continue_chapter` / `agency_continue_batch`（续写循环）/ `agency_get_run` / `agency_list_board` / `agency_cancel_run`（按 request_id 定点取消该 run 的在途 LLM 调用，不再全局取消）。

**依赖**：db / llm / router / prompts；**被依赖**：无（禁止反向依赖）。

**提示词**：`resources/prompts/agency/`。

**创世入口**：`smart_execute` 检测到小说创建意图即切换到 agency 创世流程，进度镜像到 `smart-execute-progress`；旧 GenesisPipeline 已移除（TriShot 续写路径保留）。

**意图识别 LLM 化（v0.30.11）**：`smart_execute` 的小说创建意图检测由朴素子串匹配（`user_input.contains(pattern)`）改为 LLM 意图分类器--`IntentParser::classify_writing_intent`（`src-tauri/src/intent.rs`）单次 LLM 调用产出 `WritingIntentClassification`（`is_new_novel`/`is_continuation`/`task_type`/`is_prose_request`/`input_clarity`/`detected_genre`/`confidence`），8s 超时 + 保守降级回退 + 会话级 LRU 缓存（64）。分类结果经前端 `classifyIntent` IPC -> `smart_execute` payload -> `PlanContext.intent_classification` -> planner/executor -> `task.parameters`（`detected_genre` + `task_type_hint`）下发到 agents；新增 `classify_intent` Tauri 命令。共替换 6 处高风险子串匹配点（`is_novel_creation_intent`、`find_template` 禁用、`from_instruction_and_context` 优先级 bug 修复 + hint 参数、force-correction 读 `is_prose_request`、`extract_genre` 否定+排序、intention_graph builder LLM 加固）。

**force-correction 覆盖 inspector（v0.30.12）**：planner 防线2「强制改 writer」capability 列表纳入 `inspector`（提取纯函数 `PlanGenerator::should_force_correct_to_writer` 按 LLM 分类分流--续写/创世/无分类/审查+prose 强制 writer，纯 Audit(非prose)/Rewrite 保留 inspector），「继续写当前这部小说」误路由到 inspector 返回质检报告而非续写正文的问题修复，续写现强制改 writer；提示词 Rule 9 澄清续写≠refine、Rule 21 加入 inspector 禁用。

**P3（代币优化 + 记忆持久性）**：

- **角色×任务模型路由**：主创走 Creative 档、管理走 Tool 档、编辑审计走 Background 档（经 ModelRole 体系解析，用户可按角色指派模型），`AgencyLlm::new(app_handle, run_id, role)` 按角色构造。
- **注入预算与三档目录**：上下文注入按 token 预算截断（tiktoken 计数，超预算降级裁剪）；黑板读取分 catalog（key+summary+version）/ summary / full 三档，ToolLoop 内维护会话窗口。
- **会话快照与恢复**：`agency_sessions` 表持久化会话快照；`agency_resume_run` 跨会话恢复——黑板复制到新 run + stale-replay 防护 + `.storymoss/sessions/` 文件归档。
- **V109 并发护栏**：`idx_agency_runs_one_active_per_story` 部分唯一索引（story_id 非 NULL 且 status 进行中）在 INSERT 即原子拦截同 story 并发 run；创作角色落库去重；质量门判定轮次可追溯（`evaluate_gate(..., round)`）。

**P4（验证循环）**：

- **四级 grader**（`graders.rs`）：code（确定性：字数/自重复/合同禁则）→ rule（合同兑现/追读力/规则复检）→ model（rubric 化编辑裁决，1-5 分维度评分且须引证据，旧格式回退兼容）→ human（用户修改率后置信号，字符二元组 Jaccard 距离，不进 gate）。
- **Gate v2 加权评分**：code 0.2 / rule 0.3 / model 0.5 加权总分，阈值 0.75，取代二元判定；gate 判定条目落黑板审查区（`item_type='gate'`，content 含 outcome + gate_score）。
- **V110 里程碑检查点**：`agency_checkpoints` 表按里程碑采集指标快照（chapters_done/words_total/gate_scores/tokens_used/elapsed_s），`agency_compare_checkpoints` 输出现在 vs 当时差值。
- **eval harness**（`eval_harness.rs`）：JSON 场景 + pass@k/pass^k 指标 + baseline.json 回归门，确定性模式随 `cargo test` 纳入 CI。
- **评估仪表盘**：`agency_eval_overview` IPC 五段聚合（gate 历史 + pass_rate + checkpoints + human_signals + 按角色 token 用量）；前端 `AgencyEval` 页（侧栏分析组「创作评估」，手绘 SVG 加权分趋势，零图表依赖）。

**P5（持续学习 + 代理可视化）**：

- **持续学习双轨**（`learning.rs`）：观察层——创作事件埋点写 `observations.jsonl`（app 数据目录，10MB 轮转，label 过滤防自观察）；后台 analyzer（`agency_analyze_learning`，Background 档模型）把观察提炼为 instinct（trigger/action/confidence 文件层存储）。
- **置信度引擎**：按证据数初始化置信度；用户反馈 `agency_instinct_feedback`（采纳 +0.05 / 纠正 −0.1）、周衰减 −0.02、低置信度 prune。
- **晋升管线**：instinct 置信度 ≥0.8 且跨 story 复现 → 晋升提案（`agency_promotion_candidates`）→ 学习中心人工确认（`agency_confirm_promotion`）→ 物化为 `skill.yaml` 技能；启动时自动 reload 已学技能。
- **学习中心页**：前端 `AgencyLearning`——模式列表与置信度、晋升提案确认/拒绝、观察流、手动「立即分析」；`agency_learning_overview` 聚合 IPC。
- **代理工作室页**：前端 `AgencyStudio`——三角色实时状态卡 + 黑板分区视图（事件驱动刷新）+ 活动时间线。
- **eval 纳入 CI 专用门禁**：CI 新增 `cargo test --lib agency::eval_harness` step；检查点对比 UI（`agency_compare_checkpoints` 前端落地）；`agency_eval_overview` 新增 story 级 token 聚合（每 run `MAX(tokens_used)` 去重后跨 run 求和）；rule grader 追读力口径对齐生产实现。

**续写检索门（v0.66.0，P0-1 检索接线；缘起 `docs/audits/2026-10-14-sherpa-benchmark-analysis.md`）**：Sherpa 的叙事世界模型是「状态跟踪 + 按需检索」一对——StoryMoss 的状态侧（KG/知识边界/物品账本/分层摘要）早已在生产路径，检索侧（LanceDB 向量检索）实现完整却从未被生成消费（`QueryPipeline` 零调用方、写时 Bundle 参考场景退化为关键词重叠 top 3）。本层把检索接进续写主路径：`write_beat_once` 在 `continuity_blocks` 生成后、`render_parts` 前，以节拍卡为查询源（在场角色名 ≤4 / 地点 / 冲突双方 ≤2 / 下一节点 / 指令 ≤40 字，总 ≤200 字）调 `embed_text_async`（全局语义 provider，缺省哈希回退）+ `ports::VectorStore::search`（向量路；`text_search` 是前缀 LIKE，中文多词召回不了故弃用），把 top 结果渲染成【前文相关原文（检索）】块——排除当前章及以后、score 降序同章去重、≤4 条 × ≤240 字、块 ≤1200 字、摘录「【】」降级「「」」防与 prompt 段落标记混淆。纪律：只读注入（不改门限/不改落库）、任何失败静默降级不阻断续写、无向量库（`try_state` 取不到）即跳过。开关 `AppConfig::continue_retrieval_enabled`（默认开）。测试：召回探针（FakeVectorStore 埋第 2 章细节 → 写第 40 章召回到）+ coordinator 注入/降级集成。

**人类语料校准（v0.72.0，P2-7；缘起 `docs/audits/2026-10-14-sherpa-benchmark-analysis.md`）**：`story_system::human_voice` 的阈值原为手调；本版用公版人类语料（`resources/voice_corpus/`——6 部 Project Gutenberg 明清白话小说各取正文前 2 万字符，约 12 万字；`corpus_calibration` 探针逐篇测量规则命中与句长 SD / 段落 CV 分位，可落 JSON）据证据修正：①**`FLAT_RUN_LEN` 3 → 4**——「恰好 3 句近等长」在 6 篇人类语料里 5 篇命中，而机器腔样本在该规则上零命中 ⇒ 3 是噪声门不是判别门（提到 4 后人类语料只剩 1/6 篇命中、机器腔命中数不变）；②**指标与发现门解耦**——句长离散度此前与发现门共用 `FLAT_RUN_LEN` 作段落过滤，改门会让指标漂移（同一语料 SD 12–14 → 6–9），新增 `SD_MIN_PARAGRAPH_SENTENCES = 3` 专供指标，保持 v0.65.0 基线口径。未放宽的规则与理由见报告：`mood-particle-absent` 在明清文言上 1/6 误报（register 不同，放宽会削弱现代语域判别力；规则本为 advisory 且 editor 不得据此判 blocking）；段落 CV 单独无判别力（人类中位 0.28 < 门 0.30），零误报靠「且无短段」合取——该合取承重。

**长篇稳定性回归门与概念体检（v0.71.0，P2-6/P2-9；缘起 `docs/audits/2026-10-14-sherpa-benchmark-analysis.md`）**：①P2-6 `agency::serial_harness`（`#[cfg(test)]`，确定性 MockLlm、进 CI）——把「零连续性衰减」做成可回归形态：同一场景四拍串联，第 1 拍写死角色后由保存钩子同款调用 `life_status::refresh_after_text` 落成持久事实，随后三拍分别**故意**重演死亡（`increment_replays_completed_deaths`）、使用「持有者不在场」的物品（`detect_possession_conflicts`）、说出 `character_states.secrets_unknown`（`detect_knowledge_leaks`）——断言违规稿不得落库、合规重试稿落库、四拍后死亡状态仍在；探针同时做**直接断言**（保证探针本身有效）与端到端断言（保证探针接在写作链路上）。守卫 `src-tauri/tests/serial_harness_guard.rs` 防回归门变空门。②P2-9 概念体检：`resources/prompts/agency/agency_problem_logline.md` 增三问（张力/赌注/心理）与「首行 logline + 三行诊断」输出格式；`coordinator::split_logline_diagnostics`（纯函数）切分诊断——**只有出现诊断标记才切分**（旧格式不误伤），诊断只 `log::info`（advisory，不阻塞、不进入 premise）；registry 契约测试 `problem_logline_carries_three_checks` 防三问被删。

**卷/弧中层计划（v0.70.0，P1-3；缘起 `docs/audits/2026-10-14-sherpa-benchmark-analysis.md`）**：Sherpa 的层级规划器是「季→弧→序列→剧集→场景」；StoryMoss 的三幕书纲（`story_outlines`）与逐章章纲之间没有正向计划层（段摘要每 10 章是回顾不是计划），而 `story_contracts` 的 `VOLUME` 类型早已定义、读路径已实现、全库无写入方。本层补齐：①`story_system::volume_plan`——`VolumePlan`（卷号/章范围/卷目标/卷末高潮/须兑现伏笔/线索预算/规模估计）序列化进 `story_contracts.contract_json`；`save_volume_plan` 同卷号**原地更新**（`version` 递增，与 CHAPTER 合同同语义）、不同卷号新建；`list/current` 读取；`volume_overview` 状态机 = `no_plan` / `in_volume`（含卷内余量）/ `past_end`（越过最后一卷卷末 → 建议下一卷）；`render_volume_block_for_chapter` 渲染「本卷计划 + 卷内进度」块（无卷纲返回 None）。②`AgencyCoordinator::generate_volume_plan`——Producer 档一次 `complete_json`（上下文 = 全书大纲压缩 + 世界观 + 角色 + 已有卷纲 + 最近 3 章章纲 + 未回收伏笔 6 条 + 已写进度；system 走新资产 `resources/prompts/agency/agency_volume_planner_system.md`）；卷号/起始章**以请求为准**（防模型改号），目标非空与章范围校验；命令层 `generate_volume_plan` 成功后落库——**只由作者在运行维护页显式触发**。③注入：`generate_chapter_outline` 的 `resolve_prompt_with_vars` 新增 `volume` 变量，`scene_outline.md` 以 `{{#if volume}}` 条件块插入（无卷纲时 prompt 与旧版逐字一致，短篇行为不变）；④指南针（`compass.rs`）的规模在有卷纲时接卷（`已提交 X 章 / 第 V 卷（第 A–B 章）/ N 段摘要`）；⑤前端：运行维护「卷纲」页签（状态提示 + 补充要求 + 规划按钮 + 各卷卡片）、故事系统「合同」页 VOLUME 展示；命令 `volume_plan_overview` / `generate_volume_plan`。

**手法回灌（v0.69.0，P1-5；缘起 `docs/audits/2026-10-14-sherpa-benchmark-analysis.md`）**：Sherpa 用行为数据训练散文引擎；本层是 StoryMoss 的对位——把作者裁决变成每拍手法选择的权重。①手法池加稳定 id（`story_system::human_voice::Technique{id,label,text}`，8 条，注入文本不变）；②V147 `beat_technique_log`（story/scene/chapter/beat_no/technique_id）由 `write_beat_once` 在 Append 与 NextChapter 两条落库路径写一行（best-effort，拍序号取 `read_beat_counters().append_beats`）；③`agency::technique_feedback` 归因：幕前 `recordFeedback` 不带 scene_id（且 `chapter_id` 语义不稳定），因此取「反馈时刻之前最近一拍」且间隔 ≤ `TECHNIQUE_ATTRIBUTION_WINDOW_SECS`（1 小时）、`agent_type` 为 writer（手法只注入主续写路径），产出 8 条 `TechniqueStat`（accepts/rejects/quality），`reset_technique_stats` 清空归因基底；④`human_voice::choose_technique_index(progress, recent_ids, stats)` 纯函数：样本 <5 或全无数据 → 基准轮换（每约 800 字一条）；有「质量 ≥0.5 且样本 ≥5 且最近 3 拍未用」→ 优选质量最高者（并列取更小下标）；基准位质量 ≤0 → 前移避开同样不佳与近期用过的；⑤接线：`write_beat_once` 选招后经 `render_writer_user_prompt_with_technique`（旧 `render_writer_user_prompt` 保留为 `None` 包装，prompt 顺序契约测试不变）注入；`agency_learning_overview` 增 `technique_stats`、新命令 `agency_reset_technique_stats`、学习中心「章法偏好」区块。纪律：只影响提示词里的一条写作手段，不参与质量门限、不改正文与资产。

**判官一致率（v0.68.0，P1-4；缘起 `docs/audits/2026-10-14-sherpa-benchmark-analysis.md`）**：Sherpa 用「评估器与人类审阅者 80–90% 匹配率」证明判官可用；StoryMoss 的 editor 判 blocking 时必须引用草稿原文（`blocking_issues[].evidence`，`agency_editor_auditor_system.md:38`），但这条材料此前被 `ModelGraderReport::from_verdict` 压平成字符串、从未落库——没有指标回答「编辑判的问题，作者后来改了吗」。本层：①V146 `editor_gate_records`（story_id/chapter_number/round/outcome/verdict/score/weighted/dimension_scores_json/findings_json，findings_json 原样保留 `{issue,evidence,impact,fix}`）；写入点在 `evaluate_gate_impl` 判定后（spawn_editor_qc / coordinator.evaluate_gate / GateRunner 三条调用路径共用，`spawn_blocking` best-effort，失败只告警）；②`agency::editor_agreement` 做**引用幸存判定**（确定性）：两侧归一（复用 `utils::death_text::strip_editor_markup` + 折叠空白）后按 char-bigram 包含率 ≥0.8 判「原样留存」；被删/被改写 = 采纳；引用 ≥6 字且该章有成稿才可判；每章取最新一条 gate 记录，配 `graders::human_signals`（作者修改率）对照；③`agency_eval_overview` 新增 `editor_agreement` 段（总采纳率 / 阻断命中 / 命中密度 / 每章明细），前端 AgencyEval 页新增「判官一致率」卡。纪律：**只报不改**——指标不参与门限、不自动调权重；评审模型档位（editor 默认落 Background，`llm/service.rs:267-280`）由作者按数据自行决定。

**章纲重规划（v0.67.0，P0-2 纲层局部重规划；缘起 `docs/audits/2026-10-14-sherpa-benchmark-analysis.md`）**：Sherpa 的层级规划器「识别变化、追踪下游影响、仅重规划受影响的部分」——StoryMoss 的失效重算（`story_system::recompute`，v0.64.11/12）覆盖物料层（章摘要/分层摘要/快照/关系审计），但**章纲（计划层）不在失效范围内**（改第 3 章不影响第 4 章以后的章纲）。本层补齐：①`recompute` 新增 `KIND_CHAPTER_OUTLINE`（**刻意不入 `ALL_KINDS`**——计划不是物料、不参与后台自动重算；`should_auto_recompute` 已过滤，防「永不自动清除的计划标记」每轮提交空转触发重算）+ `mark_stale_kind`/`clear_stale_kind`；②`agency::outline_replan`：`chapter_outline_candidates`（复用 `chapter_plan_from_scene_outline` 判「有章纲」，手写大纲不误伤）、`mark_outline_stale_for_edit`（覆盖已有正文且确有下游章纲才标记，from = 编辑章 + 1）、`preview`（按当前正文与资产重生成 ≤3 章新纲，**不落库**，LLM 成本有界）、`apply`（只落库作者勾选条目；`set_chapter_plan_prefix` 保留【当前场大纲】卡块；确认到第 M 章后先把标记清理再重标到 M+1——标记取 MIN 不能自行后移——全部处理完才清除）；③`update_scene` 在 `had_content_before` 且确有下游章纲时标记；④命令 `preview_chapter_outline_replans` / `apply_chapter_outline_replans` / `dismiss_stale_material`，运行维护「物料重算」页新增中文标签、新旧章纲对照对话框（**默认全部不勾选**——手写/手调章纲天然受保护）与「忽略」。哲学：报告不改写，重规划必须由作者显式触发。

**创世快速路径（v0.30.1）**：原六阶段串行流程（12-18 次 LLM 调用）压缩为三阶段 4 次调用——Phase A 概念包单调用（Producer 档，一次产出 title/genre/logline/角色卡）→ Phase B 双模式编排（可用生成模型 >1 时主创首章 ∥ 管理深度资产 `tokio::join!` 并行；≤1 即单模型时主创优先先出首章、深度资产随后串行）→ Phase C 编辑质量门/修订/装配（与 legacy 共用 `review_and_assemble`），典型远程模型首章 ≤3 分钟。回退规则：任一单调用解析失败即回退原串行多轮流程（`run_genesis_legacy_inner`，概念包结果复用）；取消信号不属于快速路径失败，直接传播收敛为 cancelled，不进入 legacy、不产生 fallback 遥测。主创模型优先（Tool 档互斥）：`pick_fastest_for_role` 在 TTFB 排序与健康回退两个分支都排除 active/creative 模型，管理/编辑不再与主创同模型；排除后无候选（单模型场景）回退允许 active，不饿死 Tool 档。smart_execute 超时回退统一为 600s（原配置加载失败时回退 180s）。

**PROBLEM 七元素框架集成（v0.30.22）**：引入 Erik Bork 的 PROBLEM 七元素作为后端创作资产，增强 Logline 生成与故事大纲。架构要点：①`run_genesis_inner` 在 concept_pack 之前新增一次 Producer LLM 调用（`generate_logline`）--当用户 premise 为简单前提（< 100 字）时触发 PROBLEM logline 生成，产出后经 `StoryRepository::update_logline` 持久化至 `stories.logline`（V114 迁移 `ALTER TABLE stories ADD COLUMN logline TEXT`，Story 模型加 `logline: Option<String>`）；②`ensure_story_outline` 改用注册表中的 PROBLEM outline 提示词生成故事大纲，`build_continue_writer_context` 注入【故事Logline】段，两者均从 DB 读取 logline 作为权威约束；③`producer_depth_assets` 增强 PROBLEM 指导；④提示词资产 `resources/prompts/agency/agency_problem_logline.md` 与 `agency_problem_outline.md` 经 WalkDir 自动注册进 PromptRegistry。

**设计文档**：`docs/plans/2026-07-17-agency-multi-agent-framework-design.md`（P1-P5 已完成，除真机验收外）。

---

## 情感回路 (v0.75.0)

设计：`docs/plans/2026-10-31-story-emotion-circuit-design.md`。把 EmotionCircuits-LLM（arXiv:2510.11328）的「情绪方向 / 局部稀疏组件 / 逐层重要性 / 全局电路调制」映射到叙事可观测层。

- **领域模块**：`src-tauri/src/emotion_circuit/`
  - `vector`：12 维情绪向量（六基本 + 六社会），权重归一化、强度独立。
  - `appraisal`：OCC 评估（相关性/一致性/归因/确定性/可控性/规范性/依恋）→ 情绪 → 行动倾向；台词策略（目标/手段/潜台词/禁忌）。
  - `carriers`：8 类表达载体（动作/台词潜台词/选择/代价/感官/内心/沉默/节奏），每拍只选 2–3 项。
  - `circuit`：情感压力场（关系压力 × 债务逾期 × 情感位移）与 `select_next_beat`；冲突引擎要求双方都有正当性。
  - `modulation`：把回路编译为【本拍情感回路】提示词块与章纲情感转折块。
  - `probe`：0 LLM 确定性探针（因果/目标/位移/声音/张力/过载/克制/稀疏）。
  - `reader`：四类读者人格、共鸣聚合与「感动四问」。
  - `repo`：V150 七张表的读写；`persist_after_beat` 落库情感链/状态/张力。
  - `adaptation` / `whitebox`：题材契约建议；本地 HF 白盒适配端口（默认 noop）。
- **数据表（V150）**：`story_emotion_contracts`、`character_emotion_states`、`scene_emotion_beats`、`emotion_tensions`、`emotion_debts`、`reader_resonance_reviews`、`emotion_probe_log`。全部 additive。
- **续写接线**：`AgencyCoordinator::write_beat_once` 在章纲生成后加载契约/张力/债务/状态，选本拍回路；若最高压关系对已在本拍阵容，替换按敌意关键词选的冲突（保留 `ConflictStage` 阶梯）；`render_writer_user_prompt_with_emotion` 把情感块放在节拍卡之后、人物锁/状态网之前；落库后 `persist_emotion_beat` 写回。
- **批量续写（v0.76.0）**：`write_chapter` 用 `plan_chapter_emotion` 生成 1–3 幕的 `ChapterEmotionPlan`，返回 `BatchChapterArtifacts`；`GateRunner`/`evaluate_gate`/`run_rule_grader` 使用同一计划；`handle_gate` revision 保留情感弧；`assemble_next_chapter` 调 `persist_chapter_plan` 写 N 行 `scene_emotion_beats`/状态/张力/探针；`run_batch_inner` 用 `last_written_plan` 做批内续接。
- **门禁**：编辑审查第 9 维 `emotion`；`run_rule_grader` 规则分 = 合同 0.4 + 追读 0.3 + 情感 0.3（无计划节拍时情感 0.5）；Gate 顶层权重 0.2/0.3/0.5 与阈值 0.75 不变。
- **不变量**：P0/P1 情感探针只记录不阻断；作者设置契约后启用，旧故事无契约时提示词逐字不变；稳定 bundle 仍在最前，情感块属于动态区；不在远程 API 上做激活级干预。

## 多 write 并行与固定语料 (v0.77.0)

- **lane 语义**：V151 将 `idx_agency_runs_one_active_per_lane` 改为只约束 `review/inspect/chat`；`write` lane 允许最多 `MAX_ACTIVE_WRITE_RUNS_PER_STORY = 3` 个活跃 run。命令层 `ensure_write_slot` 控制上限。
- **章号分配**：`story_chapter_sequences(story_id, next_chapter)` 由 `AgencyRepository::allocate_chapter_numbers` 在 `BEGIN IMMEDIATE` 事务内递增，多个 write run 获得互不重叠的连续区间；`next_chapter_number` 仅保留给 UI/提示预览。
- **Append 串行**：`run_continue_inner` 对 `PersistMode::Append` 获取 `append:{scene_id}` 租约（TTL 1800s），Drop 释放；同一场景不允许两个 Append 同时改写。
- **计数一致性**：`increment_append_beat`、`touch_refresh_beats`、`append_asset_history` 改为 `BEGIN IMMEDIATE` 读改写，避免并行 write 丢更新。
- **固定语料**：`CorpusRepository::list_pinned` 取 `pinned=1` 条目；`corpus::pinned_context_block` 渲染只读块（≤4 条、≤1200 字，优先提炼要点/摘要/短正文），注入 `write_beat_once` 的 continuity blocks、`write_chapter` 的 `render_parts` 与 `assemble_continue_user_prompt`。
- **资产引导租约（v0.77.1）**：`ensure_assets` 获取 `write:assets` 租约（TTL 600s），多 write 同时启动时只让一个 run 生成资产；其余 run 最多等 120s，超时返回 `resource_busy`，避免重复生成世界/角色/关系/大纲。
- **图片语料（v0.77.1 / v0.78.0）**：导入时纯 Rust 读取 PNG/GIF/JPEG/WebP/BMP 尺寸，生成可编辑摘要；`create(kind=image)` 无摘要也有兜底。v0.78.0 起 `distill`/`promote` 对图片优先走 `LlmAdapter::generate_with_images`（OpenAI 兼容适配器发送 `text + image_url`，优先选 deepseek-v4.1-flash 等视觉 profile）；视觉不可用/失败时回退标题/摘要/标签/文件信息，并明确「不要编造画面」；pinned 块沿用摘要/标签。
- **真机探针**：`real_machine_probe_director_planning`（CrewInspector → 导演提示词 → Tool 档 → `DirectorPlan`）与 `real_machine_probe_corpus_distill`（同源提示词 → Background 档 → `CorpusDistillation` → `distilled_json`）；均 `#[ignore]`，手动跑。

## 目录结构

```
StoryMoss/
├── src-frontend/                    # 前端代码 (React 18 + TypeScript 5.8 + Vite 6)
│   ├── src/
│   │   ├── main.tsx                # 幕后入口
│   │   ├── App.tsx                 # 幕后主应用：路由 + 全局事件监听
│   │   │
│   │   ├── frontstage/             # 幕前界面
│   │   │   ├── main.tsx            # 幕前入口
│   │   │   ├── FrontstageApp.tsx
│   │   │   ├── components/
│   │   │   │   ├── ReaderWriter.tsx
│   │   │   │   ├── RichTextEditor.tsx
│   │   │   │   ├── CharacterPeekCard.tsx
│   │   │   │   ├── IngestHealthIndicator.tsx
│   │   │   │   └── ...
│   │   │   └── styles/
│   │   │
│   │   ├── pages/                  # 幕后页面
│   │   │   ├── Dashboard.tsx
│   │   │   ├── Stories.tsx
│   │   │   ├── Characters.tsx
│   │   │   ├── Scenes.tsx
│   │   │   ├── WorldBuilding.tsx
│   │   │   ├── KnowledgeGraph.tsx
│   │   │   ├── Skills.tsx
│   │   │   ├── Mcp.tsx
│   │   │   ├── BookDeconstruction.tsx
│   │   │   ├── Tasks.tsx
│   │   │   ├── Foreshadowing.tsx
│   │   │   ├── NarrativeAnalysis.tsx
│   │   │   ├── StorySystem.tsx
│   │   │   ├── UsageStats.tsx
│   │   │   ├── WritingStats.tsx
│   │   │   └── Settings.tsx
│   │   │
│   │   ├── components/             # 共享组件
│   │   │   ├── Sidebar.tsx
│   │   │   ├── StoryTimeline.tsx
│   │   │   ├── SceneEditor.tsx
│   │   │   ├── DataLoader.tsx
│   │   │   ├── ErrorBoundary.tsx
│   │   │   └── ...
│   │   │
│   │   ├── services/               # IPC API 层 (v0.9.0 拆分)
│   │   │   ├── tauri.ts           # 兼容入口：barrel re-export
│   │   │   └── api/
│   │   │       ├── index.ts       # barrel export
│   │   │       ├── core.ts        # loggedInvoke
│   │   │       ├── stories.ts
│   │   │       ├── storySystem.ts
│   │   │       ├── skills.ts
│   │   │       ├── settings.ts
│   │   │       ├── intent.ts
│   │   │       ├── annotations.ts
│   │   │       ├── knowledge.ts
│   │   │       ├── memory.ts
│   │   │       ├── pipeline.ts
│   │   │       ├── quality.ts
│   │   │       ├── genesis.ts
│   │   │       ├── stream.ts
│   │   │       ├── subscription.ts
│   │   │       ├── writing.ts
│   │   │       └── wizard.ts
│   │   │
│   │   ├── hooks/                  # 自定义 Hooks
│   │   │   ├── useSyncStore.ts    # 统一 sync-event 监听
│   │   │   ├── useScenes.ts
│   │   │   ├── useWorldBuilding.ts
│   │   │   ├── useWorkflowNodes.ts
│   │   │   ├── useUpdater.ts
│   │   │   └── ...
│   │   │
│   │   ├── stores/                 # Zustand 全局状态
│   │   │   └── appStore.ts
│   │   │
│   │   ├── generated/              # ts-rs 自动生成类型
│   │   │   └── SyncEvent.ts
│   │   │
│   │   ├── types/                  # 前端类型定义
│   │   │   └── index.ts
│   │   │
│   │   └── utils/                  # 工具函数
│   │       └── logger.ts
│   │
│   ├── index.html
│   ├── frontstage.html
│   └── package.json
│
├── src-tauri/                       # Tauri 后端 (Rust)
│   ├── src/
│   │   ├── main.rs                 # 可执行入口
│   │   ├── lib.rs                  # crate 根：模块声明 + 全局单例 + run()
│   │   ├── handlers.rs             # generate_handler![] 宏命令注册表
│   │   │
│   │   ├── commands/               # Tauri Command 层（按领域拆分，v0.7.9+）
│   │   │   ├── mod.rs
│   │   │   ├── utils.rs           # EmitSync trait
│   │   │   ├── core.rs
│   │   │   ├── story.rs
│   │   │   ├── chapter.rs
│   │   │   ├── character.rs
│   │   │   ├── story_system.rs
│   │   │   ├── memory.rs
│   │   │   ├── pipeline.rs
│   │   │   ├── skill.rs
│   │   │   ├── mcp.rs
│   │   │   ├── intent.rs
│   │   │   ├── export.rs
│   │   │   ├── anti_ai.rs
│   │   │   ├── audit.rs
│   │   │   ├── reading_power.rs
│   │   │   ├── vector.rs
│   │   │   ├── workflow.rs
│   │   │   ├── sync.rs
│   │   │   ├── ai_op.rs
│   │   │   └── genre.rs
│   │   │
│   │   ├── scene_commands.rs       # 场景命令（v0.7.9 拆分，顶层保留）
│   │   ├── creation_commands.rs    # 创世/创作命令（v0.7.9 拆分）
│   │   ├── revision_commands.rs    # 修订命令（v0.7.9 拆分）
│   │   └── studio_commands.rs      # 工作室命令（v0.7.9 拆分）
│   │   │
│   │   ├── db/                     # 数据层 (v0.9.0 DTO + MigrationRunner)
│   │   │   ├── mod.rs
│   │   │   ├── connection.rs      # DbPool、init_db、遗留内联迁移
│   │   │   ├── migrations.rs      # 自定义 MigrationRunner
│   │   │   ├── migrations/        # V007 ~ V027 .sql 文件
│   │   │   ├── models.rs          # 数据库实体
│   │   │   ├── dto.rs             # 🆕 请求/响应 DTO (v0.9.0)
│   │   │   ├── repositories.rs
│   │   │   ├── repositories_story_system.rs
│   │   │   ├── repositories_narrative.rs
│   │   │   ├── repositories_pipeline.rs
│   │   │   ├── repositories_export.rs
│   │   │   ├── traits.rs
│   │   │   ├── repositories_tests.rs
│   │   │   └── cascade_tests.rs
│   │   │
│   │   ├── story_system/           # 合同驱动故事系统
│   │   │   ├── mod.rs             # StorySystemEngine / SceneCommitService
│   │   │   ├── chapter_service.rs # 🆕 章节领域服务 (v0.9.0)
│   │   │   ├── scene_service.rs   # 🆕 场景领域服务 (v0.9.0)
│   │   │   ├── auto_contract.rs
│   │   │   ├── contract_builder.rs
│   │   │   ├── preflight.rs
│   │   │   └── projection_writers.rs
│   │   │
│   │   ├── state_sync/             # 前后端状态同步
│   │   │   ├── mod.rs
│   │   │   ├── events.rs          # SyncEvent (ts-rs)
│   │   │   └── service.rs
│   │   │
│   │   ├── agency/                 # 多代理创作框架（创世 2.0：黑板/工具循环/三角色/协调器）
│   │   ├── agents/                 # Agent 系统
│   │   ├── memory/                 # 四层记忆系统
│   │   ├── pipeline/               # Pipeline 审校
│   │   ├── book_deconstruction/    # 拆书
│   │   ├── task_system/            # 任务调度
│   │   ├── creative_engine/        # 创意引擎 / 风格 / 连续性
│   │   ├── narrative/              # 叙事元素与管线
│   │   ├── llm/                    # LLM 适配器
│   │   ├── vector/                 # LanceDB 向量存储
│   │   ├── embeddings/             # Embedding 服务
│   │   ├── knowledge_base/         # 知识库
│   │   ├── skills/                 # 技能系统
│   │   ├── mcp/                    # MCP 工具
│   │   ├── automation/             # 自动化事件
│   │   ├── workflow/               # 工作流引擎
│   │   ├── planner/                # 计划生成与执行
│   │   ├── config/                 # 配置管理
│   │   ├── export/                 # 导出
│   │   ├── updater/                # 自动更新
│   │   ├── telemetry/              # 使用统计
│   │   ├── versions/               # 版本管理
│   │   ├── anti_ai/                # Anti-AI 审查
│   │   ├── reading_power/          # 追读力评估
│   │   ├── canonical_state/        # 规范状态
│   │   ├── utils/                  # 工具
│   │   └── tests/                  # 集成测试
│   │
│   └── Cargo.toml
│
├── e2e/                             # Playwright E2E 测试
├── docs/                            # 文档
│   ├── USER_GUIDE.md
│   ├── product-screenshots/
│   └── ...
├── scripts/                         # 工具脚本
└── README.md
```

---

## 数据流

### 场景创建流程 (v0.9.0 分层)

```
用户点击"新建场景" → StoryTimeline
→ invoke('create_scene', { story_id, sequence_number, title })
→ commands/scene_commands.rs 参数校验
→ db::CreateSceneRequest (dto.rs) 反序列化
→ SceneRepository::create()
→ SQLite
→ StateSync::emit_scene_created() 发射 sync-event
→ 前端 useSyncStore 失效 ['scenes'] 查询
→ StoryTimeline 自动刷新列表
```

### AI 场景生成流程

```
用户请求生成 → SceneGeneratorAgent
→ QueryPipeline::query() 获取上下文
→ LLM Adapter 生成场景建议
→ 返回 3 个 SceneProposal
→ 用户选择 → SceneRepository::create()
```

### 记忆 Ingest 流程

```
场景保存 → IngestPipeline::ingest()
→ Step 1: analyze_content() 提取实体关系
→ Step 2: generate_knowledge() 生成知识
→ KnowledgeGraph::save_entities()
→ KnowledgeGraph::save_relations()
→ VectorStore::store()
→ asset_bridge (v0.37.0) → 提取结果源感知 upsert 进生产资产表
  (characters / character_relationships / world_buildings /
   scenes.outline_content / story_outlines，新角色自动注册，
   手工编辑 user_created/manual 永不覆盖)
→ ingest_jobs 表更新状态 (completed/failed)
→ 发射 ingest-job-updated 事件
→ 幕前顶栏 🧠 图标更新
```

### SCENE_COMMIT 投影流程 (v6.0.0 → v0.9.0)

```
场景保存
→ scene_service.rs / chapter_service.rs 领域编排
  → SceneCommitService::auto_commit()
    → StateProjectionWriter     → memory_items (category="state")
    → IndexProjectionWriter     → memory_items (category="entity")
    → SummaryProjectionWriter   → story_summaries
    → MemoryProjectionWriter    → memory_items (category="event")
    → VectorProjectionWriter    → LanceDB VectorRecord
  → projection_status_json 记录各 Writer 状态
→ 发射 sync-event: DataRefresh + IngestionCompleted
→ v0.51.0 正文变更：`lookup_post_commit_work` → Observe（三角色）/ Ingest / Skip
```

> **v0.7.3 变更**：`ChapterCommitService` 重命名为 `SceneCommitService`，`chapter_commits` 表重命名为 `scene_commits`（Migration 70），提交粒度从 Chapter 对齐到 Scene。  
> **v0.9.0 变更**：`SceneCommitService::auto_commit` 的调用从 Command 层下沉到 `story_system/chapter_service.rs` 的 `ChapterCommitDebouncer`，触发逻辑与 HTTP/IPC 层解耦。

---

## 前端 IPC 与状态同步 (v0.9.0)

### API 服务层 (`src-frontend/src/services/api/`)

- v0.9.0 将原 `services/tauri.ts`（1,340 行上帝文件）拆分为 17 个按域子模块
- `core.ts` 仅保留 `loggedInvoke<T>`：参数脱敏 + 耗时日志 + 统一错误抛出
- 历史导入 `import { ... } from '@/services/tauri'` 仍通过 3 行 barrel 兼容
- 新增 `services/api/index.ts` barrel export，未来新模块推荐 `import { ... } from '@/services/api'`

### TanStack Query + Zustand 协作

- `stores/appStore.ts`（Zustand）：保存 `currentStory`、`stories[]`、UI 状态
- `hooks/useSyncStore.ts`：监听 Rust 发射的 `sync-event`，根据事件类型精确失效 TanStack Query 缓存
- `App.tsx`：`currentStory` 变化时批量 `cancelQueries` + `invalidateQueries`，刷新关联数据

### 前后台通信

- Rust `state_sync/events.rs` 定义 `SyncEvent`（`#[derive(TS)]` 自动生成到 `src-frontend/src/generated/SyncEvent.ts`）
- 16+ 种事件覆盖：StoryCreated / StoryDeleted / CharacterUpdated / SceneCreated / ChapterUpdated / WorldBuildingUpdated / StyleDnaUpdated / TaskUpdated / AnnotationCreated / PayoffLedgerUpdated / DataRefresh 等
- 幕前/幕后通过 Tauri 事件（`backstage-update`、`backstage-shown`）联动，逐步替代旧的 DOM CustomEvent

---

## 性能优化

### 前端

- **懒加载**: 幕前/幕后代码分割
- **虚拟列表**: 故事线长列表优化
- **防抖**: 自动保存 2 秒延迟
- **增量更新**: 精确触发重新渲染

### 后端

- **连接池**: r2d2 SQLite 连接复用
- **异步**: Tokio 运行时处理 I/O
- **缓存**: 向量索引内存缓存
- **批量处理**: Ingest 批量写入

---

## 安全考虑

1. **API Key**: 本地存储，界面显示为 `***`
2. **文件访问**: Tauri 能力限制
3. **SQL 注入**: 参数化查询
4. **XSS**: TipTap 内容转义
5. **CORS**: 仅允许本地请求

---

## 开发指南

### 启动开发服务器

```bash
# 前端开发服务器（推荐单独启动）
cd src-frontend && npm run dev
# 默认监听 http://127.0.0.1:5173/

# Tauri 开发模式（会自动启动前端并打开桌面窗口）
cd src-tauri && cargo tauri dev

# 生产构建
cd src-tauri && cargo tauri build
```

### 测试

> v0.68.1：`FrontstageApp.split-auto-switch.test.tsx` 统一 `asyncUtilTimeout: 5000` 并把三处
> 显式等待提到 10s——该文件链路（重载章节列表 → 拉新章 → 取 scene）在 CI 高负载下默认 1s
> 上界会偶发抖动（纯测试时序，产品逻辑不变）。

```bash
# Rust 单元测试
cd src-tauri && cargo test

# 前端类型检查
cd src-frontend && npx tsc --noEmit

# Playwright E2E
npm test
```

### 数据库迁移

- 启动时 `init_db()` 自动调用 `MigrationRunner::run_with_legacy()`
- SQL 迁移文件位置：`src-tauri/src/db/migrations/V###__*.sql`
- 开发环境如需重置，可删除应用数据目录下的 SQLite 文件后重新启动

---

## v0.80.3 新增：LLM 章契约

- **提示词**：`resources/prompts/planner/chapter_contract.md`。
- **生成**：`AgencyCoordinator::generate_chapter_contract_llm`；只在批量 `write_chapter` 调用（每章 1 次），失败/通用/空字段回退确定性 `compile_chapter_contract`。
- **开关**：生产默认开启（有 app_handle），测试默认关闭；`STORYMOSS_LLM_CHAPTER_CONTRACT=0/1` 覆盖。

## v0.80.2 新增：复合姓 / 候选池 / 作者称呼编辑

- **复合姓**：`naming/repository.rs::split_formal_name` 按复姓表切分账本。
- **候选池**：`naming::suggest_candidates` 保留姓氏、按语义域生成候选。
- **作者编辑**：`get_character_name`/`update_character_name` IPC；`CharacterEditModal` 称呼规则字段写回 `AddressRule`。

## v0.80.1 新增：SceneOutcome / 姓名账本

- **SceneOutcome**：V152 `scene_outcomes` + `agency/narrative_contract/outcome.rs`；装配后写回结果/状态变化/未决问题；进度块优先读最近 3 章结果。
- **NameLedger**：V153 `character_names` + `naming/repository.rs`；角色创建同事务落账，旧故事按需回填；`render_parts` 注入【本场称呼】。

## v0.80.0 新增：章契约 / 1–3 场投影 / legacy 资产接线 / 回滚开关

- **章契约**：`agency/narrative_contract/types.rs` 新增 `ChapterContract`；`compile_chapter_contract` 从节拍卡 + 章纲切 1–3 场，上一场 `outcome` 成为下一场 `entry_state`；`render_chapter_contract` 注入 stable pack。
- **批量续写**：`write_chapter` 注入章契约 + 1–3 场简报，gate 取第一场核对。
- **legacy 资产**：`render_continue_assets` stable pack 新增 `methodology_extension` / `narrative_quartet`。
- **回滚开关**：`STORYMOSS_NARRATIVE_CONTRACT=0` / `STORYMOSS_NAMING=0`。
- **E2E**：`mock-tauri.ts` 支持 `extraStories` + `emitSyncEvent`；新增 `frontstage-story-switch.spec.ts`。

## v0.79.0 新增：叙事契约 / 多作品切换 / 姓名校验

- **叙事契约 P0**：`src-tauri/src/agency/narrative_contract/`（`types` / `compile` / `render` / `verify`）。`SceneContract` 由 `SceneBeatCard` + 章纲/近文确定性编译；单拍 writer prompt 注入场简报，批量 `write_chapter` 注入同一契约；`GateRunner` / `evaluate_gate_impl` 接收契约，具名阻力缺席、正文过短、契约无效触发硬修订。
- **情感最小链**：无作者情感契约时 `compile_emotion` 产出「事件→评估→情绪→行动→代价」，`load_emotion_plan` / `load_chapter_emotion_plan` 不再无契约就关闭。
- **多作品切换**：后端 `set_active_story` / `get_active_story` 持久化 `active_story_id` + 单调 `seq`；`story-selected` 事件带 `seq/origin`；幕前 `StorySwitchController` 先 flush → 处置在途生成（前台取消/后台分离）→ 按 seq 加载 → 原子应用/清理；旧故事事件按 `story_id + storySwitchEpoch` 过滤。
- **姓名校验 P0**：`src-tauri/src/naming/` 校验重名、给定名同用字、同姓扎堆、长度塌缩、模型陈词组合；创世角色谱逐组校验；两处取名提示词改为真实姓氏分布 + 长度分布 + 反对二字冷色组合。

## 相关文档

- [V3 架构计划](docs/plans/ARCHITECTURE_V3_PLAN.md) - V3 详细设计文档
- [功能清单](docs/FEATURES.md) - 完整功能列表
- [更新日志](CHANGELOG.md) - 版本变更记录
