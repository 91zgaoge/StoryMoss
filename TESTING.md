# 🧪 StoryMoss 自动化测试环境 (v0.99.41)

本机已配置 Playwright 无头浏览器自动化测试环境，专为 AI 助手设计。

## 测试统计

### v0.99.41 变更说明（训练编审 CoT 额度 / 预调用探测超时语义）

- Rust **2356 passed / 17 ignored**（+2：`review_attempt_output_tokens` 主审额度 ≥12288、短采样第三轮 ≥8192 1；`probe_timeout_health_status()==Degraded` 且最后候选仍尝试 1）；tsc 0；Vitest **733 passed / 3 skipped**（Rust-only）；Playwright **144 passed / 5 skipped**（全量复跑）；fmt/clippy/guard/prettier/architecture_guard 全绿。
- `task_system::continuation_training::review_chapter`：真机 12-09 10/10 章在 3200 tokens 上被 reasoning 吃满（9.4k–14.4k 字符、content 空），适配器 ×4 到 12800 才出裁决。新增 `REVIEW_JSON_OUTPUT_TOKENS=12_288`（前两轮）与 `REVIEW_SHORT_OUTPUT_TOKENS=8_192`（第三轮短采样 + Creative）。
- `model_gateway::executor`：预调用探测实际 30s，日志/错误文案仍写 5s；超时记 `Unhealthy` 会把忙但健康的端点滤出候选池（真机 Ds10）。改为 `probe_timeout_health_status()=Degraded`，文案统一 30s。
- 未关闭：安装后确认下一轮训练编审首轮不再出现「空正文撞额度 3200→12800」；预调用探测超时日志显示 30s 且模型仍可被选中；v0.99.37–40 待安装回归。

### v0.99.40 变更说明（主创无稿散文兜底 / 回显与扁平参数动作恢复）

- Rust **2354 passed / 17 ignored**（+4：`write_chapter` 正常 final 无稿走散文兜底 1、action-first + 结果回显顺序恢复 1、扁平 args 收编 1、`extract_json_objects` 文档顺序 1）；tsc 0；Vitest **733 passed / 3 skipped**（Rust-only）；Playwright **144 passed / 5 skipped**（全量复跑）；fmt/clippy/guard/prettier/architecture_guard 全绿。
- `agency::coordinator::write_chapter`：非 aborted 分支黑板无本章稿且本轮未尝试写章节时走 `writer_prose_fallback`，不再整章失败中断整批（真机 12-08 第 388 章）；写错 key 仍大声失败（`test_write_chapter_wrong_key_fails_loudly` 保留）。
- `agency::tool_loop`：`parse_action_full` 第 4 层按文档顺序取首个可识别 action（`utils::json::extract_json_objects`），覆盖「action + `<result>` 结果回显」；`action_from_value` 在 `args` 缺失/为空时把顶层非保留字段收进 `args`（12-03 扁平 `board_write`）。
- 未关闭：安装后确认无稿兜底、回显恢复、扁平参数落稿三项真机生效；大纲 20 字符不重试、聚合 brief 单对象重试、Qwen/GitHub 网络只记录。

### v0.99.39 变更说明（工具调用空正文不再误判失败 / `<result>` 包裹动作可恢复）

- Rust **2350 passed / 17 ignored**（+3：`response_is_empty_failure` 排除 tool_calls 1、`<result>` 包裹动作恢复解析 1、解析入口传 tool_calls 1）；tsc 0；Vitest **733 passed / 3 skipped**（Rust-only）；Playwright **144 passed / 5 skipped**（全量复跑）；fmt/clippy/guard/prettier/architecture_guard 全绿。
- `llm::openai`：`resolve_content_with_options` 增加 `has_tool_calls`；tool_calls 响应的空 content 不再打「content 为空但 reasoning_content…」WARN，也不从 reasoning 捞 JSON。`llm::service::response_is_empty_failure` 只把「既无正文也无工具调用」记为失败，`llm_calls` 成功率不再被工具调用路径拉低。
- `agency::tool_loop::parse_action_full`：第 4 层兜底用 `extract_last_json_object` 平衡扫描，恢复 `<result>`/前导裸 `{` 包裹的 action JSON；垃圾输出仍报错。
- 未关闭：安装后确认工具调用轮次不再出现误导 WARN、`llm_calls` writer 成功率回归真实；本机仍 0.99.36，v0.99.37/v0.99.38 待安装回归。

### v0.99.38 变更说明（分章自动切换测试时序加固）

- Rust **2347 passed / 17 ignored**（数量不变，前端-only 测试改动）；tsc 0；Vitest **733 passed / 3 skipped**（数量不变，单文件复跑 1.45s）；Playwright **144 passed / 5 skipped**（全量复跑）；fmt/clippy/guard/prettier/architecture_guard 全绿。
- `FrontstageApp.split-auto-switch.test.tsx`：`asyncUtilTimeout` 5s→15s；6 条用例统一 `{ timeout: 30000, retry: 1 }`（Vitest 4 的 options 作为第二个参数，旧第三参数签名已移除）；显式 `waitFor` 上界 5s/10s→15s。背景：v0.99.25/v0.99.30/v0.99.37 的 tag 构建三次因 CI 高负载下该文件异步链超时（本机 1.4–1.6s）。
- 未关闭：v0.99.38 的 tag 构建需确认 `frontend-check` 不再红；若 15s 仍不够，下一步考虑 CI 层 vitest `retry` 或降低并行度。

### v0.99.37 变更说明（JSON 截断重试 / 分析器额度 / 状态变化证据）

- Rust **2347 passed / 17 ignored**（+3：`should_retry_truncated_json_only_for_truncated_json_content` 锁 JSON mode + length + 可补全截断 JSON 才重试，完整/围栏/散文/空正文/超封顶不重试 1；`test_analyzer_request_uses_reasoning_safe_budget` 锁后台学习分析器额度 `ANALYZER_MAX_TOKENS≥4800` 且实际透传 1；`state_change_evidence_reuses_contract_axes_without_false_positives` 锁五轴证据命中动作/信息交换、纯静态描写仍判缺失 1）。
- tsc 0；Vitest **733 passed / 3 skipped**（Rust-only，数量不变）；Playwright **144 passed / 5 skipped**（全量复跑，数量不变）；fmt/clippy/guard/prettier/architecture_guard 全绿。
- 未关闭：安装 v0.99.37 后确认 ①JSON 截断输出不再直接交给调用方（编审解析失败/资产截断减少）；②学习分析器不再 1500-token 撞额度；③生产探针「状态变化不足」误报降到 ≤1/10。

### v0.99.36 变更说明（生产探针钩子证据 / 取名额度 / 训练摘要额度）

- Rust **2344 passed / 17 ignored**（+3：`production_probe_hook_accepts_question_and_unresolved_pressure_endings` 用真机第 782/785/786/789 章结尾锁问句/「还没」/「回来」不再误报且真正无钩仍报 1；`generate_title_gives_reasoning_models_room_for_cot` 锁取名额度 ≥2048 且实际透传 1；`chapter_summary_budget_leaves_room_for_reasoning` 锁训练逐章摘要额度 ≥4800 1）。
- tsc 0；Vitest **733 passed / 3 skipped**（Rust-only，数量不变）；Playwright **144 passed / 5 skipped**（全量复跑，数量不变）；fmt/clippy/guard/prettier/architecture_guard 全绿。
- `gitnexus impact`：`verify_contract` / `run_production_probes` 均 LOW。
- 未关闭：安装 v0.99.36 后确认 ①生产探针「章末无强钩」不再 10/10 误报；②自动取名不再出现 256-token 撞额度；③训练逐章摘要首轮成功率上升。

### v0.99.35 变更说明（stop-空正文重试 / 段摘要债务去重 / 章节摘要预算）

- Rust **2341 passed / 17 ignored**（+3：`should_retry_stop_empty_content_requires_stop_reasoning_and_real_budget` 锁 stop+空正文+reasoning 才重试、探测 64 tokens 不重试 1；`insufficient_segment_debts_use_segment_start_chapter` 锁分段债务锚定段起始章（1/21）1；`chapter_summary_budget_stays_within_utility_lane` 锁章节摘要预算 ≥800 且 ≤1024 工具型上限 1）。
- tsc 0；Vitest **733 passed / 3 skipped**（Rust-only，数量不变）；Playwright **144 passed / 5 skipped**（全量复跑，数量不变）；fmt/clippy/guard/prettier/architecture_guard 全绿。
- `gitnexus impact`：`should_retry_truncated_empty` / `debt_details` / `summarize_chapter_with_quality` 均 LOW。
- 未关闭：安装 v0.99.35 后确认 ①第 16 章类 stop-empty 会先重试再判过短；②部分回填书段摘要不再逐段刷屏、质量债每段只有一行；③章节摘要 400-token 撞额度消失。

### v0.99.34 变更说明（续写训练叙述人称按原文判定）

- Rust **2338 passed / 17 ignored**（+6：第三人称对白自称不误判人称 1、第一人称原文判定 1、第三人称→第一人称漂移与对白豁免/报告证据 1、第三人称语体样本禁止第一人称叙述 1、第三人称前情提要渲染 1、第三人称名册/红线 1）。
- tsc 0；Vitest **733 passed / 3 skipped**（Rust-only，数量不变）；Playwright **144 passed / 5 skipped**（全量复跑，数量不变）；fmt/clippy/guard/prettier/architecture_guard 全绿。
- 真实数据复核：本机《从姑获鸟开始》训练上下文 1–10 章判第三人称（叙述第一人称 0.0–0.9/千字）、生成 11–20 章判第一人称（24.2–36.0/千字），与报告一致。
- 未关闭：安装 v0.99.34 后重跑一轮 10 章训练，确认 writer prompt 第三人称、POV 探针保持第三人称、门禁强制修订并在报告留证。

### v0.99.33 变更说明（续写训练 MCP 源 random 起点）

- Rust **2332 passed / 17 ignored**（+3：`find_book_total_chapter_num_reads_legado_shape` 锁 legado `get_book` 形状与 candidates/直接数组兼容 1；`pick_start_random_uses_mcp_total_when_estimate_missing` 锁 random 用源总章数 1497、取回 1/101/窗口上界且 `start+19 ≤ 1497` 1；`pick_start_random_falls_back_and_clamps` 锁无总章数回退配置起点、estimate 大于源总章数时收敛、fixed 策略不变 1）。
- tsc 0；Vitest **733 passed / 3 skipped**（Rust-only，不变）；Playwright **144 passed / 5 skipped**（全量复跑，不变）；fmt/clippy/guard/prettier/architecture_guard 全绿。
- 未关闭：安装 v0.99.33 后观察下一次 cron 训练的「续写训练起点」落在随机窗口（不再是 1）；v0.99.30/31/32 的真机回归项仍见前几轮报告。

### v0.99.32 变更说明（日志上传直连优先 / 系统代理兜底 / 超时与错误链）

- Rust **2329 passed / 17 ignored**（+4：`upload_routes_prefer_direct_then_system_proxy` 锁路线顺序 1；`upload_retries_only_transport_and_server_errors` 锁传输层错误/5xx 换路、409/401/4xx 不重试 1；`upload_failure_message_keeps_previous_route_causes` 锁失败信息保留前序路线原因 1；`upload_error_body_truncates_on_char_boundary` 锁错误体按字符边界截断 1）。
- tsc 0；Vitest **733 passed / 3 skipped**（Rust-only，不变）；Playwright **144 passed / 5 skipped**（全量复跑，不变）；fmt/clippy/guard/prettier/architecture_guard 全绿。
- 未关闭：安装 v0.99.32 后确认日志页手动上传与自动提议上传成功；系统代理节点抖动属环境（应用侧已兜底并写换路 WARN）；v0.99.27–31 仍待安装回归（v0.99.30 已安装）。

### v0.99.31 变更说明（Ingest 缺省字段 / 工具型额度 effort / 同 scene CAS 指纹）

- Rust **2325 passed / 17 ignored**（+2：`content_analysis_defaults_missing_sentiment` 锁定「缺 sentiment 取中性默认、显式值不被覆盖、仍过结构校验」1；`utility_token_budget_counts_as_structured_for_effort` 锁定「256/400/600/1024 算工具型并接 low、1025/8192/32768/None/0/负数不算、创作长文 effort 不变」1）。
- tsc 0；Vitest **733 passed / 3 skipped**（+1：`同一 scene 的排队保存使用自己上一笔成功写入后的新基线（不再假冲突）`）；Playwright **144 passed / 5 skipped**（全量复跑，不变）；fmt/clippy/guard/prettier/architecture_guard 全绿。
- 未关闭：安装 v0.99.31 后确认导入/保存 190 章书时 Step1 不再因缺 sentiment 重跑、标题自动取名与场契约核对单次通过、连续快速编辑不再出现 `scene_conflict`；v0.99.30 已安装但 07:53Z 后无训练活动，段摘要/裁决收口仍待回归；v0.99.27–29 仍待安装验证。

### v0.99.30 变更说明（编辑裁决裸 JSON / 导入书分层摘要降噪）

- Rust **2323 passed / 17 ignored**（+2：`test_parse_action_bare_editor_verdict_becomes_final` 锁定「裸裁决按 Final 收下、非终态裸对象仍报错」1；`has_any_chapter_summary_ignores_empty_and_other_stories` 锁定「空摘要/跨故事不计、非空恢复」1）。
- tsc 0；Vitest **732 passed / 3 skipped**（Rust-only，不变）；Playwright **144 passed / 5 skipped**（全量复跑，不变）；fmt/clippy/guard/prettier 全绿。
- 未关闭：安装 v0.99.30 后确认编辑裁决单轮收下、导入书保存不再刷 18–19 条段摘要告警与质量债；v0.99.28/29 的 cron/心跳/关系归一/慢端点退避仍待安装验证。

### v0.99.29 变更说明（保活探测超时补记失败）

- Rust **2321 passed / 17 ignored**（+2：`record_probe_timeout` 连续失败 +1/状态 Degraded/不写 `last_real_activity_at`/Unhealthy 不复活 1；超时记录后不再立即重探、连续 3 次让位退避 1）。
- tsc 0；Vitest **732 passed / 3 skipped**（Rust-only，不变）；Playwright **144 passed / 5 skipped**（全量复跑，不变）；fmt/clippy/guard/prettier 全绿。
- 未关闭：安装 v0.99.29 后确认慢端点超时不再 30s 连打（每次超时后 5 分钟、3 次后进入退避）；v0.99.28 的 cron/心跳/关系归一仍待安装验证。

### v0.99.28 变更说明（cron 5 字段 / 心跳首 tick / 关系类型归一）

- Rust **2319 passed / 17 ignored**（+5：5 字段补 0 秒、5 字段 `0 9 * * *` 下一次触发为 09:00:00、6 字段保持秒语义、非法表达式/缺省仍报错 4 条；关系类型复合/中文归一 1 条（含真机 11 类值）；原「同门师兄妹降级 RelatedTo」用例改写为归一化 + 真未知降级）。
- tsc 0；Vitest **732 passed / 3 skipped**（仅 cron 文案「5 字段」，不变）；Playwright **144 passed / 5 skipped**（全量复跑，不变）；fmt/clippy/guard/prettier 全绿。
- 未关闭：安装 v0.99.28 后确认既有 `0 1 * * *` 训练任务启动即注册并按 01:00 触发、`[Heartbeat] fired: elapsed=0s` 归零、Ingest 复合关系落到对应枚举。

### v0.99.27 变更说明（reporter 心跳落库顺序）

- Rust **2314 passed / 17 ignored**（+1：`finish_waits_for_pending_heartbeats`——8 次心跳后 finish 必须得到 `turn_count == 8`，锁定 `drain_heartbeats` 语义）。
- tsc 0；Vitest **732 passed / 3 skipped**（Rust-only，不变）；Playwright **144 passed / 5 skipped**（全量复跑，不变）；fmt/clippy/guard/prettier 全绿。
- 未关闭：v0.99.27 tag 构建确认 macOS `rust-check` 不再因 reporter 用例偶发红。

### v0.99.26 变更说明（保活探测降频 / 探测提示词缓存）

- Rust **2313 passed / 17 ignored**（+5：`keepalive_due` 跳过 Unhealthy/连续失败 ≥3/未探测模型、闲置 5 分钟节奏、活跃 10s 节奏、`last_real_activity` 仅真实调用写入、`ProbePromptCache` TTL 过期）。
- tsc 0；Vitest **732 passed / 3 skipped**（Rust-only，不变）；Playwright **144 passed / 5 skipped**（全量复跑，不变）；fmt/clippy/guard/prettier 全绿。
- 未关闭：安装 v0.99.26 后观察一天，确认探测降到 1,000 次/天量级、`[AppConfig] Loaded from SQLite` 大幅下降、keepalive WARN 不再占日志主体。

### v0.99.25 变更说明（日志巡检：探测退避 / 自动上传计数 / 关系类型）

- Rust **2308 passed / 17 ignored**（+4：`probe_succeeded` 失败判定、退避翻倍/封顶/成功重置、追加日志旧 ERROR 不计、生产布局行级时间过滤，未知关系类型降级 `RelatedTo`）。
- tsc 0；Vitest **732 passed / 3 skipped**（Rust-only，不变）；Playwright **144 passed / 5 skipped**（全量复跑，不变）；fmt/clippy/guard/prettier 全绿。
- 未关闭：安装后复测退避 30→60→…→3600 递增、探测日志量下降、自动上传只统计真新错误。

### v0.99.24 变更说明（训练规则提升 + 生产探针）

- Rust **2304 passed / 17 ignored**（+5：`training_rules` 规则提升幂等/不复制人名、规则块上限、生产探针失败、空规则，V165 迁移幂等）。
- tsc 0；Vitest **732 passed / 3 skipped**（Rust-only，不变）；Playwright **144 passed / 5 skipped**（全量复跑，不变）；fmt/clippy/guard/prettier 全绿。
- 未关闭：安装后跑一轮训练再跑生产续写，确认规则入库、writer prompt 出现规则块、`[ProductionProbes]` 无回归失败。

### v0.99.23 变更说明（生产复用层）

- 新增 9 条 Rust 单测：`production_context` 4（章节合同/卷纲/下一节点、DB 大纲读取、前文语体+StoryBrief）、StyleDNA 语体基线 1、生产复用 4（writer prompt 注入故事主线/语体/前文提要/红线、gate 硬核对故事计划主线、批量「下一节点」只首章生效、创世 fastpath 复用能力）。
- Rust **2299 passed / 17 ignored**（+9）；tsc 0；Vitest **732 passed / 3 skipped**（Rust-only，数量不变）；Playwright **144 passed / 5 skipped**（全量复跑，数量不变）；fmt/clippy/guard/prettier 全绿。
- 未关闭：真机创世首章与普通续写复测（确认主线/语体/前情提要/红线/gate 在无 truth 章的生产路径生效）。

### v0.99.22 变更说明（文档验证版）

- 真机验证（报告 `018e787e`，10 章）：总分 **0.734**、style **7.01**、plot **7.67**、voice **7.11**、pacing **7.17**、hooks **7.28**、承接 8.9、`reference_gap` **7.07**；编审 6 pass / 4 revise / 0 unavailable；质量门 3 通过 / 7 修订 / 0 降级；主线探针 9/10 ✓。
- Rust **2290 passed / 17 ignored**（数量不变，文档验证版）；tsc 0；Vitest **732 passed / 3 skipped**；Playwright **144 passed / 5 skipped**；fmt/clippy/guard/prettier 全绿。
- 未关闭：146 小梅诊室试探改村口跪求、149 玉碟敕神/宋辨经考据压成三件套、147 周成荤腔纯情化、148/152/153 偶发格言/预告腔；文风探针句长仍 9.6–14.0（原文 19.2）。

### v0.99.21 变更说明

- Rust **2290 passed / 17 ignored**（数量不变）：`should_retry_truncated_empty` 封顶时仍允许重试（降 effort），`structured_reasoning_task_defaults_to_low_effort` 创作 effort 回 None；文风门禁改为 editor 判修订且 style<7 时才并入。
- tsc 0；Vitest **732 passed / 3 skipped**；Playwright **144 passed / 5 skipped**；fmt/clippy/guard/prettier 全绿。
- 验收：用 v0.99.21 重跑同一 10 章训练，确认 voice/style 回到 v0.99.18 水平、空稿重试有效、editor pass 的章节不再被确定性文风门禁误改；148–150 主线钩与小梅身份按报告改进项落地。

### v0.99.20 变更说明

- Rust **2290 passed / 17 ignored**（数量不变）：`structured_reasoning_task_defaults_to_low_effort` 断言更新——声明 Reasoning 能力的模型结构化与创作散文调用都默认 `low`；显式 profile effort 仍优先、未声明 Reasoning 的 Qwren 仍不发参数。
- tsc 0；Vitest **732 passed / 3 skipped**（数量不变）；Playwright **144 passed / 5 skipped**；fmt/clippy/guard/prettier 全绿。
- 验收：用 v0.99.20 重跑同一 10 章训练，确认 `agency_writer` 空 content 归零、144–153 产出与报告完整；若仍空 content，需在模型配置显式降低 effort 或换模型。

### v0.99.19 变更说明

- Rust **2290 passed / 17 ignored**（+1）：`first_person_prose_satisfies_named_pov_and_action_hook`（第一人称正文只有「我」时不判 POV「周成」缺失；「路少，把门关上」为有效动作钩）。
- tsc 0；Vitest **732 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量复跑）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`（src-frontend）全绿。
- 验收：用 v0.99.19 重跑同一 10 章训练，确认①gate 不再因第一人称/动作钩误判、144 类章节直接通过而非误修订；②报告句长漂移收敛（叙述样本 2 段权重）；③149/150 年号/羽人图/玉碟与 146 时间线按改进项落地；④普通续写 gate 提示词逐字不变。

### v0.99.18 变更说明

- Rust **2289 passed / 17 ignored**（+4）：`term_matches_accepts_venue_synonyms`（夜总会↔包厢/吧台/门厅、医院↔病房/走廊、道观↔三清殿）、`voice_cues_extract_key_dialogue_from_truth`（「妖孽，看我法宝！」进 voice_cues）、`ai_ism_issue_flags_repeated_body_reactions_per_chapter`（咯噔/后脊梁发麻/比喻密度）、`risk_axis_keywords_cover_threat_and_weapon_words`（刀/枪/逼/命/死/追/翻脸）。
- tsc 0；Vitest **732 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量复跑）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`（src-frontend）全绿。
- 验收：用 v0.99.18 重跑同一 10 章训练，确认①报告 voice/style 回升、145 立威机制与 148「看我法宝」落地；②146 不再因「夜总会」未出现被判主线缺失；③151 类身体反应套语减少，AI 腔 gate 强制修订不拖出 deadline；④普通续写（无 style baseline）gate 提示词逐字不变。

### v0.99.17 变更说明

- Rust **2285 passed / 17 ignored**（+2）：`severe_drift_issue_flags_short_sentences_and_low_colloquial`（句长 <0.65×基线 + 口语词 <0.6×基线判严重漂移并生成带具体指标的问题；长句正常稿不误报）、`compact_exemplar_keeps_both_voice_and_narrative_samples`（compact 模式保留口语+叙述两类样本）；`style_probe` 共 6 条。
- tsc 0；Vitest **732 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量复跑）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`（src-frontend）全绿。
- 验收：用 v0.99.17 重跑同一 10 章训练，确认①报告「文风漂移探针」的句长/口语词偏离收窄；②第 149 类「冷硬 noir」章减少或消失；③gate 出现「文风严重偏离原文基线」强制修订但不拖出 deadline；④普通续写（无 style baseline）gate 提示词逐字不变。

### v0.99.16 变更说明

- Rust **2283 passed / 17 ignored**（本轮 +4，含 v0.99.15 的 +11）：①`prompt_limit_learned_in_client_estimate_units`（真机 10,275 字符/5,137 估算、8,068MB 需求/7,459MB 可用 → 上限 ≈4,748，下一轮 5,690 必须跳过）；②`prompt_token_estimate_includes_system_prompt`；③`startup_sweep_marks_stale_running_trace_failed` 与 `startup_sweep_skips_fresh_running_traces`（陈旧 running 改写 failed/关闭步骤/写中断原因，刚写入与已完成不动，坏文件不 panic）；④`memory_probes_drop_phrase_windows_from_real_reports`（往桌上一/周老师/明天中午/穿灰夹克/一件事/两半灰/三道横/出一点/半根烟/指甲盖/摸出烟 均不进探针，赵老鬼保留）。
- tsc 0；Vitest **732 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量复跑）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`（src-frontend）全绿。
- `gitnexus impact`：`sweep_interrupted_traces` 3 个直接依赖 / LOW、`record_prompt_limit_failure` 2 个 / LOW、`suspect_new_terms` 1 个 / LOW（启动清扫仅新增文件操作，不改变 State manage 顺序与窗口创建）。

### v0.99.15 变更说明

- Rust **2278 passed / 17 ignored**（+11）：`agency::mainline` 6（真实后续章摘要→逐章 goal/cast/location/key_terms/must_terms、beat block 禁止推迟主线、逐章落地探针、gate 核对块缺失要素、别名匹配「福摩萨夜总会→福摩萨」「大波浪卷女人→大波浪卷」、确定性兜底排除主角/碎片）；`agency::style_probe` 4（对白/口语画像、逐章漂移、AI 腔统计、原文语体样本优先对白段落）；`SceneBeatCard::align_to_mainline` 1（主线人物/地点/next_node 覆盖陈旧节拍卡并剥掉主角前缀）；`TrainingStage::Mainline` 契约同步。
- tsc 0；Vitest **732 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量复跑）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`（src-frontend）全绿。
- 验收：①truth_hints 训练日志出现「原著主线投影就绪：10 章逐章任务」且沙盒故事大纲 `【下一节点】` 被逐章主线块替换；②第 144 章 draft/最终 scene 以「福摩萨—邵卫江」为主线（不再是审问护士/午时石鼓），editor gate comment 点名「主线事件全部实现」；③报告新增「原著主线落地探针」「文风漂移探针」「AI 腔探针」，truth_hints 行写明注入本轮真实后续主线；④blind 模式仍不注入真实后续节点/主线投影；⑤普通续写（无 mainline projection）writer/gate 提示词逐字不变。
- tsc 0；Vitest **732 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量复跑）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`（src-frontend）全绿。
- 验收：安装 v0.99.14 后重跑同一 10 章训练，确认①新沙盒上下文 scene 序号为原书第 134–143 章（不再是 1–10）；②续写首个 scene 为第 144 章（不再是第 11 章），自动取名为「第一百四十四章 …」；③报告 `generated_chapter=144`，逐章对比表为「沙盒第 144–153 章 vs 原书第 144–153 章」。

### v0.99.13 变更说明

- Rust **2265 passed / 17 ignored**（+2 净增）：更新检查多源裁决 3（无失败=已最新、有源成功+另一源失败=已最新+warning、全失败=报错）+ `CheckUpdateResult.warning` 序列化契约 1；替换 2 条旧契约测试（旧语义「任一源失败即报错」）。
- Vitest **732 passed / 3 skipped**（+4）：切章后旧 scene 在途保存沿用调用时刻基线且不覆盖新章基线、同一 scene 仍携带 DB 指纹、视觉空稿不写库不改基线、基线属于其它 scene 时不发送指纹。
- tsc 0；Playwright **144 passed / 5 skipped**（全量复跑）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npx prettier --check` 全绿。
- 验收：①幕前连续切章写作（每次切章前有未保存改动），日志不再出现 `frontstage:persist_conflict` / `update_scene failed ... scene_conflict`，被切走的章节末次编辑已落库；②同一场景在另一窗口改写后，本窗口保存仍会被拒绝（CAS 未被放松）；③清空全章正文后不再出现基线被写成 `<p></p>` 的永久冲突；④在已是最新版本时点「检查更新」不再报错，日志只有 `[Updater] Partial check warning`；⑤两个源都不可达时仍报错并列出两源详情。

### v0.99.12 变更说明

- Rust **2263 passed / 17 ignored**（+10）：日志保留真实 mtime 回归 1、主角自称识别 1、主角误检回归 1、alias cast 合并 1、探针器物/称谓/重叠碎片 1、修订候选可用性 1、直出修订 prompt 1、LeadWriter 章节写入上限判定 1、LeadWriter 空轮提前结束 1。
- tsc 0；Vitest **728 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量复跑）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`（src-frontend）全绿。
- 验收：①重启 dev 应用后 `logs/storymoss.2026-11-22` 保留旧内容并继续追加（旧实现会删掉当日文件）；②训练报告「长程记忆」行显示识别出的主角；③训练批量修订日志出现「训练直连模式，修订跳过 tool_loop」，门禁记录出现第二轮 r2；④报告记忆探针不再出现器物/称谓碎片；⑤writer 单章最多 2 次草稿写入（日志「章节写入达到上限」）；⑥训练修订后的 round-2 门禁记录为 r2 且跟随直连 JSON（不再走 75–92s tool_loop）；⑦首稿裁决 pass、修订稿变 revise 时报告/装配保留首稿（日志「回退首稿装配」）。

### v0.99.11 变更说明

- Rust **2253 passed / 17 ignored**（+8）：撞额度空正文的重试判定/放大值封顶 2、finish_reason + reasoning tokens 解析 1、reasoning_effort 三态映射 3、全部候选冷却时恢复兜底 1、创作角色输出上限断言 1。
- 创作散文输出上限：`LeadWriter`/`Writer` 与首章、散文回退、修订直出、节拍重试统一 8192 → 32768（`CREATIVE_MAX_OUTPUT_TOKENS`），不再每章先撞额度再重试。
- tsc 0；Vitest **728 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量 141 通过 + 3 个 1024×768 视口用例在 Rust 单测并行抢 CPU 时 5s 超时，空闲后单独复跑 `backstage-viewport-acceptance.spec.ts` 75/75 通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`（src-frontend）全绿。
- 验收：①本地 mlx-serve 15-token 请求 200、12.6k prompt 正常返回、并发 2 有 batching 收益；②真实 10 章训练中 `agency_writer` 不再出现 `empty content`，JSON 任务请求体带 `reasoning_effort=low`；③单候选冷却后下一次请求仍会尝试而不是直接报「所有候选模型都因连续空正文进入冷却」。

### v0.99.10 变更说明

- Rust **2245 passed / 17 ignored**（+1）：白名单长词碎片/重叠窗口/方位虚词窗口的专名探针过滤 1；质量门文案测试扩充断言（降级为 0 时不出现「编辑审计未完成」）。
- tsc 0；Vitest **728 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`（src-frontend）全绿。
- 验收：安装 v0.99.10 后重跑同一 10 章训练，确认①报告不再出现「0 章质检降级（编辑审计未完成…）」；②训练并发落库时章节标题不再 `DB_LOCKED`；③记忆探针不再列出白名单长词的窗口碎片与「条案上/像是有」类短语。

### v0.99.9 变更说明

- Rust **2244 passed / 17 ignored**（+6）：对象型 suggestions 裁决解析 1、字符串分值/null 维度宽容解析 1、诊断维度不进下一轮改进 1、报告不列诊断短板/不悬空阈值句 1、线索标签可读化 1、跨词垃圾专名过滤 1。
- tsc 0；Vitest **728 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check` 全绿。
- 验收：安装 v0.99.9 后重跑同一 10 章训练，确认质检降级 → 0、「下一轮改进」不再出现空「原书差距（诊断）」行、记忆探针线索显示可读描述且不再出现「你脸上/把钥匙/周成把」类专名误报。

### v0.99.8 变更说明

- Rust **2238 passed / 17 ignored**（+7）：中文数字转换 1、阿拉伯/中文/空格/后缀章号解析 1、标题格式化/源标题 2、通用占位识别 1、V164 旧库标题迁移 1、V130/splitter 契约更新 1。
- tsc 0；Vitest **728 passed / 3 skipped**（+3：中文数字/格式化/展示）；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`、`python3 scripts/verify-ipc-manifest.py` 全绿。
- 验收：安装后重启应用确认 V164 迁移把当前库混合标题归一；重跑训练确认沙盒上下文「第一百三十四章 …」、生成章「第十一章 …」；幕前章节下拉统一「第N章 标题」。

### v0.99.7 变更说明

- Rust **2231 passed / 17 ignored**（+6）：`batch_deadline_seconds` 扩容/上限 1、`editor_verdict_direct_json` 直连裁决 1、失败门禁落 `editor_gate_records` 1、确定性摘要裁掉章名 1、世界观确定性兜底 1、角色 grounded cast 兜底 1。
- tsc 0；Vitest **725 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`、`python3 scripts/verify-ipc-manifest.py` 全绿。
- 验收：安装 v0.99.7 后重跑同一 10 章训练，确认编辑审计 10/10 可用、`editor_gate_records` 10 行、后 4 章不撞 run deadline、任务进度日志显示真实字数、世界观/角色非空、编审 unavailable=0。

### v0.99.6 变更说明

- Rust **2225 passed / 17 ignored**（+1）：`batch_trace_terminal_status` 三态（Ok→completed、Err→failed、取消→cancelled）。
- tsc 0；Vitest **725 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`、`python3 scripts/verify-ipc-manifest.py` 全绿。
- 验收：安装后在「运维 → Tracing」跑一次批量续写/续写训练，确认新 trace 结束时为 completed/failed/cancelled，而非长期 running。

### v0.99.5 变更说明

- Rust **2224 passed / 17 ignored**（+4）：`llm_calls` 无 cost 列的统计聚合回归 2（故事/全局/跨故事隔离、purpose 分组与排序）、telemetry 功能使用窗口聚合 1、`get_feature_usage_stats` IPC 注册表契约 1。
- tsc 0；Vitest **725 passed / 3 skipped**（数量不变，本版为 Rust/后端命令改动）；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check`、`python3 scripts/verify-ipc-manifest.py` 全绿。
- 验收：安装 v0.99.5 后打开「分析 → 数据洞察」，确认用量统计（全局/本故事/角色用量）与「功能使用」页签正常加载、无 `no such column: cost` / `Command ... not found` 错误。

### v0.99.4 变更说明

- 脚本/workflow-only：Rust **2220 passed / 17 ignored** 数量不变；tsc 0；Vitest **725 passed / 3 skipped**；Playwright **144 passed / 5 skipped**；`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check` 全绿。
- 验收：`node .github/scripts/upload-releases-ftp.mjs artifacts --check-only` 签名/清单校验通过；Cleanup Releases keep=3 成功；上传 job 重跑验证官网 latest.json。

### v0.99.3 变更说明

- Rust **2220 passed / 17 ignored**（+5）：compact 渲染/预算 2、V163 摘要缓存 TTL 1、memory probes（人物/线索/新专名）2。
- tsc 0；Vitest **725 passed / 3 skipped**（数量不变，前端 UI 勾选未新增契约）；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check` 全绿。
- 验收命令同上；本版为 Rust 训练/网关 + TrainingLab/ModelHealthPanel UI 改动。

### v0.99.2 变更说明

- Rust **2215 passed / 17 ignored**（+12）：确定性中段摘要（第 142 章 81% 邵卫江）/摘要缓存 roundtrip/单对象摘要解析/聚合 prompt/brief 字段 roundtrip 6、GPU OOM prompt-limit 解析/健康档 2、judge reference_gap/blind 过滤 2、batch progress 回调 1、OpenAI JSON mode 截断 reasoning 补全 1。
- tsc 0；Vitest **725 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check` 全绿。
- 验收命令同上；本版为 Rust 训练/网关/评分口径改动，前端视口/功能基线不变。

### v0.99.1 变更说明

- Rust **2203 passed / 17 ignored**（+12）：`StoryBrief` 渲染全章序/上限截断/空 brief 3、V162 `story_briefs` 幂等建表 1、前情提要保护/预算压力/批次账本渲染 3、资产重建 brief 落库（线索/白名单接地）/确定性兜底/伪大纲替换 3、writer 资产块全量注入（前情提要+10 章梗概+账本）1、planner 注入 brief+上一章结尾 1。
- tsc 0；Vitest **725 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check` 全绿。
- 验收命令同上；本版为 Rust 训练/续写管线改动，前端视口/功能基线不变。

### v0.99.0 变更说明

- Rust **2191 passed / 17 ignored**（+10）：跨章熔断兜底只取本章草稿（并行批量回归）、`draft_chapter_number` 解析、资产重建字段顺序（大纲/逐章梗概先于 world）、逐章梗概首尾兜底、跨章复制检测（整章复制/开头 120 字复述）、质量门逐章单归类与「判修订未完成」计数、正文首行章名裁切 4 条。
- tsc 0；Vitest **725 passed / 3 skipped**（数量不变，Rust-only）；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check` 全绿。
- 验收命令同上；本版为 Rust 训练/批量管线改动，前端视口/功能基线不变。

### v0.98.9 变更说明

- Vitest **725 passed / 3 skipped**（+2）：`task-progress` 事件同时失效任务列表与对应日志、缺失 `task_id` 不触发刷新。
- tsc 0；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；Rust **2181 passed / 17 ignored** 数量不变（前端-only 改动）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check` 全绿。
- 验收命令同上；本版为前端任务事件订阅改动，视口/功能基线不变。

### v0.98.8 变更说明

- Rust **2181 passed / 17 ignored**（+1）：日志自动上传统计回归测试——生产布局 `logs/storymoss.YYYY-MM-DD`（JSON `"level":"ERROR"`）、legacy `storymoss.log.*`（` ERROR `）、`creative_workflow.log` 三源合计，`storymoss-startup-trace.log` 与无关文件不计入，并加扫描目录契约守卫（必须指向 `app_data/logs`）。
- tsc 0；Vitest **723 passed / 3 skipped**；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check` 全绿。
- 验收命令同上；本版为 Rust-only 改动，前端视口/功能基线不变。

### v0.98.7 变更说明

- Rust **2180 passed / 17 ignored**（+8）：续写在途上一章上下文进入 writer prompt（不读 DB n-2）、门禁裁决截断修复、StyleDNA 稳定区注入、幻觉人名建议过滤、真实后续节点提取、门禁降级判定、权威人物名册块、编审截断修复。
- tsc 0；Vitest **723 passed / 3 skipped**；Playwright **144 passed / 5 skipped**（全量 E2E 复跑通过）；`cargo +nightly-2026-10-05 fmt`、`cargo clippy --all-targets`（0 error）、`python3 scripts/architecture_guard.py`、`npm run format:check` 全绿。
- 验收命令同上；本版为 Rust-only 改动，前端视口/功能基线不变。

### v0.98.6 变更说明

- CI-only：docs-guard 的 `PREV` 改为只选择稳定 tag（排除 `vX.Y.Z-nightly`），修复 rerun 时 `nightly..stable` 空 diff 误判文档未更新。
- Rust **2172 passed / 17 ignored**、tsc/Vitest **723/3**、Playwright **144/5**、Swift LegadoCore MCP **29/29** 基线不变。
- 验收命令：`cargo test --lib`、`npx tsc --noEmit`、`npx vitest run`、`npx playwright test`、`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`、`python3 scripts/architecture_guard.py`、`npm run format:check`。

### v0.98.5 变更说明

- Rust **2172 passed / 17 ignored**（+2）：V161 `continuation_training_chapter_cache` 幂等建表、章节缓存 roundtrip/刷新/跨书隔离。
- tsc/Vitest **723 passed / 3 skipped**/Playwright **144 passed / 5 skipped** 基线不变（Rust-only 改动）。
- 配套 Swift 栗子读书 v0.14.26：LegadoCore MCP 测试 **29 passed / 0 failed**（+1：header/body 分离写入）。
- 验收命令：`cargo test --lib`、`npx tsc --noEmit`、`npx vitest run`、`npx playwright test`、`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`、`python3 scripts/architecture_guard.py`、`npm run format:check`。

### v0.98.4 变更说明

- Rust **2170 passed / 17 ignored**（+3）：Legado 回环 HTTP 400/-32600「请求不完整」判定为工具未执行、只读工具请求不完整重试、写工具不在客户端层重发。
- tsc/Vitest **723 passed / 3 skipped**/Playwright **144 passed / 5 skipped** 基线不变（Rust-only 改动）。
- 验收命令：`cargo test --lib`、`npx tsc --noEmit`、`npx vitest run`、`npx playwright test`、`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`、`python3 scripts/architecture_guard.py`、`npm run format:check`。

### v0.98.3 变更说明

- Rust **2167 passed / 17 ignored**（+14）：`utils::json` 7（截断嵌套/字符串/键名/悬空冒号补全、最后 JSON 提取）、风格 DNA 截断 salvage/空对象拒绝 3、资产 bundle 截断修复/空对象拒绝 2、OpenAI JSON mode CoT JSON 提取 2。
- tsc/Vitest **723 passed / 3 skipped**/Playwright **144 passed / 5 skipped** 基线不变（Rust-only 改动）。
- 验收命令：`cargo test --lib`、`npx tsc --noEmit`、`npx vitest run`、`npx playwright test`、`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`、`python3 scripts/architecture_guard.py`、`npm run format:check`。

### v0.98.2 变更说明

- Rust **2153 passed / 17 ignored**（数量不变）：`test_budget_exhaustion_blocks_call` 反转为 `test_budget_exhaustion_does_not_block_call`——run 级 token 硬熔断暂停后，超出预算额度仍成功调用且继续记账。
- tsc/Vitest **723 passed / 3 skipped**/Playwright **144 passed / 5 skipped** 基线不变（Rust-only 改动）。
- 验收命令：`cargo test --lib`、`npx tsc --noEmit`、`npx vitest run`、`npx playwright test`、`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`、`python3 scripts/architecture_guard.py`、`npm run format:check`。

### v0.98.1 变更说明

- Rust **2153 passed / 17 ignored**（+1）：`file_slice_bounds_include_requested_start_chapter`——本地书籍源 1-based 起始章（1 / 10 / 95 / 越界）正确转 0-based 切片边界。
- tsc/Vitest **723 passed / 3 skipped**/Playwright **144 passed / 5 skipped** 基线不变（后端取章边界修复，前端零改动）。
- 验收命令：`cargo test --lib`、`npx tsc --noEmit`、`npx vitest run`、`npx playwright test`、`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`、`python3 scripts/architecture_guard.py`、`npm run format:check`。

### v0.98.0 变更说明

- Rust **2152 passed / 17 ignored**（+7）：续写训练多章默认值/自定义 `continuation_chapters` 解析；编审逐章 review 的 `continuity`/`verdict` 解析；编审跨章结构化总评解析；低分维度自动修正 `correction_block`；确定性多章报告排版（逐章表/趋势分）；改进项去重与 1600 字限长；V160 迁移幂等 + 旧报告 `continuation_chapters` 默认 1。
- tsc 0；Vitest **723 passed / 3 skipped**（训练页配置/逐章表为纯展示改动，基线不变）。
- Playwright **144 passed / 5 skipped**：视口验收 `training-lab` 复跑通过。
- 验收命令：`cargo test --lib`、`npx tsc --noEmit`、`npx vitest run`、`npx playwright test`、`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`、`python3 scripts/architecture_guard.py`、`npm run format:check`。

### v0.97.0 变更说明

- Rust **2145 passed / 17 ignored**：V159 `editor_gate_records.run_id` 迁移（含幂等 apply）；Gate 权威 3 项（单 run 回填、batch 逐章回填、QC/finish 早迟到收敛）。
- Vitest **723 passed / 3 skipped**：导航清单 3 项（六组唯一 id、布局派生、废弃别名排除）。
- Playwright **144 passed / 5 skipped**：导航 registry/Gate 收口后全量 E2E 复跑通过。
- 验收命令：`cargo test --lib`、`npx tsc --noEmit`、`npx vitest run`、`npx playwright test`、`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`、`python3 scripts/architecture_guard.py`、`npm run format:check`。

### v0.96.1 变更说明

- Rust **2141 passed / 17 ignored**（+2）：`scene_update_no_rows_maps_to_actionable_validation_error`（QueryReturnedNoRows → validation 文案含「不存在/刷新目录」、field=scene_id）、`scene_update_other_errors_keep_internal_mapping`（其余 rusqlite 错误保持 Internal）。
- 前端零改动：tsc/Vitest/Playwright 基线复跑通过。

### v0.96.0 变更说明

- Rust **2139 passed / 17 ignored**：V158 状态守卫 3（未知状态 INSERT/UPDATE ABORT、历史清理、合法 waiting）；agency task 终态守卫 2；租约续期/回收；agency waiting/stale；TrainingStage 单调；CAS FNV 指纹；Falling 叙事阶段。
- Vitest **720 passed / 3 skipped**：`update_scene` CAS 参数与指纹（+1）。
- Playwright **144 passed / 5 skipped**：入口互锁、CAS、租约改造后全量复跑通过（含 frontstage-agency-append 3 项）。
- 验收命令：`cargo test --lib`、`npx tsc --noEmit`、`npx vitest run`、`npx playwright test`、`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`、`python3 scripts/architecture_guard.py`、`npm run format:check`。

### v0.95.0 变更说明

- Rust **2130 passed / 17 ignored**：新增 `lifecycle` 转移/终态/取消 RAII 5 项；MCP Unknown 权限与写工具不重试 2 项；recompute/style-learning RAII 3 项；updater 多源 3 项；log_report 重复包 2 项；订阅过期门控 3 项；PostProcess 解析失败 1 项；拆书终态重试 1 项；projection 状态前缀 1 项。
- Vitest **719 passed / 3 skipped**：拆书 liveStatus 隔离与完成 invalidate；Prompts 草稿不互覆；日志上传/导出关闭票据；Tasks cancelled 分组与行锁；Training upsert 互斥；向导边界。
- Playwright **144 passed / 5 skipped**：状态机改造后全量 E2E（视口/功能/切书/自动保存）复跑通过。
- 验收命令：`cargo test --lib`、`npx tsc --noEmit`、`npx vitest run`、`npx playwright test`、`cargo +nightly-2026-10-05 fmt`、`cargo clippy --lib`、`python3 scripts/architecture_guard.py`、`npm run format:check`。

### v0.94.0 变更说明

- **训练资产重建链路**：
  - Rust +4：`json_bundle_parses_and_persists_all_assets`（世界观/故事大纲/角色/关系/逐章梗概落库全链路）、`asset_rebuild_prompt_mentions_grounded_schema_and_last_chapter_window`（资产 prompt 契约与末章结尾窗口）、`labeled_prose_falls_back_to_refresh_payload`（键值散文 salvage 世界观/大纲）、`skips_ungrounded_names_in_relationships_and_characters`（未接地人名/关系端点过滤）。
  - Rust +1：`chapter_outlines_accept_map_and_keep_last_chapter_tail_window`（逐章梗概映射 + 长章开场/结尾采样）。
  - Rust +1：`judge_prior_baseline_uses_last_context_chapter_tail_only`（判官承接基准只用上文章尾、不含真实基准章）。
- **结果**：Rust **2107 passed / 17 ignored**（+6）；tsc 0；Vitest **706 / 3**、Playwright **144 / 5** 基线不变；fmt/clippy/guard 全绿。
- **未关闭**：升级到 v0.94.0 后真机跑第 97 章训练，确认资产重建计数、writer 不再拒绝、gate/revision 正常、报告含承接基准与真实五维分；旧沙盒被空稿覆盖的正文需从黑板草稿/源章节恢复。

### v0.93.16 变更说明

- **续写训练连贯性根修**：
  - Rust +4：`style_anchor_excludes_truth_chapter`、`style_anchor_handles_short_context_chapters`、`continuity_anchor_uses_last_context_chapter_not_truth`、`generated_prose_validation_rejects_empty_html_and_refusal`（`<p></p>` 空稿、拒绝话术、正常 ≥300 字正文、过短稿）。
  - 新增 `assemble_continue_prose_fallback` 契约用例：system 明确「不是新故事开篇/禁止换主角、换场、新委托」，user 注入【前文】与本章 key，不得复用创世「开篇须有可见行动」提示词。
- **空稿覆盖守卫**：
  - Rust +1：`test_scene_update_rejects_visually_empty_html_overwrite`——`<p></p>`/`<p><br></p>`/`<p>  </p>`/`<p>&nbsp;</p>` 均不得覆盖已有正文。
- **结果**：Rust **2101 passed / 17 ignored**（+5）；tsc 0；Vitest **706 / 3**、Playwright **144 / 5** 基线不变；fmt/clippy/guard 全绿。
- **未关闭**：安装 v0.93.16 后真机重跑《阴脉先生》第 97 章训练，确认正文承接第 106 章现场、判官给出真实五维分；两个沙盒被空稿覆盖的正文需从黑板草稿/源章节恢复后复核。

### v0.93.15 变更说明

- **MCP 只读工具瞬时故障重试**：
  - Rust +4：`transient_transport_errors_are_classified`、`only_read_and_network_permissions_are_retry_safe`、`read_only_tool_retries_after_connection_reset`（首次 ECONNRESET 后成功）、`write_tool_is_not_retried_after_connection_reset`（写工具不重发）。
  - 真机探针：`LEGADO_MCP_TOKEN=... cargo test --lib live_legado_mcp_tools_list -- --ignored` 通过（本机栗子读书 11 工具、`list_groups` 调用成功）。
- **训练判官评分校验与降级报告**：
  - Rust +6：五维齐全解析/overall 均值折算；`{"scores":null}` 拒绝；缺维度拒绝；数字字符串与 `"7/10"` 宽容；`overall` 缺失折算与 0-10 归一；提示词标清沙盒/真实章号对应。
- **结果**：Rust **2096 passed / 17 ignored**（+10）；fmt/clippy/guard 全绿；本版未改前端，tsc/Vitest/Playwright 基线不变（706 / 3、144 / 5）。
- **未关闭**：安装 v0.93.15 后真机重跑《阴脉先生》第 97 章训练，确认取章不再中途失败且报告含五维评分（判官可用时）。

### v0.93.14 变更说明

- **任务进度/日志时间统一**：
  - Rust +1：`test_record_progress_aligns_progress_log_and_heartbeat_time`——`record_progress` 写入后 tasks.progress/updated_at、last_heartbeat_at 与 task_logs.created_at 必须完全相等。
  - Vitest +3：`datetime.test.ts`——SQLite 本地串原样展示（含日期）、RFC3339 UTC 串按浏览器本地时区换算、非法串回退。
  - Playwright 基线不变（视口/功能复跑通过）；Tasks/TrainingLab/AgencyLearning/AgencyEval/Maintenance 的时间显示走同一格式化入口。
- **结果**：Rust **2086 passed / 17 ignored**（+1）；tsc 0；Vitest **706 / 3**（+3）；Playwright **144 / 5**；fmt/clippy/guard 全绿。
- **未关闭**：真机升级后对照 Tasks 页「最近更新/心跳/日志」应为同一毫秒时间链。

### v0.93.13 变更说明

- **CI AppImage 工具预热**：Ubuntu tauri-build 前置重试下载 AppRun/linuxdeploy/插件脚本到 `~/.cache/tauri`，修 GitHub 504 连累 Linux 打包；应用代码与测试数量不变。
- **结果**：Rust **2085 passed / 17 ignored**；Vitest **703 / 3**；Playwright **144 / 5**。
- **未关闭**：v0.93.8 错误 Release 是否清理待确认。

### v0.93.12 变更说明

- **续写训练修复与任务状态可见性**：
  - Rust +2：`lenient_dna_parse_tests::float_sentence_length_parses_leniently`（22.6 → 23）、`string_sentence_length_parses_leniently`（"18.4" → 18）。
  - Vitest +2：`taskToast.test.tsx`——`focusTaskInAllTasks` 写入 `pendingTaskFocusId` 并切到全部任务页；`showTaskToast` 点击「查看任务」后 dismiss toast 并聚焦任务。
  - `handle_gate` 修订轮熔断兜底与 TrainingLab/Tasks 状态横幅由上述契约 + 视口验收覆盖；Playwright 基线不变。
- **结果**：Rust **2085 passed / 17 ignored**（+2）；tsc 0；Vitest **703 / 3**（+2）；Playwright **144 / 5**（`backstage-viewport-acceptance` 75 用例复跑通过）；fmt/clippy/guard 全绿。
- **未关闭**：安装升级后真机复测《阴脉先生》训练任务（任务 `0f3ca151`）应完成并写出报告。

### v0.93.11 变更说明

- **CI 加固**：`rust-check` / `tauri-build` 的 protoc 安装增加外层两次重试与 `Verify protoc`；修复 GitHub Release 504 导致 macOS rust-check 偶发红。应用代码与测试数量不变。
- **结果**：Rust **2083 passed / 17 ignored**；Vitest **701 / 3**；Playwright **144 / 5**。
- **未关闭**：v0.93.8 错误 Release 是否清理待确认。

### v0.93.10 变更说明

- **发布门禁修复（CI 配置）**：`docs-guard` 增加 tag 与四处版本号一致性校验；`tauri-build` 依赖 `docs-guard`（非 tag skipped 放行），`upload-to-website` / `verify-updater-manifest` 仅在门禁 success 时执行，修复「文档/版本门禁失败仍打包上传」。
- **结果**：本地 dry-run 版本校验通过、workflow YAML 解析通过；Rust **2083 passed / 17 ignored**、Vitest **701 / 3**、Playwright **144 / 5** 均不变（无应用代码改动）。
- **未关闭**：v0.93.6 / v0.93.8 历史失败 run 不重写 tag；v0.93.8 错误 Release 是否清理待确认。

### v0.93.9 变更说明

- **侧栏 IA 重构**：Sidebar 契约测试重写为六组/25 项，新增「任务组四项契约」「四项跳转独立视图」2 个用例；视口验收探针新增 `guidebook-distillation`、`training-lab` 两页 × 三档视口（+6），agency wiring 的 Tasks 入口改为「全部任务」。
- **结果**：Rust **2083 passed / 17 ignored**（本轮无 Rust 改动）；tsc 0；Vitest **701 / 3**（+2）；Playwright **144 / 5**（+6）；prettier/guard 全绿。
- **未关闭**：真机升级复测六组布局与窄态（<1024px）分组展开手感。

### v0.93.7 变更说明

- **StyleDNA 宽容解析**：新增 2 项 Rust 测试（缺 `temporal_quality` 等字段回退默认、缺整块 profile 回退默认——对照真机 `missing field 'temporal_quality'` 失败样本）；TrainingLab「立即跑」复用同书 once 行（逻辑改动，无契约变更）。
- **结果**：Rust **2083 passed / 17 ignored**（+2）；Vitest **699 / 3**；Playwright **138 / 5**；tsc/fmt/clippy/guard 全绿。
- **未关闭**：真机下一轮训练验证 DNA 生效与 overall 回升。

### v0.93.5 变更说明

- **续写质量评估落地**：新增 3 项 Rust 测试（`build_style_anchor` 多章取尾/短章边界、`CONTINUITY_HARD_RULE` 措辞完整性）；src-server 限流 SQL `COALESCE` 非空覆盖（修复 v0.93.4 的 CI Docker E0308——本地无 PostgreSQL 编译不到 sqlx 宏，已知限制再次应验：服务端改动必须以 CI 为准）。
- **结果**：Rust **2081 passed / 17 ignored**（+3）；Vitest **699 / 3**；Playwright **138 / 5**（本轮前端零改动）；tsc/fmt/clippy/guard 全绿。
- **未关闭**：真机下一轮训练对比 overall 回升幅度。

### v0.93.4 变更说明

- **agency/上传改造**：新增 4 项 Rust 测试（`LlmRequestFailed` severity=Retry/code/message、`Internal` 仍 Fatal 对照、`count_recent_errors` tracing+workflow 双格式计数与 mtime 过滤、`should_propose_auto_upload` 错误数/上传窗/提示窗/拒绝日组合判定）；agency 失败链补 error 级日志（无契约变更）。
- **结果**：Rust **2078 passed / 17 ignored**（+4）；Vitest **699 / 3**；Playwright **138 / 5** 基线不变；tsc/fmt/clippy/guard 全绿。
- **未关闭**：deploy-server 后真机复测熔断兜底/日志 ERROR/免登录与自动授权上传。

### v0.93.3 变更说明

- Rust **2074 passed / 17 ignored**（+16）：`export/content.rs` 12 项（tiptap `<p>` 连写分段、行内标签剥壳+实体解码、被转义 `&lt;p&gt;` 存活、未知实体保留、``` 围栏清理留内文、纯文本回退、br/h2 边界、script/注释丢弃、nbsp 转空格、空内容、plain_text 拼接、CRLF 归一）+ `export/pdf.rs` 4 项（CJK 宽度分类、无空白中文折行、换行尊重、内嵌字体端到端出 `%PDF-`）。
- Playwright **138**（+3）：`e2e/frontstage-story-switch-realpath.spec.ts`——①extra 故事章节不带 content（真机 `get_story_chapters` 形态）走懒加载切书落最新章；②`hangNextInvoke('update_scene')` 注入 IPC 挂起，切书 5s 超时后继续；③快速连点两本书停最后点击。mock 补 `get_chapter_aggregated_content` 按章聚合 extra 场景（对齐 `ChapterRepository::get_content`）与 `hangNextInvoke`。
- Vitest **699 / 3**、tsc、fmt、clippy、guard 不变全绿。

### v0.93.2 变更说明

- **任务融合收敛**：新增 3 项 Rust 测试（`spawn_cancel_monitor` 未取消不触发/取消置位共享标志、共享 TaskScheduler 锁表互斥语义（同实例 ensure_lock 命中同一把锁、持锁期间其他路径拿不到）、`UpdateTaskRequest.payload` 更新 roundtrip）；三执行器（续写训练/拆书/指导书）同型取消轮询收敛到统一实现，Drop 自动停止。
- **结果**：Rust **2058 passed / 17 ignored**（+3）；Vitest **699 / 3**；Playwright **135 / 5** 基线不变；tsc/fmt/clippy/guard 全绿。
- **未关闭**：原生安装包真机复测「创建计划→任务页触发→取消传播→报告跳转」全路径。

### v0.93.1 变更说明

- **CI 分章用例超时加固**：`FrontstageApp.split-auto-switch.test.tsx` 的「分章命中当前章」用例显式 20000ms 超时（内含 10s waitFor）；本地连跑 3 次通过。
- **结果**：Vitest **699/3**；Rust **2055/17**；Playwright **135/5**；fmt/clippy/guard 全绿。
- **未关闭**：原生安装包真机复测 MCP 自动连接与训练自动选工具。

### v0.93.0 变更说明

- **MCP 自动连接/训练自动化**：新增 `live_ensure_saved_server_auto_connects`（live、token 环境变量）、训练自动选工具/参数模板测试；新增 `utils/mcp` 3 项（server 前缀解析、章节工具优先、参数模板）；新增 MCP 页 E2E 1 项（自动展示保存服务器与全部工具）。
- **结果**：Rust **2055 passed / 17 ignored**；Vitest **699 / 3**；Playwright **135 / 5**；tsc/fmt/clippy/guard 全绿。
- **未关闭**：原生安装包真机复测 MCP 页自动连接与续写训练自动选工具。

### v0.92.0 变更说明

- **学习与数据闭合**：新增 5 项 Rust 测试（instinct 块 promoted 过滤与预算、skill_execute 白名单、写作策略覆盖、叙事节奏块、导演洞察 prompt）；前端无界面变更，基线不变。
- **未关闭**：原生安装包真机复测。

### v0.91.1 变更说明

- **MCP 映射契约**：新增 7 项 mapping 测试（Legado/标准 payload、版本越界、协议白名单、字段漂移、基础工具缺失、权限撤销、资源 alias）；新增 client 2 项（前缀名规范化、live Legado probe）；transport 2 项（回环识别、raw HTTP/chunked 解析）。
- **真机探针**：`LEGADO_MCP_TOKEN=<token> cargo test --lib live_legado_mcp_tools_list -- --ignored --nocapture` 直连 127.0.0.1:1122 通过：11 工具、`get_chapter_content` 带 JSON Schema、`list_groups` 返回对象；系统代理开启时仍成功。
- **结果**：Rust **2047 passed / 16 ignored**（+12）；Vitest **696 / 3**；Playwright **134 / 5**；tsc/Prettier/fmt/clippy/guard 全绿。
- **未关闭**：CI 安装包真机复测 MCP 页工具列表与权限撤销错误。

### v0.91.0 变更说明

- **调度闭合**：新增 `backstage-agency-wiring.spec.ts` 4 项（级联交给导演、Tasks 代理任务重试、SceneEditor 派发、ExecutionPanel AI 续写预填）；导演 prompt 质量债单测。
- **结果**：Rust **2035 / 15**（+1）；Vitest **696 / 3**；Playwright **134 / 5**（+4）；fmt/clippy/check/guard 全绿。
- **未关闭**：原生安装包真机复测。

### v0.90.0 变更说明

- **观测闭合**：新增 `backstage-workflow-observability.spec.ts` 3 项——仪表盘代理运行列表 + 发起创世调用、生成链路页显示 agency_writer/editor 步骤、数据洞察四角色用量。
- **Rust**：新增 run trace 注册表 roundtrip/guard drop 单测；全量结果见 AGENTS。
- **结果**：Playwright **130 passed / 5 skipped**（+3）；Vitest **696 / 3**；tsc/Prettier/guard 全绿。
- **未关闭**：原生安装包真机复测 agency 创世入口与 trace 展示。

### v0.89.9 变更说明

- **IPC 契约修复**：task_system 9 命令 + `set_story_style_dna` + narrative 4 命令补 `rename_all = "snake_case"`；task_system 20 项测试通过；Rust 全量 **2033 / 15**、Vitest **696 / 3**、tsc/prettier/guard 全绿。
- **注意**：E2E mock 层拦截 invoke，无法覆盖 IPC 参数名契约；此类问题以真机日志为准（本次由 `get_task_logs missing required key taskId` 实证）。

### v0.89.0 变更说明

- Rust **2033 passed / 15 ignored**（+3）：`log_report::tests`（sha256 确定性+64hex、上传历史 JSON 读写与 sha256 判重、manifest 序列化字段）。
- src-server：纯函数单测（sha256_hex 已知向量、zip 内 manifest 字段提取、缺失返回 None）——本地无 PG 不编译（sqlx 宏），CI/Docker 构建负责端到端。
- Vitest **696 / 3**、Playwright **127 / 5** 基线不变。

### v0.88.0 变更说明

- Rust **2030 passed / 15 ignored**（+5）：`mcp::transport::tests` ×3（SSE `data:` 解析、`is_http` 判定含空白 URL、v0.86 旧 stdio 配置 JSON 兼容反序列化）、`V156__mcp_server_configs::tests`（建表 + enabled 默认 + 主键幂等）、`V157__continuation_training_reports::tests`（建表 + 索引）。
- Vitest **696 passed / 3 skipped**：Sidebar IA 契约 23→24（分析组新增「续写训练」）；无新增用例。
- Playwright **127 passed / 5 skipped** 基线不变。

### v0.87.0 变更说明

- Rust **2025 passed / 15 ignored**（+4）：`test_parse_classification_json_is_chat_defaults_false` / `..._is_chat_true_and_alias`（意图分类 is_chat serde default 与别名）、`persona_override_flows_into_runtime_resolve`（工作室 agent.md 覆盖 → resolve_prompt_with_vars 读到覆盖 → 变量渲染 → 恢复默认 全链路，内存库建 prompt_overrides 表）、`persona_roles_prompts_are_registered`（四枚 agency_*_system prompt_id 注册断言）。
- Vitest **696 passed / 3 skipped**（+10）：`utils/__tests__/agentMention.test.ts`——四角色提及/全角 ＠/紧跟文字/仅提及空正文/句中提及不误判/未知角色/默认导演/角色 key 集合对齐。
- Playwright **127 passed / 5 skipped** 基线不变；全量首轮出现一次 knowledge-graph@800×600 并行 flake，单文件与全量复跑均通过。

### v0.86.0 变更说明

- **导演链路回归**：`target_end_chapter` 校验（仅 lead_writer/≥1/互斥）、快照完整 ID 断言、`directed_batch_count` 边界（=5 过/6 拒/越过拒）、2 章批量端到端（分配 4-5 → 逐章 gate+装配 → 到章自动停且不多写）、越界/超限失败不留半截章、执行器 8 位短 ID 解析 + 未知 ID 可操作错误 + 部分失败系统消息隔离、reqwest 发送错误可重试分类、`peek_next_chapter` 与分配口径一致性。
- **结果**：Rust **2021 passed / 15 ignored**（+8）；Vitest **686 / 3**；Playwright **127 / 5** 基线不变；tsc/Prettier/guard 全绿。
- **未关闭**：真机（另一台机器）升级后复测「60 章结束第一阶段」全流程。

### v0.85.2 变更说明

- **场景错位回归**：九场景 + 长正文，覆盖 1000/1024/1279/1280/1400px；断言中屏第一行高度等于工作区、正文标题位于预览面板内、执行区不重叠、宽屏三栏顶部对齐，并验证滚动返回与滚动中缩放。
- **修复**：Scenes 中屏显式 `100% auto` 行；ExecutionPanel 堆叠 `h-auto`、宽屏 `h-full`。
- **结果**：Playwright **127 passed / 5 skipped**（+1）；Vitest **686 / 3**；tsc/Prettier/guard 全绿。Rust 业务源码未改，未重复跑 Rust 全量；未本地打包。
- **未关闭**：原生窗口缩放仍需 CI 安装包复测。

### v0.85.1 变更说明

- **双源更新器（Rust）**：GitHub 优先、官网备用；新增源顺序/HTTPS、网络错误可重试、验签/IO/安装错误不可重试、备用源同版本与双源错误文案测试；更新器定向测试 **5 项**。
- **网络语义**：清单 20s 总超时；下载 10s 连接 + 30s 读取、无总下载上限；验签成功后才发 `update-download-complete`。
- **结果**：Rust **2013 passed / 15 ignored**（+3）；Clippy/check/fmt/guard 全绿；Vitest **686 / 3**、Playwright **126 / 5** 基线通过。线上 GitHub `latest.json` 实测版本 v0.85.0、7 平台、URL 与签名条目完整。
- **未关闭**：辅助函数与线上清单已验，但完整原生换源升级仍需 CI 安装包复测；不自动覆盖用户安装。

### v0.85.0 变更说明

- **幕后布局与视觉精修（前端）**：修复创作路径/模型角色逐字竖排、Panel 1000px 裁切、Scenes Grid 错位、故事线标题零宽与幕前浮层遮挡；设置、场景编辑和代理工作台补齐容器回退与滚动。
- **探针升级**：`backstage-viewport-acceptance.spec.ts` 扩为 23 视图 ×3 档（800×600 / 1024×768 / 1400×900）；全部视图断言无错误边界且主区非空，技能/维护/级联/用量/链路/评估/学习等页面另验数据就绪文本，故事合同与知识图谱验页签不竖排；新增 `backstage-layout-regression.spec.ts` 六项真实内容验收；mock 补齐多模型、长正文场景、合法管线数组与各页空态响应。
- **结果**：Vitest **686 passed / 3 skipped**；Playwright **126 passed / 5 skipped**；tsc / Prettier / architecture_guard 全绿。Rust 源码未改，未重复执行 Rust 全量测试。
- **未关闭**：原生安装包的窗口缩放、滚动与幕前打开仍需使用 CI 产物在 macOS/Windows 复测。

### v0.84.2 变更说明

- **V155 匹配扩展（Rust）**：收后叙事专名 + 人称过滤；本机模拟碎片窗口命中 9→19；Rust **2010 / 15**；vitest **684 / 3**；playwright **97 / 5**；fmt/clippy/guard 全绿。
- **未关闭**：仍有碎片未命中数值线程（保持无窗口，不伪造）；卷号无法映射场景序号；安装包 UI 交互复测。

### v0.84.1 变更说明

- **弹窗壳收尾 + 伏笔窗口（前端/Rust）**：StyleDnaModal/ExportDialog 迁共享 Modal；`plan_line_summaries` 支持卷号与 12 条；V155 碎片继承数值线程窗口。Rust **2010 / 15**（+2）；vitest **684 / 3**（+5）；playwright **97 / 5**；tsc/prettier/fmt/clippy/guard 全绿。
- **未关闭**：126 条碎片仅少数命中数值线程（其余保持无窗口，不伪造）；卷号无法映射场景序号；安装包 UI 交互复测。

### v0.84.0 变更说明

- **字体自托管（前端）**：Cinzel 400/600 本地 TTF + @font-face；playwright 97/5、vitest 679/3、tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：StyleDnaModal/ExportDialog 壳；安装包 UI 交互复测。

### v0.83.9 变更说明

- **Login 迁移（前端）**：LoginModal → Modal + 暗色化；vitest 679/3、playwright 97/5、tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：StyleDnaModal/ExportDialog 壳；安装包 UI 交互复测。

### v0.83.8 变更说明

- **启动修复（前端）**：移除字体外链阻塞 + loading 挂 React 挂载；playwright 97/5、vitest 679/3、tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：Cinzel 系统 serif 兜底；真机离线复测。

### v0.83.7 变更说明

- **设置控件完成**：UnifiedModelManager 控件迁移；13 面板标准控件全部共享组件；vitest 679/3、playwright 97/5、tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：StyleDnaModal/ExportDialog/Login 壳；安装包 UI 交互复测。

### v0.83.6 变更说明

- **GeneralSettings 控件（前端）**：9 控件迁共享组件；滑块/开关豁免；vitest 679/3、playwright 97/5、tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：UnifiedModelManager 等剩余面板仍作用域样式。

### v0.83.5 变更说明

- **设置控件（前端）**：AgentConfig/RouteSimulator/PromptsPanel 控件迁共享组件；vitest 679/3、playwright 97/5、tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：GeneralSettings/UnifiedModelManager 等大面板仍作用域样式。

### v0.83.4 变更说明

- **模型编辑控件（前端）**：13 控件迁 Input/Select/Textarea；vitest 679/3、playwright 97/5、tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：其余 12 设置面板仍作用域样式。

### v0.83.3 变更说明

- **弹窗壳迁移（前端）**：升级/角色编辑/模型编辑迁 Modal；vitest 679/3、playwright 97/5、tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：Settings Field 逐字段迁移；StyleDnaModal/ExportDialog/Login 保持原壳。

### v0.83.2 变更说明

- **清单摘要（Rust 2008 / 15，+1）**：F1–F6 埋/收摘要进 prompt；真机复验命中 3/8（4.7s）。前端基线不变。
- **未关闭**：跨卷计划无章号；最多 6 条。

### v0.83.1 变更说明

- **弹窗视口探针**：3 个 Modal @800×600 boundingBox + 内滚断言；playwright **97 / 5**（+3）；vitest 679/3。
- **未关闭**：Settings Field 逐字段迁移。

### v0.83.0 变更说明

- **弹窗统一（前端）**：6 个手写弹窗迁 Modal；vitest 679/3；playwright 94/5；tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：Settings Field 逐字段迁移；专用组件壳不动。

### v0.82.9 变更说明

- **弹窗迁移（前端）**：Dashboard/Stories 新建故事 + Stories 风格样例迁 Modal；vitest 679/3、playwright 94/5、tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：Characters/WorldBuilding/GenresTab 自绘弹窗；Settings Field 逐字段迁移。

### v0.82.8 变更说明

- **真机探针（Rust 2007 / 15 ignored，+2）**：导演场景目标（本机 Qwen3.8，target_scene=9）与伏笔实际使用（命中 3/7）；V154 回填 1/127。
- **CI**：v0.82.7 全绿（frontend/rust×3/e2e/tauri-build×3）。
- **未关闭**：126 条伏笔碎片无结构化窗口；安装包交互复测。

### v0.82.7 变更说明

- **补交遗漏文件**：ui 组件 10 个 + 单测 5 个 + V154 迁移；本地 tsc / vitest 679 / 3 / playwright 94 / 5 / Rust 2007 / 13 / fmt 全绿。
- **未关闭**：确认本次 tag CI 全平台构建转绿。

### v0.82.6 变更说明

- **V154 迁移（Rust 2007 / 13，+1）**：伏笔文本计划回填结构化窗口（阿拉伯/中文/多条取最早/幂等）；前端基线不变。
- **未关闭**：迁移仅启动跑一次；后续新增伏笔靠文本兜底；真机复测。

### v0.82.5 变更说明

- **伏笔文本计划解析（Rust 2006 / 13，+1）**：中文数字章号；多条计划优先逾期。前端基线不变。
- **未关闭**：跨行拆字不解析；真机复测。

### v0.82.4 变更说明

- **伏笔文本计划（Rust 2005 / 13，+1）**：解析「收/回收：第N章」进窗口提示（逾期/临期/远期）；仅阿拉伯数字。
- **未关闭**：中文数字不解析；清单多条计划取第一条；真机复测。

### v0.82.3 变更说明

- **导演场景快照（Rust 2004 / 13，+1）**：CrewSnapshot scenes（最近 24 场）；导演 prompt Scenes 区块；审批卡 `场景N` 目标显示（AgencyStudio 断言）。
- **未关闭**：真机复测；快照只取最近 24 场。

### v0.82.2 变更说明

- **导演场景级修订（Rust 2003 / 13，+1）**：target_scene 集成测试（目标场景更新/非目标不变/gate 执行/prompt「指定场景」）；导演校验补 4 断言。前端基线不变。
- **未关闭**：导演快照无场景编号；真机复测。

### v0.82.1 变更说明

- **续写主路径限额（Rust 2002 / 13）**：WriteTimeBundle pending/overdue 3/1→8/2；前端基线不变。
- **未关闭**：结构化回收窗口样本全空；真机复测伏笔使用。

### v0.82.0 变更说明

- **伏笔续写接入（Rust 2002 / 13，+3）**：排序优先（逾期/临期/远期）、去重截断、配额 8、预算前置与 900 上限、硬指令；`cargo check` / nightly fmt 全绿。
- **前端基线**：vitest 679 / 3、playwright 94 / 5（未改前端）。
- **未关闭**：结构化回收窗口样本全空；真机复测伏笔实际使用。

### v0.81.6 变更说明

- **P3.1（Rust 1999 / 13 不变）**：设置控件作用域样式 + 页面级 ErrorBoundary；vitest **679 / 3**；playwright **94 / 5**（46 视口用例）；tsc/prettier/guard 全绿。
- **未关闭**：自定义向导弹窗；真机复测设置外观。

### v0.81.5 变更说明

- **收尾（Rust 1999 / 13 不变）**：8 处手写弹窗补限高内滚；Card 圆角契约。vitest **679 / 3**；playwright **94 / 5**（46 视口用例）；tsc / prettier / guard 全绿。
- **未关闭**：Settings Field/Input 逐面板迁移；真机复测弹窗滚动。

### v0.81.4 变更说明

- **P3（Rust 1999 / 13 不变）**：confirmDialog 单测 +2（回退 window.confirm / Portal 确认与取消）；视口探针扩到 23 视图 ×2 档 = 46 用例（窄态折叠组程序化展开）。vitest **679 / 3**；playwright **94 / 5**；tsc / prettier 全绿。
- **未关闭**：设置面板 Field/Input 逐面板迁移。

### v0.81.3 变更说明

- **P2（Rust 1999 / 13 不变）**：视口探针扩到全导航 21 页 × 800×600/1400×900 = 42 用例（含运维/分析折叠组展开）；语料/日志 e2e 断言同步页头文案。vitest **677 / 3**；playwright **80 / 5**；tsc / prettier 全绿。
- **未关闭**：P3 逐面板遍历截图。

### v0.81.2 变更说明

- **核心六页改造（Rust 1999 / 13 不变）**：新增 `backstage-viewport-acceptance.spec.ts` 12 用例（6 页 × 800×600/1400×900，断言无横向溢出+截图留档）；角色页 3 处既有 e2e 断言同步页头文案。vitest **677 / 3**；playwright **60 / 5**；tsc / prettier 全绿。
- **未关闭**：P2/P3 页面改造沿用该探针逐页扩展。

### v0.81.1 变更说明

- **导航重组（Rust 1999 / 13 不变）**：Sidebar IA 契约测试按创作5/资产7/运维5/分析5/系统1 重写（+1）；日志页 e2e 分组入口改「运维」。vitest **677 / 3**；playwright **48 / 5**；tsc / prettier 全绿。
- **未关闭**：P1-2 核心页改造需逐页 800×600/1400×900 截图验收。

### v0.81.0 变更说明

- **幕后 UI 重设计 P0（Rust 1999 / 13 不变）**：新组件单测 +19（Modal 4、ConfirmDialog 3、Field/controls 3、Table 4、Skeleton/EmptyState 2、Button 别名与 token 回归 3）；vitest **676 / 3**；playwright **48 / 5** 基线不变；tsc / prettier 全绿。
- **未关闭**：P1–P3 页面改造期间每页需 800×600/1400×900 截图验收；文案删除需 PR 内附录 B 核对表。

### v0.80.8 变更说明

- **幕后窗口关闭白屏修复（Rust 1999 / 13 不变）**：`backstage` CloseRequested 补 `api.prevent_close()`，保留 WebView 不再销毁；`show_backstage` 重建窗口改用 tauri.conf.json 配置。行为修复无新增用例；`cargo check` / nightly fmt 全绿；前端基线 vitest 657 / 3、playwright 48 / 5 不变。
- **未关闭**：原生窗口关闭/重开需安装包真机复测（自动化无法覆盖 WebView2 生命周期）。

### v0.80.7 变更说明

- **章节改名（前端 only，Rust 1999 / 13 不变）**：vitest **657 passed / 3 skipped**（+4：中文数字标题展示 1、下拉就地改名 2、大标题铅笔入口 1）；playwright **48 passed / 5 skipped**（+1：章节下拉就地改名 E2E）；tsc / prettier / guard 全绿。
- **未关闭**：自动取名/自动分章仍把中文数字标题视为占位；真机安装包需重启后复测。

### v0.80.6 变更说明

- **导演修订既有章（Rust 1999 passed / 13 ignored，+1）**：target_chapter 修订既有章且 gate 装配 1；校验用例补 3 断言（lead_writer 合法、非 lead_writer 拒绝、章号≥1）。
- **前端/E2E**：tsc / prettier 全绿；vitest 653 / 3；playwright 47 / 5。
- **未关闭**：target_chapter 仅章级；修订后不重新 ingest KG；真机复测需重启安装包；人类 A/B。

### v0.80.5 变更说明

- **导演派发 LeadWriter（Rust 1998 passed / 13 ignored，+2）**：导演指令注入批量 writer prompt 且 gate 装配 1；调度器原子章号（既有第3章 → 新第4章）+ gate 装配 1。
- **前端/E2E**：tsc / prettier 全绿；vitest 653 / 3；playwright 47 / 5。
- **未关闭**：导演派发尚无显式目标章参数字段，lead_writer 派发按「下一章」处理（v0.80.6 已闭环）；真机复测需重启安装包；人类 A/B。

### v0.80.4 变更说明

- **多代理日志修复（Rust 1996 passed / 13 ignored，+5）**：网关 tool_calls 空正文 1；调度器熔断状态 1；ingest Companion/浮点 1；age 浮点/空串 1；对话派发 LeadWriter salvage 1。
- **前端/E2E**：tsc / prettier 全绿；vitest 653 / 3；playwright 47 / 5。
- **未关闭**：导演派发的 LeadWriter 仍只写黑板草稿，未自动装配进故事正文（v0.80.5 已闭环）；真机复测需重启安装包；人类 A/B。

### v0.80.3 变更说明

- **LLM 章契约（Rust 1991 passed / 13 ignored）**：`generate_chapter_contract_llm` + chapter_contract 提示词；批量 writer 接入，确定性契约兜底；测试环境不额外调用。
- **前端**：tsc/prettier 全绿；vitest 653 / 3；playwright 47 / 5。
- **未关闭**：人类 A/B、设置页灰度、真机样章、LLM 契约质量复测。

### v0.80.2 变更说明

- **复合姓/候选池（Rust 1991 passed / 13 ignored，+3）**：复姓账本 1 项；候选池 2 项；称呼 IPC 编译通过。
- **前端**：`CharacterEditModal` 称呼规则字段；tsc / prettier 全绿；vitest 653 / 3；playwright 47 / 5。
- **未关闭**：LLM 章契约；称呼 UI 仅一条规则；候选池小样本；人类 A/B。

### v0.80.1 变更说明

- **SceneOutcome / NameLedger（Rust 1988 passed / 13 ignored，+4）**：`scene_outcomes` upsert/roundtrip 2 项；`character_names` upsert/roundtrip 2 项；V152/V153 迁移幂等。
- **前端/E2E**：vitest 653 / 3；playwright 47 / 5；tsc/prettier 全绿。
- **未关闭**：LLM 章契约、称呼规则仍默认全名、候选池/作者编辑 UI、人类 A/B。

### v0.80.0 变更说明

- **章契约（Rust 1984 passed / 13 ignored，+3）**：`ChapterContract` 1–3 场投影；单场不伪造多幕；章契约简报渲染。
- **前端/E2E**：vitest 653 / 3；playwright **47 / 5**（新增 `frontstage-story-switch.spec.ts`：幕前收到 story-selected 后切到乙故事且不残留甲正文）；tsc/prettier 全绿。
- **legacy 资产**：`render_continue_assets` 稳定区新增 methodology / narrative_quartet；回滚开关 `STORYMOSS_NARRATIVE_CONTRACT` / `STORYMOSS_NAMING`。
- **未关闭**：LLM 章契约、完整 NameLedger/称呼图、SceneOutcome 落库、人类 A/B。

### v0.79.0 变更说明

- **叙事契约 P0（Rust 1981 passed / 13 ignored，+28）**：`SceneContract`/`StateDelta`/`EmotionChain` 类型与校验；确定性场契约编译（通用 next_node 回退到章纲/ChangeDelta，不产通用句）；场简报渲染；契约核对（具名阻力缺席/正文过短/契约无效）；gate 签名接契约；姓名校验 4 项；active story 4 项。
- **前端（vitest 653 passed / 3 skipped，+6）**：`story-selected` 的 `seq/origin` 契约 2 项；生成中幕后选中另一部小说的切换集成 1 项；契约/情感/姓名相关组件与 prompt 快照扩展。
- **E2E（playwright 46 passed / 5 skipped）**：切换/契约相关用例扩展，既有编辑/创世/导航/性能用例全绿。
- **静态门禁**：`npx tsc --noEmit`、`cargo clippy --lib`、`cargo +nightly-2026-10-05 fmt -- --check`、`npm run format:check`、`python3 scripts/architecture_guard.py` 全绿。
- **未关闭**：章契约 LLM 生成/1–3 场投影、完整 NameLedger/称呼图与 DB 落库、legacy 资产映射、人类 A/B、双窗口多故事切换 E2E。

### v0.78.0 变更说明

- **视觉多模态（Rust 1953 passed / 13 ignored）**：`OpenAiAdapter::build_messages` 图片输入契约（text + image_url 数组、纯文本仍为字符串）；真机视觉探针 `real_machine_probe_vision_image_input` 实跑通过（deepseek-v4.1-flash 3.9s 描述 logo.png）。
- **语料视觉提炼**：`CorpusService::distill`/`promote` 优先视觉 profile，失败回退摘要/标签；文本路径回归通过。
- **前端/E2E**：无改动；vitest 647 / 3；playwright 45 / 5。
- **未关闭**：视觉仅 OpenAI 兼容 provider；图片提炼质量依赖模型视觉能力。

### v0.77.1 变更说明

- **资产引导租约 + 图片语料（Rust 1952 passed / 12 ignored，+2）**：
  ①图片尺寸解析测试（PNG 800×600 / GIF 320×240）；②图片摘要不再只有标题（含 MIME/尺寸/文件/请作者补充描述）；③`ensure_assets` 租约由 LeaseManager 覆盖（与既有租约测试同源）；④全量续写/批量/情感回路回归通过。
- **前端/E2E**：无新增页面；vitest 647 / 3；playwright 45 / 5。
- **未关闭**：未接入视觉模型/OCR，图片像素仍不可读；作者需填写摘要。

### v0.77.0 变更说明

- **多 write 并行（Rust 1950 passed / 12 ignored，+4 测试、+2 ignored 真机探针）**：
  ①V151 索引测试：同 story 第二个 write run 允许、review run 仍冲突；②`allocate_chapter_numbers` 在既有第 5 章后分配 6/7、8、9/10，验证互不重叠；③固定语料：`corpus::pinned_context_block` 只含 pinned、无 pinned 返回 None；writer prompt 注入断言；④批量情感回归仍通过。
- **真机探针（`#[ignore]`）**：导演规划、语料提炼；本机实跑通过（5.1s / 66.1s），不作为 CI 门禁。
- **前端/E2E**：Corpus 固定 tooltip 文案更新；vitest 647 / 3；playwright 45 / 5。
- **未关闭**：并行 write 的 ensure_assets 仍可能重复生成资产；固定语料仅文本摘要；探针样本单一。

### v0.76.0 变更说明

- **批量续写情感弧（Rust 1946 passed / 10 ignored，+11）**：
  ①章弧 1/2/3 幕、无契约 None、峰值预算、上一章 plan 作为起点；②短/长文按幕切分；③批量提示词 ≤900 字、修订块 ≤600 字；④`persist_chapter_plan` 写 N 行 `scene_emotion_beats` + `source=batch` 状态 + 张力累积；⑤`run_chapter_emotion_probes` 多幕聚合；⑥批量 writer task 注入情感块并落库幕；⑦`build_revision_task_with_emotion` 保留本章弧。
- **前端/E2E 无改动**：vitest 647 / 3；playwright 45 / 5；mock 无需新增命令。
- **未关闭**：人类 A/B 与真实模型端到端批量情感目标达成率待复测；批量探针仍 advisory。

### v0.75.0 变更说明

- **情感回路（Rust 1935 passed / 10 ignored，+45）**：
  ①`emotion_circuit` 领域单测：12 维向量归一化/距离/词典提取、OCC 评估→情绪→行动倾向、载体稀疏（≤3 且含动作/选择）、压力场选拍/峰值预算/逾期债务、调制块长度与因果链、确定性探针（机器腔/人类克制的误报边界）、读者面板中位数/未获信服覆盖、题材契约建议、白盒 noop 拒绝；②V150 仓储：契约/状态/张力/情感链/探针日志 round-trip，关系播种张力只播一次，`persist_after_beat` 写场景链+状态+张力累积；③节拍卡：情感块位于节拍卡之后、指令之前，无情感时不出现；④`continue_assets`：有张力/弧光时 L1 卡补最小情感，无情感资产时保持旧行为；⑤`graders`：规则分加入情感维度且无计划节拍时中性 0.5。
- **前端（vitest 647 passed / 3 skipped，+1）**：AgencyStudio「情感」页签显示契约/张力/债务并可运行读者面板。
- **E2E 无改动**：playwright 45 / 5；mock 补 5 个情感回路命令。
- **未关闭**：人类 A/B 尚未跑；读者面板只做代理指标；批量续写 `write_chapter` 未接；真实模型情感目标达成率待复测。

### v0.74.3 变更说明

- **稳定前缀与超时校准（Rust 1890 passed / 10 ignored，+5）**：
  ①`render_continue_assets` 稳定区顺序与缓存契约——改变 next_node/地点/在场角色时 `【下一节点】` 之前逐字节相同；②`condense_story_outline_stable` 不注入下一节点；③`condense_world_setting_stable` 不按本拍重排规则；④`large_prompt_limits` 按 2,500 tok/s 冷预填充触发（1 万仅警示、40 万 → 190s/310s、100 万 → 430s/550s），只放大不缩小。
- **前端（vitest 646 passed / 3 skipped，数量不变）**：徽章 aria-label 改为「冷缓存首字可能较慢」，title 断言包含「预填充约 5 秒」。
- **E2E 无改动**：playwright 45 / 5。
- **未关闭**：安装包仍为旧版本；真实 Ds10 首字节与缓存命中率需安装后复测。

### v0.74.2 变更说明

- **大提示词与前缀缓存（Rust 1885 passed / 10 ignored，+6）**：
  ①`large_prompt_limits` 阈值 10k、只放大不缩小、首字节 cap=0 不反向收紧；②`render_writer_user_prompt_with_technique` 稳定 bundle 早于节拍卡/指令/摘要/末句锚点；③`chunk_text` 短文档不切、连续分段、超 8 段均匀抽样保留首尾、窗口不为空。
- **前端（vitest 646 passed / 3 skipped，+2）**：`FrontstageBottomBar` 大提示词徽章显示（12.3k）与阈值以下不显示。
- **E2E 无改动**：playwright 45 / 5。
- **未关闭**：安装包仍为旧版本；真实 Ds10 首字节需安装后复测；Ds10/本地 MLX 端点仍需用户在设置中处理。

### v0.74.1 变更说明

- **日志驱动修复（Rust 1879 passed / 10 ignored，+5）**：
  ①`TaskScheduler` Director 作为子 agent 被拒绝；②`DirectorPlanner::validate_action` 拒绝缺 target_id 的 retry/cancel 与缺 run_id 的 cancel_run/resume/materialize/recheck；③`drop_empty_content_demoted` 剔除空正文冷却候选；④`canonical_capability_id` 归一化 agent_writer/agent_inspector/skill_* 旧 id；⑤`asset_bridge` 角色别名解析（`陈砚 -> 小满` 不再跳过）。
- **前端/E2E 无改动**：vitest 644 / 3；playwright 45 / 5。
- **未关闭**：安装包仍为 v0.74.0，需安装 v0.74.1 后复测日志；Ds10/本地 MLX 端点仍需用户在设置中处理。

### v0.74.0 变更说明

- **语料 / 导演 / 任务底座（Rust 1874 passed / 10 ignored，+12）**：
  ①V149 迁移——lane 回填、V109 索引原子替换、新表/索引幂等；②`AgencyRun.lane` 与 per-lane 唯一索引（write/review 并存、同 lane 冲突）；③任务注册表状态机/心跳/stale 回收；④租约 acquire/冲突/过期/回收；⑤Reporter 心跳与结束 await；⑥TaskScheduler 异步派发、依赖等待、取消登记；⑦导演计划解析/确认策略；⑧corpus 仓储 CRUD/link/文件路径；⑨corpus_search/corpus_read 工具；⑩IPC 契约（corpus/director/chat/crew 命令注册、V149 文件存在）。
- **前端（vitest 644 passed / 3 skipped，+14）**：语料页列表/详情/AI 提炼/交给导演 3 条；AgencyStudio 11 条（四角色、黑板、时间线、run 选择、错误提示、业务键去重、观察、资产跳转、发送消息、审批确认）。
- **E2E（playwright 45 passed / 5 skipped，+2）**：语料页加载/选中/AI 提炼；代理工作室剧组/对话/现场 + `agency_chat_send`。
- **未关闭**：真实模型端到端（导演规划、语料提炼/转资产）未跑真机探针；多 write 并行与 pinned 语料进续写上下文属 P1。

### v0.73.14 变更说明

- **角色身份去重（Rust +6，1844 passed / 10 ignored）**：
  ①`V148__dedupe_character_entities` 迁移用例——同名重复角色保留与 `characters`
  同 id 的行，属性缺口补齐，关系/`memory_items`/场景提及改线，幂等；
  ②`character_identity::rename_rewrites_scene_tokens_and_keeps_old_name_resolvable`——
  改名同步场景 token，旧名登记别称后仍解析回本人；③`CharacterRepository::update`
  在 kg/legacy id 不一致时按旧名回退改名；④`get_by_story` 同名不重复、仅 legacy 行保留；
  ⑤`link_entities` 别称命中复用原实体 id 与规范名；⑥实体属性合并时空值不覆盖已有值。
- **前端（vitest +5，639 passed / 3 skipped）**：`StyleDnaModal` 五条——单一风格先选中
  再点确定才落库、关闭不落库、弹窗限高且操作区可见、混合页签固定按钮并可保存、
  已有混合配置异步加载后回填到面板。
- **真机未复测**：迁移在用户下一次启动时执行；建议升级后先打开「资料」页确认重复角色卡合并。

### v0.73.13 变更说明

- **补回 `get_canonical_state`（Rust +4，1838 passed / 10 ignored）**：
  ①`tests/ipc_registry_contract_test.rs` 两条源码契约——`handlers.rs` 必须真的注册
  `canonical_state::commands::get_canonical_state`，且「Canonical state」段落不能只剩注释
  （防 2026-06 的 refactor 回滚事故重演）；②`canonical_state::tests` 两条功能用例——载荷形状
  （`narrative_phase` / `story_context.overdue_payoffs`，前端只读这两个字段）与未知故事报错。
- **前端（vitest +7，634 passed / 3 skipped）**：`useExecutionState.test.tsx` 三条（取数映射、
  未收录阶段降级 Setup、命令失败静默降级不卡加载态）；`services/api/__tests__/core.test.ts`
  四条（字符串/`Error`/结构化错误进日志行、超长截断）。
- **守卫**：`verify-ipc-manifest.py` 移除 `get_canonical_state` 白名单，并跳过
  `__tests__`/`*.test|spec.*`（测试里的假命令名不是运行时契约）。
- **未改动**：playwright 43 passed / 5 skipped。

### v0.73.12 变更说明

- **文思活跃火焰动画（vitest +2，627 passed / 3 skipped）**：
  ①活跃态渲染 `.wensi-flame`、被动态不渲染；②CSS 含 `wensi-flame-flicker` 关键帧与
  `prefers-reduced-motion` 下的 `animation: none` 契约。
- **实现**：`FrontstageHeader` 活跃分支给 Flame 加 `wensi-flame` 类；`frontstage.css` 增加
  缩放/旋转/暖光动画，被动与关闭态保持静态。
- **未改动**：playwright 43 passed / 5 skipped；Rust 1834 passed / 10 ignored。

### v0.73.11 变更说明

- **手法落库竞态修复（1834 passed / 10 ignored）**：`record_beat_technique_log` 从 fire-and-forget
  `spawn_blocking` 改为 `async fn` + await；`test_continue_logs_beat_technique_and_replays_author_verdict`
  连续 5 次通过（此前在 CI Ubuntu 偶发读到空表）。
- **未改动**：前端零改动；vitest 625 / playwright 43 passed / 5 skipped。

### v0.73.10 变更说明

- **空正文冷却阈值 2 → 1（无新增用例，1834 passed / 10 ignored）**：
  `empty_content_demotes_after_first_failure_and_clears_on_real_success`——单次真实调用空正文即降权；
  探测成功不清零、真实非空生成才清零的语义不变。原因：空正文模型单次调用可达 155 秒，等 2 次会吃掉 310 秒。（v0.74.3 更正：这不代表模型已死；Ds10 是冷预填充算力上限。）
- **未改动**：前端零改动；vitest 625 / playwright 43 passed / 5 skipped。

### v0.73.9 变更说明

- **故事切换同步（playwright +1，43 passed / 5 skipped）**：
  `故事卡片点击同步选中到幕前`——点击故事卡片后断言 `__calls` 中出现
  `notify_frontstage_story_selected` 且 `story_id` 正确。
- **实现**：新增 `notify_frontstage_story_selected` 命令（只广播 `storySelected`，不显示/聚焦幕前）；
  故事卡片、Stories/Sidebar 的「开幕前」、全局 `FrontstageLauncher` 均携带 `currentStory`；
  幕前生成中收到切换请求改为 toast 提示。
- **未改动**：Rust 1834 passed / 10 ignored；vitest 625 passed / 3 skipped。

### v0.73.8 变更说明

- **续写空正文跨档兜底（+1 回归，1834 passed / 10 ignored）**：
  `test_continue_writer_falls_back_to_background_role_on_empty`——主创档两次返回「短」后，
  后台档兜底产出正文并完成装配；同时更新 `test_continue_prose_fallback_failure_does_not_enter_tool_loop`
  的调用次数断言（大纲 + 主创 + 同模型重试 + 后台/工具档各一次 = 5，仍不得进入 write_chapter tool_loop）。
- **实现**：`write_beat_once` 未达 200 字符时按 EditorAuditor → Producer 各兜底一次（时间不足跳过），
  最终错误文案提示检查创作模型是否只输出思考。
- **未改动**：前端零改动；vitest 625 / playwright 42 passed / 5 skipped。

### v0.73.7 变更说明

- **空正文冷却（+3 测试，1833 passed / 10 ignored）**：`empty_content_demotes_after_two_failures_and_clears_on_real_success`
  / `empty_content_failure_does_not_affect_other_models` / `clear_demotion_also_resets_empty_content_streak`。
- **默认模型删除与上下文目录**：`test_remove_default_llm_profile_promotes_next_and_clears_roles`（替换旧的
  「默认模型不可删」断言）、`catalog_context_length_recognizes_common_models`、`context_from_model_entry_recognizes_common_fields`。
- **上下文自动探测**：`detect_model_context` 命令（OpenAI 兼容 /models → Ollama /api/show → 内置目录），
  模型弹窗「上下文长度 + 自动检测」，留空保存自动探测。
- **日志时间**：日志页与诊断卡片改为本地时间。
- **未改动**：vitest 625 / playwright 42 passed / 5 skipped。

### v0.73.6 变更说明

- **超时语义拆分（+1 回归，1828 passed / 10 ignored）**：
  `response_headers_timeout_uses_dedicated_marker`——本地起一个只接受连接、不回任何响应字节的
  TCP 服务，`send_with_response_timeout` 必须在超时后返回 `LLM_RESPONSE_HEADERS_TIMEOUT` 标记
  （服务层映射为 `LLM_RESPONSE_TIMEOUT`），而不是误判为连接超时。
- **实现**：TCP 建连仍走 `connect_timeout`；响应头等待改用首字节超时（默认 180s）；
  后端连接超时默认 15→60；`is_retriable_error` / 错误码覆盖新类型。
- **未改动**：前端零改动；vitest 625 / playwright 42 passed / 5 skipped。

### v0.73.5 变更说明

- **幕前启动器不再遮挡页头按钮（playwright +1，42 passed / 5 skipped）**：
  `日志页右上「复制」按钮不被幕前悬浮启动器遮挡`——1680px 视口进入日志页，对「复制」执行
  `click({ trial: true })`，若被悬浮层拦截会直接失败（旧 `top-4 right-4` 位置下已用该用例复现红）。
- **实现**：`FrontstageLauncher` 定位改为 `bottom-6 right-6`，为页头操作与右上角 toast 让位。
- **未改动**：Rust 1827 passed / 10 ignored；vitest 625 passed / 3 skipped。

### v0.73.4 变更说明

- **CI e2e 任务固定 runner（无应用代码变更）**：`ubuntu-latest` 于 2026-10-26 指向 Ubuntu 26.04，
  当前 Playwright 不支持 `ubuntu26.04-x64`，`e2e-check` 在未改前端代码的提交上误红；
  `.github/workflows/build.yml` 的 e2e 任务改为 `runs-on: ubuntu-24.04`。
- **测试基线不变**：Rust 1827 passed / 10 ignored；vitest 625 passed / 3 skipped；playwright 41 passed / 5 skipped。

### v0.73.3 变更说明

- **创世管理 Agent 熔断韧性（+2 回归，1827 passed / 10 ignored）**：
  ①`test_genesis_salvages_producer_assets_on_max_turns`——producer 耗尽 16 轮后，已写黑板的世界观资产
  被 materialize 落库，首章继续产出（原用例断言「MaxTurns 必须致命」，按新契约改为 salvage 成功断言）；
  ②`test_genesis_recovers_with_producer_direct_fallback`——producer 连续 3 次解析失败且黑板无资产时，
  单调用 JSON 回退产出 2 张角色卡并落库，创世继续。
- **新增实现**：`producer_direct_fallback`（单调用、复用 `agency_producer_system`）；前端零改动。
- **未改动**：vitest 625 passed / 3 skipped；playwright 41 passed / 5 skipped。

### v0.73.2 变更说明

- **CI 格式检查固定 rustfmt 版本（无应用代码变更）**：nightly rustfmt 于 2026-10-25 起改变中文注释
  换行，Windows `rust-check` 在未改 `.rs` 的提交上误报格式失败。CI 与 pre-commit 固定
  `nightly-2026-10-05`；本地用 `cargo +nightly-2026-10-05 fmt -- --check` 验证。
- **测试基线不变**：Rust 1826 passed / 10 ignored；vitest 625 passed / 3 skipped；playwright 41 passed / 5 skipped。

### v0.73.1 变更说明

- **设置页入口迁移回归（playwright +2，41 passed / 5 skipped）**：
  ①「超时设置可从模型页签直达」——设置 → 模型 → 超时，断言面板与两项输入标签可见，且无 pageerror；
  ②「写作页签在 list_workflows 返回 null 时不崩溃」——e2e mock 对未实现命令返回 null，覆盖
  `WorkflowSettings` 新增的 `Array.isArray` 防御，断言写作策略可见且无「应用出错」。
- **设计**：超时面板由 `GeneralSettings sections={['timeouts']}` 渲染，`writing` 区段不再包含它；
  模型页签子导航为 管理 / 路由模拟 / 健康 / 超时。
- **未改动**：Rust 侧零改动，`cargo test --lib` 1826 passed / 10 ignored 基线不变；vitest 625 passed / 3 skipped。

### v0.73.0 变更说明

- **后台 LLM 链条效率改造（1826 passed / 10 ignored，+10 用例）**：
  ①`ingest_second_call_with_same_text_skips_llm_entirely`——计数桩端到端证明「同内容第二次 ingest = 0 次
  LLM、改文后计数上升」（依赖新增窄接口 `IngestLlm`，测试无需 Tauri 运行时）；
  ②`ingest_cache_round_trip_guards_and_dedupe` / `ingest_text_hash_is_stable_and_change_sensitive`
  （缓存作用域、空白归一、同签名去重、清缓存；进程级缓存用例以 `CACHE_TEST_LOCK` 串行防互相清空）；
  ③`commit_digest_*` 六例：合并输出解析（含思考链/围栏剥离）、坏形态拒绝与分数钳位、提示词资产契约
  （`chapter_commit_digest_carries_both_output_contracts`）、连续失败熔断门；
  ④`refresh_dedupes_identical_scan_within_ttl_but_not_after_invalidate`（扫描去重 + `revive` 失效后能重标）。
- **未改动**：前端与官网代码零改动；Laya 决策引擎经评估后全线不采用（盘点文档归档）。

### v0.72.3 变更说明

- **真机探针工具链修正（+1 ignored，1816 passed / 10 ignored）**：
  ①`ProbeLlm` 三档路由（`CreativeWriting`→创作 / `WorldBuilding|Analysis`→工具 /
  `Proofreading|Editing`→编辑）——旧版只认 `TaskType::Editing`，而编辑审计的角色任务类型是
  `Proofreading`，编辑调用实际全打到创作档（v0.72.2「发现 b」即此假象）；
  ②`build_adapter` 连接超时 10s→60s（对齐生产默认；10s 会把本地模型大提示词的非流式调用
  误判为连接超时）；③gate 记录读取加 10s 轮询（落库走 detach 的 `spawn_blocking`，
  立刻读库的「0 行」是时序假象）。
- **新探针** `real_machine_probe_role_model_viability`：对配置里每个档案直连跑
  「连通 / 章纲式产出 / 编辑裁决 JSON（直接调用生产 `editor_verdict_prose_fallback`）」三列矩阵，
  为「哪个模型当哪一档」提供证据；配 `STORYMOSS_PROBE_TOOL_MODEL` /
  `STORYMOSS_PROBE_EDITOR_MODEL` 可先试穿再落地。
- **E2E flake 修复**：`e2e/mock-tauri.ts` 补 `check_update`/`get_current_version`——
  `useUpdater(true)`（App.tsx）挂载 5s 后自动检查，mock 未实现时慢机/并行负载下
  「页面加载无 console 错误」类用例偶发红（症状：`Cannot read properties of null (reading 'has_update')`）。
- **换档后真机复测**（读真机配置）：章纲 1835 字（2544 字提示词含【本卷计划】注入）/ 卷纲 ✅ /
  质量门完整 8 维裁决 + `editor_gate_records` 落库 ✅ / 续写 1515 字 + 检索块 + 手法落库 ✅。
- **验证**：`cargo test --lib` 1816 passed / 10 ignored；clippy 0 error；
  tsc / vitest 625 passed / playwright 39 passed（5 skipped）/ fmt / prettier / guard 全绿。

### v0.72.2 变更说明

- **真机功能探针（+3 ignored，1816 passed / 9 ignored）**：`agency::real_machine_probes`——
  真机库/向量库副本 + 真机模型（写作档/编辑档按 `TaskType` 路由）：
  ①`real_machine_probe_continue_retrieval_technique_agreement`（检索块注入 + 手法落库 + 同步质量门）；
  ②`real_machine_probe_volume_plan_and_outline_injection`（卷纲生成 + 章纲 prompt 注入契约）；
  ③`real_machine_probe_outline_replan_preview`（候选识别 + 预览不落库）。
  跑法：`cargo test --lib real_machine_probe -- --ignored --nocapture`
  （可选 `STORYMOSS_DB` / `STORYMOSS_PROBE_MODEL` / `STORYMOSS_PROBE_CONFIG_DIR`）。
- `life_status::tests::real_machine_probe_resurrect_is_blocked` 加数据形态守卫（真机故事已重写为 3 章，
  第 10 章不存在时打印跳过而非误红）。
- 真机结论与四个发现（推理模型 content 空 / 编辑档不产出裁决 / 仪表盘窄屏竖排 / 图谱画布不渲染）：
  `docs/audits/2026-10-14-real-machine-probe-report.md`。
- 官网截图换真机实拍；landing 25 passed / tsc / prettier / build 全绿。

### v0.72.1 变更说明

- **无代码变更**：应用侧基线沿用 v0.72.0（`cargo test --lib` 1816 passed / 6 ignored；
  前端 625 passed / 3 skipped）。本版为专题文档与官网同步。
- **官网（landing）测试**：`cd landing && npm test` → vitest **25 passed / 7 files**（新增
  `LongformSection` 渲染用例）；`npx tsc --noEmit` / `npm run build` / `npx prettier --check` 全绿。
- **未关闭**：官网截图仍为 2026-07 旧版（幕前/幕后/知识图谱三张），需运行应用重新截取后替换
  `landing/public/screenshots/`。

### v0.72.0 变更说明

- **Rust +1 ignored（1816 passed / 6 ignored）**：人类语料校准探针（P2-7）——
  `cargo test --lib corpus_calibration -- --ignored --nocapture`（可选
  `STORYMOSS_VOICE_CORPUS` / `STORYMOSS_VOICE_OUT`）；`FLAT_RUN_LEN` 3→4 后
  `flat_rhythm_flags_uniform_sentence_run_but_not_varied_prose` 契约更新为「四句连串报、
  三句连串不报」；`machine_probe` 复跑机器腔 5 条命中不降、人类对照 0 误报。
- 前端未改动：tsc / vitest（625 passed / 3 skipped）沿用 v0.71.0 基线。
- **语义边界**：语料为明清白话，报告是下限参照；现代语域阈值改动需另行采样。

### v0.71.0 变更说明

- **Rust +3（1816 passed / 5 ignored）**：稳定性回归门 + 概念体检——`serial_stability_across_beats`
  （四拍串联：死亡落库 / 死亡重演被拦 / 物品归属被拦 / 知识越界被拦；违规稿不落库、合规稿落库、
  死亡状态仍在）、`logline_split_keeps_single_line_and_extracts_diagnostics`、
  `problem_logline_carries_three_checks`；守卫 2 项
  （`serial_harness_module_is_registered_and_cfg_test` /
  `serial_harness_keeps_cross_beat_probes_and_violation_markers`，跑法
  `cargo test --test serial_harness_guard`）。
- 前端未改动：tsc / vitest（625 passed / 3 skipped）沿用 v0.70.0 基线。
- **真机探针（手动，未跑）**：真机连续续写若出现「死人复活/物品归属/知识越界」应被拦下进
  质量债；**未跑通前不得宣称长篇稳定性已在真机达成**。

### v0.70.0 变更说明

- **Rust +6（1813 passed / 5 ignored）**：卷/弧中层计划（P1-3）——存取往返（同卷号原地更新且
  version 递增）、`volume_overview` 三态与卷内余量、注入块内容/卷外无块/无卷纲无块、宽松解析
  与校验、`test_chapter_outline_prompt_carries_volume_goal`（章纲 prompt 携带本卷计划与进度、
  卷外不注入）、合同树可见 VOLUME、`compass_scale_links_to_volume_plan`。跑法：
  `cargo test --lib volume`。
- **前端 +3（625 passed / 3 skipped）**：维护页「卷纲」页签（状态文案 / 卷卡片 / 补充要求 /
  生成命令参数）与合同页卷纲展示；tsc / playwright 39 passed / 5 skipped 全绿。
- **真机探针（手动，未跑）**：规划第一卷 → 续写时章纲 prompt 带卷目标 → 写到卷末出现
  「该规划下一卷」；**未跑通前不得宣称中观计划已在真机生效**。

### v0.69.0 变更说明

- **Rust +10（1807 passed / 5 ignored）**：手法回灌（P1-5）——id 稳定与标签一致、
  无数据回落基准轮换、优选已被接受并避开已被证明不佳、前移跳过近期用过、指定下标渲染有界、
  落库与最近取值、时间窗归因（窗口外/非 writer 归因失败）、重置清空、V147 幂等迁移、
  coordinator 端到端（`test_continue_logs_beat_technique_and_replays_author_verdict`：
  第一拍落库且 prompt 含该手法 → 造 5 次放弃 → 第二拍避开并落新手法 → 统计可见）。
  跑法：`cargo test --lib technique`。
- **前端 +1（623 passed / 3 skipped）**：学习中心「章法偏好」渲染（接受/放弃/样本不足）
  与「重置统计」命令；tsc / playwright 39 passed / 5 skipped 全绿。
- **真机探针（手动，未跑）**：真机连续续写若干拍 + Tab/Esc → 学习中心统计变化 → 下一拍
  手法是否避开被放弃者；**未跑通前不得宣称作者偏好已真正改善续写**。

### v0.68.1 变更说明

- **仅测试（CI 超时加固）**：`FrontstageApp.split-auto-switch.test.tsx` 增加
  `configure({ asyncUtilTimeout: 5000 })`（该文件链路含「重载章节列表 → 拉新章 → 取 scene」
  多段异步；Linux CI 上默认 1s 上界曾 0>0 失败），三处显式等待 5s → 10s（曾 5015ms 超时）。
  证据链：v0.67.0 同内容 tag 构建全绿 + 本机重复跑全绿 + v0.66.0（未改前端）同样红 → 纯时序抖动。
- 验证：vitest 622 passed / 3 skipped；该文件连续重复跑 3 次全绿；tsc / prettier ✅；
  未改 Rust（1797 passed / 5 ignored 基线）。

### v0.68.0 变更说明

- **Rust +5（1797 passed / 5 ignored）**：判官一致率（P1-4）——
  `quote_survival_three_states`（引用留存/改写/删除三态 + 短引用不可判）、
  `normalize_strips_markup_and_whitespace`、
  `compute_agreement_joins_records_and_final_text`（每章取最新 gate 记录、采纳计分、
  修改率对照、空数据不报错）、`short_evidence_and_missing_final_are_not_judgeable`、
  `v146_creates_editor_gate_records_idempotently`。跑法：`cargo test --lib editor_agreement`。
- **前端**：`AgencyEval.test.tsx` 增加「判官一致率」卡断言（总采纳率 / 可判条数 / 每章修改率）；
  vitest 622 passed / 3 skipped、tsc、playwright 39 passed / 5 skipped 全绿。
- **真机探针（手动，未跑）**：真机跑 ≥3 章后在「创作评估 → 判官一致率」人工核对 1 个样本
  （引用是否确被作者改动）；**未跑通前不得宣称判官质量已可量化到可信**。

### v0.67.0 变更说明

- **Rust +4（1792 passed / 5 ignored）**：章纲重规划（P0-2）——
  `mark_outline_stale_only_when_downstream_plans_exist`（无下游不标 / 有下游标 from=n+1 /
  MIN 取最早 / 中文标签）、`outline_kind_is_excluded_from_auto_recompute`（只有计划标记时
  自动重算不触发空转；物料标记照常触发）、`preview_and_apply_round_trip`（预览不落库 →
  应用一章保留标记并推进到下一章 → 全部完成清除；卡块保留）、
  `apply_skips_mismatched_scene_and_empty_plan`。跑法：`cargo test --lib outline_replan`。
- **前端 +2（622 passed / 3 skipped）**：`Maintenance.test.tsx`——「章纲待重规划：预览后勾选应用
  （默认不勾选 / 只提交勾选项 / skipped 章不可勾选）」与「忽略清掉标记」；
  `npx tsc --noEmit` / `playwright 39 passed / 5 skipped` 全绿。
- **真机探针（手动，未跑）**：编辑旧章 → 维护页出现「章纲待重规划」→ 预览/勾选应用 →
  标记推进或清除；**未跑通前不得宣称计划漂移已在真机闭环**。

### v0.66.0 变更说明

- **Rust +8（1788 passed / 5 ignored）**：续写检索门（P0-1）——
  `agency::retrieval` 7 单测（query 组装/截断/去重、块渲染排除当前章与未来章、条数/字数上限、
  同章去重、`【】`→`「」` 清洗与空结果 `None`、章号前缀剥离）；
  **召回探针** `retrieval_recall_probe_finds_distant_detail`（FakeVectorStore 埋「第 2 章
  玉佩交给苏会山」→ 写第 40 章召回到该细节；空库 / 无库 / 空查询三类降级为 `None`）；
  coordinator 集成 `test_continue_injects_retrieval_block_and_degrades_without_store`
  （`for_test_with_store` 断言检索块进入 writer prompt、当前章记录被排除；无向量库整块缺席）。
  跑法：`cargo test --lib retrieval`；CI 门禁 `cargo test --lib`（含 eval harness 三场景，
  无向量库自动跳过检索）。
- 前端未改动：`npx tsc --noEmit` / `npx vitest run`（620 passed / 3 skipped）/
  `npx playwright test`（39 passed / 5 skipped）沿用 v0.65.4 基线。
- **真机探针（手动，未跑）**：≥10 章的书，指令含远距离细节关键词 → 观察【前文相关原文（检索）】
  块命中与 token/延迟增量；**未跑通前不得宣称检索已改善续写质量**。

### v0.65.4 变更说明

- **用例隔离修复（仅测试）**：幕前 `useFrontstageStore` 为模块级单例，同文件上一个用例的
  正文会污染下一个用例（`captured.content` 断言在应用加载完成前通过，CI Linux 上表现为
  `Unable to find a label with the text of: 展开章节列表`）。`FrontstageApp.latest-chapter.test.tsx`
  的 `beforeEach` 增加 store 复位 + 首次交互等候选出。计数不变：620 passed / 3 skipped。

### v0.65.3 变更说明

- **前端 +11（620 passed / 3 skipped）**：幕前切章链路回归探针——`RichTextEditor 切章正文同步`
  3 用例（章 id 变化必须写新章正文 / 幽灵隐藏窗口内也写 / 同章后台同步仍让位于焦点守卫）；
  「懒加载过的章节再次点击应能重新打开」（修复前命中 `Already attempted lazy-load` 为红）；
  「分章切换：未随新章正文呈现的幽灵续文必须保留」（修复前被无条件清空为红）+ 保序契约
  「已随新章正文呈现时清空」；`isGhostDeliveredInContent` 5 用例（含真机分章形态文本样本）。
  本次未改 Rust（沿用 v0.65.2 基线 1780 passed / 5 ignored）；playwright 39 passed / 5 skipped。

### v0.65.2 变更说明

- **Rust +2（1780 passed / 5 ignored）**：`continue_beat_system_carries_human_voice_doctrine`
  （主续写 system 必须携带文笔基线）、`drama_beat_system_bans_unfilmable_interiority`
  （短剧 system 必须要求可拍性）；行数上界契约 19→24。

### v0.65.1 变更说明

- **Rust +1（1778 passed / 5 ignored）**：`test_v0650_human_voice_doctrine_in_prompts`
  ——六个写作/规划/审查提示词必须分别携带人类文笔基线要素。

### v0.65.0 变更说明

- **Rust +15（1778 passed / 5 ignored）**：human_voice 9 项（句长趋同判/不判、具身化独大 vs 平直命名、
  语气词缺失仅在有对话时、花式标签仅在于无「说/道」时、连词堆叠与双音节填充、抽象包装需聚集、
  文学文本零误报、手法轮换与注入块长度、审查块边界）；anti_ai 校准 3 项（平直命名不判缺陷、
  重复「说」不判缺陷而花式轮换判、句长离散度判法）；写作提示词注入契约 2 项（含四个写作/规划提示词的人类文笔准则契约）；prose_lint 校准改写 1 项。
- **设计验收探针**（ignored，手动跑）：`cargo test --lib human_voice::machine_probe -- --ignored --nocapture`
  ——机器腔样本命中 5 条、人类腔样本 0 误报；句长 SD 6.24 对 14.97、语气词 0 对 4、平直命名 0 对 2。
  设 `STORYMOSS_DB` 可对真机库副本附跑（本机库当前无章节正文，自动跳过）。

### v0.64.12 变更说明

- **Rust +5（1764 passed / 4 ignored）**：指纹语义（忽略标记/检测正文变化）、指纹未变不重算、
  章数上限保留标记续算、自动触发判定与并发去重、V145 幂等。
- **真机探针扩展**：二轮重算 `0 条重写 / N 条未变`、`should_auto_recompute(提交第12章)=Some(9)`。

### v0.64.11 变更说明

- **Rust +14（1759 passed / 4 ignored）**：摘要质量与段摘要报告（3）、物料失效与重算（4，
  含 V143）、关系归一（4，含 V144）、按证据撤回与支撑审计（3）。
- **前端 +2（609 passed / 3 skipped）**：物料重算页签（失效列表 + 一键重算 + 空态）。
- **真机探针扩展**：V144 回填全量校验、失去支撑关系审计、`mark_stale` → `recompute_from`
  端到端（无模型路径）。

### v0.64.10 变更说明

- **Rust +7（1745 passed / 4 ignored）**：冲突阶梯推进（相邻不同句）、卡块冲突行解析、
  四级指令互异、升级级缺代价判缺口、加压级不苛求代价、对峙原地复述（前文相似度）、
  `char_bigram_similarity`。
- **真机探针扩展**：真机第 10 章正文连编译两拍，断言阶梯推进且文本不同。

### v0.64.9 变更说明

- **Rust +7（1738 passed / 4 ignored）**：`is_generic_next_node`、卡块不落库/不采信、
  `chapter_plan_from_scene_outline`（卡块剥离 + 手写大纲保留）、`set_chapter_plan_prefix`、
  章纲保留（`scene_fields_from_facts`）、投影形态 2（真机 KG + 历史键值）、探针扩展
  （真机 commit 产物跑 state/index writer）。
- **改造既有 1**：`test_run_continue_append_keeps_scene_and_releases_run` —— Append 首拍
  多一次「新章补章纲」调用并落库，第二拍不再生成（断言 2 → 3 次调用 + 章纲前缀存在）。

### v0.64.8 变更说明

- **Rust +1**：`dead_names_expand_to_registered_aliases`（别称表命中的称号幻影行
  随死者一并排除，活人不连坐）→ 全量 1731 passed / 4 ignored。

### v0.64.7 变更说明

- **Rust +13**（1730 passed / 4 ignored）：`db::character_life`（单调标记 / 标记往返 / 章序回填 + KG 兜底 / 改判后可再次判死）、
  `story_system::life_status`（判定与单调 / 否定句豁免 / 标记与改判 / **真机验收探针 ignored**）、
  `V142` 4 项（回填章次 / 状态标记 / 幂等 / 不连坐）、接入契约 2 项
  （`persisted_dead_beats_local_window_for_cast_and_next_node`、
  `load_sync_marks_persisted_dead_character_in_card`）。
- **前端 +3（vitest）**：人物页「已死（第 N 章）」徽标、改回存活提交 `alive=true`、
  标记身故 `alive=false` 与取消确认不提交。
- **真机探针（手动）**：
  `STORYMOSS_DB=<真机库> cargo test --lib life_status::tests::real_machine_probe_resurrect_is_blocked -- --ignored --nocapture`
  ——复制库副本跑 V142 回填与续写准入，断言已死角色被排除出 cast 且角色卡带标记。

### v0.64.6 变更说明

- 新增 Rust 8 项：解析 3（称号形态解析 / 别称与幻影行并回 / 无依据不猜）、合并 1（关系与场景关联去重 + 正文名字 token 改写）、V141 迁移 2（合并命名形态重复行 / 不同人物不误并）、`same_person` 称号在前形态 1、ingest 入口探针 1（「苏世子 = 苏亦铁」抽到即并回，再次抽到不建行）。
- **经验**：身份归一要有**两层**——形态规则（确定性，管称号+名）与别称表（LLM 供给，管字/号/官称）；只做一层必漏。
- 全量基线：`cargo test --lib` 1717 passed / 3 ignored；`npx vitest run` 604 passed / 3 skipped；`cargo clippy` 0 error。

### v0.64.5 变更说明

- 新增 Rust 4 项（`story_system::commit_service::tests`）：同章两次 `init_commit` 复用同一行 + 不同章各占一行；重新提交回到 `pending` 且清空派生字段；挂载点刷新（带 scene 覆盖、缺省保留原值）；**端到端探针**——同章已有 commit 时跑完整 `auto_commit`（无 LLM 走启发式回退）必须成功、复用同一行且摘要重算（该项随 master 提交，下次打包生效）。
- **经验**：带 `UNIQUE` 约束的「一章一条」表，初始化必须走 UPSERT；只测「第一次」会漏掉重复提交路径（真机就是这么漏的）。
- 全量基线：`cargo test --lib` 1709 passed / 3 ignored；`npx vitest run` 604 passed / 3 skipped；`cargo clippy` 0 error。

### v0.64.4 变更说明

- 新增 Rust 1 项：`probe_timeout_still_attempts_last_candidate`（最后一个候选被探测超时仍要真打一次；后面还有候选时保持快速回退）。
- 本版含 v0.64.3 全部用例（前端 +10 / Rust +6），构建直接取 master。
- 全量基线：`cargo test --lib` 1705 passed / 3 ignored；`npx vitest run` 604 passed / 3 skipped；`cargo clippy` 0 error。

### v0.64.3 变更说明

- 新增前端 10 项（`format.test.ts`）：段首收尾符并回 8 项（真机形态 / 实体 / 整段仅引号 / 全角缩进 / 8 个方向性字符逐字 / ASCII 直引号不动 / 开向字符不并 / 无上一段不动）+ 真机句子切分与透传路径回归 2 项。
- 新增 Rust 6 项：`TextUtils::merge_leading_closing_punct_paragraphs` 基础 / 实体 / 方向性 3 项，V139 迁移 3 项（含「V128 结果重跑不动」）。
- **经验**：句读切分与段落组装是两段独立逻辑，切分把收尾符切给下一句时，组装会把它变成段首孤引号；覆盖测试必须同时钉住「文本级切分」与「HTML 级合并」两个层次。
- 全量基线：`cargo test --lib` 1704 passed / 3 ignored；`npx vitest run` 604 passed / 3 skipped；`cargo clippy` 0 error。

### v0.64.2 变更说明

- 新增 Rust 7 项：配偶推导不扩散（1）、关系不变量 4（血亲对上的夫妻行 / 单人 ≥3 配偶 / 继室双配偶不误伤 / 别名归一）、关系表路径（【角色情感关系】）去污（1）、落库覆盖保护（既有父子、同僚不被推导改写）（1）。
- 关系守卫相关用例都带**真机事故 fixture**：`WEDDING_TAIL`（「苏会山与曹元佩一并坐下」）与 `WEDDING_ASSASSINATION_TAIL`（「将苏会山、曹元佩夫妇罩住」），复用《帝国的烟火》现场文本，避免再造合成样本。
- 全量基线：`cargo test --lib` 1698 passed / 3 ignored；`npx vitest run` 594 passed / 3 skipped（前端无改动）；`cargo clippy` 0 error。

### v0.64.1 变更说明

- 无新增用例；加固 `FrontstageApp.split-auto-switch` 分章切换用例：三处 `waitFor` 显式 5s 上界（默认 1000ms 在 CI 高负载下超时，曾致 v0.64.0 首轮发布构建失败）。**经验**：涉及「重载列表 → 拉取 → 切换」多段异步链路的断言必须显式给上界。
- 基线不变：Rust 1691 passed / 3 ignored；vitest 594 passed / 3 skipped；landing 24 passed。

### v0.64.0 变更说明

- 新增 Rust 6 项：投影路由表契约（产物全覆盖 / 同步顺序与 writer 名一致 / 无孤儿 writer / 状态键含异步 / 产物空值判定 / 路由摘要 on/off）。
- 新增前端 4 项：`Maintenance` 页面（质量债结清 / 待确认确认与拒绝 / 文风偏好停用 / 成本聚合与盲区告警）。
- **验证清单新增 `cargo clippy`**：CI 使用不带 `-D warnings` 的 `cargo clippy`，但 deny 级 lint（如 redundant_comparisons）会直接阻塞发布（v0.63.0 即因此失败）。
- 全量基线：`cargo test --lib` 1691 passed / 3 ignored；`npx vitest run` 594 passed / 3 skipped。

### v0.63.0 变更说明

- 新增 Rust 14 项：质量债 4 项（幂等 upsert/升级/结清/建议窗口）+ 检查点与时间旅行 4 项（as-of 过滤/快照幂等/current_only 标注/知情流水端到端）+ 指南针 3 项（块格式提取/派生/空故事）+ 待确认队列 2 项 + 三把尺子组合契约 1 项（`tests/three_rulers_contract_test.rs`）。
- 前端无改动（vitest 590 / 3 skipped 不变）。
- 全量基线：`cargo test --lib` 1685 passed / 3 ignored。

### v0.62.0 变更说明

- 新增 Rust 18 项：`prose_lint` 8 项（各规则正反例 + 文学文本零误报 + 渲染边界）、`style_learning` 5 项（解析/门控/幂等 upsert/停用/块渲染）、`llm::cost` 4 项（聚合/阈值/盲区/未知故事）、伏笔窗口话术 1 项。
- 同步补齐两处测试内嵌 schema（foreshadowing_tracker 手写 DDL）以匹配 V137 新列。
- 全量基线：`cargo test --lib` 1671 passed / 3 ignored。

### v0.61.0 变更说明

- 新增 Rust 10 项：章节摘要解析/回退 4 项（`chapter_summary`）+ 分层金字塔 6 项（段数学/区间收集/幂等 upsert/全书纲要/纲要块/自适应窗口）。
- 前端无改动（vitest 590 / 3 skipped 不变）。
- 全量基线：`cargo test --lib` 1653 passed / 3 ignored。

### v0.60.0 变更说明

- 新增 Rust 15 项：`memory::continuity` 8 项（知识流落库/揭示状态单向推进/物品 upsert 与状态/泄密与归属纯函数/探针接线）+ `cascade_rewriter::impact_report` 6 项（帖主测试③下游影响/忽略与 stale 迁移/无处不在实体过滤/冲突解析容错/KG 实体名解析）+ `continue_assets` 连续性块渲染 1 项。
- 新增前端 5 项：`CascadeCenter` 页面（批次渲染与失效标记/去查看定位/忽略/触发改写/空态）。
- 全量基线：`cargo test --lib` 1643 passed / 3 ignored；`npx vitest run` 590 passed / 3 skipped。

### v0.59.4 变更说明

- 无行为变更（发布纪律与网站链路修复）。新增 CI 作业 `docs-guard`（tag 推送时校验 8 份必需文档）。
- 基线不变：`cargo test --lib` 1628 passed / 3 ignored；`npx vitest run` 585 passed / 3 skipped；landing 24 tests。

### v0.59.3 变更说明

- 新增：故事大纲来源保护 3 项（materialize 不覆盖手写 / 仍更新机器来源 / ingest 不追加手写）+ 仓库层来源标记 2 项。
- 删除：死模块 `memory/hybrid_search.rs`（无测试）。
- 全量基线：`cargo test --lib` 1628 passed / 3 ignored；`npx vitest run` 585 passed / 3 skipped。

### v0.59.2 变更说明

- 新增：`isEmptyEditorHtml` 空文档判定 3 项（前端）；`extract_and_sanitize_json` 尾随逗号换行 2 项（Rust）。
- 删除：4 个孤儿 hook 的 27 项测试（无生产消费者）。
- 门禁：`e2e-check` 提升为阻塞；Playwright 39 passed / 5 skipped（连续两轮）。
- 全量基线：`cargo test --lib` 1626 passed / 3 ignored；`npx vitest run` 585 passed / 3 skipped。

### v0.59.1 变更说明

- 无测试变更（整仓格式化修复，恢复 CI 格式门）。基线不变：`cargo test --lib` 1624 passed / 3 ignored；vitest 609 passed / 3 skipped。

### v0.59.0 变更说明

- 新增：迁移 checksum/集合水位线、索引与级联、后台取消传播、质检闭环、提示词资产、导出与 server 加固的回归。
- 新增：provider 故障注入测试（reasoning_content 空正文 / 围栏 JSON / 截断与空响应）。
- 新增：golden 续写 harness（`#[ignore]`，需真机模型；`STORYMOSS_GOLDEN_MODEL` + `STORYMOSS_GOLDEN_OUT` 产出指标 JSON）。
- E2E：新增 `e2e/frontstage-agency-append.spec.ts`（幕前续写落库 / 不重复 / 生成中重复提交）。
- 全量基线：`cargo test --lib` 1624 passed / 3 ignored（+41）；`npx vitest run` 609 passed / 3 skipped（+2）；Playwright 39 passed / 5 skipped。

### v0.58.0 变更说明

- 节拍卡改变项、续写原地踏步合同、编辑审计 impact/fix、复述近文探针、V131 story_format、幕后短剧选择器。
- 测试调整：Rust +11；vitest +1。
- 全量基线：`cargo test --lib` 1583 passed / 2 ignored（+11）；`npx vitest run` 607 passed / 3 skipped（+1）。

### v0.56.2 变更说明

- 悬挂闭合引号合并认全角缩进；空行/存量 HTML 孤段并回；后台审查顶栏 fail-open。
- 测试调整：Rust +1；vitest +4。
- 全量基线：`cargo test --lib` 1572 passed / 2 ignored（+1）；`npx vitest run` 606 passed / 3 skipped（+4）。

### v0.56.1 变更说明

- 拆人探针认独立称呼；死人目光探针。
- 测试调整：Rust +2。
- 全量基线：`cargo test --lib` 1571 passed / 2 ignored（+2）；`npx vitest run` 602 passed / 3 skipped（基线，本版无前端逻辑变更）。

### v0.56.0 变更说明

- 续写导演锁、拆身/亲缘探针、关系 upsert、`ensure_relationships`。
- 测试调整：Rust +20。
- 全量基线：`cargo test --lib` 1569 passed / 2 ignored（+20）；`npx vitest run` 602 passed / 3 skipped（基线，本版无前端逻辑变更）。

### v0.55.0 变更说明

- catalog 名+一行、`asset_read`、续写冻结、短操作合同。
- 测试调整：Rust +7。
- 全量基线：`cargo test --lib` 1549 passed / 2 ignored（+7）；`npx vitest run` 602 passed / 3 skipped。

### v0.54.0 变更说明

- Agency ToolLoop 原生 tools：`ToolSpec`/`ToolCall`、三适配器、`resolve_loop_action`、续写不带 tools。
- 测试调整：Rust +16。
- 全量基线：`cargo test --lib` 1542 passed / 2 ignored（+16）；`npx vitest run` 602 passed / 3 skipped。

### v0.53.6 变更说明

- 大婚礼成死亡检测、死人退出阵容、下一拍跳过已写行刺、探针拦重演。
- 测试调整：Rust +7。
- 全量基线：`cargo test --lib` 1526 passed / 2 ignored（+7）；`npx vitest run` 602 passed / 3 skipped。

### v0.53.5 变更说明

- 确认前不写库；确认稿按手改落库；幕前确认/取消/重写。
- 测试调整：Rust +2；vitest +5。
- 全量基线：`cargo test --lib` 1519 passed / 2 ignored（+2）；`npx vitest run` 602 passed / 3 skipped（+5）。

### v0.53.4 变更说明

- 「写后续的故事大纲，同时生成后续的场景大纲」形状检测 + 后置纠正不进 Append。
- 测试调整：Rust +2。
- 全量基线：`cargo test --lib` 1517 passed / 2 ignored（+2）。

### v0.53.3 变更说明

- 落库摘要含大纲正文；后续指令靶解析；提示词从章末往下写；幕前弹窗契约。
- 测试调整：Rust +3。
- 全量基线：`cargo test --lib` 1515 passed / 2 ignored（+3）；`npx vitest run` 597 passed / 3 skipped。

### v0.53.2 变更说明

- 真机键值散文（双靶英文冒号、场景大纲中文冒号）、仅场景 salvage、「重新生成」形状。
- 测试调整：Rust +7。
- 全量基线：`cargo test --lib` 1512 passed / 2 ignored（+7）。

### v0.53.1 变更说明

- 对象 `story_outline`、中文键、顶层 core_conflict、散文 salvage、短垃圾仍不写库。
- 测试调整：Rust +6。
- 全量基线：`cargo test --lib` 1505 passed / 2 ignored（+6）。

### v0.53.0 变更说明

- 按正文重写资产：靶解析、分类纠正、四靶 persist、mock LLM execute、幕前不进纸面。
- 测试调整：Rust +19；vitest +1。
- 全量基线：`cargo test --lib` 1499 passed / 2 ignored（+19）；`npx vitest run` 597 passed / 3 skipped（+1）。

### v0.52.0 变更说明

- 拍级编译：近文 1500、任务点名准入、L1/L2 卡、大纲封顶、准入轨迹。
- 测试调整：Rust +7。
- 全量基线：`cargo test --lib` 1480 passed / 2 ignored（+7）。

### v0.51.6 变更说明

- 网关 `apply_active_model_front`：工具档/后台档不被创作模型盖链头。
- 测试调整：Rust +3。
- 全量基线：`cargo test --lib` 1473 passed / 2 ignored（+3）。

### v0.51.5 变更说明

- 进行中续写不弹中断卡；`active_run` 弹窗渲染空。
- 测试调整：弹窗契约改为渲染空；FrontstageApp +1。全量 `npx vitest run` 596 passed / 3 skipped。

### v0.51.4 变更说明

- 进行中创作任务弹窗不再去设置；`isActiveCreativeRunConflict` 契约。
- 测试调整：vitest +3；Rust 既有 `test_map_active_run_conflict` 增 `field=active_run`。
- 全量基线：`cargo test --lib` 1470 passed / 2 ignored；`npx vitest run` 596 passed / 3 skipped（+3）。

### v0.51.3 变更说明

- 大纲去规划、过短不在剩余不足时重试、取消停候选链。
- 测试调整：Rust +4。
- 全量基线：`cargo test --lib` 1470 passed / 2 ignored（+4）。

### v0.51.2 变更说明

- 续写切断节拍卡/约束规划泄露：`detect_and_strip_bare_cot` 强信号全文切断。
- 测试调整：Rust CoT / sanitize +3；continue_beat system 断言同步。
- 全量基线：`cargo test --lib` 1466 passed / 2 ignored（+3）。

### v0.51.1 变更说明

- 幕前取消键 / 发射键卸掉系统原生按钮外观；契约锁 `appearance-none`。
- 测试调整：vitest +1；Rust 未重跑。
- 全量基线：`cargo test --lib` 1463 passed / 2 ignored（基线，本版无 Rust 逻辑变更）；`npx vitest run` 593 passed / 3 skipped（+1）。

### v0.51.0 变更说明

- 手写/粘贴正文观察：30s 同窗 Observe/Ingest/Skip；主创不改正文；观察 run 不撞 V109；编辑静默。
- 测试调整：Rust +9（1463）；vitest +1（592）。
- 全量基线：`cargo test --lib` 1463 passed / 2 ignored（+9）；`npx vitest run` 592 passed / 3 skipped（+1）。

### v0.50.2 变更说明

- 自动分章派生标题跟随章号；Append 不用分章前旧全文覆盖截断章；V130 修存量标题。
- 测试调整：Rust +4（1454）；vitest +1（591）。
- 全量基线：`cargo test --lib` 1454 passed / 2 ignored（+4）；`npx vitest run` 591 passed / 3 skipped（+1）。

### v0.50.1 变更说明

- 自动分章后续写：分页不含新章时补拉 `get_chapter_scenes`；`resolve_append_scene_id` 把 chapter id 解析成关联 scene。
- 测试调整：Rust +1（1450）；vitest 计数不变（590，改既有分章契约）。
- 全量基线：`cargo test --lib` 1450 passed / 2 ignored（+1）；`npx vitest run` 590 passed / 3 skipped。

### v0.50.0 变更说明

- 续写三角色闭环：活动 start/done 落库、资产栏投影、当前场大纲、审查进下一拍。
- 测试调整：Rust +13（1449）；vitest +2（590）。
- 全量基线：`cargo test --lib` 1449 passed / 2 ignored（+13）；`npx vitest run` 590 passed / 3 skipped（+2）。

### v0.49.1 变更说明

- 卸掉幕前划词浮条：删除 `AiSelectionActions` 及其 14 项组件测试；宿主测试改为断言浮条永不出现。
- 测试调整：vitest −17（588）；Rust 未重跑。
- 全量基线：`cargo test --lib` 1436 passed / 2 ignored（基线，本版无 Rust 逻辑变更）；`npx vitest run` 588 passed / 3 skipped（−17）。

### v0.49.0 变更说明

- 正文为大纲真相源：姓名门闩、场景结构归纳、熔断不挡续写、未接地书纲不注入、场外开篇探针。
- 测试调整：Rust +18（1436）。
- 全量基线：`cargo test --lib` 1436 passed / 2 ignored（+18）；`npx vitest run` 605 passed / 3 skipped。

### v0.48.1 变更说明

- 划词浮条：短选不出条、拖选结束才出、idle 无输入框、Esc 收起。
- 测试调整：vitest +4（605）；Rust 未重跑。
- 全量基线：`cargo test --lib` 1418 passed / 2 ignored（基线，本版无 Rust 逻辑变更）；`npx vitest run` 605 passed / 3 skipped（+4）。

### v0.48.0 变更说明

- 续写按镜头在场、节点落地当前席、旧快照不覆盖、连续续写先写入幽灵。
- 测试调整：Rust +5（1418）；vitest 计数不变（601，幽灵提交无新用例）。
- 全量基线：`cargo test --lib` 1418 passed / 2 ignored（+5）；`npx vitest run` 601 passed / 3 skipped。

### v0.47.0 变更说明

- 续写质量闭合 P0–P3：债务旗标、节点不回绕、别名/场次、BeatState 探针、八拍 mock 契约。
- 测试调整：Rust +22（1413）；vitest 未重跑。
- 全量基线：`cargo test --lib` 1413 passed / 2 ignored（+22）；`npx vitest run` 601 passed / 3 skipped（基线，本版无前端逻辑变更）。

### v0.46.0 变更说明

- 传统色主题：12 套纸帘印、幕前/幕后分选、旧四套迁移、gold=锚色、`--ai-accent-tint` 跟随当前窗。
- 测试调整：vitest +11（601）；Rust 未重跑。
- 全量基线：`cargo test --lib` 1391 passed / 2 ignored（基线，本版无 Rust 逻辑变更）；`npx vitest run` 601 passed / 3 skipped（+11）。

### v0.45.1 变更说明

- 续写前文：开篇+近文双窗、剥 HTML、在场只看近文、预算保章末。
- 测试调整：Rust +6（1391）；vitest 未重跑。
- 全量基线：`cargo test --lib` 1391 passed / 2 ignored（+6）；`npx vitest run` 590 passed / 3 skipped（基线，本版无前端逻辑变更）。

### v0.45.0 变更说明

- 提示词运行时组装：`assemble()` 金标 + 创世/续写/ToolLoop 接线；场景预览 Agency；三工具用法；内置模板 leftover CI。
- 测试调整：Rust +18（1385）；vitest 计数不变（590，默认场景断言改 `agency_continue`）。
- 全量基线：`cargo test --lib` 1385 passed / 2 ignored（+18）；`npx vitest run` 590 passed / 3 skipped。

### v0.44.1 变更说明

- 幕前输入框去掉 WKWebView 原生描边；契约锁 textarea class，不只查外壳。
- 测试调整：vitest +1（590）；Rust 未重跑。
- 全量基线：`cargo test --lib` 1367 passed / 2 ignored（基线，本版无 Rust 逻辑变更）；`npx vitest run` 590 passed / 3 skipped（+1）。

### v0.44.0 变更说明

- 墨纸补齐：输入无框、Medium 分文件、纸 chroma、选区 22%、顶栏 press、warm 内芯、Panel 高光、弹簧 500ms、侧栏去金框。
- 测试调整：vitest +11（589）；Rust 未重跑。
- 全量基线：`cargo test --lib` 1367 passed / 2 ignored（基线，本版无 Rust 变更）；`npx vitest run` 589 passed / 3 skipped（+11）。

### v0.43.0 变更说明

- 墨纸视觉进化：`AiPromptBar` flush、底栏无 pulse、本地文楷、EmptyHint、press 契约测试。
- 测试调整：vitest +22（578）；Rust 未重跑。
- 全量基线：`cargo test --lib` 1367 passed / 2 ignored（基线，本版无 Rust 变更）；`npx vitest run` 578 passed / 3 skipped（+22）。

### v0.42.0 变更说明

- 续写按拍选取资产：`continue_assets` 纯函数 + `write_beat_once`/`write_chapter`/`build_writer_context_from_db` 接线；章节大纲不再全表角色。
- 测试调整：Rust +13（1367）；vitest 未重跑。
- 全量基线：`cargo test --lib` 1367 passed / 2 ignored（+13）；`npx vitest run` 556 passed / 3 skipped（基线，本版无前端逻辑变更）。

### v0.41.2 变更说明

- 续写超时：网关 `candidate_fits_prompt` 跳过超窗候选；`write_beat_once` 散文失败不进 tool_loop；wrong-key 契约改直打 `write_chapter`。
- 测试调整：Rust +4（1354）；vitest 未重跑。
- 全量基线：`cargo test --lib` 1354 passed / 2 ignored（+4）；`npx vitest run` 556 passed / 3 skipped（基线，本版无前端逻辑变更）；`npx tsc --noEmit` ✅。

### v0.41.1 变更说明

- 续写上线核验：sanitize + 8% 重试、改写永不 TimeSliced/TriShot、划词不 Append、finalize 测试跳过 LLM、文思活跃 `scene_id`、Append 集成（同章不建行 + 立即释放 run）。
- 测试调整：Rust +5（1350）；vitest 仍 556 / 3 skipped。
- 全量基线：`cargo test --lib` 1350 passed / 2 ignored（+5）；`npx vitest run` 556 passed / 3 skipped；`npx tsc --noEmit` ✅。

### v0.41.0 变更说明

- Agency 唯一续写路径：`PersistMode::Append/NextChapter`、SceneBeatCard、Bundle 情感字段、按拍债务、写回出场/冲突/地点、切断 TimeSliced/TriShot 续写路由。
- 测试调整：Rust +17 契约测试（Append 落库门槛、smart_execute 续写路由、execute_writer 拒续写/创世等）；vitest 不变。
- 全量基线：`cargo test --lib` 1345 passed / 2 ignored（+17）；`npx vitest run` 556 passed / 3 skipped（不变）；`npx tsc --noEmit` ✅。

### v0.40.0 变更说明

- AI 原生组件库 P3（数据展示六件套：AiSearchList/AiCodeBlock/AiDiffTable/AiFilterTable/AiRecordsTable/AiInsightCards）+ P4（收尾：残留清理 + 视觉修正 + 浅色页令牌化）。
- 测试调整：vitest P3 +41（564）→ P4 −8（556，死件自带测试随删除移除）；Rust 无改动（1328 不变）。
- 全量基线：`cargo test --lib` 1328 passed / 2 ignored；`npx vitest run` 556 passed / 3 skipped（+33 vs v0.39.0）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` 全绿。

### v0.39.0 变更说明

- AI 原生组件库 P1（生成体验五件套）+ P2（代理与任务五件套）共 10 组件入库 `components/ui/ai/` 并接入落点；保存 UNIQUE 修复（scene 自愈补建重定向既有关联 scene + 序号避让）。
- 测试调整：vitest P1 +32（487）→ P2 +36（523）；Rust +2（`repositories_tests.rs` scene 自愈重定向/序号避让回归）。
- 全量基线：`cargo test --lib` 1328 passed / 2 ignored（+2）；`npx vitest run` 523 passed / 3 skipped（+68）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` 全绿。

### v0.38.2 变更说明

- 代理工作室实时动态持久化 + 前端轮询：新增 `agency_activity_log` 表（V129 迁移），`emit_activity` / `emit_progress` fire-and-forget 写 DB；新增 `agency_list_activities` 命令；前端 3s 轮询 + DB/live 合并去重。
- 测试调整：Rust +1（`test_log_and_list_activities`：log_activity x3 + log_progress x2 -> list_activities 返回 5 条，验证字段 + id ASC 顺序 + run_id 过滤）。
- 全量基线：`cargo test --lib` 1326 passed / 2 ignored（+1）；`npx vitest run` 455 passed / 3 skipped（无前端测试变更）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` 全绿。

### v0.38.0 变更说明

- 代理工作室实时显示修复与三 Agent 完善：agency 事件监听提升到常驻 `App.tsx` 顶层 + 新增全局 `agencyActivityStore`（cap 200）；三 Agent start/done 全路径配对；legacy 概念完成信号角色标注修复；后台质检实时推 `agency-board-changed`；幕前动词映射补全；幕后时间线业务键去重；续写熔断不丢稿流程级测试补齐（行为已由 65d90b5/v0.30.30 实现）。
- 测试调整：Rust +5（coordinator 事件信号配对 + 续写熔断流程级测试）；vitest +17（agencyActivityStore 单测 + AgencyStudio 订阅 store 重构 + 动词映射/时间线去重）。
- 全量基线：`cargo test --lib` 1306 passed / 2 ignored（+5）；`npx vitest run` 421 passed / 3 skipped（+17）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` 全绿。

### v0.37.0 变更说明

- 资产回流：提取 prompt 写作级升级（`memory_content_analysis.md`）；新增资产桥 `memory/asset_bridge.rs`（memory 层 → 生产资产表源感知 upsert，手工编辑永不覆盖）；Agency 续写落库后后台 `spawn_asset_ingest`；per-story 进程内锁 + `BACKGROUND_LLM_SEMAPHORE` 后台串行化；失败不致命。
- 测试调整：Rust +14（资产桥 upsert / 源感知合并 / 新角色注册 / 并发锁 / Agency 接入回归）。无前端逻辑变更。
- 全量基线：`cargo test --lib` 1301 passed / 2 ignored（+14）；`npx vitest run` 404 passed / 3 skipped（未动）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` 全绿。

### v0.30.46-48 变更说明

- 创世持久化链路审计修复（v0.30.46）：创世后补偿保存 / 场景装配原子化 + 空正文防护 / foreshadowing 落库 / item_type 别名归一化 / characters upsert。
- 角色谱静默失败 + llm_calls 空表（v0.30.47，issue #13/#14）：角色谱/文风/首场景健壮 JSON 解析；`prompt[..200]` 字节切片 panic 修复；向导防重入；拆书 4 处 toast 改 `extractMessage`。
- 向导策略加载误报 + 快速创作空输入确认（v0.30.48，issue #15）。
- 测试调整：`novel_creation.rs` +5 回归测试（markdown 围栏解析 / 缺字段不 panic / 缺 key 报错）；`materialize.rs` +3 测试（伏笔落库 / 别名 / upsert）；角色去重语义测试更新。
- 全量基线：`cargo test --lib` 1098 passed / 2 ignored；`npx vitest run` 352 passed / 3 skipped；`npx tsc --noEmit` ✅；`cargo +nightly fmt` 全绿。

### v0.30.45 变更说明

- 修复文思活跃模式续写提示词泄露（LLM 思维链泄露到正文）：①`llm/openai.rs` `resolve_content` 移除 `reasoning_content` 回退（`content` 为空即返回空，不再用 CoT 兜底）；②`max_tokens` 2048 -> 4096；③新增 `detect_and_strip_bare_cot`（≥3 条 CoT 信号行触发剥离）接入 `sanitize_novel_output` 后处理；④writer 提示词新增反推理指令（禁止输出思考过程/推理链）。
- 测试调整：新增 `detect_and_strip_bare_cot` 单元测试（+4：纯正文不剥离 / 纯 CoT 全量剥离 / 混合内容剥离 CoT 保留正文 / 不足 3 信号行不剥离）。无前端逻辑变更。
- 全量基线：`cargo test --lib` 1091 passed / 2 ignored（+4）；`npx vitest run` 352 passed / 3 skipped（无前端逻辑变更）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（539，零新增）/ prettier / architecture_guard 全绿。

### v0.30.44 变更说明

- 修复文思活跃模式续写报"生成过程异常结束，未收到有效内容"：移除 `handleRequestGeneration` 和 `handleSmartGeneration` 中 smartExecute resolve 后的提前 `smartExecuteInFlightRef.current = false`，改为在各内容交付退出路径统一清除 `smartExecuteInFlightRef` + `smartExecuteNeedDiagnosticRef`；活跃模式分支在打字机之前直接 `appendAiContent` 绕过打字机。纯前端修复，无 Rust 变更。
- 测试调整：新增 `FrontstageApp.wensi-active.test.tsx`（+2 测试：①活跃模式续写内容直接追加到编辑器正文不走打字机幽灵文本；②`smartExecuteNeedDiagnosticRef` 被清除不触发误报诊断）。RichTextEditor mock 修复：`getHTML()` 此前返回 stale `props.content`（appendText 后未更新），改为用 mutable ref 跟踪编辑器内部 HTML。
- 全量基线：`cargo test --lib` 1087 passed / 2 ignored（无 Rust 变更）；`npx vitest run` 352 passed / 3 skipped（+2）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（538，零新增）/ prettier / architecture_guard 全绿。

### v0.30.43 变更说明

- 修复续写内容丢失根因：`flushSceneSave` 改为直接读 `editorRef.getHTML()`（编辑器实际 HTML）而非滞后的 `latestContentRef`（200ms HTML 防抖窗口）；`onChapterUpdated` 新增守卫保护未保存内容 + 同步 `latestContentRef`。纯前端修复，无 Rust 变更。
- 测试调整：`FrontstageApp.restart-content.test.tsx` +1（close-flush 保存编辑器实际内容而非滞后 latestContentRef 回归测试）；3 个测试文件的 RichTextEditor mock 补 `getHTML` 方法。
- 全量基线：`cargo test --lib` 1087 passed / 2 ignored（无 Rust 变更）；`npx vitest run` 350 passed / 3 skipped（+1）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（538，零新增）/ prettier / architecture_guard 全绿。

### v0.30.42 变更说明

- 修复世界观生成失败（LLM 返回 markdown 代码块包裹的 JSON + 未转义引号 + 静默失败 + prompt 字段名不匹配）：①`agency/coordinator.rs::parse_lenient` 复用 `crate::narrative::extract_and_sanitize_json`（剥离围栏/修复裸换行/括号深度匹配），失败回退旧首尾花括号截取；②`agents/novel_creation.rs` 提取 `parse_world_options_response` 纯函数先剥离围栏再解析 + 失败时 `log::warn!` 记录片段；③两份 prompt 修正字段名（`concepts` -> `world_buildings`）+ 格式约束。
- 测试调整：`agency/tests.rs` +2（parse_lenient 剥离围栏 + 尾部杂散 `}` / 修复字符串内裸换行）；`novel_creation.rs` +3（干净 JSON / markdown 围栏包裹 / 缺 world_buildings 键报错守卫）。
- 全量基线：`cargo test --lib` 1087 passed / 2 ignored（+5）；`npx vitest run` 349 passed / 3 skipped（无前端逻辑变更）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（538，零新增）/ prettier / architecture_guard 全绿。

- 修复续写内容被假阳性去重静默丢弃（模型回显指令 + 短文本假阳性 + 内容丢失）：`isTextDuplicate` 新增最小长度守卫（归一化后 < 30 字符直接返回 false）；新增 `stripInstructionEcho` 剥离模型回显的用户指令前缀，在 `handleRequestGeneration` 和 `handleSmartGeneration` 的 `sanitizeContinuationOutput` 后调用。纯前端修复，无 Rust 变更。
- 测试调整：`isTextDuplicate.test.ts` +2（短文本假阳性守卫 + 长文本真阳性）；`textCleanup.test.ts` +7（`stripInstructionEcho` 7 场景：正常剥离/冒号分隔/不匹配不剥/短输入不剥/空输入不剥/剩余过短保留/长指令剥离）；更新 2 既有测试（前缀检测改用 ≥40 字符 + `isTextDuplicate` 用 ≥30 字符）。
- 全量基线：`cargo test --lib` 1082 passed / 2 ignored（无 Rust 变更）；`npx vitest run` 349 passed / 3 skipped（+13）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（538，零新增）/ prettier / architecture_guard 全绿。

- 修复代理工作室不显示活动记录数据（`activeRunId` 仅从事件捕获 + 无 `list_runs` 命令）：后端新增 `agency_list_runs` 命令 + `list_runs_for_story` repository 方法；前端 `AgencyStudio.tsx` 水合 `activeRunId` + 历史时间线重建 + run 选择器。
- 测试调整：`agency/repository.rs` +1 回归（`test_list_runs_for_story`：多 run 排序 / story_id 过滤 / limit / 空结果）；`AgencyStudio.test.tsx` +3（水合 activeRunId 显示黑板 / run 选择器多 option / 历史时间线从 board items 重建）；原有"渲染三角色状态卡与黑板空态"测试更新 mock（加 `listRuns`）。
- 全量基线：`cargo test --lib` 1082 passed / 2 ignored（+1）；`npx vitest run` 339 passed / 3 skipped（+3）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（538，baseline 540，-2 修复既有 `needless_question_mark`）/ prettier / architecture_guard 全绿。

### v0.30.39 变更说明

- 修复续写不按故事大纲推进剧情（TimeSliced 路径缺失 `build_progression_anchor`）：v0.30.31 引入的 `build_progression_anchor` 只在 TriShot 路径调用，从未移植到 TimeSliced 路径（默认续写路径）。修复：`execute_time_sliced` 的 prompt 模板后、`ending_anchor` 前插入 `build_progression_anchor` 调用，与 TriShot 对齐。
- 测试调整：无新增测试（`build_progression_anchor` 函数本身已由 v0.30.31 测试覆盖：`test_build_progression_anchor_directive_only_no_assets` + `test_build_progression_anchor_full_sections`）。本次为调用点接线修复，函数行为不变。
- 全量基线：`cargo test --lib` 1081 passed / 2 ignored（无新增）；`npx vitest run` 336 passed / 3 skipped（无前端变更）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（539，baseline 540 零新增）/ prettier / architecture_guard 全绿。

### v0.30.38 变更说明

- 修复续写输出被编辑器元评论污染（is_prose_request 被 serde 默认 false 导致 sanitize 跳过）：三层修复--①`intent.rs` `parse_classification_json` 后置不变量（续写/创世缺 `is_prose` 时强制设 `true`）；②`intent.rs` `build_classification_prompt` "继续写"示例补 `is_prose=true`；③`planner/mod.rs` `sanitize_plan_for_prose_request` 门控扩展为 `is_prose_request || is_continuation`。
- 测试调整：`intent.rs` +3 回归（续写缺 is_prose 后置纠正 / 创世缺 is_prose 后置纠正 / 改写缺 is_prose 保持 false）；`planner/mod.rs` +1 回归（is_continuation=true + is_prose_request=false 仍触发净化塌缩）。更新 `test_parse_classification_json_lenient_prose_affix`（is_continuation 改 false 避免与后置不变量冲突）。
- 全量基线：`cargo test --lib` 1081 passed / 2 ignored（+4）；`npx vitest run` 336 passed / 3 skipped（无前端变更）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（539，baseline 540 零新增）/ prettier / architecture_guard 全绿。

### v0.30.37 变更说明

- 修复创作生成失败时 toast 显示 "[object Object]"（issue #12）：10 个前端文件共 36 处 catch 块的 `String(err)` / `instanceof Error ? .message : String(err)` / `?.message || String(err)` 统一替换为 `extractMessage(err)`（`src/utils/errorHandler.ts`）。覆盖 `FrontstageApp`（smart_execute 主/次 + 修稿/审稿/定稿）/ `SceneEditor`（生成大纲/草稿）/ `Stories`（快速创作/向导创作/风格保存/风格生成）/ `RichTextEditor`（文思生成/排版）/ `WenSiPanel`（自动续写/修改）/ `usePipeline`（6 处）/ `CharacterStatePanel` / `Skills`（7 处）/ `PromptsPanel`（5 处）/ `useUpdater`。不动 `main.tsx`/`ErrorBoundary.tsx`（已优先取 `.message`）。
- 测试调整：新增 `src/utils/__tests__/errorHandler.test.ts`（+8：AppError 普通对象提取 `message` 断言不等于 `[object Object]` / 带 `data` / `parseStructuredError` 识别 / `Error.message` 内嵌 JSON / 普通 Error / 字符串 / 带 `.message` 对象 / 兜底文案）。
- 全量基线：`cargo test --lib` 1077 passed / 2 ignored（纯前端无 Rust 变更）；`npx vitest run` 336 passed / 3 skipped（+8）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（539，纯前端无 Rust 变更 baseline 不变）/ prettier / architecture_guard 全绿。

### v0.30.36 变更说明

- 修复首次创世指令不保存到输入历史：`FrontstageApp.tsx` `handleSmartGeneration` 的 `story_created` 处理块在 `setCurrentStory(新故事)` 后同步 `saveInputHistory(新故事ID, [创世指令, ...])`，useEffect 随后加载即可读到。纯前端修复。
- 测试调整：新增 `FrontstageApp.input-history-genesis.test.tsx`（+2：创世指令持久化到新故事 localStorage + 切换到新故事后按↑召回创世指令）。
- 全量基线：`cargo test --lib` 1077 passed / 2 ignored（纯前端无 Rust 变更）；`npx vitest run` 328 passed / 3 skipped（+2）；`npx tsc --noEmit` ✅；prettier / architecture_guard 全绿。

### v0.30.35 变更说明

- editor 质检后台异步化：`agency/coordinator.rs` 新增 `assemble_only`（pub(crate)，纯装配落库）+ `spawn_editor_qc`（后台 `tokio::spawn`，独立 300s deadline，`app_handle=None` 时 no-op）；`genesis_fastpath` / `run_genesis_legacy_inner` Phase C 改为 `assemble_only` + `spawn_editor_qc`，返回 `verdict:EditorVerdict::pending()`；删除 `review_and_assemble`；`EditorVerdict` 加 `pending()`；新增 `EVENT_GENESIS_QC_RESULT`。前端 `FrontstageApp.tsx` 新增 `genesis-qc-result` 监听 + 三态 toast。
- 测试调整：新增 `test_editor_verdict_pending_defaults` + `test_assemble_only_persists_scene_without_qc`（Rust，+2）；移除 3 个已不适用的 genesis 同步质检测试（`test_genesis_revision_path` / `test_genesis_aborts_when_editor_aborted` / `test_gate_fails_after_verdict_parse_retry`）；`test_editor_verdict_prose_fallback` 由 genesis-based 改为直接测 `evaluate_gate` 保留 prose-fallback 覆盖；`test_fastpath_single_model_producer_first` 调用次数 `>= 4` -> `>= 3`（editor 后台化）；新增前端 `FrontstageApp.genesis-qc.test.tsx`（+4：事件注册 + passed/salvaged/failed 三态 toast）。
- 全量基线：`cargo test --lib` 1077 passed / 2 ignored（+2 净增）；`npx vitest run` 326 passed / 3 skipped（+4）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（539，baseline 540 零新增）/ prettier / architecture_guard 全绿。

### v0.30.34 变更说明

- 序列化场景持久化：`FrontstageApp.tsx` 新增 `saveChainRef` + `persistSceneContent` Promise 链序列化所有 `update_scene`；`flushSceneSave` / `handleContentChange` saveFn / 保护性保存统一走此函数；`handlePipelineRefine` `setContent` + `onReviseResult` `insertText` 补 `latestContentRef` 同步 + `flushSceneSave`；`lib.rs` close 超时 3s -> 6s。
- 全量基线：`cargo test --lib` 1078 passed / 2 ignored（无新增后端测试）；`npx vitest run` 322 passed / 3 skipped；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（baseline 540 零新增）/ prettier / architecture_guard 全绿。

### v0.30.33 变更说明

- 修复关闭应用时续写内容丢失：`lib.rs` `graceful_shutdown` 加 `AtomicBool` 幂等守卫 + 新增 `graceful_quit` 命令 + `CloseRequested` 改 `api.prevent_close()` + emit `frontstage-flush-requested` + 3s 超时兜底；`FrontstageApp.tsx` 新增 `flushSceneSave` 共享落库函数 + close-flush 监听 effect + `appendAiContent` 改立即落库 + `selectChapter` 切换前 flush。
- 全量基线：`cargo test --lib` 1078 passed / 2 ignored（无新增后端测试，无逻辑变更影响现有测试）；`npx vitest run` 322 passed / 3 skipped（无前端逻辑变更）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（baseline 540 零新增）/ prettier / architecture_guard 全绿。

- 增强性指令纳入世界观/故事大纲/场景大纲/上下文强关联：`commands/orchestrator.rs` `build_logline_context_sync` 新增 `world_setting`（拉 world_buildings concept+rules前3+history）；`agents/orchestrator.rs` `build_progression_anchor` 加 `user_instruction` 参数 + 显式调和指令（资产=硬约束/指令=创作方向）；`agency/coordinator.rs` 创世 `writer_first_chapter`/`writer_prose_fallback` 调和；2 份 prompt 资产（`agency_logline_suffix_contextual.md`/`orchestrator_timesliced_writer.md`）。
- 后端测试变更：`test_build_progression_anchor_injects_all_sections` 扩展断言指令段 + 调和指令（本次创作指令/在硬约束内落实指令核心意图/保留指令核心意图）；`test_build_progression_anchor_empty_returns_empty` 改传空指令；新增 `test_build_progression_anchor_directive_only_no_assets`（仅有指令无资产边界：断言"推进剧情向前发展"且不含"硬约束"调和措辞）。
- 全量基线：`cargo test --lib` 1078 passed / 2 ignored（+1）；`npx vitest run` 322 passed / 3 skipped（无前端逻辑变更）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（baseline 540 零新增）/ prettier / architecture_guard 全绿。

### v0.30.31 变更说明

- 续写链路修复（世界观/故事大纲/场景大纲注入与剧情推进方向）：`orchestrator.rs` `build_progression_anchor` + `write_time_bundle.rs`/`manifest.rs`/`creation_commands.rs`/`service.rs` 注入层 + `coordinator.rs` Agency 注入函数 + 4 份 prompt 资产。
- 后端测试变更：新增 `test_build_progression_anchor_injects_all_sections`（预置 story + 2 场景 outline_content + bundle 含 story_outline/world_setting/scene_outline -> 输出含剧情推进方向/故事大纲/本章场景大纲/已推进进度/世界观核心规则/不得原地踏步）与 `test_build_progression_anchor_empty_returns_empty`（空 bundle 无场景 -> 空串）；`test_ensure_world_building_generates_when_missing` 断言更新（concept 现存全文含历史背景，history 不再单独冗余存储，断言改为 concept 含"星环崩塌"）；`test_batch_parallel_two_chapters` 因 `generate_chapter_outline` 恢复"无故事大纲时短路"保持并发时序通过。
- 全量基线：`cargo test --lib` 1077 passed / 2 ignored（+2）；`npx vitest run` 322 passed / 3 skipped（无前端逻辑变更）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（baseline 540 零新增）/ prettier / architecture_guard 全绿。

### v0.30.30 变更说明

- Agency 创作链路结构性优化（抗重复闭环 + 质量门宽松度 + 熔断不丢稿）：`agency/coordinator.rs` D1/D2/E1/E2/E3 五点修复。
- 后端测试变更：新增 4 项单测--`test_model_grader_scoreless_pass_below_threshold`（E1：scoreless pass -> 0.7 < 0.75 阈值，scored 4.5 -> 0.9）、`test_salvage_failed_gate`（E2：长稿 ≥600 -> Some(pass)，短稿 -> None，边界 600 字符 -> Some）、`test_cleanup_prose_for_persist_trims_self_repetition`（D1：双段落自重复 -> 清理后仅 1 段）、`test_continue_writer_maxturns_board_recovery`（E3：writer 10 次 board_write 后 MaxTurns 熔断 -> 从黑板取回草稿 run 完成）；现有 scoreless pass verdict 统一加 `"score":4.5`（E1 使 model_score 0.9 > 旧 0.85 保证原过门测试不退化），`test_verdict_legacy_format_fallback` 断言 0.85 -> 0.7。
- 全量基线：`cargo test --lib` 1069 passed / 2 ignored（+4）；`npx vitest run` 322 passed / 3 skipped（无前端变更）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（baseline 540 零新增）/ prettier / architecture_guard 全绿。

### v0.30.29 变更说明

- 内容质量根因修复（强模型结构化大纲不再被丢弃 + 大纲/世界观约束到生成链路）：`agency/coordinator.rs` 五点修复。
- 后端测试变更：新增 `depth_assets_outline_tests` 模块 5 项（`normalize_outline` 对象/字符串/空/部分/未知 fallback）；`test_build_continue_writer_context` 扩展 MASTER_SETTING 红线注入断言（红线在 ctx 头部、先于角色段）；`fastpath_script` 等 8 项编排测试适配 P1 串行 producer-first 调用序（mock 队列 concept -> depth -> writer -> editor，取消测试 `fire_on` 2 -> 3）。
- 全量基线：`cargo test --lib` 1065 passed / 2 ignored；`npx vitest run` 322 passed / 3 skipped（无前端变更）；`npx tsc --noEmit` ✅；`cargo +nightly fmt` / clippy（baseline 540 零新增）/ prettier / architecture_guard 全绿。

### v0.30.28 变更说明

- UI 双模式设计系统重塑（幕前墨纸 / 幕后机械）+ 落地页下载从 `latest.json` 自动同步 + 幕前交互打磨。
- 前端测试变更：移除 `useGhostChrome` hook 及其 6 项单元测试（ghost-chrome 静止蒙版下线）；`FrontstageBottomBar` logline 内联幽灵测试全绿。
- 全量基线：`cargo test -p storymoss` 1060 passed（无 Rust 变更）；`npx vitest run` 322 passed / 3 skipped；`npx tsc --noEmit` ✅；fmt / clippy（baseline 549 零新增）/ prettier / architecture_guard 全绿。

### v0.30.26 变更说明

- 统一 Logline 增强提示为内联幽灵文本 + 修复分时预检缺少角色：
  - 前端 `FrontstageBottomBar.tsx` 改为内联幽灵后缀渲染，移除旧的 `.frontstage-logline-hint` 建议条；`FrontstageApp.tsx` 按 `→` 追加后缀逻辑简化，移除 `originalInputForLoglineRef` / `intentClassificationInput` 透传。
  - 后端 `commands/orchestrator.rs` 的 `generate_logline_hint` 改用新增 `agency_logline_suffix` prompt，返回追加后缀。
  - 后端 `intent.rs` 兜底路径增加按输入文本判断创世意图；`story_system/preflight.rs` 的 `QuickPreflightChecker` 在角色表为空时自动创建占位主角。
- 新增 prompt 资产：`resources/prompts/agency/agency_logline_suffix.md`。
- 更新 vitest 测试：`FrontstageBottomBar.test.tsx` 的 logline 相关断言改为验证内联幽灵文本。
- 全量基线：`cargo test -p storymoss` 1060 passed；`npx vitest run` 310 passed / 3 skipped；`npx tsc --noEmit` ✅；fmt / clippy / prettier / architecture_guard 全绿。

### v0.30.25 变更说明

- 续写 600s 超时修复（三层根因）：`openai.rs` 新增 `reasoning_content` 字段 + `resolve_content` 纯函数 fallback（DeepSeek 推理模型空 content）；`auto_contract.rs` 4 个 `build_*` 调用各包 30s timeout；`FrontstageApp.tsx` 续写时后台 fire-and-forget auto_contract。
- 新增 5 个 Rust 测试：`resolve_content` fallback 场景（空 content + reasoning_content / content 非空不 fallback / 空 reasoning_content / Message 反序列化 reasoning_content / OpenAiDelta 反序列化）。
- 全量基线：`cargo test --lib` 987 passed（+5）；`npx vitest run` 311 passed / 3 skipped；fmt / clippy（baseline 549）/ tsc / prettier / architecture_guard 全绿。

### v0.30.24 变更说明

- Logline 幽灵提示（用户输入简单创世指令时实时生成增强版 logline）：`commands/orchestrator.rs` 新增 `generate_logline_hint` 命令 + 纯函数 `should_skip_logline_generation` / `is_valid_logline`；`FrontstageApp.tsx` 新增 logline state + 1.5s 防抖 + `->` / `Esc` 键盘处理；`FrontstageBottomBar.tsx` 新增建议条渲染 + CSS。
- 新增 4 个 Rust 测试：`test_should_skip_logline_generation_empty_input` / `test_should_skip_logline_generation_long_input` / `test_should_skip_logline_generation_normal_input` / `test_is_valid_logline`。
- 新增 4 个 vitest 测试：logline 渲染 / loading 提示 / 点击接受 / 空输入不渲染。
- 全量基线：`cargo test --lib` 982 passed（+4）；`npx vitest run` 311 passed / 3 skipped。

### v0.30.23 变更说明

- 意图分类 Bug 修复（LLM 分类去偏 + 失败兜底上下文化）：`intent.rs` `build_classification_prompt` 移除 `已有故事={story}` 上下文注入（偏差来源）+ 移除保守措辞 + 新增 3 正例；新增 `conservative_fallback_with_context(has_existing_story)`（LLM 失败时无故事->创世/有故事->续写）；仅缓存 LLM 成功结果不缓存兜底；缓存键简化为仅 `user_input`。`FrontstageApp.tsx` 两处 LLM 失败兜底上下文化（`stories.length === 0`）。
- 新增 4 个回归测试：`test_conservative_fallback_no_story_is_genesis`（无故事兜底->创世）/ `test_conservative_fallback_with_story_is_continuation`（有故事兜底->续写）/ `test_classification_prompt_no_context_bias`（提示词无 DB 状态偏差）/ `test_classification_prompt_has_positive_examples`（提示词含正例）。
- 全量基线：`cargo test --lib` 978 passed（+4）；`npx vitest run` 307 passed / 3 skipped。

### v0.30.22 变更说明

- PROBLEM 七元素框架集成（Logline 生成 + 故事大纲增强）：引入 Erik Bork 的 PROBLEM 七元素作为后端创作资产。`coordinator.rs` 新增 `generate_logline`（简单 premise < 100 字触发 PROBLEM logline 生成）；`run_genesis_inner` 在 concept_pack 前注入 logline Producer LLM 调用并落库（V114 迁移 `ALTER TABLE stories ADD COLUMN logline TEXT`，Story 模型加 `logline: Option<String>`，`StoryRepository::update_logline`）；`ensure_story_outline` 改用注册表 PROBLEM outline 提示词，`build_continue_writer_context` 注入【故事Logline】，`producer_depth_assets` 增强 PROBLEM 指导；提示词资产 `resources/prompts/agency/agency_problem_logline.md` / `agency_problem_outline.md` 经 WalkDir 自动注册。
- 新增 3 个 logline 回归测试：`test_generate_logline_from_simple_premise`（简单 premise 触发 PROBLEM logline 生成）/ `test_generate_logline_skipped_for_long_premise`（长 premise ≥ 100 字跳过生成）/ `test_logline_stored_after_genesis`（创世后 logline 落库 `stories.logline`）。
- 全量基线：`cargo test --lib` 974 passed（+3）。

### v0.30.21 变更说明

- 续写资产层级生成：`ensure_assets` 扩展检查 world_buildings / story_outlines，缺失时调 `ensure_world_building` / `ensure_story_outline` 单次 Producer LLM 调用生成并落库。`build_continue_writer_context` 注入故事大纲。`generate_chapter_outline` 在 writer tool_loop 前生成章节大纲。`handle_gate` 存 `scenes.outline_content`。新增 `test_ensure_world_building_generates_when_missing` + `test_ensure_story_outline_generates_when_missing` + `test_generate_chapter_outline` + `test_generate_chapter_outline_skips_without_story_outline`。更新现有续写测试预置 world_buildings + story_outlines + 章节大纲 mock 响应。`cargo test --lib` 971 passed。

### v0.30.20 变更说明

- Agency 续写效率优化：续写 `run_continue`/`run_continue_batch` 加 `setup_run_deadline`（tool_loop 超时保护）；`write_chapter` 加散文回退（`writer_prose_fallback` 参数化 `chapter_key`）+ 上下文预注入（`build_continue_writer_context` 读 DB 角色/世界/场景）；Editor 质量门加 deadline + 草稿预注入；`llm_connect_timeout_secs` 默认 60s -> 15s。新增 `test_continue_writer_prose_fallback`（续写 writer 熔断 -> 散文回退 -> 章节成功）+ `test_build_continue_writer_context`（DB 资产预注入上下文非空）。`cargo test --lib` 967 passed。

### v0.30.19 变更说明

- 修复质量门编辑审计 Agent 熔断（本地模型 JSON 不遵从）：`evaluate_gate_impl` 中 editor tool_loop 连续解析失败/达最大轮数熔断时原直接 Failed。Fix：salvage（熔断时 `parse_lenient` 提取末轮裁决）+ `editor_verdict_prose_fallback`（单次 `llm.complete()` 直接请求裁决 JSON，与 `writer_prose_fallback` 同理）。新增 `test_editor_verdict_prose_fallback` 正向回归（editor 熔断 -> 散文回退产出 pass 裁决 -> run completed）；2 个现有熔断测试更新为显式验证回退也失败时 run 仍 failed。`cargo test --lib` 965 passed。

### v0.30.18 变更说明

- 修复幕前意图分类 null 崩溃：`handleSmartGeneration` 调 `classifyIntent` 后 `classification.is_new_novel` 读 null 崩溃（v0.30.16 CI E2E 根因）。E2E mock（`e2e/mock-tauri.ts`）对未注册命令返回 null 触发。Fix：post-catch null 兜底 + 不缓存 null。无新增单测（null 兜底由现有 genesis-duplicate 14 项 vitest 覆盖回归）。
- macOS 构建失败（v0.30.16 tag）：`Info.plist Io(code 5)` 为 GitHub runner 瞬时 I/O flake，已 `gh run rerun --failed` 重建；E2E 为 `continue-on-error` 非门禁。
- 全量基线：`npx vitest run` 307 passed / 3 skipped；`npx tsc --noEmit` ✅；`npm run format:check` ✅。纯前端无 Rust 变更，cargo 基线 964 passed 不变。

### v0.30.17 变更说明

- 幕前顶部创世状态显示三 Agent 动作/进度：新增 `useAgencyAgentActivity` hook 订阅 `agency-agent-activity`/`agency-run-progress` 事件；FrontstageHeader 顶部状态栏渲染 主创/管理/编辑审计 进度（进行中琥珀 saving、已完成绿色 saved），run 结束清空。
- 测试：FrontstageHeader.test.tsx 新增 `@tauri-apps/api/event` 回调捕获 mock + 2 用例（三 Agent 进度渲染 / run 结束清空）。
- 全量基线：`npx vitest run` 307 passed / 3 skipped（+2）；`npx tsc --noEmit` ✅；`npm run format:check` ✅。纯前端无 Rust 变更，cargo 基线 964 passed 不变。

### v0.30.16 变更说明

- 故事资产手动编辑：故事大纲（Stories.tsx 查看/编辑 UI，调 useUpdateStoryOutline）、故事摘要（KnowledgeGraph.tsx SummaryCard 编辑，调 useUpdateStorySummary）、伏笔内容编辑+删除（后端 ForeshadowingTracker update/delete 方法 + 命令 + 注册；前端 useUpdate/DeleteForeshadowing hook + Foreshadowing.tsx 编辑表单/删除）、角色关系编辑（useUpdateCharacterRelationship hook + RelationshipCard 编辑表单）。
- 测试：更新 Characters.test.tsx mock 补 useUpdateCharacterRelationship 导出。
- 全量基线：`cargo test --lib` 964 passed；`npx vitest run` 305 passed / 3 skipped；tsc / fmt / clippy（零新增，baseline 550）/ architecture_guard 全绿。

### v0.30.15 变更说明

- 场景围绕故事大纲生成（创作原则加固）：根因 A 场景大纲生成 `generate_scene_outline` 复用故事级 outline_planner 提示词且不注入 story_outlines.content 致幻觉新角色"金敏秀"；根因 B writer（TimeSliced/TriShot）prompt 从不包含故事大纲致续写偏离。Fix A：新增场景级提示词 `scene_outline.md`（强制复用已登场角色、禁止发明新角色、围绕故事大纲节点）+ `generate_scene_outline` 注入故事大纲 + `build_outline_prompt` 分流；Fix B：`WriteTimeBundle` 加 `story_outline` 字段 + `to_prompt` 红线后插入权威段【故事大纲（必须围绕展开）】，一处覆盖两条 writer 路径，冲突时以故事大纲为准。
- 新增 4 个回归测试：WriteTimeBundle `to_prompt` story_outline 渲染 / 红线-故事大纲顺序不变量 / story_outline 缺失不渲染；registry `scene_outline` 提示词注册（含"禁止发明新角色"指令）。
- 全量基线：`cargo test --lib` 964 passed（+4）；fmt / architecture_guard 全绿；clippy 零新增（baseline 550）。

### v0.30.14 变更说明

- 续写返回风格增强模板修复（多步 plan 尾部非 writer 覆盖正文，第 5 次复发）：`execute_plan`（executor.rs:685-687）用最后产出 `content` 的步骤作为 `final_content`，force-correction（防线 2）只修正首步无法拦截尾部 style_enhancer/inspector，其模板/报告覆盖 writer 正文；新增防线 3 `PlanGenerator::sanitize_plan_for_prose_request` 在咽喉点（force-correction 之后）对所有 `is_prose_request` plan 净化（移除 builtin.style_enhancer/text_formatter/character_voice/emotion_pacing；续写塌缩单 writer；其余弹出尾部非 writer 保证末步 writer；空则补 writer），保留 [inspector, writer] Rule 9 流，非 prose（Audit）不净化。
- 新增 12 个 sanitize 回归测试（`sanitize_plan_for_prose_request`：inspector+style_enhancer 多步、style_enhancer 单步、writer+style_enhancer、inspector+writer Rewrite 保留、续写多步塌缩、续写单 writer 不变、Audit 不净化、outline+writer 保留、outline 单步补 writer、空 plan、无分类不净化、净化 writer 步带 instruction/current_content/story_id）。
- 全量基线：`cargo test --lib` 960 passed（+12）；fmt / architecture_guard 全绿；clippy 零新增（baseline 550）。

### v0.30.13 变更说明

- 续写返回风格增强模板修复（SING 路径绕过 force-correction）：SING（IntentionGraphPlanner）路径直接返回 plan、绕过 `PlanGenerator::generate_plan` 内的防线 2，续写被 SING 路由到 `builtin.style_enhancer` 返回"请提供需要增强的原始文本"模板；提取 `PlanGenerator::force_correct_first_step_to_writer`（`pub(crate)`，封装 swap + understanding/purpose 标注）在 plan 执行咽喉点 `execute_with_context`（`execute_plan` 之前，所有 plan 来源 SING/PlanGenerator/fallback 必经）统一施加，幂等。
- 新增 4 个咽喉点 force-correction 回归测试（`force_correct_first_step_to_writer`：SING style_enhancer 修正、writer 幂等不改动、空 plan 不 panic、inspector 续写修正）。
- 全量基线：`cargo test --lib` 948 passed（+4）；fmt / architecture_guard 全绿；clippy 零新增（baseline 550 -> 549）。

### v0.30.12 变更说明

- planner force-correction 覆盖 inspector（修复续写误路由到 inspector 返回质检报告）：提取纯函数 `PlanGenerator::should_force_correct_to_writer`（可单测），将 inspector 纳入 swap-to-writer 列表，按 LLM 分类分流（续写/创世/无分类/审查+prose 强制 writer；纯 Audit(非prose)/Rewrite 保留 inspector）；提示词 Rule 9 澄清续写≠refine、Rule 21 加入 inspector 禁用。
- 新增 8 个 force-correction 回归测试（`should_force_correct_to_writer`：inspector 续写/审查/改写/创世/无分类分流）。
- 全量基线：`cargo test --lib` 944 passed（+8）；`npx vitest run` 305 passed；tsc / fmt / clippy / format 全绿。

### v0.30.11 变更说明

- 意图识别 LLM 化重构：用 `IntentParser::classify_writing_intent`（`src-tauri/src/intent.rs`）单次 LLM 调用产出 `WritingIntentClassification`，替换 6 处高风险朴素子串匹配点（`is_novel_creation_intent`、`find_template` 禁用、`from_instruction_and_context` 优先级 bug 修复 + hint 参数、force-correction 读 `is_prose_request`、`extract_genre` 否定+排序、intention_graph builder LLM 加固）；新增 `classify_intent` Tauri 命令与前端 `classifyIntent` IPC。
- 新增测试：`parse_classification_json` 解析单测覆盖合法/容错路径；`is_prose` 别名回归测试锁定 force-correction 路径读取 `is_prose_request`。
- 全量基线：`cargo test --lib` 936 passed（+7）；`npx vitest run` 305 passed（+8）；tsc / fmt / clippy / architecture_guard 全绿。

### v0.30.10 变更说明

- 续写返回风格增强模板修复（模板匹配误路由 + content 空兜底注入）：新增 5 个 Rust 单测（`inject_content_fallback` 5 场景：depends_on 注入 / content 已存在跳过 / 无 outputs 时用 current_content / 无 content 返回 false / 优先 outputs 胜过 current_content）；executor.rs 续写意图跳过模板匹配；mod.rs force-correction 扩展到 style_mimic/plot_analyzer/builtin；Rule 21 强化。
- 全量基线：`cargo test --lib` 929 passed（+5）；fmt / clippy 无新增告警。无前端变更。

### v0.30.9 变更说明

- 续写返回 Inspector 审查模板修复（inspector draft 空内容兜底注入）：新增 5 个 Rust 单测（`inject_inspector_draft_fallback` 5 场景：depends_on 注入 / draft 已存在跳过 / dep 不存在扫描兜底 / 无 content 返回 false / 空 content 跳过）；planner 提示词增加 inspector `draft={{step_N}}` JSON 示例与 Rule 9 强化。
- 全量基线：`cargo test --lib` 924 passed（+5）；fmt / clippy 无新增告警。无前端变更。

### v0.30.8 变更说明

- 全面修复 nullable 列读取（`Invalid column type Null` 系列）：新增 2 个 Rust 单测（world_buildings cultures/rules NULL 兜底 + 合法 JSON 解析）；系统性修复 8 个 repository 文件 31 处 nullable 列读取（scene/version/studio/writing_style/kg/user_pref），全部改为 `Option<String>` + 兜底；V112/V113 迁移回填所有 nullable JSON/TEXT 列。
- 全量基线：`cargo test --lib` 919 passed（+2）；fmt / architecture_guard 全绿。无前端变更。

### v0.30.7 变更说明

- 计划执行失败修复（LLM 在 depends_on 写入上下文名）：新增 2 个 Rust 单测（`topological_sort` 非 step_id 依赖跳过 + 混合依赖排序），验证 executor 依赖校验与 `topological_sort` 行为一致。
- 全量基线：`cargo test --lib` 917 passed（+2）；fmt / tsc / architecture_guard 全绿。无前端变更。

### v0.30.4 变更说明

- 幕前输入历史持久化（按故事隔离）：新增 2 个 vitest（持久化写入 + 重载后 ↑ 召回），覆盖 localStorage 读写与故事隔离。
- 全量基线：`npx vitest run` 297 passed（+2）；`npx tsc --noEmit` 通过；`prettier --check` 通过。无 Rust 变更。

### v0.30.0 变更说明

- Agency 多代理创作框架（创世 2.0）P1–P5 全部完成，测试体系包括：`src-tauri/src/agency/` 26+ 单元测试（coordinator / gate / graders / board / budget / session / learning / eval_harness 等）；eval harness JSON 场景随 `cargo test` 运行；CI 另设 `cargo test --lib agency::eval_harness` 专用门禁 step。
- 全量基线：`cargo test --lib` 877 passed；`npx vitest run` 295 passed。

### v0.26.59 变更说明

- 新增官网落地页组件测试（landing）：`DownloadButton` 平台检测与链接断言 8 tests；全量 landing 19 passed。
- 无 Rust/前端应用逻辑变更，全量基线保持 `cargo test --lib` 770 passed、`npx vitest run` 292 passed。

### v0.26.57 变更说明

- 新增 `chapter_splitter` 单元测试 7 passed（mode_parse、resolve_max_chars、word_count/plot 切分边界）。
- 新增 `export::assemble` 单元测试 8 passed（scenes 为真相源、孤儿场景、标题回退）。
- 新增 `prompts::registry` 测试：目录解析、场景组合预览。
- 前端新增 `useExport.test.ts` 4 passed（取消保存、文本/二进制处理、空内容拒绝）。
- 前端 `PromptsPanel.test.tsx` 5 passed（加载、展开编辑器、导入参数、打开目录、组合预览）。
- 全量基线：`cargo test --lib` 769 passed；`npx vitest run` 292 passed。

### v0.26.56 变更说明

- executor 写 AppConfig 契约测试加 `mock_app_config_lock`，并行 `--test-threads=8` 稳定。

### v0.26.55 变更说明

- 新增 `ModelCard.enabled.test.tsx`（开启/关闭开关契约）。
- Rust：`apply_disable_side_effects` / `disabled_model_excluded_from_gateway_registry` / `test_probe_model_rejects_missing_or_disabled` / `test_disabled_model_not_selected_after_registry_reload`。

### v0.26.54 变更说明

- `clear_demotion` / `demoted_degraded_creative_still_promoted` / `auto_clears_sticky_unhealthy_creative` / `user_sets_creative_x_overrides_demoted_y` / `sync_creative_to_active_llm` 契约通过。

### v0.26.53 变更说明

- `FrontstageHeader`：单击故事名不得调用 `onOpenBackstage`；设置按钮可回幕后；双击仍进编辑。

### v0.26.52 变更说明

- `include_in_gateway_status` / `is_promotable_user_model` / `sync_creative_to_active_llm` 契约 4 passed。
- `useSyncStore.bug.spec`：`model_config`/`app_settings` 失效含 `gateway-status` 5 passed。

### v0.26.51 变更说明

- `displayStoryTitle` / `displayChapterTitle` 展示契约；`FrontstageHeader` / `EditableChapterTitle` 双击改名交互 30 passed。

### v0.26.50 变更说明

- `story_system::scene_service`：AutoIngest 防抖窗口契约 6 passed（含 debounce=commit 同窗）。
- `useBackendActivityListener.contract`：contract-auto-progress 不得注册 running 2 passed。

### v0.26.49 变更说明

- `agents::orchestrator`：`last_n_sentences` / `build_ending_anchor` / 纪律后置序契约 3 passed。

### v0.26.48 变更说明

- `updater::tests`：下载进度累加 + 404 错误文案契约 2 passed。
- CI：`verify-updater-manifest` 在 tag 发布后校验 `latest.json`。

### v0.26.47 变更说明

- 无测试变更；`cargo +nightly fmt -- --check` 恢复通过。

### v0.26.46 变更说明

- `background_generate_templates_declare_strategy_section`：5 个 externalized 模板契约。
- `normalize_methodology_id` / `final_methodology_step_after_genesis` / Genesis strategy notes 注入契约。
- 拆书 chunker 与 StoryArc 持久化相关单测（见 commit 5a5c9b1）。

### v0.26.45 变更说明

- `narrative::protagonist_card`：merge/render/probe/soft_retry 契约 6 passed。
- Genesis first_scene 增加 `protagonist_card` 变量；Call3 尾注注入。

### v0.26.44 变更说明

- Genesis `quick_phase_steps` 契约更新为四步（含「铺设开篇骨架」）；新增 `parse_opening_skeleton` / `opening_skeleton_from_concept` 契约测试。
- `extract_story_meta_fallback` 覆盖加厚字段（protagonist_name / core_conflict / world_one_liner）。

### v0.26.43 变更说明

- StatusIcon / FrontstageBottomBar：emoji→Lucide + 状态解析修复（+4）。
- vitest 全绿。

### v0.26.42 变更说明

- RichTextEditor：接受后 30s 内新续写须显示幽灵段落（+1）。
- `RichTextEditor.duplicate.test.tsx` 6 passed。

### v0.26.41 变更说明

- finalize scene_id 直写单测 3；MemoryFacade unified facts 7；V104–V106 迁移。
- `cargo test --lib` 701 passed。

### v0.26.40 变更说明

- Sidebar impact badges / 诊断默认折叠；SceneEditor pipeline rail；PromptCoverageBar；MemoryFacade KG top-5。
- `cargo test --lib memory::facade` 5；相关 vitest 15+。

### v0.26.39 变更说明

- Sidebar 五组 IA + Insights 三 Tab vitest；`writing-stats` 重定向契约。
- vitest 249 passed（+5）。

### v0.26.38 变更说明

- PromptsPanel：展开编辑器 / 打开目录 / 组合预览 vitest；framework_guidance + preview_prompt_composition Rust 单测。
- `cargo test --lib` 690 passed（+5）；vitest 244 passed（+2）。

### v0.26.37 变更说明

- `updateSceneIpc` 契约测试；幕前自动保存参数形状锁定。

### v0.26.36 变更说明

- 配置热同步：`app_settings` sync、editor/theme Tauri 事件；vitest +3（useEditorConfig / useSyncStore）。

### v0.26.35 变更说明

- Dashboard `scene_count` 单测数据对齐；幕后导航统一 store；`apply_wizard_to_story` 为新增 IPC（跨层）。
- 前端 R7–R11 为 UI/导航改动，以 `tsc` + 既有 vitest（含 Dashboard）门禁为主。


| 套件                                | 数量     | 状态                           |
| ----------------------------------- | -------- | ------------------------------ |
| `cargo test --lib`                  | 690      | ✅ 0 failed / 2 ignored        |
| `cargo test --lib prompt_synthesis` | 19       | ✅（TriShot 三击管线全部通过） |
| `cargo test --lib narrative::genesis` | 12     | ✅（创世四步/骨架解析/重试闸门/payload 契约） |
| `cargo test --lib narrative::protagonist_card` | 6 | ✅（人物卡 merge/render/probe） |
| `npx tsc --noEmit`                  | 前端类型 | ✅                             |
| `cargo check`                       | —        | ✅ 零错误                      |
| `npm run format:check`              | 代码风格 | ✅ 零差异                      |

| 类型           | 数量      | 状态                                         |
| -------------- | --------- | -------------------------------------------- |
| Rust 单元测试  | 685       | ✅ 全部通过 (`cargo test --lib`)             |
| 前端单元测试   | 242       | ✅ 全部通过 (`vitest run`)                   |
| 前端构建测试   | —         | ✅ `npm run build` 通过                      |
| Tauri 构建测试 | —         | ✅ `cargo tauri build` 通过                  |
| Playwright E2E | 41 (36+5) | ✅ 行为驱动测试（CI 中 `continue-on-error`），其中 `genesis-duplicate.spec.ts` 验证自动接受后幽灵段落隐藏 |

### v0.26.24 新增测试

- **散布式句子块重复**：Rust `test_trim_self_repetition_interspersed_*` + TS `trimInterspersed*` 用例；golden fixture 新增 `interspersed_repeated_block` / `interspersed_short_sentence_unchanged`。
- **跨内容重叠剥离**：Rust `test_strip_existing_overlap_*`（6 条）；TS `stripExistingOverlap` / `sanitizeContinuationOutput` 用例。
- **截断末句裁剪**：Rust/TS `trimDanglingTail` 用例。

### v0.26.28 Phase 4 新增测试

- **策略选择移入 Quick Phase**：`genesis.rs` `quick_phase_steps` 为「概念 → 策略选择 → 铺设开篇骨架 → 撰写开篇」四步（v0.26.44）、`background_steps` 为 5 步的单元契约；步骤 `step_number`/`total_steps`/`progress_percent` 一致性覆盖。
- **Prompts 外部化**：`prompts/registry.rs` 运行时加载 `resources/prompts/**/*.md` 的集成测试；95 个提示词全部可解析且公开 API 保持不变的回归测试。
- **迁移脚本拆分**：`MigrationRunner` + `RustMigration` trait 对 70 个编号 Rust 迁移与 SQL 迁移统一排序、过滤、执行的测试；`schema_migrations` 版本语义保持不变的兼容性测试。
- **知识图谱手动 CRUD UI**：新建实体、添加关系交互的 Playwright 覆盖。
- **世界构建 AI 生成 / 角色 AI 扩展 / 叙事分析图表**：对应组件渲染、API 调用、数据回写的单元与集成测试。

### v0.26.27 Phase 3 新增测试

- **L4 诊断互链**：GenesisPanel → TracingPanel / Logs 跳转与预过滤行为覆盖；TracingPanel detail → GenesisPanel 回跳选择对应 run 覆盖。
- **UsageStats operation 分组**：按 `operation` 字段拆分的四标签页渲染与聚合逻辑测试。
- **Foreshadowing UX**：`setup_scene_id` 下拉绑定 `useScenes`、高级区 `target_start_scene` / `target_end_scene` 编辑交互测试。
- **前端循环依赖守卫**：`npx madge --circular src/main.tsx` 验证循环数为 0；新增 `types/editor.ts`、`stores/contracts/*` 的导入方向单测。
- **Tauri 循环依赖守卫**：`creative_engine ↔ llm` 已无互相 import；`model_gateway ↔ router` 仍存少量直接 import，静态检查标记后续迁移目标；`ports/` / `domain/` 共享 trait 的单元测试。

### v0.26.26 Phase 2 新增测试

- **角色编辑与关系 CRUD**：`CharacterEditModal` 与 `CharacterRelationshipForm` 的创建 / 更新 / 删除路径测试。
- **L2 创世溯源徽章**：`is_auto_generated` / `source` 字段在角色、场景、世界观、知识图谱等页面的显示规则测试。
- **Story System 合同播种状态**：MASTER_SETTING + CHAPTER_1 合同状态卡渲染；失败运行警告摘要测试。
- **Scenes 续写跳转幕前**：`ExecutionPanel` 主行动打开 frontstage 的交互测试。
- **Repository trait 注入**：`creative_engine` 通过 `db/traits.rs` 调用 repository 的契约测试；`db/repositories/*.rs` 拆分后 re-export 一致性测试。

### v0.26.25 Phase 1 新增测试

- **GenesisPanel 步骤模型**：`src-frontend/src/utils/__tests__/genesisSteps.test.ts` 验证 Quick（3 步）+ Background（5 步）顺序、`steps_json.errors` 展示、story / 幕前跳转。
- **仪表盘统计卡**：点击跳转对应页面与口径一致性测试。
- **Stories Wizard 重复建故事**：已有故事 update 路径不重复创建的故事级测试。
- **后端特征测试**：
  - `model_gateway/executor.rs`：happy path + 模型降级 / 超时错误路径。
  - `db/repositories.rs`：创建 / 更新 / 删除 round-trip 与级联清理。
  - `memory/ingest.rs`：实体关系提取成功与字段缺失降级路径。

### v0.26.19 新增测试

- **Rust Genesis 契约测试**：`compute_trim_ratio`/`should_retry_self_repetition`/`select_first_chapter_content`/`build_first_chapter_chapter_switch` 纯函数边界与 payload 契约；`background_steps` 6 步固定顺序；`world_concept_for_character_prompt`；mutex 中毒恢复；`GenesisStepError` 严重度分级与累计；`genesis_runs` 状态流转。
- **跨层共享 trim golden fixture**：`tests/fixtures/trim_golden.json`（7 条用例），Rust `trim_self_repetition_matches_shared_golden_fixture` 与 TS `textCleanup.golden.test.ts` 双跑同一 fixture，锁定跨层一致性。
- **前端 Gap B/C + 状态机**：Gap B（空 finalContent 不锁 delivered）、P0-3（懒加载失败不锁 delivered）、Gap C（delivered + 编辑器有内容 → 跳过 setContent）、p4-4（重复入站也跳过）、状态机端点契约。

### 测试文件分布

**前端单元测试** (`src-frontend/src/**/*.test.{ts,tsx}`):

- `frontstage/hooks/`：useFrontstageWensi ×6、useFrontstagePanels ×8、useFrontstageEditor ×7、useFrontstageGeneration ×6
- `frontstage/components/`：HelpPanel ×3、ZenModeExit ×2、FrontstageHeader ×11、FrontstageSidebar ×3、FrontstageBottomBar ×3、FrontstageApp ×5
- `utils/`：cn ×5、format ×14、numberFormat ×19、settings ×4
- `hooks/`：useSettings ×4
- `services/`：settings ×4
- 其他：smoke ×1、useSyncStore.bug ×1、LlmProfileForm.bug ×1

**Rust 单元测试** (`src-tauri/src/**/*.rs` 内 `#[cfg(test)]`):

- `db/repositories_tests.rs`：18 例
- `db/cascade_tests.rs`：6 例
- `db/repositories_narrative.rs`：3 例（source/status round-trip、repository 读写 round-trip）
- `canonical_state/tests.rs`：8 例
- `task_system/tests.rs`：15 例
- `task_system/integration_tests.rs`：5 例
- `prompts/registry.rs`：提示词注册表测试（内置 prompt 解析、覆盖读取、分类枚举）
- `creative_engine/anti_ai/`：AntiAiRewriter 4 例、OpeningClarityGate 5 例、LivingAuthorGuard 6 例
- `utils/validation_tests.rs`：16 例
- `utils/style_align.rs`：3 例
- `utils/text.rs`：12 例（新增 `trim_self_repetition` 自重复清理测试）
- `utils/file.rs`：3 例
- `pipeline/executor.rs`：9 例
- `pipeline/refine.rs`：3 例
- `pipeline/review.rs`：3 例
- `story_system/scene_service.rs`：5 例
- `narrative/elements.rs`：8 例
- `creative_engine/style/dna.rs`：4 例
- `book_deconstruction/parser.rs`：3 例
- `config/settings_tests.rs`：13 例

**E2E 测试** (`e2e/*.spec.ts`):

- `storymoss.spec.ts`：12 例（数据持久化、页面加载、响应式）
- `frontstage-editing.spec.ts`：7 例（编辑器、自动保存、模式切换）
- `backstage-pages.spec.ts`：8 例（各页面加载与导航）
- `navigation.spec.ts`：4 例（URL 路由）
- `context-menu.spec.ts`：2 例（右键菜单）
- `example.spec.ts`：1 例（冒烟测试）
- `performance/tiptap-benchmark.spec.ts`：2 例（性能基准，默认跳过）

## ✅ 已安装组件

| 组件       | 版本          | 状态      |
| ---------- | ------------- | --------- |
| Bun        | 1.3.6         | ✅        |
| bunwv      | 0.0.5         | ✅ (备用) |
| Playwright | latest        | ✅        |
| Chromium   | 147.0.7727.15 | ✅        |

## 🚀 快速开始

### 1. 运行所有测试

```bash
npm test
# 或
npx playwright test
```

### 2. 截图所有页面

```bash
npm run screenshot
```

### 3. 快速截图幕前界面

```bash
npm run screenshot:front
```

### 4. 快速截图幕后界面

```bash
npm run screenshot:back
```

### 5. 交互式调试

```bash
npm run test:ui
```

## 📸 截图示例

测试环境已成功截图：

### 幕前界面 (Frontstage)

- 温暖纸张色调 (#f5f4ed)
- 简洁写作界面
- AI 续写功能入口

### 幕后界面 (Backstage)

- 深色影院主题
- 仪表盘统计
- 左侧导航菜单

截图保存在 `e2e/screenshots/` 目录。

## 🛠️ 测试脚本

### 使用 test-helper.js

```bash
# 显示帮助
node scripts/test-helper.js help

# 启动开发服务器
node scripts/test-helper.js start

# 运行测试
node scripts/test-helper.js test

# 截图
node scripts/test-helper.js screenshot

# 清理截图
node scripts/test-helper.js clean

# 查看报告
node scripts/test-helper.js report
```

### 使用 BrowserTestHelper 类

```typescript
import { BrowserTestHelper, runTest } from "./e2e/test-helper";

// 方式 1: 使用 runTest 包装器
runTest(async (helper) => {
  await helper.navigate("http://localhost:5173");
  await helper.screenshot("homepage");
  await helper.click("button");
  await helper.type('input[name="title"]', "测试标题");
  await helper.sleep(1000);
});

// 方式 2: 手动控制
const helper = new BrowserTestHelper();
await helper.start("chromium", false); // 启动有界面浏览器
await helper.navigate("http://localhost:5173");
await helper.screenshot("test");
await helper.stop();
```

## 📝 测试命令参考

### 导航

- `helper.navigate(url)` - 导航到 URL
- `helper.getTitle()` - 获取页面标题
- `helper.getUrl()` - 获取当前 URL

### 截图

- `helper.screenshot(name)` - 截图保存
- `helper.sleep(ms)` - 等待指定时间

### 交互

- `helper.click(selector)` - 点击元素
- `helper.clickText(text)` - 点击包含文本的元素
- `helper.type(selector, text)` - 输入文本
- `helper.clear(selector)` - 清除输入框
- `helper.press(key)` - 按下按键
- `helper.scroll(dx, dy)` - 滚动页面

### 等待

- `helper.waitFor(selector)` - 等待元素出现
- `helper.waitForText(text)` - 等待文本出现

### JavaScript

- `helper.eval(script)` - 执行 JS 代码
- `helper.getText(selector)` - 获取元素文本
- `helper.exists(selector)` - 检查元素是否存在

## 🎯 测试场景示例

### 测试版本管理功能

```typescript
test("版本时间线截图", async ({ page }) => {
  await page.goto("/index.html#/scenes");
  await page.waitForTimeout(3000);

  // 查找版本时间线组件
  const versionTimeline = page.locator('[data-testid="version-timeline"]');
  if (await versionTimeline.isVisible()) {
    await versionTimeline.screenshot({
      path: "e2e/screenshots/version-timeline.png",
    });
  }
});
```

### 测试响应式布局

```typescript
test("多分辨率测试", async ({ page }) => {
  const sizes = [
    { width: 1920, height: 1080, name: "desktop" },
    { width: 1366, height: 768, name: "laptop" },
    { width: 768, height: 1024, name: "tablet" },
  ];

  for (const size of sizes) {
    await page.setViewportSize(size);
    await page.goto("/frontstage.html");
    await page.screenshot({
      path: `e2e/screenshots/responsive_${size.name}.png`,
    });
  }
});
```

## 🔧 配置说明

### Playwright 配置 (playwright.config.ts)

```typescript
export default defineConfig({
  testDir: "./e2e",
  projects: [
    {
      name: "chromium",
      use: { ...devices["Desktop Chrome"] },
    },
  ],
  use: {
    baseURL: "http://localhost:5173",
    screenshot: "only-on-failure",
    video: "on-first-retry",
  },
  webServer: {
    command: "cd src-frontend && npm run dev",
    url: "http://localhost:5173",
  },
});
```

## 📊 测试报告

运行测试后查看报告：

```bash
npm run test:report
```

报告位于 `playwright-report/` 目录。

## 🐛 故障排除

### 浏览器未安装

```bash
npx playwright install chromium
```

### 端口被占用

修改 `playwright.config.ts` 中的端口配置。

### 测试超时

增加 `timeout` 配置：

```typescript
timeout: 60000, // 60秒
```

## 📚 参考文档

- [Playwright 官方文档](https://playwright.dev/)
- [bunwv GitHub](https://github.com/NatiCha/bunwv)
- [StoryMoss 架构文档](./ARCHITECTURE.md)

---

_最后更新: 2026-08-29 - v0.58.0 戏剧工艺 / 短剧格式，测试基线 cargo 1583 / vitest 607_
