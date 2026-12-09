# StoryMoss (草苔) v0.99.41 项目完成状态


> 最后更新: 2026-12-10（**v0.99.41：日志巡检（服务端日志包列表为空）——训练逐章编审不再被 CoT 吃光额度 / 预调用探测超时不再误踢忙模型**：转读本机 12-09（v0.99.36 运行）约 1.05 万行，0 ERROR / 575 WARN（心跳 343 条、本地端点 keepalive 106 条与大提示词/网络为主，环境）。10 章训练（《阴脉先生》1449–1458 上下文→1459–1468）完整跑完，报告 `7bfb4bc7` 加权 **0.627**（style 6.2/plot 6.4/voice 5.9/承接 7.65/reference_gap 5.85），编审 0 pass/10 revise/0 不可用。两处应用侧问题：①逐章编审 10/10 章在 3200 tokens 上被 reasoning 吃满（9.4k–14.4k 字符、content 空），适配器 ×4 放大到 12800 才出裁决（10 章批白烧 10 轮、多 5–8 分钟）；②预调用探测实际 30s 但日志写「5s」，且超时按 Unhealthy 记账——忙但健康的端点被 `is_model_available` 滤出候选池（12-09 Ds10 因此被跳过）。修复：①`REVIEW_JSON_OUTPUT_TOKENS=12_288`/`REVIEW_SHORT_OUTPUT_TOKENS=8_192`（前两轮完整对照、第三轮短采样）；②`probe_timeout_health_status()=Degraded`，日志/错误文案统一 30s。Rust **2356/17**（+2），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier/architecture_guard 全绿；`gitnexus impact` review_chapter LOW、generate max LOW，detect-changes 仅在 generate 大函数行范围内。**未关闭**：安装后确认编审首轮不再 3200→12800、探测超时不再判 Unhealthy；v0.99.37–40 待安装回归；Qwen/Ds10 端点与 GitHub 网络属环境。
> 历史（2026-12-09 / **v0.99.40：日志巡检（服务端日志包列表为空）——主创未写稿不再中断整批 / action+结果回显与扁平参数动作可恢复**：转读本机 12-08（v0.99.36 运行）9,461 行，1 ERROR / 290 WARN（心跳 121 条、本地 Qwen keepalive 128 条与上游网络为主，环境）。唯一 ERROR 是《阴脉先生》训练批（384–393）在第 5 章失败「草稿区缺少第388章」，后 6 章全丢；对账：writer 原生 board_read（空正文属合法工具回合）→ 下一轮 action+`<result>` 回显解析失败 → 第三轮 37,764 CoT tokens 后只 final 44 字符，黑板无稿。修复：①`write_chapter` 正常 final 无稿时与熔断/修订路径一致走散文直出兜底，批不中断；②`extract_json_objects` + `parse_action_full` 第 4 层按文档顺序恢复首个 action（附提示）；③`action_from_value` 扁平 args 收编（12-03 board_write 参数平铺、`args={}` 白写）。Rust **2354/17**（+4），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier/architecture_guard 全绿；`gitnexus impact` 两符号 LOW、detect-changes 0 受影响流程。**未关闭**：安装后确认无稿兜底/回显恢复/扁平参数落稿；大纲 20 字符不重试、聚合 brief 单对象重试、Qwen/GitHub 网络只记录。
> 历史（2026-12-08 / **v0.99.39：日志巡检（服务端无新包，v0.99.35/v0.99.33 均已处理）——工具调用空正文不再误判失败 / `<result>` 包裹动作可恢复**：转读本机 12-07（v0.99.36 运行）10,370 行，0 ERROR / 513 WARN（心跳 283 条 + 本地端点不可达 116 条为主）。10 章训练完整跑完（987–996，报告 `889f6bc2`《阴脉先生》）加权 **0.755**（style 7.15/plot 7.87/voice 7.25/承接 8.92/reference_gap 7.3），编审 5 pass / 5 revise、0 不可用。修复：①26 条「content 为空但 reasoning_content」WARN 与 `llm_calls` writer 23 次 `empty content` 失败均来自原生 tool_calls 响应（gateway 同日零「返回空内容」）；解析层先识别 tool_calls，命中时不再告警、不从 reasoning 捞正文，`response_is_empty_failure` 只把「无正文且无工具调用」记失败。②LeadWriter 输出 `{\n<result>\n{"type":"tool",…}` 被首尾截取成非法 JSON，`parse_action_full` 增加平衡扫描兜底恢复。Rust **2350/17**（+3），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier/architecture_guard 全绿；`gitnexus impact` 两符号 LOW。**未关闭**：安装后确认工具调用轮次不再出误导 WARN、writer 成功率回归真实、`<result>` 包裹当轮解析；本机仍 0.99.36，v0.99.37/38 待安装回归；CoT-only 成本仍涉及创作 effort 权衡，只记录。
> 历史（2026-12-07 / **v0.99.38：构建稳定性——分章自动切换用例不再偶发超时**：v0.99.37 tag 构建 `frontend-check` 唯一失败为 `FrontstageApp.split-auto-switch.test.tsx`「分章命中当前章」在 CI 高负载下 waitFor 10s 超时（10,349ms，expected 'ch-1' to be 'ch-2'）；同提交 master 构建、三平台 rust-check、docs-guard 全绿，本机同文件 3 次复跑 1.4–1.6s 通过；该文件在 v0.99.25/v0.99.30 tag 构建也栽过同类时序。改动（纯测试时序，不改产品逻辑）：asyncUtilTimeout 5s→15s；6 条用例统一 `{ timeout: 30000, retry: 1 }`（Vitest 4 options 作为第二参数）；显式 waitFor 5s/10s→15s。Rust **2347/17**（不变），tsc 0，Vitest **733/3**（不变，单文件 1.45s），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier/architecture_guard 全绿。**未关闭**：v0.99.38 的 tag 构建需确认 frontend-check 不再红；若 15s 仍不够，下一步考虑 CI 层 vitest retry 或降低并行度。
> 历史（2026-12-07 / **v0.99.37：日志巡检（服务端无新包：v0.99.35/v0.99.33 两个包均已处理）——JSON 截断重试 / 学习分析器额度 / 生产探针状态变化证据**：转读本机 12-06（v0.99.36 运行）10,136 行，0 ERROR / 410 WARN，WARN 主体为本地端点不可达与心跳/大提示词。真机验证 v0.99.36 全部生效：stop 空正文重试触发（reasoning 4,532 字符）后 response_len=5,074 且场契约核对 1.00；自动取名 10/10 无撞额度；训练逐章摘要 20 次 0 失败；生产探针钩子 10/10；第一人称保持 10/10；旧 trace 0 条 running。12-06 训练报告 `74d9865e`《阴脉先生》第 82–91 章加权 0.74（style 6.9/plot 7.8/voice 7.2/承接 8.7/reference_gap 7.5）。修复：①JSON mode 正文被 max_tokens 截断时 content 非空，旧实现只重试空正文、半截 JSON 原样返回（编审直连裁决解析失败、资产重建只能 salvage）；新增 `should_retry_truncated_json`（截断 JSON 才放大 ×4、封顶 32768 并降 effort 重试一次）；②后台学习分析器 1500 tokens 被 CoT 吃满（reasoning 3,227–3,420 字符），`ANALYZER_MAX_TOKENS` 1500→4800；③生产探针 `plot_state_delta` 旧 20 个抽象词对第 82/84/85/87 章零命中（4/10 误报，编审 plot 均分 7.8），改为复用叙事契约五轴 `axis_keywords` 证据。Rust **2347/17**（+3），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier/architecture_guard 全绿。**未关闭**：安装 v0.99.37 后确认 JSON 截断重试生效、分析器不再 1500 撞额度、状态变化探针误报降到 ≤1/10；12-06 训练 writer 21/34 次空正文（deepseek-v4 40–53k prompt、completion 29–43k 全烧 CoT）仍是最主要浪费，涉及创作 effort 质量权衡，本轮只记录；编审直连 JSON 解析失败完整 raw 未落库、根因未确认；本地 Qwen3.5/Qwren127/Ds10 端点不可达属环境。历史（2026-12-06 / **v0.99.36：日志巡检（服务端新增 v0.99.35 / v0.99.33 两个包）——生产探针钩子误报 / 章节取名与训练摘要额度**：去重后新窗口 12-05 全日（v0.99.35）0 ERROR / 1,089 WARN、12-01 0 ERROR / 123 WARN，WARN 主体为心跳/大提示词/本地端点不可达。真机验证上一版：v0.99.34 第三人称修复生效（《从姑获鸟开始》报告 `6c333293`「原文第三人称，续写保持第三人称（10 章核对）」，仅第 19 章一处破口）、v0.99.35 段摘要聚合生效（12-01 的 55 条逐段 → 12-05 汇总 6 条）、训练逐章摘要 10/10（缓存 0/兜底 0）。修复：①`[ProductionProbes]` 对《阴脉先生》第 780–789 章全判「章末无强钩」，实际章末为「少的那根呢？」「飞机还没起飞，人就先没了」「进不进人？」「剥皮那位…回来收账」——抽出 `narrative_contract::verify::tail_has_hook`（问号 + 36 个未决压力词，补「回来」）供场末契约与生产探针共用，真机 10 章命中 0/10 → 9/10；②`[chapter-title]` 单日 20 次 256-token 撞额度（CoT 298–366 字符），取名预算 256→2048；③训练逐章摘要 1200 tokens 被 CoT（1699–3038 字符）吃满，预算 1200→4800。Rust **2344/17**（+3），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier/architecture_guard 全绿；`gitnexus impact` `verify_contract`/`run_production_probes` LOW。**未关闭**：安装 v0.99.36 后确认探针钩子告警 ≤1/10、取名不再撞 256、训练摘要首轮成功率上升；v0.99.35 stop-empty 重试在 12-04/12-05 窗口未触发（无 stop+空正文），仍待复现；编审直连 JSON 每日 3–4 次解析失败仍靠第二次全量调用兜底（完整 raw 未落库，根因未确认，只记录不修）；本地端点不可达 / Qwen3.8 model_not_found / deepseek-v4 CoT-only 属环境。历史（2026-12-05 / **v0.99.35：日志巡检（本机 12-03/12-04，服务端无新包）——stop 空正文不再吞掉章节大纲 / 部分回填书段摘要不再逐段刷屏 / 章节摘要预算 400→1024**：两天仅 1 条 ERROR（训练沙盒章节被后台管线写入时幕前保存的 `scene_conflict`，真实并发冲突）与 3,492 条 WARN（约 2/3 为本地端点不可达与心跳）。修复：①`finish_reason=stop` + 空正文 + 有 reasoning 时适配器补一次重试并降 effort（探测 64 tokens 除外）——12-04 01:11 第 16 章大纲模型思考 11,713 字符后 stop、content 空，旧逻辑只重试 length，导致「章节大纲生成过短（0 字符），跳过」；②`segment_summary` 部分回填（第 0 段 0/10、第 2 段 1/10）时每次 commit 逐段 WARN（12-03 29 次、12-04 11 次）且按章累计质量债，改为汇总一条 warning、分段债务按段起始章去重（全书纲要仍用当次章号，NULL 在 SQLite UNIQUE 不去重）；③`chapter_summary` 预算 400→1024（12-04 单日 103 次空正文撞额度，CoT 516 字符吃光 400），仍在工具型额度内保持 low effort。Rust **2341/17**（+3），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier/architecture_guard 全绿；`gitnexus impact` 三个符号均 LOW。**未关闭**：安装 v0.99.35 后确认大纲 stop-empty 重试生效、段摘要不再刷屏/债务不累积、章节摘要首轮成功率上升；v0.99.34 第三人称训练复测仍待安装后执行；本地端点/GPU/代理抖动属环境。历史（**v0.99.34：续写训练叙述人称按原文判定——第三人称原著不再被整批改写成第一人称「我」**：本机 12-03/12-04 四轮《从姑获鸟开始》训练（最新报告 `61da3f50`，12-04 15:58）显示原书第 1 章是第三人称（李阎作叙述主体），沙盒第 11–20 章续写却全部以「我」叙述；`style_dnas` 早已检测 `perspective.pov_type=close_third`。复核：上下文 1–10 章叙述第一人称 0.0–0.9/千字（10/10 第三人称），生成 11–20 章 24.2–36.0/千字（10/10 第一人称）；原文报告基线 6.5/千字，续写 19.8–28.6/千字。根因：训练红线第 7 条「主角在叙述中始终是『我』」、第 2 条「保持第一人称碎嘴」、名册主角标「第一人称『我』」、前情提要「第一人称一律用『我』」、上一轮改进「恢复第一人称自嘲」、编审语体基线、门禁 POV 核对（「我×3」算满足）共同作用。修复：`NarrationPov` 剥离对白后逐章投票判定（≥10/千字=第一人称、≤4=第三人称、<2 票=Unknown）；训练红线/名册/语体样本/前情提要/报告/编审 prompt 按 POV 生成；`pov_drift_issue` 在第三人称原著出现第一人称叙述时即使 editor 判 pass 也强制修订一次并写入报告「叙述人称探针」；生产红线与 StoryBrief 同样按人称生成。Rust **2338/17**（+6），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier/architecture_guard 全绿；真实数据复核 10/10 章人称判定与报告一致。**未关闭**：安装 v0.99.34 后重跑《从姑获鸟开始》10 章训练，确认 writer prompt 第三人称、POV 探针保持第三人称、门禁强制修订并在报告留证。历史（**v0.99.33：续写训练 random 策略对 MCP 源生效——每日 cron 不再固定重训第 1 章起**：服务端新到 2 个包（`f5da3cfe` v0.99.30 / 12-02 16:02 +08:00、`30762ee4` v0.99.31 / 12-03 07:42 +08:00，覆盖 11-29～12-02 23:42Z）；新增窗口 12-02 08:02Z–23:42Z（v0.99.30）0 ERROR，WARN 全为本地端点 keepalive（`127.0.0.1:11234`、`10.62.239.13:17098` 不可达/超时），唯一 ERROR 是 v0.99.31 已修的 same-scene 假冲突（安装前版本）。对账 12-02 01:00–02:27Z 的 10 章训练（chapter 11–20，v0.99.29）发现：任务 `续写训练 · 阴脉先生`（cron `0 1 * * *`）`strategy=random`、`est_total_chapters=0`，但 `fetch_chapters` 的 MCP 源直接 `start_chapter.unwrap_or(1)`，完全忽略 strategy（只有文件源走 `pick_start`），而源书 legado `get_book` 返回 `total_chapter_num=1497`——每日 cron 实际固定训练第 1–20 章。修复：MCP 源先 `resolve_mcp_book_meta`（同一次 `get_book` 同时解析 `book_url` 与 `total_chapter_num`，不增加往返），再由 `pick_start` 计算起点（`est_total_chapters` 与源总章数取小为上界，随机窗口保证 `start + want` 不越界）；取不到总章数回退配置起点并 WARN，任务日志打印「续写训练起点：第 N 章（策略 random，源总章数 N）」；`find_book_total_chapter_num` 兼容 book/candidates/直接数组，`pick_start_rolled` 供单测注入。Rust **2332/17**（+3），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier/architecture_guard 全绿。真机只读核对：legado `get_book` → `total_chapter_num=1497`、`list_chapters` → `total=1497`、index 0=内容简介/index N=第 N 章。**未关闭**：安装 v0.99.33 后观察下一次 cron 训练的「续写训练起点」落在 1–1476 随机窗口（不再是 1）；v0.99.30/31/32 的真机回归项仍见前几轮报告（需要一次导入/训练/编辑活动才能验证）；本地模型端点不可达、GPU OOM、GitHub Releases 不可达属环境。历史（**v0.99.32：日志上传加固——直连优先 + 系统代理兜底**：本机 12-03 07:42:55 / 07:44:24 两次 `[FE] ✗ upload_log_report failed`（50,491ms / 82,012ms，`上传日志包失败: error sending request for url (https://storymoss.top/api/logs/upload)`）；`log_reports/` 已有 12-02 16:02 与 12-03 07:42 两个包但历史最后仍是 12-01。复核端点正常：health 200（0.67s）、curl 直连上传 201（1.6s）、reqwest 系统代理 201/409（1.5s）。根因：reqwest 默认 `auto_sys_proxy=true` 走 macOS 系统代理（xray 10808 → vmess 节点），节点瞬时故障时请求悬挂 50–82s；`ServerClient` 裸 `Client::new()` 无 connect/总超时、无重试、无代理兜底。修复：新增 `direct_client`（`ClientBuilder::no_proxy()`）与系统代理客户端，二者 `connect_timeout=8s` / `timeout=60s`；`upload_log_package` 按「直连 → 系统代理」尝试，仅传输层错误与 5xx 换路，409 幂等重复/401/其它 4xx 直接返回；失败信息带 reqwest source chain 并保留前序路线原因，错误体按字符边界截断 200 字节。真机探测（同 reqwest 0.12.4）：`no_proxy()+8s/60s` 上传 409 1.6s、系统代理路径 201/409 1.5s；12-03 两个待上传包已上传服务端。Rust **2329/17**（+4），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**，fmt/clippy/guard/prettier/architecture_guard 全绿。**未关闭**：安装 v0.99.32 后确认日志页手动上传与自动提议上传均成功；系统代理节点抖动属环境，应用侧已兜底并记录换路 WARN。历史（**v0.99.31：日志巡检（本机 12-01/12-02，服务端 3 个包均已处理）**：①`storymoss.2026-12-02` 07:21:08 `[Ingest Step1] Attempt 1/2: JSON parse error: missing field 'sentiment'`——190 章导入书的知识抽取（prompt 7,254 字符、输出 17,469 字符、单次 98s）因模型漏一个描述性字段被判整份 JSON 失败，两次 ~100s 调用白跑；`ContentAnalysis` 唯独 `sentiment` 没有 `serde(default)`。②同日 43 次「空正文撞额度」横跨 256–4096：`[chapter-title]` 与场契约核对用 256 tokens 且无 `response_format`，旧逻辑不算结构化 → 不给声明 Reasoning 的 deepseek-v4 发 `reasoning_effort`，服务端默认 high，CoT 先烧光 256（305–328 字符）→ 空正文 → ×4 重试才出结果。③07:21:13.402/408 同一 scene 两笔 `update_scene` 相隔 6ms：第一笔成功后第二笔仍带入口旧指纹 → `scene_conflict`，前端误报「另一窗口已更新」并停止保存。修复：`SentimentAnalysis` 默认 + `#[serde(default)]`；新增 `UTILITY_TOKEN_BUDGET=1024` 与 `structured_for_reasoning_effort`（≤1024 工具型调用按结构化给 low，创作长文不变）；`persistSceneContent` 在 `await prev` 后用仍跟踪本 scene 的最新基线，跨 scene 仍不发指纹。Rust **2325/17**（+2），tsc 0，Vitest **733/3**（+1），Playwright **144/5**，fmt/clippy/guard/prettier/architecture_guard 全绿，三个改动符号 impact 均 LOW。**未关闭**：安装后确认导入不再因缺 sentiment 重跑、标题/契约核对单次通过、快速编辑不再假冲突；v0.99.30 已于 12-02 07:53Z 安装（之后 763 行 0 ERROR/12 WARN 全为本地端点保活，暂无训练可验证段摘要/裁决收口）；v0.99.27–29 仍待安装回归；Qwen 端点/GPU OOM/GitHub 不可达属环境。
> 历史（2026-12-02 / **v0.99.30：日志巡检——编辑裁决裸 JSON 不再熔断 / 导入书分层摘要不再刷屏**：服务端新增 3 个包（均 v0.99.27 / macOS，覆盖 11-25/27/28/29/30、12-01），去重后 ERROR 仅 2 条（cron 5 字段，v0.99.28 已修）。两处新应用侧问题：①`storymoss.2026-11-27`（8,782 行，2 ERROR / 981 WARN）06:40–06:42 与 06:44–06:45 两次 `EditorAuditor 第 1/2/3 轮解析失败 … missing field 'type'` 熔断，末轮 raw 是完整裁决 `{"verdict":"revise",…}`——`action_from_value` 只认 `name`/`content`，裸裁决被判格式错误，只能多两轮散文回退。②同一故事（约 190 章导入书）每次 commit 连打 18–19 条 `[segment_summary] 第N段数据不足（0/10）` 并逐段写质量债（每章 18–19 行）；全书仅第 186 章有逐章摘要，段摘要在回填前不可能生成。修复：终态裁决字段（`verdict`/`dimension_scores`/`blocking_issues`）按 `Final` 收下；新增 `has_any_chapter_summary` 短路为单条告警。Rust **2323/17**（+2），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿；`parse_action_full`/`refresh_summaries` LOW。**未关闭**：安装后确认裁决单轮收下、导入书不刷屏；v0.99.28/29 修复仍待安装验证；CoT-only 空正文/GPU OOM/端点与 GitHub 不可达属环境。）历史（**v0.99.29：日志巡检——保活探测超时被外层 guard 取消后不记失败，慢端点每 30s 重打且永不退避**：本机 v0.99.27 `storymoss.2026-11-28`（973 行，0 ERROR / 53 WARN）12:20:58–12:32:28 `keepalive model-0a2ffdd2 超时 (30s)` 连续 24 次、间隔 30.000s，12:32:51 端点 22.5s 正常应答；11-27 同签名 42 次（Qwen 21 连）、11-25 8 次。根因 `tokio::time::timeout(30s, probe_model)` 外层先于内层 30s 超时触发，取消 future 同时取消 `apply_probe_result` 记账 → 失败计数恒 0、`last_checked_at` 恒旧。修复：`HealthRegistry::record_probe_timeout`（连续失败 +1、刷新 `last_checked_at`、状态 Degraded、不写 `last_real_activity_at`），超时后按闲置 5 分钟重探、3 次后交给退避。Rust **2321/17**（+2），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿；`keepalive_due`/`run_keepalive_probe` LOW。**未关闭**：安装后确认超时不再 30s 连打；v0.99.28 cron/心跳/关系归一仍待安装验证；Qwen 端点/11234 GPU OOM 属环境。）历史（**v0.99.28：日志巡检——cron 5 字段任务从不执行 + 心跳 0 秒刷屏 + 关系类型复合值降级**：本机 v0.99.27 的 `storymoss.2026-11-27`（8,166 行，2 ERROR / 960 WARN）。①前端训练页/任务页用标准 5 字段 cron（`0 9 * * *`/`0 1 * * *`），`cron` crate 要求 6/7 字段，任务保存成功但注册失败，`续写训练 · 阴脉先生`（enabled=1）从未执行；修复 `normalize_cron_pattern` 补 `0` 秒，既有任务下次启动即注册。②`[Heartbeat] fired: elapsed=0s` 431 条（占 WARN 45%）——`tokio::time::interval` 首个 tick 立即完成且未消费；修复为先消费立即 tick，首条心跳 10s 后发出。③Ingest Step2 31 次把 `Family/Partner`、`Negotiation/Rival`、`PotentialEnemy`、`敌对/控制`、`同伙分账/推诿`、`同门师兄妹` 等可归一值降级 `RelatedTo`；修复新增 `normalize_relation_type`（英文枚举/同义词 + 复合后缀 + 中文关键词），Step2 prompt 改显式枚举并禁止组合自造。Rust **2319/17**（+5），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿；`parse_cron_schedule`/`de_relation_type_lenient` LOW。**未关闭**：安装后确认既有 cron 任务注册并触发、0s 心跳归零、复合关系落对应枚举；Qwen keepalive/GPU OOM 属环境。）
> 历史（v0.99.27：修复任务心跳与 finish 的落库竞态**——v0.99.26 tag 构建 macOS `rust-check` 唯一失败 `test_reporting_llm_heartbeats_and_finish`（`0 ≠ 1`）暴露真实时序：`heartbeat` 是 `spawn_blocking` fire-and-forget，`finish` 另起阻塞任务写完成状态，后到的心跳被 `UPDATE … WHERE status IN ('running','waiting')` 静默丢弃，`turn_count` 少计（历史多轮 tag 的 reporter heartbeat flake 即此）。修复：`TaskReporter` 登记未落库心跳句柄，`finish` 先 `drain_heartbeats()`（每个上限 5s）再写完成状态；心跳仍不阻塞 LLM。Rust **2314/17**（+1），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿；`gitnexus impact` `TaskReporter::finish`/`heartbeat` MEDIUM（各 5 个直接调用方，签名不变）。**未关闭**：v0.99.27 tag 构建确认 macOS 转绿、`latest.json` 更新。）
> 历史（v0.99.26：日志巡检——保活探测闲置降频 + 探测提示词缓存——本机 v0.99.25 一天日志 0 ERROR，但 33,819 行里约 29,000 行（86%）是健康探测：`prompt_len=33` 探测 15,529 次（含付费远端 deepseek-v4 10,413 次）、`response_len=2` 完成 13,700 行、`[AppConfig] Loaded from SQLite` 3,324 行，真实生成仅 **45 次**；WARN 907 条中 685 条是 keepalive 失败（两端点 5–7% 抖动）。①`run_keepalive_probe` 改为 `keepalive_due`：只保活 Healthy/Degraded，连续失败 ≥3 交给退避重试，闲置模型 5 分钟一次、活跃模型 10s 一次；②`HealthRecord.last_real_activity_at` 仅真实调用写入；③`ProbePromptCache`（60s TTL，Arc 共享）。Rust **2313/17**（+5），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：安装后观察探测与 `AppConfig` 读取下降。）
> 历史（v0.99.25：日志巡检修复——Windows v0.99.14 日志包显示健康探测「退避重试」三模型各 93–97 次跨 24h、退避恒为 30s：`probe_model` 对调用失败返回 `Ok(success=false)`，调度器只判 `Err` 把失败当成功；改为按 `ProbeResult.success` 判定并按 30→60→…→3600s 退避，启动/keepalive 同步按真实结果记 warn。自动上传错误计数增加行级时间过滤（`creative_workflow.log` 只追加，旧实现把 11-08–11-17 的 20 条旧 ERROR 当成「新错误」）。Step2 知识生成对枚举外关系类型（真机 `同门师兄妹`）降级为 `RelatedTo`，不再整段 JSON 失败。Rust **2308/17**（+4），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：安装后复测退避递增与探测日志量、自动上传只计真新错误。）
> 历史（v0.99.25：日志巡检修复——Windows v0.99.14 日志包显示健康探测「退避重试」三模型各 93–97 次跨 24h、退避恒为 30s：`probe_model` 对调用失败返回 `Ok(success=false)`，调度器只判 `Err` 把失败当成功；改为按 `ProbeResult.success` 判定并按 30→60→…→3600s 退避，启动/keepalive 同步按真实结果记 warn。自动上传错误计数增加行级时间过滤（`creative_workflow.log` 只追加，旧实现把 11-08–11-17 的 20 条旧 ERROR 当成「新错误」）。Step2 知识生成对枚举外关系类型（真机 `同门师兄妹`）降级为 `RelatedTo`，不再整段 JSON 失败。Rust **2308/17**（+4），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：安装后复测退避递增与探测日志量、自动上传只计真新错误。）
> 历史（v0.99.24：训练报告通用规则提升层 + 生产回归探针**——新增 `agency/training_rules.rs` 与 V165 `training_rule_promotions`，从训练报告维度均分/通用信号提取 8 类不书名/人名/情节的规则，按 key 去重累计；`ProductionStatic` 注入 writer/gate/auto_write 规则块（1800 字/8 条）；批量/单章/genesis 装配后运行 `[ProductionProbes]`（文风/AI 腔/主线/承接/推进/口吻/节奏/钩子）；旧报告升级时幂等补齐。Rust **2304/17**（+5），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：真机训练→生产续写验收。历史（v0.99.23：续写训练能力全量复用**——新增 `agency/production_context.rs`，从故事大纲/CHAPTER 合同/卷纲/Blueprint 派生生产主线投影，从前文 scene 抽取语体样本/基线并确定性构建 StoryBrief；`write_chapter`/`write_beat_once`/修订/章纲/GateRunner/`evaluate_gate`/genesis fastpath/后台 QC 全部接入，生产默认直连编审 JSON，genesis 自动绑定题材推荐风格 DNA，生产写作红线 9 条。批量主线只有首章用「下一节点」，后续章用合同/卷纲 beat。Rust **2299/17**（+9），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：真机创世首章与普通续写复测。历史（v0.99.22：v0.99.21 真机验证通过——10 章训练报告 `018e787e`（13:20–14:12）加权 **0.734**（历轮最高：v0.99.16 0.729、v0.99.20 0.689、v0.99.17 0.7175），style **7.01**、plot **7.67**、voice **7.11**、pacing **7.17**、hooks **7.28**、承接 8.9、`reference_gap` **7.07**（最初问题轮 2.9）；编审 **6 pass / 4 revise / 0 unavailable**（上轮 1/9/0）；质量门 3 通过/7 修订/0 降级；主线探针 9/10 ✓；10 章全部落库 2.7–3.8k。强项：承接近乎无缝、主线节点与真实章顺序高度重合（145/150/151 几乎逐一对应）、148「妖孽，看我法宝」与 151 碑线/152 身世按 voice_cues/mainline 落地。**仍未根治**：146 小梅诊室试探被改村口跪求、149 玉碟敕神/宋辨经考据压成三件套、147 周成荤腔纯情化、148/152/153 偶发格言/预告腔；文风漂移探针句长仍 9.6–14.0（原文 19.2）。测试 **2290/17**（文档验证版，数量不变），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：146/149/147 三类软组织问题需下一轮训练验证；空稿重试已生效（writer 空 content 未再导致整章缺失），模型 CoT 仍偶发。
> 历史（v0.99.21：创作 effort 回滚 + 封顶空稿降 effort 重试 + 文风门禁建议化——v0.99.20 报告 `21b15629` 0.689/style6.75/voice6.5，低 effort 让 10/10 编审可用但压低声口；144 editor style8 被确定性 style gate 强制修订后报告 style 6.5；空 content 因 writer 32768 封顶且重试条件 `<cap` 失效。本版创作 effort 回滚、封顶空稿重试并临时 low、style/AI 腔 issue 只在 editor 已判修订且 style<7 时并入。Rust **2290/17**，tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：10 章训练复测。
> 历史（v0.99.20：推理模型创作调用默认 low**——v0.99.19 真机启动段 12:05–12:08 连续 5 次 writer 空 content，prompt 37,899 tokens、completion 29,773–31,978、finish_reason=length；writer 32768 已封顶，×4 重放无余量。本版 default_reasoning_effort 对 Reasoning 模型结构化与创作都 low。Rust **2290/17**（数量不变），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：10 章训练复测。
> 历史（v0.99.19：训练二次收敛**——v0.99.18 报告 `29f3107d`（0.7169/style 6.875/voice 7.125/`reference_gap` 6.5/主线探针 9/10 ✓）显示 voice 回升但句长仍 11.3–13.0，149/150 纪年与玉碟、146 时间线硬伤；gate 2 通过/8 修订，144 因第一人称正文无「周成」判 POV 缺失、动作钩「把门关上」不被识别。本版 POV 接受第一人称、钩子证据词扩容；语体样本 1 口语+2 叙述（compact 1+1），句长阈值 0.75×、口语 0.65×、比喻 >3/千字。Rust **2290/17**（+1），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：10 章真机复测。
> 历史（v0.99.18：训练「声音」修复**——v0.99.17 报告 `5a3fb41e`（0.7175/`reference_gap` 6.5/主线探针 9/10 ✓/style 6.95/voice 6.85）证明叙述长句样本生效（144 句长无报警、145/147/148/149/150/152/153 11.6–14.2），但 editor 仍判冷硬 noir/铺陈明喻、市井碎嘴下降；145 立威丢失吐烟定身机制、148/151 关键台词与身体反应套语未被逐章 gate 抓住、146 夜总会写成吧台/门厅触发误判修订。本版 `MainlineBeat` 增 `key_turn`/`voice_cues`，地点匹配加场景同义词，`style_probe::ai_ism_issue` 单章判 AI 腔并接入 gate，语体样本全章节取最高 2 口语+1 叙述，红线每章 3 处碎嘴/比喻≤3，risk/emotion 证据词扩容。Rust **2289/17**（+4），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：10 章真机复测。
> 历史（v0.99.17：训练文风硬核对**——v0.99.16 真机 10 章报告 `7b878237` 主线已修复（`reference_gap` 2.9→6.67、主线探针 9/10 ✓、AI 腔未检出），但文风漂移探针显示句长 9.5–13.3（原文 19.2）、口语词 1.1–1.4/千字（原文 3.3），149 章 editor 判 style 5。根因是原样本只抽口语/对白段落，模型越写越短；editor 对多数章 style 7 放行。本版在原文语体样本中加入「叙述样本」（平均句长不低于基线、对白 <25%，首/中/尾章各一段），并要求两类样本都模仿；新增 `severe_drift_issue`（句长 <0.65×基线 + 口语词 <0.6×基线，或对白低 20pt、比喻 >2.5×基线）与 coordinator `with_style_baseline`/gate `style_issue`，训练中即使 editor 判 pass 也强制修订一次，修订直出带原文样本。Rust **2285/17**（+2），tsc 0，Vitest **732/3**（数量不变），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：用 v0.99.17 重跑同一 10 章训练，确认句长/口语词漂移收敛、149 类冷硬章减少，且强制修订不拖出 deadline；连续两轮观察。
> 历史（v0.99.16：日志巡检三处应用侧收口**——日志包 `14356f2f`（v0.99.14 / macOS，11-22～11-24）自身窗口 0 条 ERROR，3 次 `check_update` 与 1 次 `scene_conflict` 均为 v0.99.13 前旧记录。①**GPU 容量路由单位错配**：11-24 连续 8 次 Qwren127 OOM，每次学习都存服务端 token（中文约 0.71 token/字），闸门却按 `chars/2` 比较，学到的上限永远够不到，v0.99.2 的路由从未生效；改为按客户端估算折算，`prompt_tokens_est` 计入 system prompt，所有容量闸门同口径。②**记忆探针短语误报**：报告列出 `往桌上一/周老师/明天中午/穿灰夹克/一件事/两半灰/三道横/出一点/半根烟/指甲盖/摸出烟`；新增首字介词/动词/数词过滤、时间词、称谓后缀与器物收尾。③**trace 永久 running**：6 条训练 trace 重启后仍为 running；`TraceStore::new` 启动同步清扫超过 30 分钟的遗留 running（关闭步骤、写 failed 与中断原因），多实例安全。本版同时包含上一轮未发版的 v0.99.15（原著主线投影 + 原文语体样本常驻）。Rust **2283/17**（本轮 +4，含 v0.99.15 的 +11），tsc 0，Vitest **732/3**（数量不变），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿，gitnexus impact 三个符号均 LOW。**未关闭**：安装后重跑 10 章训练，确认 Qwren 大 prompt 只学一次并按容量跳过、报告探针无上述短语、重启后旧 trace 不再 running。
> 历史（v0.99.15：续写训练原著主线投影 + 原文语体样本常驻**——11-24 两轮 10 章训练（`d5f75064` 总分 0.696 / `900d60ef` 0.706）编审反复点名「原著主线被弃：144 章把福摩萨推明日，之后另起老曹—法林寺—三理教平行支线」「风格逐章冷硬 Noir、碎嘴自嘲与市井诙谐持续稀释」。根因不是模型不听话：①沙盒故事大纲的「下一节点」只由 134–143 上下文归纳（「就地审问伪装护士」），writer 按硬大纲把原书 144 章「去福摩萨找邵卫江」推迟；②`style_dna_applied=true` 时只注入 StyleDNA 六维指标，原文语体样本仅在上一轮 style<6.0 才注入，10 章批量每章只喂上一章生成稿，风格逐章自我稀释；③节拍卡仍用上一章 cast（杨晓雯），章契约要求正文出现她，正确主线的章也被规则复检打回修订。本版新增 `agency::mainline`：真实后续章逐章摘要→逐章硬任务/关键要素/must_terms，写进沙盒故事大纲并通过 builder 注入章纲、writer、gate（gate 确定性缺失时强制修订一次），生成后做主线落地探针；新增 `agency::style_probe`：原文语体样本+量化基线（句长/对白/第一人称/口语词/比喻）每章常驻，并输出文风漂移/AI 腔确定性探针；`SceneBeatCard::align_to_mainline` 用主线人物/地点/推进节点覆盖陈旧节拍卡；训练红线补市井自嘲、反冷硬、反 AI 腔、开章赌注与单一强钩；批量 premise 去掉「第N章起」避免 editor 直连 JSON 纠结章号。真机 18:17 训练已确认第 144/145 章按「福摩萨—邵卫江」主线落地，editor 门禁 comment 直接写「主线事件全部实现：报赵开来之名、直呼邵卫江、包厢围攻…」。Rust **2278/17**（+11），tsc 0，Vitest **732/3**（数量不变），Playwright **144/5**（全量复跑）；fmt/clippy/guard/prettier 全绿。**未关闭**：完成本轮 10 章训练报告，确认主线落地探针逐章 ✓、文风漂移/AI 腔探针下降、报告总分与 reference_gap 回升。
> 历史（v0.99.14：续写训练沙盒章号沿用原书**——训练沙盒 `1122-1829` 上下文 scene 1–10 对应原书第 134–143 章，续写落库却是第 11/12 章（自动取名「第十一章 朱砂印与二八车」「第十二章 半盒烟换一句大河村」），10 份报告 `generated_chapter` 全为 11。`seed_scenes` 用 `(i+1)` 丢弃源章号、续写起点固定 `context_n+1`，报告/总评按内部序号派生。本版 scene/chapter 序号改原书真实章号，新增 `sandbox_continuation_start`（续写首章取真实后续基准首章，143 章后起续写 → 第 144 章），指令/报告/总评章号统一。Rust **2267/17**（+2），tsc 0，Vitest **732/3**（数量不变），Playwright **144/5**（全量复跑）；fmt/clippy/guard/prettier 全绿。**未关闭**：安装 v0.99.14 后重跑同一 10 章训练，确认新沙盒第 144 章起、报告 `generated_chapter=144`；旧沙盒不迁移。
> 历史（v0.99.13：切章 CAS 基线与更新检查裁决**——v0.99.10/macOS 日志包 `db37e769`（11-17～11-22）27 条 ERROR：10 次 `scene_conflict` 全部发生在切章后 10–50ms，冲突对象都是上一章 scene——`persistSceneContent` 等 `await prev` 之后才读共享基线，切章已把基线换成新章正文，上一章保存拿错指纹 → 误报「另一窗口更新」并丢末次编辑；`check_update` 12 次 + `install_update` 3 次假失败——GitHub 源不可达（实测请求返回空）、官网明确「无更新」，旧裁决仍整体报错。本版把基线改为 `SceneBaseline{sceneId, content}` 并在入口同步捕获，跨 scene 不发指纹、在途保存不覆盖新章基线，视觉空稿不写库（后端忽略正文但返回命中 1 行，旧实现会把基线写成空稿导致永久冲突）；更新检查改为「有源给出确定结果即采用」，另一源失败降为 `warning` 日志，所有源都失败才报错；`install_update` 无更新时返回准确文案。1,403 次空正文冷却经核对全部来自真实调用（探针不写冷却计数），v0.99.11 已覆盖；本地模型连接/GPU 容量属环境。Rust **2265/17**（+2 净增），tsc 0，Vitest **732/3**（+4），Playwright **144/5**（全量复跑）；fmt/clippy/guard/prettier 全绿。**未关闭**：安装 v0.99.13 后连续切章确认不再出现 `scene_conflict`、末次编辑不丢；官网无更新时不再报错。
> 历史（v0.99.12：续写训练真机复盘**——11-22 的 10 章训练（报告 `aa70a919`，总分 0.688 / 承接 9.1）编审 6 章判修订，但报告「0 章修订 / 7 章判修订但修订未完成」：修订只要 tool_loop 正常结束就记账、模型没写黑板也算完成；v0.99.11 重跑时单章修订 prompt 约 30k 字符（15k tokens），24 分钟仍未完成。同日重启后当日 tracing 从新进程第一行开始，`cleanup_old_logs` 条件写反导致启动删掉刚写入的日志；确定性 cast 兜底按出场顺序把「大波浪卷女人」标成主角，brief「我/主角/周成」并存，编审把主角姓名判成配角；记忆探针仍报器物碎片。本版修正日志保留条件、主角只认原文自称并合并「我/主角/阴脉先生」、训练修订改为完整正文+问题直出并校验「不同且 ≥300 字」、LeadWriter 写作上限 2 稿且 round-2 跟随直连 JSON、修订变差回退首稿、探针长串优先+称谓/器物收尾过滤、红线补身份/配角互动/禁用比喻排比。Rust **2263/17**（+10），tsc 0，Vitest **728/3**（数量不变），Playwright **144/5**（全量复跑）；fmt/clippy/guard/prettier 全绿。**未关闭**：安装 v0.99.12 后重跑同一 10 章训练，确认「主角：周成」、修订完成数 >0、探针无器物碎片、重启后 tracing 保留；直出修订成功率需连续两轮观察。
> 历史（v0.99.11：模型调度止血**——本机实机对账确认 writer 只申请 8192 输出、推理模型 CoT 吃满后空正文（`finish_reason=length`），08:38–08:44 连续 8 次被判主创熔断；`LlmProfile.reasoning_effort` 从未发送；`candidate_count=1` 时一次空正文冷却唯一候选 10 分钟。本版解析 finish_reason/reasoning tokens，撞额度 ×4（封顶 32768）重试一次；创作角色输出上限 8192→32768；打通 reasoning_effort（JSON 默认 low、未声明 reasoning 的端点不发送）；全冷却恢复候选兜底；keepalive/pre-call 探测 5s/4 tokens → 30s/64 tokens，空正文告警 60s 节流。本机 mlx-serve 同步换 mixed-4-8bit/ctx 65536/os-reserve 8G/batching：15-token 200、12.6k prompt 6.9s、并发 2 总 3.56s vs 串行 4.45s、空闲内存 8.2→23.6 GB。Rust **2253/17**（+8），tsc 0，Vitest **728/3**（数量不变），Playwright **144/5**（全量 141 + 3 个 1024×768 视口用例因与 Rust 单测并行抢 CPU 超时，空闲后该 spec 75/75 复跑通过）；fmt/clippy/guard/prettier 全绿。**未关闭**：安装后重跑 10 章训练确认 writer 空正文归零；`app_config.Qwren127` 仍写旧模型名与 11234（mlx-serve 不校验 model 字段，旧名仍可服务），方便时可改为 `mixed-4-8bit` + 直连 11235 并重启以绕过单并发代理。

> 历史（v0.99.10：训练报告/标题落库/记忆探针收尾**——11-21 本机 v0.99.9 两轮 10 章训练（`f8119c97` 总分 0.86 / 承接 9.9 / 编审 10/10；`e51f6033` 总分 0.65），暴露三处应用侧问题：①报告写「0 章质检降级（编辑审计未完成，已放行保产出）」自相矛盾；②第一轮第 12/13 章自动取名报 `database is locked`、标题缺失（Deferred 事务在 WAL 下先读后写升级锁返回 BUSY_SNAPSHOT，不走 busy_timeout）；③记忆探针误报白名单长词碎片（宏达投/达投资）、同一串重叠窗口（深蓝夹/蓝夹克）与方位/虚词短语（条案上/像是有/缕青烟）。本版让降级说明只在确有降级时出现、标题写回改 Immediate 事务、探针按白名单子串/重叠窗口最长串/方位字收尾过滤。Rust **2245/17**（+1），tsc 0，Vitest **728/3**（数量不变），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装后重跑同一 10 章训练，确认训练并发落库时自动取名不再 DB_LOCKED、报告降级文案消失；推理模型空 content / tool_loop 熔断 / 章节大纲 0 字符仍属模型环境。

> 最后更新: 2026-11-21（**v0.99.9：训练报告与编审裁决健壮性**——11-20 真机 10 章训练总分 0.70（承接 9.1、编审 10/10 可用），但仍有 2 章质检降级；日志显示模型返回合法 JSON 却被判解析失败——`EditorVerdict.suggestions` 只接受字符串，模型按 `blocking_issues` 同形返回对象数组。本版让 `suggestions` 接受字符串/对象/单值、`score` 接受数字字符串、`dimension_scores` 忽略 null；诊断维度 `reference_gap` 不再进入短板/跨章阈值句/下一轮空修正；记忆探针输出可读线索描述并过滤跨词边界垃圾专名。Rust **2244/17**（+6），tsc 0，Vitest **728/3**（数量不变），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装后重跑同一 10 章训练，确认质检降级 → 0、下一轮改进不再出现空「原书差距」行。

> 最后更新: 2026-11-20（**v0.99.8：章节标题统一**——历史库/训练沙盒同时存在 `第 134 章`、`第12章`、裸标题、中文数字四种形态；新增 `utils::chapter_title`（中文数字转换/前缀解析/标题格式化/源标题提取），`parse_chapter_number` 支持阿拉伯、中文、空格与带后缀，`canonical_chapter_title` 改中文数字，训练源章标题从正文首行恢复，自动取名写「第二章 雨夜叩门」，幕前 `displayChapterTitle` 统一展示「第二章 铜钱与脚印」，V164 迁移归一旧库 chapters/scenes.title。Rust **2238/17**（+7），tsc 0，Vitest **728/3**（+3），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装后重启确认 V164 迁移当前库标题；重跑训练确认沙盒上下文「第一百三十四章 …」、生成章「第十一章 …」。

> 最后更新: 2026-11-20（**v0.99.7：续写训练 v0.99.6 真机复盘修复**——真机 10 章训练总分 0.683（承接 8.89、情节 7.0），但 0 通过/0 修订/9 章质检降级、10 章仅 1 行门禁记录；`agency_editor` 失败 40/成功 9，editor tool_loop 连续解析失败后散文回退也失败，Ds10/deepseek-v4 CoT-only 空正文、Qwren GPU OOM；第 17 章起 run deadline（10×240s+120s）触发。本版训练编辑审计直连 JSON（带参照资产 + CoT JSON 提取，成功跳过 tool_loop）；失败门禁统一落 `editor_gate_records`；批量 deadline 600s/章+600s、上限 4h；`chapter_chars` 进度显示真实字数；世界观/角色用逐章事实 + grounded cast 确定性兜底；编审第三次 2500 字短采样 + `CreativeWriting` 路由。Rust **2231/17**（+6），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装 v0.99.7 后重跑同一 10 章训练，确认审计 10/10 可用/降级 0、门禁记录 10 行、后 4 章不撞 deadline、进度真实字数、世界观/角色非空、编审 unavailable=0。

> 最后更新: 2026-11-20（**v0.99.6：批量/续写训练 trace 终态收尾**——v0.99.0 日志包中 11-17 的 250 步、11-18 的 530 步训练 trace 在结束 1 天后仍为 `running`；v0.96.1 的 `RunTraceGuard::finish` 只覆盖创世/续写/单角色，`run_continue_batch_body`（批量续写/导演分批/续写训练共用）漏了收尾。批量路径改为按结果与取消标记写 completed/failed/cancelled，与 `agency_runs` 同源；状态判定抽纯函数 +1 单测。Rust **2225/17**（+1），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装后在「运维 → Tracing」跑一次批量续写，确认新 trace 不再停在 running。

> 最后更新: 2026-11-20（**v0.99.5：用量统计幽灵 cost 列 + 功能使用命令未注册**——日志巡检 v0.99.0/macOS 包（11-19 上传，41 ERROR/24 WARN）：①`get_llm_call_stats`/`get_llm_usage_by_role` 查 `llm_calls.cost`，该表从未有 cost 列，用量页每次报 `no such column: cost`（11-14 实锤）；改为只聚合次数/token，`total_cost` 恒 0，`'global'` 恢复跨故事汇总；②前端 `get_feature_usage_stats` 调用的命令从未注册，功能使用页签恒报 `Command not found`（11-14 实锤）；新增命令并注册（默认 30 天、限幅 1–365）。Rust **2224/17**（+4），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装后打开数据洞察确认两个页签不再报错；`check_update` 平台/网络失败结合发布清单复核。

> 最后更新: 2026-11-19（**v0.99.4：官网 Release 保留策略 5→3**——v0.99.2 三平台构建成功但 `upload-to-website` 在 macOS `.sig` 报 552 Disk full；retention=5 且服务器正好 5 版，pre-upload cleanup「nothing to clean up」，官网 latest.json 停在 0.99.1。脚本默认 `RELEASE_RETENTION_COUNT` 5→3、Cleanup Releases keep 默认 5→3；Cleanup keep=3 已释放空间，v0.99.2 上传 job 重跑中，v0.99.3/v0.99.4 按新策略上传。**未关闭**：确认官网 latest.json 最终版本与 macOS 更新包签名校验。

> 最后更新: 2026-11-19（**v0.99.3：训练 compact/blind/probes + brief 预览 + 模型 GPU 诊断**——v0.99.2 剩余 P1/P2 收口：compact prompt（预算 6000/brief 2200/ledger 600/progress 900）、训练页盲测与紧凑勾选、资产逐章进度（35→40）、记忆探针（人物留存/线索未推进/地点跳切/疑似新专名）、V163 摘要缓存 30 天 TTL、`training_get_story_brief` 报告详情预览、`ModelHealthReport.prompt_limit_tokens` 模型页诊断。Rust **2220/17**（+5），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：真机复测 compact Qwren OOM=0、blind A/B、资产逐章进度、brief 预览、模型页 GPU 上限。

> 最后更新: 2026-11-19（**v0.99.2：续写训练资产分阶段 + 网关容量路由 + 进度/评分口径收口**——v0.99.1 真机报告 0.63/承接 7.2 验证长程记忆有效，但资产重建仍失败（deepseek-v4 CoT-only 23k completion、Qwren127 GPU OOM 16,781 tokens、Ds10 空）、brief 2042 字首尾摘要/0 白名单/0 cast；网关 147 writer 调用 55 次失败；确定性摘要漏第 142 章 81% 的邵卫江；编审把原书后续差距混进 continuity（16/17/20=1/2/2）；任务 40% 停 45 分钟；gate 3 降级/1 未修订。改为逐章摘要（小 prompt/并发 3/V163 缓存）→ 聚合 brief（只喂摘要）；JSON mode 补全 reasoning 截断 JSON；GPU OOM 学习 `prompt_limit_tokens≈N*Y/X` 并按 prompt 跳过本地小模型；确定性事件摘要（首/中段冲突句/尾）；batch progress sink 每章写 progress/log/heartbeat；judge continuity 只对沙盒上一章，新增 reference_gap 分列；blind 反馈模式过滤真实后续节点。Rust **2215/17**（+12），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装 v0.99.2 后真机重跑 10 章训练，确认资产两阶段/缓存、brief 中段铺垫、Qwren 大 prompt OOM=0、进度逐章推进、承接/reference_gap 分列；blind A/B。

> 最后更新: 2026-11-19（**v0.99.1：续写训练长程记忆**——11-18/11-17 两轮 10 章训练分别 0.40（承接 3.1）与 0.24（承接 1.2），编审结论「缺乏长程记忆」。复核代码与库：资产重建即使产出 10 条逐章梗概，writer 进度块只读最近 3 章正文末 220 字；第 11 章后 `scene_outcomes` 更把上下文替换成 3 条 outcome；planner 只读 3 条梗概且 1400 字承接锚点在 3200 字 directive 之外；11-18 资产失败后 `ensure_story_outline` 用「正文头 600 + 尾 1800」生成「第 134 章单章回顾 + 下一拍规划」，截到 1200 字冒充故事大纲。新增 `story_briefs` V162 与 `StoryBrief`（逐章事实/未结线索/人物态/设定白名单），资产重建落库时同时写 `scenes.outline_content` + brief（失败用原文首尾确定性兜底）；训练续写前 `ensure_story_brief + ensure_deterministic_outline`，`with_assets_seeded(true)` 跳过 `ensure_assets` 伪大纲；`render_continue_assets` 把前情提要放 protected 稳定区最前，预算 6000→9000（有 memory 时）；`progress_lines_from_parts` 全量逐章梗概（最近 12 章/1600 字）+ outcomes 补充；planner 单独注入 brief + 上一章结尾；批次滚动账本（gate∥writer 并发时在途 n-1 先入账）；编审参照资产同样注入前情提要；红线引用白名单/未结线索；0 角色时也注入「第一人称不得另起姓名」。Rust **2203/17**（+12），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑），fmt/clippy/guard 全绿。**未关闭**：安装 v0.99.1 后真机重跑《阴脉先生》134–143→144–153 的 10 章训练，确认报告「长程记忆」行 10 章全部进入 prompt、承接/情节回升、无新体系名词。

> 最后更新: 2026-11-18（**v0.99.0：续写训练「跨章复制/原地踏步」根修**——复核本机最新训练报告与数据库：scene 13/14、16/17、19/20 正文哈希完全相同，黑板 draft 11–20 本身连续，但落库 scene 依次是 draft12、13、14、14、16、17、17、19、20、20（draft11/15/18 未装配）。根因是 `handle_gate` 修订轮熔断后按「黑板任意最新稿」兜底，并行批量里取到的是下一章；新增 `draft_chapter_number` + `latest_draft_for_chapter`（只接受本章 `item_type=chapter` 草稿），`revision_draft_with_fallback` 第 2 层同步收敛。训练侧新增 5 条写作红线（设定/语体/推进/承接/设定白名单，章纲规划可见 + 锚点后压轴）、资产重建字段顺序前置 + 逐章梗概首尾兜底、跨章复制检测（相同/开头 120 字复述判不可用）、质量门逐章单一归类并显式「判修订未完成」计数；writer/修订 prompt 增加一次成稿纪律，正文首行章名落库前裁掉。Rust **2191/17**（+10），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装 v0.99.0 后真机重跑同一 10 章训练，确认 scene 11–20 与 draft 11–20 一一对应、无相邻章重复、承接/情节分回升；风格与自创设定红线需连续两轮观察。

> 最后更新: 2026-11-18（**v0.98.9：任务进度与执行日志展示不一致**——任务列表 5s 轮询已把头部进度刷到 40%，但 `useTaskLogs` 只在 `task-status-changed` 时失效，运行中的 `task-progress` 事件无人消费，展开的日志面板一直停在展开时刻的「进度 5%」。新增 `useTaskProgressSync` 在 App 顶层订阅进度事件，同时失效 `['tasks']` 与 `['task_logs', task_id]`；后端本就同 now 写进度/心跳/日志，刷新后两者一致。Vitest **725/3**（+2），tsc 0，Playwright **144/5**（全量复跑），Rust 数量不变（前端-only），fmt/prettier/guard 全绿。**未关闭**：安装 v0.98.9 后展开运行中的续写训练任务，确认日志随阶段实时推进且与头部进度一致。

> 最后更新: 2026-11-18（**v0.98.8：日志自动上传提议链路根修**——官网日志包列表连续多日为空、本机 11-11 后无新包且从未生成 `log_upload_state.json`；定位到 `maybe_propose_log_upload` 把 `app_data` 根目录传给 `count_recent_errors`（日志实际在 `app_data/logs/`）、匹配前缀写 `storymoss.log`（滚动文件实为 `storymoss.YYYY-MM-DD`）、tracing 按纯文本 ` ERROR ` 匹配（生产为 JSON `"level":"ERROR"`）——错误计数恒 0，自动提议永不触发。新增 `log_scan_dir` 契约 + 三源匹配修复（兼容 legacy/开发 compact），本机 11-17 日志 100 条 ERROR 修复后可识别。Rust **2181/17**（+1），tsc 0，Vitest **723/3**，Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装 v0.98.8 后真机确认启动弹窗与官网上传；仅开幕前窗口时提示可能延迟 24h（已记录改进建议）。

> 最后更新: 2026-11-17（**v0.98.7：续写训练报告驱动修复**——本机 9 份《阴脉先生》报告复核后，修复批量续写「gate(n-1)∥writer(n) 时 DB 只有 n-2」的在途承接断裂（PriorChapterContext 进入 writer+章纲）、编辑审计熔断/降级放行冒充通过（轮数/输出额度/内嵌直裁/报告分离）、StyleDNA 未进入续写 prompt、训练生成正文反灌资产造成的幻觉回灌；训练指令携带权威名册并过滤上一轮幻觉建议，编审/总评改 JSON mode+截断修复。Rust **2180/17**（+8），tsc 0，Vitest **723/3**，Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装 v0.98.7 后真机复跑 10 章训练，确认连续承接、编审 10/10 可用、报告区分质检降级与下一轮分数回升。

> 最后更新: 2026-11-15（**v0.98.6：docs-guard 重跑比较修复 + macOS 公证恢复**——`PREV` 只选稳定 tag，排除 `vX.Y.Z-nightly`，修复 nightly 与稳定 tag 同 commit 时 diff 为空误判文档未更新；Apple 协议续签后重新发版。Rust **2172/17**（数量不变），tsc 0，Vitest **723/3**，Playwright **144/5**，Swift MCP 29/29。**未关闭**：确认 v0.98.6 macOS 公证、官网上传与 updater 校验成功。

> 最后更新: 2026-11-14（**v0.98.5：训练源章节缓存 + 栗子读书 MCP 读竞态服务端修复**——新增 V161 `continuation_training_chapter_cache`（server_id + book_ref + chapter_index），MCP 取章先命中缓存再调用，任务日志记录命中/新读；栗子读书 v0.14.26 在 accept 后清除客户端 socket 继承的 O_NONBLOCK，header/body 分次到达不再误判「请求不完整」，SO_RCVTIMEO 180s 阻塞读。Rust **2172/17**（+2），tsc 0，Vitest **723/3**，Playwright **144/5**，Swift MCP 29/29。**未关闭**：真机复跑训练确认次轮缓存全命中；缓存暂不自动过期。

> 最后更新: 2026-11-14（**v0.98.4：Legado 回环 HTTP「请求不完整」重试**——本机续写训练 15:26 两次在 `get_chapter_content` 报 400/-32600；实测 Legado MCP reader 在 accept 后立即读请求，客户端 connect 与 write 之间延迟 ≥1ms 即判 body 未到达。新增 `is_request_not_executed_error`（JSON-RPC 未解析、工具未执行）→ 回环 `tools/call` 安全重发一次；客户端把同类 400 纳入只读工具瞬时故障重试，写工具不重发。Rust **2170/17**（+3），tsc 0，Vitest **723/3**，Playwright **144/5**。**未关闭**：真机复跑训练取章 20 章、编审与报告落库。

> 最后更新: 2026-11-13（**v0.98.3：训练风格 DNA / 资产重建的推理模型 JSON 容错**——真机 deepseek-v4 风格 JSON 在 556 字处截断、资产重建 content 全空而 reasoning_content 7770 字；新增 `utils/json.rs`（`extract_last_json_object` + `complete_truncated_json`）；OpenAI 适配器仅在 JSON mode 下从 CoT 提取最终 JSON；风格分析 JSON mode + 4096→8192 两次尝试 + 截断 salvage；资产重建 JSON mode + 8192 + 截断修复/空 bundle 拒绝。Rust **2167/17**（+14），tsc 0，Vitest **723/3**，Playwright **144/5**。**未关闭**：真机复测同书训练风格/资产重建与报告落库。历史（v0.98.2：agency run 级 token 硬熔断暂停**——续写训练 10 章批量此前共用一个 300k run 预算，writer/gate/修订/装配累计到 314,545 时在编审阶段报「预算耗尽」，整条管线判死；现按用户要求 `AgencyBudget::check()` 恒放行，`tokens_used` 记账与检查点/成本观测保留，恢复限制只需在 `check()` 内比较 `token_budget`。Rust **2153/17**（测试数不变，熔断用例语义反转），tsc 0，Vitest **723/3**，Playwright **144/5**。**未关闭**：真机复测 10 章训练完成、逐章编审与报告落库。历史（v0.98.1：本地书籍训练源取章起点修复**——`file` 源 1-based `start_chapter` 此前直接当 0-based 切片索引，跳过指定章并整体错一位；新增 `file_slice_bounds` 做 `start-1` 转换与越界可操作错误，章号标签 `start+i`；MCP 源与第 1 章起不受影响。Rust **2153/17**（+1），tsc 0，Vitest **723/3**，Playwright **144/5**。**未关闭**：真机复测本地/MCP 完整 10 章训练链路。历史（v0.98.0：续写训练多章化 + 编审 Agent 全面对比 + 报告驱动优化**——`TrainingPayload` 拆 `chapter_count`/`continuation_chapters`（默认 10+10），训练一次连续续写 10 章并对比原书后 10 章；每对逐章调用编审 Agent（`agency_editor_auditor_system`）六维+承接裁决，再做跨章总评生成《续写质量分析报告》；`load_training_feedback` 读取上一轮维度均分，低分维度自动加码本轮修正（承接 1400 字锚点/强制风格锚点/钩子与节奏要求）；V160 报告表加续写章数、真实基准章与逐章编审 JSON；训练页新增续写章数配置与逐章对比表。Rust **2152/17**（+7），tsc 0，Vitest **723/3**，Playwright **144/5**。**未关闭**：真机复测完整 10 章训练全链路；长批量续写在模型配额波动下的稳定性。历史（v0.97.0：Gate 单一权威 + 导航单一 registry**——V159 给 `editor_gate_records` 加 `run_id`，后台 QC 早/晚于 finish 都幂等回填 `run.result.verdict`（batch 逐章）；`navigation/views.ts` 统一六组 IA/label/icon/impact/fullHeight，`navigation/viewComponents.tsx` 用 `Record<ViewType, ComponentType>` 穷举页面映射，App 删除 renderView switch。Rust **2145/17**，tsc 0，Vitest **723/3**，Playwright **144/5**。**未关闭**：真机复测 Gate verdict 回填与导航全页点击；V159 存量库迁移需执行一次。历史（v0.96.1：日志巡检修复**——`RunTraceGuard` 终态收尾（trace 不再卡 running）、`update_scene` no-rows 错误语义化（可操作文案）；Rust **2141/15**（+2）。历史（v0.96.0：未尽状态机债务收口**——租约后台续期 + acquire 前过期回收；agency 依赖等待显式 waiting + dispatch 前 reap_stale；V158 为 6 张状态表建触发器并清理历史未知状态；`update_scene` 正文 FNV-1a CAS；Request/Smart 入口 ref 互锁（生成开始即释放）；TrainingStage 8 阶段枚举；删除 auth/oauth/session；WindowVisibility + toggle 锁；AutomationLifecycle 单循环；Falling 阶段可达；前端布局单源。Rust **2139/17**，tsc 0，Vitest **720/3**，Playwright **144/5**。**未关闭**：Gate verdict 三副本、Sidebar 与 renderView 仍各自维护；真机复测租约/CAS/入口互锁。）

> 最后更新: 2026-11-10（**v0.95.0：隐式状态机治理**——新增 Rust `lifecycle` 转移表与 RAII `CancelHub`；任务/agency/聊天/审批终态不可被迟到结果覆盖；前端 `state/generation.ts` 唯一解释器 + 后台活动单一 reducer；章节选择 epoch、幽灵/保存/切书失败恢复；拆书/Prompts/日志上传/导出/Tasks/Training/向导/技能执行流程状态收敛；MCP Unknown 权限、updater 多源、重复日志包、projection 前缀、style-learning/recompute RAII、PostProcess 解析失败、订阅过期门控、拆书终态重试。Rust **2130/17**，tsc 0，Vitest **719/3**，Playwright **144/5**。**未关闭**：真机复测取消/审批/训练/日志上传；租约续期与 DB CHECK、P2/P3 窗口/自动化/叙事阶段/视图单源。）

> 最后更新: 2026-11-10（**v0.94.0：续写训练资产重建 + 编审/对比闭环**——训练先用上下文章重建世界观/故事大纲（含下一节点）/角色卡/角色关系/逐章梗概，再走既有 writer→gate/revision→assembly；资产分析只允许前文实际人名、未接地人名跳过；判官增加上一章结尾承接基准；报告记录「资产重建→编审→对比」三段流程。Rust **2107/17**（+6），Vitest **706/3**、Playwright **144/5** 基线不变。**未关闭**：升级后真机重跑第 97 章训练；旧沙盒空稿正文恢复。）

> 最后更新: 2026-11-10（**v0.93.16：续写训练连贯性与空稿守卫**——文风/承接锚点只取上下文章，末位真实基准章不再泄漏；训练指令携带上一章结尾 900 字硬承接锚点，禁止新主角/新委托/新场景；过期建议按承接区间过滤；资产缺失时 writer 不得输出拒绝话术，散文回退改为带前文的续写 prompt；判分前拒绝 `<p></p>`/短稿/拒绝话术；`update_scene` 视觉空 HTML 不再覆盖已有正文。Rust **2101/17**（+5），Vitest **706/3**、Playwright **144/5** 基线不变。**未关闭**：升级后真机重跑第 97 章训练；两个沙盒被空稿覆盖的原始正文需从黑板/源章节恢复。）

> 最后更新: 2026-11-09（**v0.93.15：续写训练稳定性与报告可信度**——MCP 只读工具遇瞬时 `Connection reset`/超时会重试两次（写工具绝不重发）；训练判官输出校验五维评分，缺失时重试一次，仍不可用则存「评分不可用」降级报告（overall=null，趋势跳过），不再落假 0.00；报告标清「沙盒第 N 章（对应真实第 M 章）」；闭环提示词修正「上一1轮」文案。Rust **2096/17**（+10），前端基线不变 Vitest **706/3**、Playwright **144/5**。**未关闭**：安装 v0.93.15 后真机重跑第 97 章训练取章与评分。）

> 最后更新: 2026-11-09（**v0.93.14：任务进度/日志时间统一**——`record_progress` 一次写入进度、日志、心跳同毫秒 now；任务事件带 timestamp；前端统一本地日期时间格式化并清除诊断页 raw slice。Rust **2086/17**（+1），Vitest **706/3**（+3），Playwright **144/5**。**未关闭**：真机 Tasks 页核对同一时间链。）

> 最后更新: 2026-11-09（**v0.93.13：CI AppImage 打包工具预热**——Ubuntu tauri-build 前置多轮重试预热 `~/.cache/tauri`（AppRun/linuxdeploy/插件脚本），修 GitHub Releases 504 导致 Linux 打包失败；测试基线不变 Rust **2085/17**、Vitest **703/3**、Playwright **144/5**。）

> 最后更新: 2026-11-09（**v0.93.12：续写训练失败根修 + 任务状态可见性**——修订轮熔断不再判死整条续写管线（保留首轮草稿继续装配）；StyleDNA 平均句长宽容小数/字符串解析；训练页常驻状态横幅（执行中/失败/完成 + 重试 + 查看任务）；全局任务 toast 带「查看任务」并聚焦「全部任务」对应行。Rust **2085/17**（+2），Vitest **703/3**（+2），Playwright **144/5**。**未关闭**：安装升级后真机复测该训练任务报告落库。）

> 最后更新: 2026-11-09（**v0.93.11：CI protoc 下载重试**——rust-check/tauri-build 的 `arduino/setup-protoc` 外层三步重试 + `Verify protoc`；修复 GitHub Release 504 导致的 macOS rust-check 偶发红。测试基线不变：Rust **2083/17**，Vitest **701/3**，Playwright **144/5**。）

> 最后更新: 2026-11-09（**v0.93.10：发布门禁修复**——`docs-guard` 增加 tag 与四处版本号一致性校验；`tauri-build`/官网`upload-to-website`/`verify-updater-manifest` 改为依赖 docs-guard 结果，文档或版本门禁失败时不再打包与发布。修复 v0.93.6/v0.93.8「门禁红仍上传」漏洞；v0.93.8 曾误传 0.93.7 产物。测试基线不变：Rust **2083/17**，Vitest **701/3**，Playwright **144/5**。）

> 最后更新: 2026-11-09（**v0.93.9：侧栏「任务」提升为一级菜单**——新增一级组（排在创作之后）收纳全部任务/拆书/指导书提炼/续写训练；指导书提炼新增 `guidebook-distillation` 独立视图，页签与侧栏高亮双向同步；拆书移出创作组、续写训练移出默认折叠的分析组。Rust **2083/17**（无 Rust 改动），Vitest **701/3**（+2），Playwright **144/5**（+6）。**未关闭**：真机复测六组布局与窄态手感。）

> 最后更新: 2026-11-09（**v0.93.7：StyleDNA 宽容解析 + 训练任务行复用**——二轮分析抓到 DNA 失效真根因（LLM 漏 `temporal_quality` 字段即整份解析报废），八个结构体加容器级 serde default；「立即跑」双向复用同书任务行。Rust **2083/17**（+2），Vitest **699/3**，Playwright **138/5**。**未关闭**：真机下一轮训练验证 DNA 生效与 overall 回升。）

> 最后更新: 2026-11-09（**v0.93.5：续写质量评估落地 + deploy-server 编译修复**——《阴脉先生》评估实锤承接断裂与风格 DNA 静默失效；三处续写指令注入 `CONTINUITY_HARD_RULE` 硬承接约束；`build_style_anchor` DNA 失败时用原文末尾节选做 few-shot 锚点；src-server 限流 SQL `COALESCE` 非空覆盖修 CI E0308。Rust **2081/17**（+3），Vitest **699/3**，Playwright **138/5**（前端零改动）。**未关闭**：真机下一轮训练对比回升幅度。）

> 最后更新: 2026-11-09（**v0.93.4：agency 错误入日志 + 修订主创熔断三层兜底 + 日志上传免登录与自动授权**——失败链补 log::error、`revision_draft_with_fallback`（精确 key→任意 key→prose 直出）、`AppError::LlmRequestFailed`(Retry) 网关闪断重试、上传删双端登录门 + 自动检查弹窗授权上传。Rust **2078/17**（+4），Vitest **699/3**，Playwright **138/5** 基线不变。**未关闭**：deploy-server 后真机复测全路径。）

> 最后更新: 2026-11-09（**v0.93.3：导出格式修复与幕后切书死端加固**——新增 `export/content.rs` 统一清洗 tiptap HTML 存量（块级切段/实体解码/去围栏），EPUB 对齐幕前阅读样式（衬线/两端对齐/缩进 2em/行高 1.8），PDF 内嵌 Noto Serif SC 子集字体 + 按显示宽度折行修复中文乱码；切书链 flush 5s 超时、失败降级继续、selectStory 落地校验重试、懒加载死端按空正文兜底。Rust **2074/17**（+16），Vitest **699/3**，Playwright **138**（+3）。**未关闭**：真机复测 EPUB/PDF 导出与切书全路径。）

> 最后更新: 2026-11-08（**v0.93.1：CI 分章用例 20s 超时加固**；功能随 v0.93.0 发布——MCP 自动连接与幕后界面简化。Vitest **699/3**；Rust **2055/17**；Playwright **135/5**。）
>
> 最后更新: 2026-11-08（**v0.93.0：MCP 自动连接与幕后界面简化**——启动/打开页面自动 ensure enabled 保存服务器、MCP 页状态与工具目录、续写训练自动选工具与参数。**未关闭**：原生安装包真机复测。）
>
> 最后更新: 2026-11-08（**v0.92.0：学习与数据闭合**——instinct/skill/写作策略进 agency，叙事节奏/追读债进写作上下文，洞察进导演快照，修订后重采 KG。Rust 全量结果见 AGENTS。）
>
> 最后更新: 2026-11-08（**v0.91.1：MCP 映射层版本/权限契约 + 栗子读书工具列表/回环代理修复**——`mcp/mapping.rs` 协议白名单与 Legado 0.14.x 源版本门、10 基础读工具、Network/Write/Private 权限快照；`McpTool` 兼容 `inputSchema`、`McpResource` 兼容 `mimeType`；回环 HTTP 改原生单次 write，11 工具真机列出；结构化 `MCP_*` 错误码。Rust **2047/16**；Vitest **696/3**；Playwright **134/5**。**未关闭**：CI 安装包真机复测 MCP 页与权限撤销错误。）
>
> 最后更新: 2026-11-08（**v0.91.0：主工作流调度闭合**——质量债进导演巡检并真实落库；级联批次/编辑器/场景快捷动作全部预填导演；Tasks 页代理任务可重试/取消。Rust **2035/15**；Vitest **696/3**；Playwright **134/5**。）
>
> 最后更新: 2026-11-08（**v0.90.0：主工作流观测闭合**——agency run 级 trace（四角色 step + 导演 plan）、仪表盘 AgencyRunsPanel（读 agency_runs + 发起创世）、数据洞察角色用量卡。Playwright **130/5**；Vitest **696/3**；tsc/prettier/guard 全绿。）
>
> 最后更新: 2026-11-08（**v0.89.9：三族 IPC 参数契约修复**——task_system 9 命令 + `set_story_style_dna` + 叙事 4 命令统一 `rename_all = "snake_case"`，修掉真机 `get_task_logs missing required key taskId` 及同族的任务创建/过滤/风格绑定静默失效；顺带补正 v0.87–v0.89 遗漏的 `FALLBACK_VERSION` 同步。Rust **2033/15**；Vitest **696/3**；tsc/prettier/guard 全绿。**未关闭**：真机复验任务页日志与创建任务。）
>
> 最后更新: 2026-11-07（**v0.89.0：日志压缩上传官网 + ZCode 每日分析修复**——`log_report.rs` 打包近 3 天日志（20MB 预算、SHA-256 命名、不含正文），日志页两步显式授权上传（无静默上传），本机+服务端双 sha256 去重；src-server `/api/logs/*`（005 迁移、运维令牌下载、每小时 72h 清理、docker volume + deploy 注入 secret）；ZCode 每天 10:00 下载日志包分析修复（每轮 ≤3 个，全门禁，无问题只写报告）。Rust **2033/15**（+3）。**未关闭**：deploy-server 部署 + LOG_OPS_TOKEN secret 需用户操作。）
>
> 历史摘要（v0.88.0：MCP 流式 HTTP 客户端 + 续写训练定时闭环**——`McpServerConfig` 增 url/headers，新增 `HttpTransport`（Streamable HTTP/SSE/会话保持），V156 配置持久化 + 启动自动重连，MCP 页 HTTP/stdio 模式；`TaskType::ContinuationTraining` 执行器：栗子读书/本地书取章 → 独立沙盒 → 风格 DNA → 上轮建议注入 → 续写 → 真实后续章五维对比（V157 报告表）→ 沙盒自动清理；新增「续写训练」页。Rust **2030/15**（+5）；Vitest **696/3**；Playwright **127/5**。**未关闭**：栗子读书真机接入实测。）
>
> 历史摘要（v0.87.0：统一幕后/幕前人机对话**——`@导演/@管理/@编审/@主创` 统一解析（含全角 ＠），幕前底部输入栏智能路由：@提及快路直发、意图分类 `is_chat` 转入幕前对话浮层（默认 @导演，预填双保险），共享 ChatPanel 令两窗口会话实时同步；工作室角色卡新增「人设」入口编辑四 agent 的 agent.md（PersonaEditModal，覆盖经 prompt_overrides 即时生效），主创/管理/编审默认人设专业化精修。Rust **2025/15**（+4）；Vitest **696/3**（+10）；Playwright **127/5**。**未关闭**：幕前智能路由误判率真机观察。）
>
> 历史摘要（v0.86.0：导演主工作流三项修复**——巡检快照输出完整任务/运行 ID + 短 ID 前缀解析兜底，单动作失败不再炸整回合；reqwest 「error sending request」归为可重试；新增导演 `target_end_chapter`「续写到第 N 章自动停」（单次≤5 章，`depends_on_action` 串行分批），审批卡显示「续写至第N章」。Rust **2021/15**（+8）；Vitest **686/3**；Playwright **127/5**。**未关闭**：真机升级后复测 60 章全流程。）
>
> 最后更新: 2026-11-07（**v0.85.2：场景面板错位修复**——中屏第一行显式占满工作区，执行区自然高度落入下一行；宽屏三栏对齐；九场景五档几何探针验证无裁切、可滚动返回。Playwright **127/5**；Vitest **686/3**。）
>
> 最后更新: 2026-11-07（**v0.85.1：GitHub 优先的双源自动更新**——官网备用；清单故障转移、下载连接/读取超时、同版本网络重试；验签/安装错误不换源，完成事件在验签后发出。Rust **2013/15**；Vitest **686/3**；Playwright **126/5**；全量检查通过。）
>
> 最后更新: 2026-11-07（**v0.85.0：幕后布局重建与视觉精修**——修复逐字竖排、Panel 限高裁切、场景 Grid 错位与悬浮遮挡；设置/工作台容器自适应，三档全导航与真实内容探针通过。Vitest **686/3**；Playwright **126/5**；tsc/prettier/guard 全绿。Rust 源码未改。）
>
> 最后更新: 2026-11-06（**v0.84.2：V155 计划线程匹配扩展**——收后叙事专名 + 人称过滤；碎片窗口模拟命中 9→19。Rust **2010 / 15**；vitest 684/3；playwright 97/5；fmt/clippy/guard 全绿。）
>
> 最后更新: 2026-11-06（**v0.84.1：弹窗壳收尾 + 伏笔计划窗口补齐**——StyleDnaModal/ExportDialog 迁共享 Modal；卷号计划/12 条上限；V155 碎片按清单线程继承窗口。Rust **2010 / 15**；vitest 684/3；playwright 97/5；tsc/prettier/fmt/clippy/guard 全绿。）
>
> 最后更新: 2026-11-06（**v0.84.0：Cinzel 字体自托管**——本地 400/600 TTF + @font-face；幕后 LXGW+Cinzel 零外部字体依赖。playwright **97 / 5**；vitest 679/3；tsc/prettier 全绿。）
>
> 最后更新: 2026-11-06（**v0.83.9：Login 弹窗迁 Modal 并暗色化**——邀请码 Input、OAuth 按钮保留、stone→ai token；法律声明逐字保留。vitest **679 / 3**；playwright **97 / 5**；tsc/prettier 全绿。）
>
> 最后更新: 2026-11-06（**v0.83.8：启动可靠性修复**——移除 Google Fonts 外链阻塞，本地 LXGW @font-face；loading 屏在 React 挂载时隐藏（load+8s 兜底）。playwright **97 / 5**；vitest 679/3；tsc/prettier 全绿。）
>
> 最后更新: 2026-11-05（**v0.83.7：设置控件组件化完成**——13 面板标准控件全部迁 Input/Select/Textarea；滑块/复选框/文件/代码 textarea 豁免。vitest **679 / 3**；playwright **97 / 5**；tsc/prettier 全绿。）
>
> 最后更新: 2026-11-05（**v0.83.6：GeneralSettings 控件组件化**——9 控件迁 Input/Select/Textarea；滑块/开关豁免；提示与禁用态保留。vitest **679 / 3**；playwright **97 / 5**；tsc/prettier 全绿。）
>
> 最后更新: 2026-11-05（**v0.83.5：设置控件组件化继续**——AgentConfig/RouteSimulator/PromptsPanel 下拉与输入迁 Select/Input；checkbox/提示词代码 textarea 豁免。vitest **679 / 3**；playwright **97 / 5**；tsc/prettier 全绿。）
>
> 最后更新: 2026-11-05（**v0.83.4：模型编辑控件组件化**——13 个控件迁 Input/Select/Textarea；复选框豁免；register/API Key/参数范围/系统提示词不变。其余面板仍作用域样式统一。vitest **679 / 3**；playwright **97 / 5**；tsc/prettier 全绿。）
>
> 最后更新: 2026-11-05（**v0.83.3：专用弹窗壳迁 Modal**——升级/角色编辑/模型编辑；字段、约束、API Key 显隐、系统提示词全部保留；StyleDnaModal/ExportDialog/Login 不动。vitest **679 / 3**；playwright **97 / 5**；tsc/prettier 全绿。）
>
> 最后更新: 2026-11-05（**v0.83.2：伏笔清单 blob 紧凑计划摘要**——`F1 代签笔迹（埋第1章 → 收第12章）`最多 6 条替代 240 字截断；真机复验 184 字续写命中 3/8。Rust **2008 / 15 ignored**（+1）；前端基线不变。）
>
> 最后更新: 2026-11-05（**v0.83.1：弹窗视口回归探针**——3 个 Modal 在 800×600 下 boundingBox 不超出视口且有内滚；playwright **97 / 5**（+3）；vitest 679/3；tsc/prettier 全绿。）
>
> 最后更新: 2026-11-05（**v0.83.0：剩余手写弹窗全迁 Modal**——体裁模板/角色添加/AI 扩展/世界观规则/文化/AI；label、必填、JSON 校验、loading/禁用文案逐字保留。vitest **679 / 3**；playwright **94 / 5**；tsc/prettier 全绿。）
>
> 最后更新: 2026-11-05（**v0.82.9：Dashboard/Stories 弹窗迁统一 Modal**——新建故事×2 + 风格样例；字段/必填/300 字下限/loading/300-3000 字约束提示全部保留；进度弹窗有意保留。vitest **679 / 3**；playwright **94 / 5**；tsc/prettier 全绿。）
>
> 最后更新: 2026-11-05（**v0.82.8：真机探针**——导演场景目标（scenes=9，模型返回 target_scene=9，7.6s）；伏笔实际使用（资产伏笔块 ✅，192 字续写命中 3/7 候选，5.9s）；V154 仅回填 1/127。Rust **2007 / 15 ignored**（+2）；前端基线不变。**附带确认**：v0.82.7 CI 全绿含三平台安装包。）
>
> 最后更新: 2026-11-05（**v0.82.7：补交遗漏新增文件**——v0.81.0–v0.82.6 的 `git add -u` 漏掉 10 个 ui 组件、5 个单测与 V154 迁移；补交后仓库完整。本地 tsc/vitest 679/3/playwright 94/5/Rust 2007/13 全绿。**未关闭**：确认本次 tag CI 转绿。）
>
> 最后更新: 2026-11-04（**v0.82.6：V154 伏笔计划文本回填结构化窗口**——扫描 target_end 为空伏笔，解析「收/回收：第N章」（阿拉伯/中文），取最早回填；幂等。Rust **2007 / 13**（+1）；cargo check/nightly fmt 全绿；前端基线不变。）
>
> 最后更新: 2026-11-04（**v0.82.5：伏笔文本计划解析补齐**——中文数字（第九章）与多条「收：第N章」优先逾期；Rust **2006 / 13**（+1）；cargo check/nightly fmt 全绿；前端基线不变。）
>
> 最后更新: 2026-11-04（**v0.82.4：伏笔文本回收计划进窗口提示**——target_end 为空时解析「收/回收：第N章」，按逾期/临期/远期分档；仅阿拉伯数字。Rust **2005 / 13**（+1）；cargo check/nightly fmt 全绿；前端基线不变。）
>
> 最后更新: 2026-11-04（**v0.82.3：导演场景调度可用化**——CrewSnapshot 增加最近 24 场场景列表（序号/章/标题/字数），导演提示词输出 Scenes 区块；审批卡显示「场景N」目标。Rust **2004 / 13**（+1）；vitest **679 / 3**；playwright **94 / 5**；tsc/prettier/fmt/guard 全绿。）
>
> 最后更新: 2026-11-04（**v0.82.2：导演 target_scene 场景级修订**——target_scene（场景序号，仅 lead_writer，与 target_chapter 互斥）；调度器校验场景并按 chapter_id 映射章号；批量管线显式 scene override，gate 通过只更新目标 scene。Rust **2003 / 13**（+1）；cargo check/nightly fmt 全绿；前端基线不变。）
>
> 最后更新: 2026-11-04（**v0.82.1：续写主路径伏笔限额修正**——`WriteTimeBundle::load_sync` 的 pending/overdue 从 3/1 改 8/2，与 snapshot/adapter 对齐；此前 v0.82.0 扩容在真实续写路径未生效。Rust **2002 / 13**；cargo check/nightly fmt 全绿；前端基线不变。）
>
> 最后更新: 2026-11-04（**v0.82.0：伏笔进入续写热路径**——本机 127 条未回收伏笔实证旧实现只取最老 3 条且伏笔块预算首选清空；改为逾期/临期/窗口排序、去重截断、配额 8、块前置与 900 上限、【本拍伏笔（必须使用）】硬指令。Rust **2002 / 13**（+3）；前端基线不变；cargo check/nightly fmt 全绿。**未关闭**：结构化回收窗口样本全空；需真机复测。）
>
> 最后更新: 2026-11-04（**v0.81.6：设置控件作用域统一 + 页面级错误边界**——`.settings-panel-scope` 一次覆盖 13 面板原生控件并豁免 range/checkbox/file；App 每视图包 ErrorBoundary（单页崩溃不再全屏空白）。vitest **679 / 3**；playwright **94 / 5**；tsc/prettier/guard 全绿。**未关闭**：自定义向导弹窗保持自绘；真机复测。）
>
> 最后更新: 2026-11-04（**v0.81.5：弹窗限高内滚补齐 + 圆角契约**——8 处手写弹窗补 85dvh 限高与内滚；Card 默认圆角 xl，幕后 rounded-2xl 清零。vitest **679 / 3**；playwright **94 / 5**；tsc/prettier/guard 全绿。**未关闭**：Settings Field/Input 逐面板迁移；真机复测弹窗滚动。）
>
> 最后更新: 2026-11-04（**v0.81.4：P3 确认体系收口 + UserMenu 暗色化 + Settings 文案删除 + Agency 页头对齐**——confirmDialog 全局入口 + ConfirmPortal，20 处 confirm 迁移（文案逐字保留）；UserMenu token 化；Settings 七处文案删除/压缩；Agency 三页对齐；探针 23 视图 ×2 档。vitest **679 / 3**（+2）；playwright **94 / 5**（+14）；tsc/prettier 全绿。**未关闭**：设置面板原生输入逐面板迁移 Field/Input。）
>
> 最后更新: 2026-11-04（**v0.81.3：P2 数据诊断页模板化 + 文案删除**——10 页接 PageHeader；Logs/Tracing 撤 100vh 魔法数；NarrativeAnalysis 栅格断点 + SVG hex 令牌化；空态/骨架统一；附录 A 对应文案删除（约束句保留）；视口探针扩到 21 页 ×2 档 = 42 用例。vitest **677 / 3**；playwright **80 / 5**（+20）。**未关闭**：P3 设置+工作台+confirm 迁移。）
>
> 最后更新: 2026-11-04（**v0.81.2：核心六页模板改造 + 文案删除 + 视口验收探针**——Characters/Stories/WorldBuilding/Foreshadowing 接 PageHeader；Scenes 双栏改 grid 断点（800px 溢出修复）；7 处空态改 EmptyState；附录 A 对应文案删除（约束保留）；Dashboard 未定义 token/圆角修复；新增 12 用例 800×600/1400×900 无溢出探针。vitest **677 / 3**；playwright **60 / 5**（+12）；tsc/prettier 全绿。**未关闭**：P2 数据诊断页、P3 设置+工作台。）
>
> 最后更新: 2026-11-04（**v0.81.1：侧边导航重组 + 双壳视觉统一**——Sidebar 五组改为创作5/故事资产7/运维5/分析5/系统1（技能拆书入创作，诊断拆运维/分析，默认折叠），23 条目 label 零改动；Sidebar 与 NavRail 统一左侧金条 active 指示；Sidebar 色彩令牌化；日志页 e2e 分组入口同步。vitest **677 / 3**（+1）；playwright **48 / 5**；tsc/prettier 全绿。**未关闭**：P1-2 核心页模板改造与文案删除。）
>
> 最后更新: 2026-11-04（**v0.81.0：幕后 UI 重设计 P0 基建**——设计文档 `docs/plans/2026-11-04-backstage-ui-redesign-design.md` 经批准；新增 Modal/ConfirmDialog/PageHeader/Field/Input/Select/Textarea/Table/EmptyState/Skeleton/layers 共享组件；Button 收敛 4 规范变体+兼容别名并修复未定义 token；Toaster 令牌化；z-index 五档契约。tsc/prettier 全绿；vitest **676 / 3**（+19）；playwright **48 / 5** 基线不变。**未关闭**：P1 导航重组+双壳视觉统一+核心页模板；P2/P3 待做。）
>
> 最后更新: 2026-11-03（**v0.80.8：幕后窗口关闭后重开白屏修复**——`backstage` 的 CloseRequested 补 `api.prevent_close()` 后再 `hide()`，不再销毁窗口；`show_backstage` 在窗口缺失时用 tauri.conf.json 的 backstage 配置 `from_config` 重建，与启动路径一致并记录 warn。Rust **1999 / 13**；`cargo check` / nightly fmt 全绿；前端未改动（vitest 657 / 3、playwright 48 / 5）。**未关闭**：原生窗口关闭/重开需安装包真机复测，macOS / Windows 都要重启应用后验证。）
>
> 最后更新: 2026-11-03（**v0.80.7：章节名可改——下拉列表就地重命名 + 手写中文数字标题不再被章号覆盖**——章节切换下拉每行新增铅笔，任意章节可就地改名且不切换当前章；当前章走 `update_scene`、非当前章走 `update_chapter`，统一由 `applyChapterTitleLocally` 刷新章节列表/场景/store；编辑器大标题旁新增铅笔（双击保留）；`displayChapterTitle` 只让阿拉伯数字占位标题跟随章号，`第一章`/`第八章` 等手写中文数字标题原样显示。Rust 未改动 **1999 / 13**；vitest **657 / 3**（+4）；playwright **48 / 5**（+1）；tsc/prettier/guard 全绿。**未关闭**：自动取名/自动分章仍将中文数字标题视为占位；真机安装包需重启后复测。）
>
> 最后更新: 2026-11-03（**v0.80.6：导演修订既有章——`target_chapter` 目标章语义 + 修订管线仍过质量门**——`DirectorActionSpec.target_chapter` 仅 lead_writer 可用且 ≥1；调度器校验目标章存在后跳过新章号分配，走 `run_revise_chapter_with_cancel`；`write_revision_chapter` 以目标章正文为修订基底，gate/revision 后 `assemble_existing_chapter` 更新原 scene，不创建新章、不推进 beat；质量门失败不覆盖原正文。Rust **1999 passed / 13 ignored**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。**未关闭**：target_chapter 仅章级；修订后不重新 ingest KG；真机复测需重启安装包；人类 A/B、设置页灰度、真机样章。）
>
> 最后更新: 2026-11-03（**v0.80.5：导演派发 LeadWriter 自动续写并装配——原子章号 + GateRunner 质量门，不绕过门禁**——`DirectorExecutor` 对 lead_writer dispatch 写入 `directed_chapter=true`；`TaskScheduler` 检查 write lane 上限后用 `story_chapter_sequences` 原子分配下一章，调用 `run_continue_batch_with_cancel`（count=1）走 GateRunner/handle_gate/装配；`write_chapter` 接受 director directive 并在章契约/情感块后注入【导演派发指令】，空指令逐字不变；任务摘要带章号/scene/verdict，失败/取消回填聊天。Rust **1998 passed / 13 ignored**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。**未关闭**：导演派发尚无显式目标章参数字段，lead_writer 派发按「下一章」处理（v0.80.6 已闭环）；真机复测需重启安装包；人类 A/B、设置页灰度、真机样章。）
>
> 最后更新: 2026-11-02（**v0.80.4：按本机多代理日志修复——熔断不丢稿 + 状态语义 + 网关工具回合 + ingest 宽容解析**——`run_role_task_reported` 对 LeadWriter/Writer 熔断从黑板取回 ≥200 字草稿并标 completed；`TaskScheduler::run_task` 只在 cancel 令牌命中时标 cancelled，MaxTurns/Deadline/ParseFailures 落 failed 并带熔断主因，失败/取消回填聊天占位消息；`run_role_task` 熔断不再把占位串拼进正文；`gateway_content_is_empty` 认可「空 content + 非空 tool_calls」；ingest `Companion` 归一为 Ally、importance/age 接受浮点与数字字符串。Rust **1996 passed / 13 ignored**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。**未关闭**：导演派发的 LeadWriter 仍只写黑板草稿，未自动装配进故事正文（v0.80.5 已闭环）；真机复测需重启安装包；人类 A/B、设置页灰度、真机样章。）
>
> 最后更新: 2026-11-02（**v0.80.3：批量续写接入 LLM 章契约（确定性兜底）**——新增 chapter_contract 提示词；`generate_chapter_contract_llm` 生成 JSON 并覆盖确定性章契约，失败/通用/空字段回退；仅批量 `write_chapter` 调用（每章 1 次），生产默认开启、测试默认关闭，`STORYMOSS_LLM_CHAPTER_CONTRACT` 可强制开关。Rust **1991 passed / 13 ignored**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。**未关闭**：人类 A/B、设置页灰度开关、真机样章、LLM 契约质量复测。）
>
> 最后更新: 2026-11-02（**v0.80.2：复合姓解析 + 姓名候选池 + 作者编辑称呼规则**——账本按复姓表切分；`suggest_candidates` 按语义域生成候选；新增 `get_character_name`/`update_character_name`，`CharacterEditModal` 可编辑字/号/小名/绰号/公开/私下/敌对称呼/取名故事。Rust **1991 passed / 13 ignored**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。**未关闭**：LLM 章契约、称呼 UI 仅一条规则、候选池小样本、人类 A/B。）
>
> 最后更新: 2026-11-02（**v0.80.1：SceneOutcome 结构化落库 + 姓名账本/称呼块**——V152 `scene_outcomes` + 仓库，Append/NextChapter/批量装配后写回，进度块优先读最近 3 章结果；V153 `character_names` + 仓库，角色创建同事务落账、旧故事按需从 characters 回填，`render_parts` 注入【本场称呼】。Rust **1988 passed / 13 ignored**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。**未关闭**：LLM 章契约、称呼规则仍默认全名、候选池/作者编辑 UI、人类 A/B。）
>
> 最后更新: 2026-11-02（**v0.80.0：章契约 + 1–3 场投影 + legacy 资产接线 + 回滚开关 + 多故事切换 E2E**——新增 `ChapterContract`/`compile_chapter_contract`，批量 `write_chapter` 注入章契约 + 1–3 场简报；`render_continue_assets` 消费 `methodology_extension`/`narrative_quartet`；`STORYMOSS_NARRATIVE_CONTRACT=0`/`STORYMOSS_NAMING=0` 可回滚；新增 `frontstage-story-switch.spec.ts`。Rust **1984 passed / 13 ignored**；vitest **653 passed / 3 skipped**；playwright **47 passed / 5 skipped**；tsc/clippy/fmt/guard 全绿。**未关闭**：LLM 章契约、完整 NameLedger/称呼图、SceneOutcome 落库、人类 A/B。）
>
> 最后更新: 2026-11-02（**v0.79.0：叙事契约 P0 + 多作品切换 + 姓名校验**——新增 `agency/narrative_contract/`（SceneContract/StateDelta/EmotionChain、确定性编译、场简报、契约核对）；单拍/批量 writer prompt 注入场契约，GateRunner/evaluate_gate_impl 接契约，硬失败强制修订；情感最小链默认启用；后端 `set_active_story/get_active_story` + 幕前 StorySwitchController，删除生成中 toast-return 守卫、隔离旧故事事件；`naming` 模块校验重名/同用字/同姓/长度塌缩/陈词组合。Rust **1981 passed / 13 ignored**；vitest **653 passed / 3 skipped**；playwright **46 passed / 5 skipped**；tsc/clippy/fmt/guard 全绿。**未关闭**：章契约 LLM 生成、完整 NameLedger/称呼图、legacy 资产映射、人类 A/B。）
>
> 最后更新: 2026-11-01（**v0.78.0：图片语料接入视觉模型**——OpenAI 兼容适配器新增 `generate_with_images`（默认忽略图片，保持非视觉适配器兼容）；`CorpusService::distill`/`promote` 对图片语料优先选视觉 profile（deepseek-v4.1-flash），读 data URL 走视觉调用，失败回退摘要+标签。真机探针 3.9s 正确描述 logo.png。Rust **1953 passed / 13 ignored**；vitest 647 / 3；playwright 45 / 5；tsc/clippy/fmt/guard/IPC 全绿。**未关闭**：视觉仅 OpenAI 兼容 provider；图片提炼质量依赖模型视觉能力。）
>
> 最后更新: 2026-11-01（**v0.77.1：资产引导租约 + 图片语料可用化**——①`ensure_assets` 获取 `write:assets` 租约（TTL 600s），多 write run 同时启动时只让一个生成资产，其余等待/超时 `resource_busy`，不再重复生成。②图片导入纯 Rust 读取 PNG/GIF/JPEG/WebP/BMP 尺寸并生成可编辑摘要；`create(kind=image)` 无摘要也有兜底。③`distill`/`promote` 无正文时使用标题/摘要/标签/文件/类型/大小，明确「未启用视觉识别，不要编造画面」。Rust **1952 passed / 12 ignored**（+2）；vitest 647 / 3；playwright 45 / 5；tsc/clippy/fmt/guard/IPC 全绿。**未关闭**：未接入视觉模型/OCR，图片像素仍不可读；作者需填写摘要。）
>
> 最后更新: 2026-11-01（**v0.77.0：多 write 并行 + 固定语料 + 真机端到端**——①V151 将 write lane 从单活跃放开为多活跃（命令层上限 3），`story_chapter_sequences` 原子分配互不重叠的章号区间；幕前 Append 对同一场景加租约；beat 计数器/资产历史改 `BEGIN IMMEDIATE` 读改写。②`CorpusRepository::list_pinned` + `pinned_context_block` 把作者固定语料只读注入单拍/批量 writer prompt（≤4 条、≤1200 字）。③新增真机导演规划与语料提炼探针；本机实跑：导演 5.1s（intent=repair、1 动作）、语料 66.1s（四类各 5 条并写回）。Rust **1950 passed / 12 ignored**；vitest 647 / 3；playwright 45 / 5；tsc/clippy/fmt/guard/IPC 全绿。**未关闭**：并行 write 的 ensure_assets 仍可能重复生成资产（幂等兜底）；固定语料仅文本摘要；探针样本单一。）
>
> 最后更新: 2026-11-01（**v0.76.0：批量续写接情感回路**——`ChapterEmotionPlan` 按章纲关键事件生成 1–3 幕；`write_chapter` 返回 `BatchChapterArtifacts` 并注入【本章情感回路（批量续写）】；GateRunner/evaluate_gate/run_rule_grader 使用同一计划，revision 保留情感弧；装配后 `persist_chapter_plan` 写 N 行 `scene_emotion_beats`/状态/张力/探针；`last_written_plan` 把上一章末幕 `to` 作为下一章起点。Rust **1946 passed / 10 ignored**（+11）；vitest 647 / 3；playwright 45 / 5；tsc/clippy/fmt/guard/IPC 全绿。**未关闭**：人类 A/B 与真实模型端到端批量情感目标达成率待复测。）
>
> 最后更新: 2026-10-31（**v0.75.0：情感回路（Story Emotion Circuit）**——①新增 `src-tauri/src/emotion_circuit/`：12 维情绪向量、OCC 评估、8 类表达载体、压力场选拍、调制器、确定性探针、读者面板、题材契约建议、白盒适配端口；V150 七张表（情感契约/角色情绪状态/拍级情感链/关系张力/情感债务/读者面板/探针日志）。②情感上游于情节：续写先选最高压「角色-关系-债务」组合，再决定本拍事件的情感读法；writer prompt 动态区注入【本拍情感回路】，旧故事无契约时逐字不变。③每拍落库情感链/状态/张力，ingest 把 mood 折成 12 维状态回流，情感债务可兑现/延期/忽略。④编辑第 9 维 emotion；rule grader 规则分改为合同 0.4 / 追读 0.3 / 情感 0.3（无节拍中性 0.5）。⑤代理工作室「情感」页签、角色情感四元组编辑、5 个 IPC 命令。Rust **1935 passed / 10 ignored**（+45）；vitest **647 passed / 3 skipped**（+1）；playwright 45 / 5；tsc/clippy/fmt/guard/IPC 全绿。**未关闭**：人类 A/B 未跑，不得宣称「已能感动读者」；批量续写 `write_chapter` 未接；真实模型情感目标达成率待复测。）
>
> 最后更新: 2026-10-31（**v0.74.3：稳定/变动前缀拆分 + 冷预填充超时校准**——①`render_continue_assets` 拆 stable pack（红线 → 故事大纲 → 世界观 → Logline → 本章大纲）与 dynamic tail（下一节点、角色卡/名册/关系/冲突/目标/进度/前文/伏笔/检索块）；`condense_story_outline_stable` 不注入/不按 next_node 筛选，`condense_world_setting_stable` 保持原文顺序；缓存契约测试断言改变下一节点/地点/在场角色时 `【下一节点】` 之前逐字节相同。②超时豁免改为按 2,500 tok/s 冷预填充估算：1 万 token 仅警示；40 万 → 190s/310s，100 万 → 430s/550s，上限 600s/900s，只放大不缩小。③进度与幕前徽章改为报告冷缓存预估，只有真的放宽才说放宽。④撤回「删除 Ds10」建议：Ds10 是 2×4090 冷预填充算力上限，不是死端点。Rust **1890 passed / 10 ignored**（+5）；vitest **646 passed / 3 skipped**；playwright 45 / 5。**未关闭**：安装包仍为旧版本；真实 Ds10 首字节与缓存命中率需安装后复测。）
>
> 最后更新: 2026-10-31（**v0.74.2：Ds10 首字节超时治理**——①续写主创提示词改为稳定 bundle 在前、每拍变动内容在后；②语料提炼对 >12k 字符文档按 12k 分段摘要后再汇总；③大提示词进度/心跳文案显式警示；④幕前状态栏新增「大提示词 12.3k」徽章。Rust **1885 passed / 10 ignored**；vitest **646 passed / 3 skipped**；playwright 45 / 5。**v0.74.3 更正**：Ds10 不是死端点，不应删除；其慢是冷预填充算力上限。）
>
> 最后更新: 2026-10-31（**v0.74.1：按本机运行日志修复 v0.74.0 导演/意图图错误**——①导演计划 JSON 被 ToolLoop 当 tool action 解析导致连续 8 轮熔断：TaskScheduler/run_role_task(_reported)/DirectorExecutor 拒绝 `AgentRole::Director`，导演只走 DirectorPlanner；②`retry_task` 缺 `target_id` 令审批确认报错：导演计划先校验 dispatch role/instruction、retry/cancel task_id、cancel_run/resume/materialize/recheck run_id，不合格动作丢弃并在 reply 说明；提示词要求 target_id 来自巡检快照；③网关候选链执行前剔除「连续空正文、10 分钟冷却」模型，全冷却时快速返回可操作错误；④意图图旧 capability id 归一化（agent_writer/agent_rewriter→writer、agent_inspector→inspector、skill_*→builtin.*）；⑤`asset_bridge`/`materialize` 关系名增加 `character_aliases` 回退。Rust **1879 passed / 10 ignored**（+5）；vitest 644 / 3；playwright 45 / 5。**未关闭**：安装包仍为 v0.74.0，需安装 v0.74.1 后复测；Ds10/本地 MLX 端点仍空正文/连接失败，需用户在设置中处理。）
>
> 最后更新: 2026-10-30（**v0.74.0：语料资产 + 导演 Agent + 幕后剧组对话 + lane/task/lease**——新增 `corpus_items/corpus_links` 与幕后语料页（导入/提炼/转资产/交给导演）；新增 `AgentRole::Director`、导演提示词与「导演区」黑板，导演 inspect→plan→异步 dispatch→follow-up；代理工作室改三栏（花名册/对话/现场），支持 @管理/@编审/@主创、审批卡、任务/告警/租约/黑板/时间线；V149 将 V109 索引升级为 `(story_id, lane)`，新增任务注册表、资源租约、TaskScheduler/TaskReporter/LeaseManager；对话/巡检不建 write run。Rust **1874 passed / 10 ignored**（+12）；vitest **644 passed / 3 skipped**（+14）；playwright **45 passed / 5 skipped**（+2）。**未关闭**：真实模型端到端导演规划/语料提炼未跑真机；多 write 并行与 pinned 语料进续写上下文属 P1。）
>
> 最后更新: 2026-10-30（**v0.73.14：角色改名去重 + 风格弹窗可确认**——编辑角色后的 ingest 改用 `save_entities_batch`（按链接 id upsert），`CharacterRepository::update` 在 id 未命中时按旧名回退更新 legacy 行，`get_by_story` 按名字排除已由 kg 实体表示的行，改名登记旧名别称并同步场景出场/冲突 token，新增 V148 迁移合并存量同名重复角色；写作风格弹窗限高可滚动、单一风格先选中再确认、右上角可关闭。Rust **1844 passed / 10 ignored**（+6）；vitest **639 passed / 3 skipped**（+5）。）
>
> 最后更新: 2026-10-29（**v0.73.13：补回 `get_canonical_state` 命令 + 日志可读性**——该命令在 refactor 回滚（b4448325）后只剩 `handlers.rs` 一行注释，前端执行面板每次挂载打三条失败 IPC 并静默显示「铺垫阶段」；现新增 `canonical_state::commands::get_canonical_state`（`spawn_blocking` 聚合快照）并注册，白名单同步删除。顺带给 `candidate_try` 日志加请求前缀、失败日志行带错误原因。Rust **1838 passed / 10 ignored**（+4）；vitest **634 passed / 3 skipped**（+7）。）
>
> 最后更新: 2026-10-29（**v0.73.12：幕前「文思活跃」改用动态火焰**——活跃态 Flame 加 `wensi-flame` 类，1.15s 缩放/旋转/暖光跳动；被动与关闭态保持静态星星/关闭图标，形成明显对比；`prefers-reduced-motion` 下停用动画。vitest **627 passed / 3 skipped**（+2）。）
>
> 最后更新: 2026-10-28（**v0.73.11：手法落库竞态修复（发布流水线）**——v0.73.10 tag 构建在 Ubuntu 偶发挂 `test_continue_logs_beat_technique_and_replays_author_verdict`（`beat_technique_log` 读到空表）；`record_beat_technique_log` 改为 await 落库。目标用例连续 5 次通过；Rust **1834 passed / 10 ignored**。v0.73.10 的构建因此未上传官网，以 v0.73.11 为准。）
>
> 最后更新: 2026-10-28（**v0.73.10：空正文冷却阈值 2 → 1**——死端点 `Ds10` 单次调用 155 秒才返回 0 字符，连续 2 次才冷却会先烧掉 310 秒；现在一次空正文即进入 10 分钟冷却，不再重复置顶。（v0.74.3 更正：Ds10 是冷预填充算力上限，不是死端点，不需要删除。）Rust **1834 passed / 10 ignored**。）
>
> 最后更新: 2026-10-28（**v0.73.9：多部小说切换修复**——故事卡片点击此前只更新幕后状态，从未通知幕前；只有卡片上的「打开」会发 `storySelected`。新增 `notify_frontstage_story_selected`（只广播不弹窗），卡片点击、Stories/Sidebar 的「开幕前」、全局启动器均携带当前故事；生成中收到切换改为 toast 提示。playwright **43 passed / 5 skipped**（+1）。）
>
> 最后更新: 2026-10-28（**v0.73.8：续写空正文跨档兜底**——真机 `write_beat_once 过短（0 字符），续写回退仍失败`：创作档推理模型非流式只返回思考。现在主创档两次未产出正文时，按后台档 → 工具档各兜底一次（≥200 字符即采用），最终失败文案提示切换模型。Rust **1834 passed / 10 ignored**（+1）。）
>
> 最后更新: 2026-10-27（**v0.73.7：空正文冷却 + 默认模型可删 + 上下文自动探测 + 日志本地时间**——①推理模型返回「推理 token 有、正文 0 字符」时，显式角色模型连续 2 次空正文后进入 10 分钟冷却，不再每轮置顶空转；②默认模型允许删除并自动提升剩余启用模型，同时清空 active/角色引用，配置加载自愈失效引用（修复「已删除模型仍在调用」）；③新增 `detect_model_context`（/models → Ollama /api/show → 内置目录），模型弹窗可自动检测上下文长度，留空保存自动探测；④日志页与诊断卡片改本地时间。Rust **1833 passed / 10 ignored**（+6）。）
>
> 最后更新: 2026-10-26（**v0.73.6：超时语义拆分（推理模型不再被 15s 误杀）**——用户日志中 deepseek-v4-flash 非流式调用反复在 15000ms 报 `LLM_CONNECTION_TIMEOUT`，根因是「等待响应头」被压在了连接超时上。现在 TCP 建连由 `connect_timeout` 负责，响应头等待改用「首字节超时」（默认 180s，新增 `LLM_RESPONSE_TIMEOUT` 可重试 1 次），后端连接超时默认 15→60。`cargo test --lib` **1828 passed / 10 ignored**（+1 回归）。）
>
> 最后更新: 2026-10-26（**v0.73.5：幕前启动器移至右下角**——日志页右上「复制」等页头按钮被悬浮的「开幕前」启动器遮挡（1680px 窗口）；`FrontstageLauncher` 从 `top-4 right-4 z-50` 改为 `bottom-6 right-6 z-40`，让出页头与右上角 toast 区域。新增 Playwright 回归（1680px 日志页「复制」trial click，旧位置已实测复现拦截）。playwright **42 passed / 5 skipped**（+1）。）
>
> 最后更新: 2026-10-26（**v0.73.4：E2E 任务固定 Ubuntu 24.04**——GitHub `ubuntu-latest` 当天指向 Ubuntu 26.04，当前 Playwright 不支持该平台，`e2e-check` 在未改前端代码的提交上误红；`.github/workflows/build.yml` 的 e2e 任务显式 `runs-on: ubuntu-24.04`，经验入档 LESSONS 12。无应用代码变更。）
>
> 最后更新: 2026-10-26（**v0.73.3：创世管理 Agent 熔断 salvage + 单调用回退**——用户真机创世报「管理 Agent 被熔断（达到最大轮数），资产生产未完成」；legacy 创世此前对 producer 熔断直接判死、已写资产作废。现在熔断后先落库已有资产并继续首章（进度 degraded），`spawn_producer_resume` 后台补齐世界/大纲/关系；黑板无可用资产时走一次单调用 JSON 回退（复用 producer 系统提示词）产出最小资产包；Producer `max_turns` 12→16，熔断日志记录每轮 action。`cargo test --lib` **1827 passed / 10 ignored**（+2 回归）。**未关闭**：真机创世未复跑（需 deepseek-flash + Qwen3.5 工具档再验）。）
>
> 最后更新: 2026-10-26（**v0.73.2：CI 格式检查固定 rustfmt 版本**——v0.73.1 推送后 Windows `rust-check` 在「Check Rust formatting」红，而本次未改任何 `.rs`；根因是 CI 每日拉最新 nightly rustfmt（Windows 当天为 2026-10-25 版），`wrap_comments` 换行算法变化。`.github/workflows/build.yml` 与 `.githooks/pre-commit` 固定 `nightly-2026-10-05`，经验入档 LESSONS 11。无应用代码变更。）
>
> 最后更新: 2026-10-26（**v0.73.1：模型超时设置回到「模型」页签 + 设置页健壮性修复**——超时面板从「写作」页签最下方迁到「模型」页签新增的「超时」子页签（管理 / 路由模拟 / 健康 / 超时），`timeout`/`timeouts` 深链直达；`WorkflowSettings` 对 `list_workflows` 返回非数组时用 `Array.isArray` 兜底，不再整页被错误边界替换；`docs/USER_GUIDE.md` 同步标签结构。验证：tsc ✅、vitest 625 passed / 3 skipped、playwright **41 passed / 5 skipped**（+2 回归）、prettier ✅；Rust 侧无改动，1826 passed / 10 ignored 基线不变。）
>
> 最后更新: 2026-10-15（**v0.73.0：后台 LLM 链条效率改造**——决策引擎 Laya 经约 100 次真机实测后**全线不采用**（盘点见 `docs/audits/2026-10-15-decision-points-inventory.md`）；改造成果：①IngestPipeline **同内容结果复用**（同一正文被「资产回流」与「30s 提交」两条后台路径各跑一次三次 LLM，第二次起 0 次调用；指纹变即不复用）；②Step2/Step3 并发（三连→两轮）；③提交链**摘要 + mini review 合并为一次调用**（新资产 `chapter_commit_digest`，失败完整回退旧两步 + 连续失败 3 次熔断）；④死亡扫描同指纹 300s 内只扫一遍（`revive` 失效备忘）；⑤内部窄接口 `IngestLlm` 让「第二次 0 调用」成为可回归的端到端用例。`cargo test --lib` 1826 passed / 10 ignored（+10）。**未关闭**：真机端到端未复跑（不得宣称真机耗时已下降）；director 富化门控与网关切探惰性化评估后未做。v0.72.3：真机换模复测工具链 + 换模决策入档**（测试与文档，产品行为零改动）——探针 `ProbeLlm` 改**三档路由**（旧版只认 `TaskType::Editing`、把编辑档 `Proofreading` 误路由到创作档 deepseek → v0.72.2「发现 b」为假象）+ 连接超时对齐生产（10s→60s，10s 会误杀本地模型大提示词的非流式调用）+ gate 记录读取加轮询（落库走 detach 写，「0 行」是时序假象）+ 新探针 `real_machine_probe_role_model_viability`（换模矩阵：连通/章纲/编辑裁决）+ `STORYMOSS_PROBE_TOOL_MODEL`/`STORYMOSS_PROBE_EDITOR_MODEL` 覆盖 + `editor_verdict_prose_fallback` 提 `pub(crate)` + `e2e/mock-tauri.ts` 补 `check_update`/`get_current_version`（修既有 flake）。报告修正发现 a/b 归因并新增「§五 换模决策」「§5.6 换档后复测」。用户已据此换档：**工具模型 → Qwen3.5-27B-Uncensored；后台任务模型 → 本地 MLX 档 `Qwen3.8-Flash-Next-MLX-Serve`（127.0.0.1:11234，262k ctx）；创作档 deepseek-flash 不变**。换档后复测全绿：章纲 1835 字（含卷计划注入）/ 卷纲 ✅ / 质量门完整 8 维裁决 + `editor_gate_records` 落库 ✅ / 续写 1515 字 + 检索 + 手法 ✅。**未关闭**：新编辑档打分偏宽待数据；「合同兑现 0.00」待单查；v0.72.2 发现 c/d 未修。v0.72.2：真机功能探针 + 官网换实拍**——`agency::real_machine_probes`（真机库副本 + 真机模型，写作/编辑档按 TaskType 路由）三项探针首次把 v0.66–v0.72 新功能在真机跑通：检索召回第 1/2 章原文、卷纲在真实故事产出并注入章纲 prompt、重规划预览不落库、语料校准对真机 0 误报；四个发现（推理模型 content 空 / 编辑档不产出裁决 / 仪表盘窄屏竖排 / 图谱画布不渲染）记入报告。官网三张截图换真机实拍（旧图实为连接错误态）。**未关闭**：发现 a/b 需换模型后复跑，c/d 未修。v0.72.1：文档与官网同步（无代码变更）**——专题文档对齐实现：FEATURES 新功能补充 / CREATION_FLOW 增补与更正（Agency 唯一主线、新资产/新表/VOLUME 语义）/ MODULE_CHARTER agency 行与关键子模块登记 / TROUBLESHOOTING 4 条新排查 / KIMI 版本；Sherpa 与 ai-novel 审计补「落地状态」，16 份历史快照加横幅，ARCHITECTURE 顶部清单补 v0.66–v0.72.1；官网新增「长篇」区块并修正「五维/模式卡/四级评分者」等过时文案。**未关闭**：官网截图仍为 2026-07 旧版。v0.72.0：人类语料校准（Sherpa 借鉴 P2-7）**——引入 `resources/voice_corpus/`（6 部 PG 公版中文小说、约 12 万字）+ `corpus_calibration` 探针；据证据把 `FLAT_RUN_LEN` 3→4（人类语料 5/6 篇命中「恰好 3 句」而机器腔样本该规则零命中）；解耦句长离散度指标与发现门（新增 `SD_MIN_PARAGRAPH_SENTENCES`）；报告 `docs/audits/2026-10-14-human-voice-corpus-calibration.md`。**未关闭**：明清白话 ≠ 现代网文语域（下限参照）；探针不进 CI。v0.71.0：长篇稳定性回归门 + 创世概念体检（Sherpa 借鉴 P2-6/P2-9）**——`agency::serial_harness` 四拍串联（写死 → 重演死亡/使用不在场物品/说出未知秘密逐项被探针拦下，违规稿不落库、合规稿落库、死亡状态仍在；守卫测试防空门）+ `agency_problem_logline` 三问（张力/赌注/心理）与 `split_logline_diagnostics`（advisory 只记日志不污染 premise）。测试 +3（1816 passed / 5 ignored）。**未关闭**：真机未复跑；harness 测回路非文笔。v0.70.0：卷/弧中层计划（Sherpa 借鉴 P1-3）**——把 `story_contracts` 里早已定义却无人写入的 `VOLUME` 合同补成真资产：`story_system::volume_plan`（卷目标/卷末高潮/须兑现伏笔/线索预算/章范围；同卷号原地更新 version 递增；状态机 no_plan/in_volume/past_end）+ `generate_volume_plan`（Producer JSON 调用，作者显式触发）+ 章纲生成注入「本卷计划与卷内进度」（`scene_outline.md` 条件块；无卷纲逐字不变）+ 指南针规模接卷 + 运行维护「卷纲」页签与合同页展示。测试 +6（1813 passed / 5 ignored）、vitest +3（625）。**未关闭**：真机未复跑，不得宣称中观计划已在真机生效。v0.69.0：作者裁决回灌每拍手法池（Sherpa 借鉴 P1-5）**——V147 `beat_technique_log` 每拍落一行 + `agency::technique_feedback` 按时间窗把 Tab 接受/Esc 放弃归因到最近一拍的手法（≤1 小时、agent_type=writer）+ `human_voice::choose_technique_index` 纯函数（样本<5 走基准轮换 / 优选已被接受 / 避开已被证明不佳）+ 学习中心「章法偏好」区块与重置命令；只影响一条写作手段、不参与门限。测试 +10（1807 passed / 5 ignored）、vitest +1（623）。**未关闭**：真机未复跑，不得宣称作者偏好已真正改善续写。v0.68.1：v0.68.0 的 CI 收尾（分章切换用例超时加固，仅测试）**——`FrontstageApp.split-auto-switch.test.tsx` 在 Linux CI 因 `waitFor` 超时偶发失败（v0.67.0 同内容全绿、本机重复跑全绿、v0.66.0 未改前端同样红——纯时序抖动）：`asyncUtilTimeout` 统一 5s、三处显式等待提到 10s。产品代码零改动。v0.68.0：判官一致率（Sherpa 借鉴 P1-4）**——「编辑判的问题，作者后来改了吗」有数字了：V146 `editor_gate_records`（每次 gate 判定落一行，findings_json 原样保留含 evidence 的结构）+ `agency::editor_agreement` 引用幸存判定（char-bigram 包含率 ≥0.8 且引用 ≥6 字；被删/被改写=采纳）+ `agency_eval_overview` 新增 `editor_agreement` 段 + AgencyEval「判官一致率」卡（总采纳率/阻断命中/命中密度 + 每章对照）。只报不改，不参与门限。测试 +5（1797 passed / 5 ignored）。**未关闭**：真机未复跑，不得宣称判官质量已可量化到可信。v0.67.0：纲层失效与局部重规划（Sherpa 借鉴 P0-2）**——编辑旧章后，下游章纲不再默默过期：新增 `KIND_CHAPTER_OUTLINE`（刻意不入 `ALL_KINDS`，不参与后台自动重算；`should_auto_recompute` 已过滤）+ `agency::outline_replan`（候选判定复用 `chapter_plan_from_scene_outline` 不误伤手写大纲 / 确有下游章纲才标记 / `preview` 重生成 ≤3 章新纲不落库 / `apply` 只落库作者勾选条目并推进失效标记）；`update_scene` 在覆盖已有正文时标记；维护页「物料重算」新增中文标签、新旧章纲对照对话框（默认全部不勾选——手写/手调章纲天然受保护）与「忽略」。测试 +4（1792 passed / 5 ignored）、vitest +2（622）。**未关闭**：真机端到端未复跑，不得宣称计划漂移已在真机闭环。v0.66.0：续写检索接线（Sherpa 借鉴 P0-1）**——Sherpa 的叙事世界模型是「状态跟踪 + 按需检索」一对：StoryMoss 的状态侧（KG/知识边界/物品账本/分层摘要）早已在生产路径，检索侧（LanceDB 向量检索）实现完整却从未被生成消费（`QueryPipeline` 零调用方、写时 Bundle 参考场景退化为关键词重叠 top 3）。本版新增 `agency::retrieval` 检索门：续写前以节拍卡为查询源（在场角色/地点/冲突双方/下一节点/指令）做一次向量检索，把前文相关原文摘录作为只读块注入 writer prompt（排除当前章、≤4 条×≤240 字、块 ≤1200 字、摘录「【】」降级防段落标记混淆）；生产从 Tauri State 取库、失败静默降级；开关 `continue_retrieval_enabled`（默认开）；召回探针与注入/降级测试 +8 → `cargo test --lib` 1788 passed / 5 ignored。**未关闭**：真机端到端未复跑，不得宣称检索已改善续写质量。v0.65.4：v0.65.3 的 CI 收尾（用例隔离）**——v0.65.3 的 tag 构建挂 `frontend-check`：新增用例 macOS 绿、Linux 红，根因是幕前 `useFrontstageStore` 模块级单例跨用例污染（上一个用例的正文让新用例的 `captured.content` 断言在应用加载完成前通过），`beforeEach` 增加 store 复位、首次交互等候选出；产品代码与回归语义不变（pre-fix 代码下该用例仍红）。v0.65.3：幕前「续写后正文消失 / 章节点不开」真机缺陷修复**——真机《帝国的烟火》第 2 章续写 → 自动分章出第 3 章 → 幕前自动切换，用户看到续文消失、重启后又有、且第 3 章此后点不开；本机日志留痕三处独立缺陷：①`lazyLoadingChapterIdsRef` 只 add 不 delete（懒加载过一次的章本次会话内永久打不开）→ 在途去重 + 可重试；②`RichTextEditor` 的「有焦点不强制 setContent（W2-F1）/ Tab 接受后 30s 禁同步（v0.24.9）」把无交互的分章自动切换的新章正文挡掉（屏幕停在旧章、章标题已切走）→ 以章 id 为文档身份，切章优先于两道守卫；③`selectChapter` 无条件清除未确认幽灵续文 → 新纯函数 `isGhostDeliveredInContent` 判定是否已随新章正文呈现，未呈现则保留 + 顶栏提示。回归探针修复前逐条复跑为红：vitest 620 passed / 3 skipped（+11）、tsc ✅、playwright 39 passed / 5 skipped ✅。v0.65.2：主续写路径 system 提示词补文笔准则**——核对链路发现主续写的 system 提示词是 `CONTINUE_BEAT_SYSTEM`（assembly.rs 内联常量，用户不可覆盖）而非 `agency_lead_writer_system`：补第 7 条文笔（四模式情绪/句长参差/不解释主题/重复「说」/具体实物）+ 对照示例；`DRAMA_BEAT_SYSTEM` 按剧本语域补「情绪用可拍的动作与台词演」。v0.65.1：v0.65.0 收尾**——叙事架构层写进章纲规划（回声测试 / 因果松动一次 / 不要预支答案 / 不做「理解+接受+成长」收束 / 关系网稀疏 / 主题不直说）、改写纪律写进润色提示词（删优于加），新增六提示词契约测试；v0.65.0：人类文笔基线**——把「AI 写多了、人写少了」的分布偏移做成确定性规则与提示词。方法来源开源项目 sepia / StoryScope，逐条注明实测方向：`story_system::human_voice`（句长离散度 `flat-rhythm`、语气词缺失 `mood-particle-absent`、情绪具身化独大 `embodied-only`、连词堆叠、双音节填充、花式对话标签、抽象包装、段落过匀；全部 advisory + 量化指标）；每拍写作提示词注入 7 条固定准则 + 8 条手法池按篇幅轮换；editor 审查加【人类文笔基线】块与诊断纪律（分组核查 / 引用原文 / 白名单 / 优先删换）；commit 记录落库。校准既有模块：`prose_lint` 的「不是…而是」改为聚集（≥2）才报；`anti_ai` 三处方向错误判定修正（平直命名情绪不是缺陷、重复「说」是常态、感官密度低不是 AI 指纹），并修复「」引号对话整块漏检。验收探针：机器腔样本命中 5 条、人类腔样本 0 误报，句长 SD 6.24 对 14.97。v0.64.8：称号幻影行随死者一并排除——KG 里只有称号的角色行（公主/镇北王）按 v0.64.6 解析策略随死者退场。v0.64.7：**死人不得复活**——角色生死状态持久化。真机《帝国的烟火》第 2 章被打死的明成公主在第 10/11 章被续写成活人：生死此前只由「当前章末 1500 字」窗口临时推断、从未落库。V142 加 `characters.life_status`/`death_chapter` 并按章序扫描正文回填；`auto_commit` 与 `update_scene` 即时刷新；已死角色不进 cast/下一拍，角色卡注入「已死（第 N 章），不得作为活人行动」，导演锁渲染「已死」；单调写回 + 人物页「已死」徽标与一键改判（假死情节）。真机验收探针（库副本）通过：明成公主被排除出 cast、在 dead 名单、角色卡带标记。v0.64.6：**人物称呼归一**——`景亲王`/`景亲王曹元寿`、`苏世子`/`苏亦铁` 这类「同一人多个称呼」不再各占一个角色行：V140 别称表 + 建行前解析 + 命中即合并 + 抽取 aliases + V141 启动迁移。v0.64.5：**同章重复续写不落 commit**——改为复用既有行的 UPSERT。v0.64.4：**模型失败不再伪装成「文本过短」**、探测超时不再跳过最后一个候选。含 v0.64.3：**下引号孤行根除**。v0.64.2：续写人物关系错乱修复 + 关系不变量守卫）
>
> v0.30.43：修复续写内容丢失根因--flushSceneSave 读取滞后 latestContentRef + onChapterUpdated 覆写未保存内容）
> GitHub: https://github.com/91zgaoge/StoryMoss

---

## 🚧 当前迭代

- **Agency 多代理创作框架**：P1（多代理框架骨架）+ P2（质量门 / 并发与 token 预算 / 并行稳态循环 / request_id 定点取消 / 续写循环 / 资产落库 / smart_execute 切换与旧 GenesisPipeline 移除）+ P3（角色×任务模型路由 / 全局 LLM 并发闸门 / 注入 token 预算与黑板三档目录 / agency_sessions 会话快照 / agency_resume_run 跨会话恢复 / V109 并发护栏）+ P4（code/rule/model/human 四级 grader / Gate v2 加权评分阈值 0.75 / V110 里程碑检查点与对比 / eval harness 与 baseline 回归门 / 评估仪表盘页）+ P5（持续学习双轨：observations.jsonl 观察层 + 后台 analyzer + instinct 文件层 / 置信度引擎 / ≥0.8 跨 story 晋升物化 skill.yaml / 学习中心页 / 代理工作室页 / eval CI 门禁）已完成。除真机验收外 P1–P5 已完成，框架收官。**v0.30.1 创世提速（Genesis Fastpath）已发布**：创世压缩为三阶段 4 次 LLM 调用（概念包 -> 主创首章 ∥ 管理深度资产 -> 编辑质量门），典型远程模型首章 ≤3 分钟；主创模型优先（多模型时 Tool 档排除 active/creative，单模型时主创先出首章）；单调用解析失败自动回退 legacy 串行流程，取消信号不误入回退；smart_execute 超时回退统一 600s。

---

## ✅ 最近完成功能

### v0.73.0 - 后台 LLM 链条效率改造（2026-10-15）

- **IngestPipeline 同内容结果复用**：`ingest_with_cancel` 入口查「同故事 + 同正文指纹」缓存
  （TTL 900s / 16 条 / 仅成功写），命中即整链跳过返回上次结果——每次重复省最多 9 次串行后台 LLM。
- **Step2/Step3 并发**：`tokio::join!`（两步只依赖 Step1 分析结果；错误类型非 Send 已在 join 内收敛为 String）。
- **提交链合并调用**：新资产 `resources/prompts/memory/chapter_commit_digest.md` +
  `chapter_summary::{build_digest_prompt, parse_commit_digest, summarize_and_review_chapter}`；
  `auto_commit` happy path 每章 2 次 LLM → 1 次，失败回退旧两步，连续失败 3 次本会话停用合并路径。
- **死亡扫描去重**：`life_status` 扫描备忘（故事/章/指纹 300s），`revive` 清备忘。
- **窄接口**：`memory::ingest::IngestLlm`（`LlmService<R>` 全运行时实现），端到端计数桩用例。
- **验证**：`cargo test --lib` 1826 passed / 10 ignored；clippy 0 / fmt / guard / tsc / vitest 625 /
  playwright 39 / prettier 全绿。
- **未关闭**：真机端到端未复跑；Laya 不采用；director 富化门控与网关切探惰性化未做。

### v0.72.3 - 真机换模复测工具链 + 换模决策入档（2026-10-15）

测试与文档版（产品行为仅一处 `pub(crate)` 可见性）：

- **探针修正**：三档路由（`CreativeWriting`→创作 / `WorldBuilding|Analysis`→工具 /
  `Proofreading|Editing`→编辑）；`build_adapter` 连接超时 10s→60s（对齐生产）；gate 记录读取
  加 10s 轮询；探针 2 打印章纲 prompt 长度与开头。
- **新探针 4**：`real_machine_probe_role_model_viability`——对配置里每个档案直连跑「连通 /
  章纲式产出 / 编辑裁决 JSON（直接调用生产散文回退函数）」三列矩阵；env 覆盖
  `STORYMOSS_PROBE_TOOL_MODEL` / `STORYMOSS_PROBE_EDITOR_MODEL` 支持换模前试穿。
- **e2e 加固**：`e2e/mock-tauri.ts` 补 `check_update`/`get_current_version`——`useUpdater(true)`
  挂载 5s 后自动检查，mock 未实现时慢机/并行负载下页面加载类用例的「无 console 错误」断言偶发红。
- **换档后复测**（读真机配置）：探针 2 章纲 1835 字 + 卷纲 ✅；探针 1 续写 1515 字 / 检索块 /
  手法落库 / 质量门完整裁决 / `editor_gate_records` 1 行 ✅；矩阵三档（Qwen3.5 章纲+裁决 ✅、
  新 MLX 章纲+裁决 ✅、deepseek 章纲 ✅ 但结构类调用间歇空响应）。
- **验证**：`cargo test --lib` 1816 passed / 10 ignored；clippy 0 error；tsc / vitest 625 / playwright 39 /
  fmt / prettier / guard 全绿。
- **未关闭**：新编辑档（MLX）打分偏宽（8 维全 5.0）待判官一致率数据；「合同兑现 0.00」既有现象待单查；
  发现 c（仪表盘窄屏竖排）/ d（图谱画布不渲染）未修。

### v0.72.2 - 真机功能探针 + 官网换实拍（2026-10-14）

- **新增**：`agency::real_machine_probes`（3 项 ignore 探针：续写检索+手法+质量门 / 卷纲+章纲注入 /
  重规划预览）；`life_status` 真机探针加数据形态守卫。
- **真机结论**：✅ 检索（第 1/2 章原文召回）/ 手法落库 / 卷纲+注入契约 / 预览不落库 / 语料校准 0 误报；
  ⚠️ 判官裁决链路可达但真机编辑档模型不产出裁决。
- **发现**：①deepseek-flash 为推理模型（长输出 content 空 → 章纲类不可用）；②编辑档 Qwen 达最大轮数；
  ③仪表盘「创作路径」面板 ≤1115pt 竖排；④知识图谱画布真机不渲染。详见
  `docs/audits/2026-10-14-real-machine-probe-report.md`。
- **官网**：三张截图换真机实拍 + 文案同步（旧图为 2026-07 的连接错误态）。
- **验证**：Rust 1816 passed / 9 ignored（+3 ignored）；clippy/fmt/guard ✅；官网 25 passed / build ✅。
- **未关闭**：换模型后复跑（a/b）；c/d 修复；后台质检真机手动观察。

### v0.72.1 - 文档与官网同步（2026-10-14）

- **文档**：FEATURES 新功能补充；CREATION_FLOW「增补与更正」（创世/续写主线更正 + 新提示词资产
  / `volume` 变量 / V146/V147 / VOLUME 合同 / 新增注入块与台账）；MODULE_CHARTER `agency` 行 +
  关键子模块登记 + prompts 禁依赖；TROUBLESHOOTING 4 条新排查 + 版本/死链修复；KIMI 版本；
  USER_GUIDE 头部；Sherpa/ai-novel/project-review/laya 四份审计补落地状态或修正引用；
  16 份历史快照加「历史快照」横幅；ARCHITECTURE 顶部清单补 v0.66.0–v0.72.1 八条。
- **官网**：新增「长篇」区块（按需检索 / 卷纲 / 改稿不漂 / 跨拍守卫）+ 导航「长篇」；
  修正「五维审查→八维」「模式卡→已学模式」「四级评分者→三级加权 + 修改率独立信号」；
  循环学习补「章法偏好」；CTA 与 meta 描述同步。
- **验证**：Rust 基线不变（1816 passed / 6 ignored）；官网 vitest 25 passed（+1）、tsc / build /
  prettier 全绿；推送触发 deploy-landing。
- **未关闭**：官网截图仍为 2026-07 旧版（需运行应用重截）；5 张未引用截图保留。

### v0.72.0 - 人类语料校准（Sherpa 借鉴 P2-7，2026-10-14）

- **改动**：`resources/voice_corpus/`（6 部 PG 公版中文小说 + README）+ `corpus_calibration`
  探针（ignore；逐篇命中与 SD/CV 分位，可落 JSON）；`FLAT_RUN_LEN` 3→4（有证据）；
  指标/发现门解耦（`SD_MIN_PARAGRAPH_SENTENCES=3`）；校准报告入 docs/audits。
- **验证**：`cargo test --lib` **1816 passed / 6 ignored**；机器腔探针命中不降（5 条）、
  人类对照 0 误报；clippy 0 error / fmt / guard / tsc / vitest 625 全绿。
- **未关闭**：明清白话语域边界；未断言人类命中率上限；探针不进 CI。

### v0.71.0 - 长篇稳定性回归门 + 创世概念体检（Sherpa 借鉴 P2-6/P2-9，2026-10-14）

- **P2-6**：`agency::serial_harness` 同场景四拍串联——写死 → 重演死亡被拦 / 使用不在场持有者
  物品被拦 / 说出 secrets_unknown 被拦；违规句四拍后一次未落库、死亡状态仍在；守卫测试
  `tests/serial_harness_guard.rs`。
- **P2-9**：`agency_problem_logline` 三问 + 「首行 logline + 三行诊断」；`split_logline_diagnostics`
  切分（advisory 记日志；旧格式不误伤）；registry 契约测试。
- **验证**：`cargo test --lib` **1816 passed / 5 ignored（+3）**；前端未改动（vitest 625）；
  clippy 0 error / fmt / guard / tsc 全绿。
- **未关闭**：真机未复跑；harness 测跨拍约束回路而非模型文笔；诊断依赖模型遵循格式且只进日志。

### v0.70.0 - 卷/弧中层计划：VOLUME 合同（Sherpa 借鉴 P1-3，2026-10-14）

- **为什么**：Sherpa 的层级规划器是「季→弧→序列→剧集→场景」；StoryMoss 的三幕书纲与逐章章纲
  之间没有正向计划层，而 `story_contracts` 的 `VOLUME` 类型早已定义、读路径已实现、全库无写入方。
- **改动**：`story_system::volume_plan`（存取/状态机/渲染）；`generate_volume_plan` + 提示词资产
  `agency_volume_planner_system.md`；章纲生成 `volume` 变量注入（`{{#if volume}}` 条件块）；
  指南针规模接卷；`volume_plan_overview`/`generate_volume_plan` 两命令；维护页「卷纲」页签 +
  合同页 VOLUME 展示。
- **验证**：`cargo test --lib` **1813 passed / 5 ignored（+6）**；vitest 625（+3）；
  clippy 0 error / fmt / guard / tsc / playwright 39 全绿。
- **未关闭**：真机未复跑；卷纲 v1 不可手改；章号顺延不重编号卷范围；短剧未接。

### v0.69.0 - 作者裁决回灌每拍手法池（Sherpa 借鉴 P1-5，2026-10-14）

- **为什么**：Sherpa 用行为数据训练散文引擎；StoryMoss 的对位是把作者裁决变成每拍决策的
  权重——v0.65.0 起每拍注入一条写作手法，但 Tab 接受/Esc 放弃从未影响下一拍用哪条。
- **改动**：手法池加稳定 id；V147 `beat_technique_log` 每拍落一行；`agency::technique_feedback`
  时间窗归因（窗口外/非 writer 不归因）与统计/重置；`choose_technique_index` 纯函数（无数据
  基准轮换 / 优选≥0.5 质量且样本≥5 / 基准位≤0 前移避开）；`write_beat_once` 选招传入
  prompt（旧渲染函数保留 None 包装，顺序契约不动）；Append/NextChapter 落库；学习中心
  「章法偏好」区块 + `agency_reset_technique_stats`。
- **验证**：`cargo test --lib` **1807 passed / 5 ignored（+10）**；vitest 623（+1）；
  clippy 0 error / fmt / guard / tsc / playwright 39 全绿。
- **未关闭**：真机未复跑；归因时间窗近似；modify 类反馈前端尚未产生。

### v0.68.1 - v0.68.0 的 CI 收尾（分章切换用例超时加固，2026-10-14）

- **为什么**：v0.68.0 的 tag 构建挂在 `frontend-check`——分章自动切换用例在 Linux CI 因
  `waitFor` 超时失败（默认 1s / 显式 5s 两种上界各命中一次）；v0.67.0 同内容全绿、本机重复跑
  全绿、v0.66.0（未改前端）同样红 → 纯时序抖动。
- **改动（仅测试）**：`configure({ asyncUtilTimeout: 5000 })` + 三处显式等待 5s → 10s。
- **验证**：vitest 622 passed / 3 skipped；该文件重复跑 3 次全绿；tsc / prettier ✅；
  未改 Rust（1797 passed / 5 ignored 基线）。
- **未关闭**：v0.66.0 / v0.68.0 的 tag 构建未产出安装包（上传步骤随之跳过，不污染
  `latest.json`）；以本版为发布版本。

### v0.68.0 - 判官一致率（Sherpa 借鉴 P1-4，2026-10-14）

- **为什么**：Sherpa 用「评估器与人类审阅者 80–90% 匹配率」证明判官可用；StoryMoss 的
  editor 判 blocking 时必须引用草稿原文，但这条材料被压平成字符串、从未落库，没有指标回答
  「编辑判的问题，作者后来改了吗」。
- **改动**：V146 `editor_gate_records`（gate 判定落一行；findings_json 保留 evidence；
  写入点 `evaluate_gate_impl` 三条路径共用、best-effort）。`agency::editor_agreement`：
  引用幸存判定（确定性；char-bigram 包含率 ≥0.8、引用 ≥6 字；每章取最新记录）+
  `human_signals` 修改率对照；`agency_eval_overview` 加 `editor_agreement` 段；
  AgencyEval 页「判官一致率」卡（总采纳率 / 阻断命中 / 命中密度 / 每章表）。
  **只报不改**：不参与门限、不自动调权重。
- **验证**：`cargo test --lib` **1797 passed / 5 ignored（+5）**；vitest 622（卡渲染断言）；
  clippy 0 error / fmt / guard / tsc / playwright 39 passed / 5 skipped 全绿。
- **未关闭**：真机未复跑（≥3 章后人工核对 1 个样本）；未覆盖误报维度；一致率只报不改。

### v0.67.0 - 纲层失效与局部重规划（Sherpa 借鉴 P0-2，2026-10-14）

- **为什么**：审计 `docs/audits/2026-10-14-sherpa-benchmark-analysis.md`——Sherpa 的层级规划器
  「识别变化、追踪下游影响、仅重规划受影响的部分」；StoryMoss 的失效重算覆盖物料层
  （章摘要/分层摘要/快照/关系审计），但章纲（计划层）不在失效范围内：改了第 3 章，第 4 章
  以后的章纲不受任何影响。
- **改动**：`recompute` 新增 `KIND_CHAPTER_OUTLINE`（**刻意不入 `ALL_KINDS`**）+ `mark_stale_kind`/
  `clear_stale_kind` + `should_auto_recompute` 过滤非物料类（防计划标记每轮提交空转触发重算）。
  新模块 `agency::outline_replan`：`chapter_outline_candidates` / `mark_outline_stale_for_edit`
  （确有下游章纲才标记，from=编辑章+1）/ `preview`（≤3 章、不落库）/ `apply`（只落库勾选条目，
  `set_chapter_plan_prefix` 保留【当前场大纲】卡块；确认到第 M 章后标记清理后重标到 M+1，
  全部处理完才清除）。`update_scene` 覆盖已有正文且确有下游章纲时标记。命令
  `preview/apply_chapter_outline_replans` + `dismiss_stale_material`；维护页新增中文标签、
  新旧章纲对照对话框（默认全部不勾选）与「忽略」，「重算」起始章不再被计划层拉低。
- **验证**：`cargo test --lib` **1792 passed / 5 ignored（+4）**；vitest **622 passed / 3 skipped（+2）**；
  clippy 0 error / fmt / guard / tsc / playwright 39 passed / 5 skipped 全绿。
- **未关闭**：真机端到端未复跑（编辑旧章 → 维护页 → 预览/应用 → 标记推进或清除）；
  重规划手动触发（不自动改写）；每轮上限 3 章。

### v0.66.0 - 续写检索接线（Sherpa 借鉴 P0-1，2026-10-14）

- **为什么**：`docs/audits/2026-10-14-sherpa-benchmark-analysis.md`——Sherpa 的叙事世界模型是
  「状态跟踪 + 按需检索」一对；StoryMoss 状态侧（KG/知识边界/物品账本/分层摘要）在生产路径，
  检索侧实现完整却零生成调用（`QueryPipeline` 模块级 `#![allow(dead_code)]`；写时 Bundle 参考
  场景退化为关键词重叠 top 3）。本版把「按需取精确上下文」接进续写主路径。
- **改动**：新增 `agency::retrieval`——`build_retrieval_query`（节拍卡 → ≤200 字查询：
  在场角色 ≤4 / 地点 / 冲突双方 ≤2 / 下一节点 / 指令 ≤40 字）+ `render_retrieval_block`
  （排除当前章及以后、score 降序同章去重、≤4 条 × ≤240 字、块 ≤1200 字、摘录「【】」降级
  「「」」防段落标记混淆）+ `fetch_retrieval_block`（embed → `ports::VectorStore::search`，
  失败静默降级；`text_search` 前缀 LIKE 中文召回不了弃用）。`AgencyCoordinator` 生产从
  Tauri State `try_state` 取库、`#[cfg(test)] for_test_with_store` 注入；注入点在
  `write_beat_once` 的 `continuity_blocks` 生成后、`render_parts` 前（Bundle 区受保护段，
  prompt 顺序契约不变）；开关 `AppConfig::continue_retrieval_enabled`（默认开）。
- **验证**：`cargo test --lib` **1788 passed / 5 ignored（+8）**：7 单测 + 召回探针
  （FakeVectorStore 埋「第 2 章 玉佩交给苏会山」→ 写第 40 章召回到）+ coordinator 集成
  （检索块进 prompt / 当前章排除 / 无库整块缺席）；clippy 0 error / fmt / guard ✅；
  前端未改动（vitest 620 / 3 skipped、playwright 39 / 5 skipped 沿用 v0.65.4 基线）。
- **未关闭**：真机端到端未复跑（**不得宣称检索已改善续写质量**）；本地哈希 embedding 召回
  有限；无相关性阈值过滤；后续版本：v0.67.0 纲层失效与重规划、v0.68.0 判官一致率。

### v0.64.12 - 自动后台重算 + 指纹感知（2026-10-08）

- **V145** `scene_commits.summary_source_hash`（提交时写正文指纹）；`recompute_scoped` 指纹感知：
  只重算正文变过的章、只重建摘要变过的段（长书不再等于一次全量重写）。
- **自动触发**：提交防抖成功后若存在「自第 N 章起失效」且 N ≤ 提交章，后台自动重算——
  后台模型闸门 + 同故事并发去重 + 单轮 12 章上限（超出保留标记续算）+
  `AppConfig::auto_recompute_after_edit` 开关（默认开）。
- **真机探针**：一轮重算 4 条重写 → 二轮 0 条重写 / 4 条未变；自动判定 `Some(9)`。
- **基线**：`cargo test --lib` 1764 passed / 4 ignored（+5）；vitest 609 / 3 skipped。

### v0.64.11 - 物料失效重算 + 关系归一 + 摘要失败可见（2026-10-08）

- **物料失效与重算**：V143 `story_material_staleness`（编辑正文即记「自第 N 章失效」）+
  `story_system::recompute`（章节摘要按当前正文重算、分层摘要/全书纲要删旧重建、快照重写、
  关系支撑审计）+ 运行维护页「物料重算」页签与两个命令。
- **关系归一**：V144 两列（`relation_kind` 受控词表 + `relation_flags`）+ `db::relation_kind`
  分类器，接入冲突阶梯敌意判定与关系不变量血亲/配偶判定；`relation_retract` 按
  `kg_relations.evidence` 摘证据撤回（编辑路径已接）。
- **摘要失败可见**：`summarize_chapter_with_quality` 与 `SegmentRefreshReport` 的所有回退/
  失败路径入质量债。
- **真机探针**（库副本）：46 行关系全归一、失去支撑 0 行、`mark_stale(9)` → 重算通过。
- **基线**：`cargo test --lib` 1759 passed / 4 ignored（+14）；vitest 609 / 3 skipped（+2）。

### v0.64.10 - 冲突升级/衰减：同一对峙不得连拍复述（2026-10-08）

- `ConflictStage` 四阶梯（加压→升级→结账→余波），从上一拍卡块的 `冲突：` 行推进；
  `compile_beat_card_located_prev` 接线 Append / observe / 批量三条路径；上一对到余波
  即轮换到别的对峙对。
- 探针两缺口入质量债：「冲突未升级」（升级/结账级缺代价标记）、「冲突原地复述」
  （与前文 bigram 相似度 ≥0.62，新增 `TextUtils::char_bigram_similarity`）。
- **真机探针**（库副本）：真机第 10 章正文连编译两拍 Press → Escalate。
- **基线**：`cargo test --lib` 1745 passed / 4 ignored（+7）。

### v0.64.9 - 续写重演修复 + 投影 writer 恢复落库（2026-10-08）

- **重演根因四段**：卡块回灌成章纲；`_existing_outline` 参数被忽略导致新建章章纲被覆盖丢弃；
  方法论兜底「下一拍」被落库并被逐拍采纳；自动分章新章从不生成章纲（只有近文阵容 + 静态
  敌意关系）。**修复**：章纲合并 + 兜底句不落库不采信 + 只剥卡块形态的 `chapter_plan_from_scene_outline`
  + `needs_plan` 时 Append 补章纲（落库为前缀）。
- **投影 writer**：`missing field subject` / `entity_id` 的真因是反序列化目标没有生产者
  （实际产物是 KG 实体/关系视图）；`normalize_delta_items` 兼容四形态并落库。
- **真机验收**（库副本）：真机 commit 产物跑两个 writer 全部成功，`memory_items` state+entity
  250 行。
- **基线**：`cargo test --lib` 1738 passed / 4 ignored（+7）。

### v0.64.8 - 称号幻影行随死者一并排除（2026-10-08）

- KG 里的纯称号幻影行（`公主`、`镇北王`，无 `characters` 行）随死者一并排除出 cast：
  `life_status::dead_names` 复用 v0.64.6 的 `resolve_character_id` 解析策略（精确名 →
  别称表 → 唯一同人形态命中），解析不出来不猜。
- 真机探针 dead 名单 `[公主, 明成公主, 苏会山, 镇北王]`；新增契约
  `dead_names_expand_to_registered_aliases`。
- **基线**：`cargo test --lib` 1731 passed / 4 ignored（+14）。

### v0.64.7 - 死人不得复活：角色生死状态持久化（2026-10-08）

- **真机事故**：明成公主第 2 章被一拳打死（「七窍喷血……登时气绝」「明成公主的尸体躺在原处」
  「公主尸身移西院」），自动续写到第 10、11 章又让她走路、说话、夺印、抓人手腕——同一场景里
  她的尸体仍停在门板上。
- **根因**：生死唯一来源是 `dead_names_in_text` 对**当前章末 1500 字**（`PRIOR_CAST_CHAR_CAP`）
  的扫描；第 2 章的死亡到第 9 章早已滑出窗口。抽取的死亡信号只落在
  `kg_entities.attributes.status`（不进任何注入路径），`characters` 无生死列。
- **修复**：V142 两列 + 存量回填（章序扫描正文，KG `status=Dead` 兜底）；判定下沉
  `utils::death_text`、列读写回填在 `db::character_life`、策略在 `story_system::life_status`；
  `auto_commit` / `update_scene` 即时落库；`beat_card` dead 名单与下一拍并入持久化已死；
  `WriteTimeBundle` 角色卡注入「已死（第 N 章），不得作为活人行动」；单调写回 +
  人物页徽标与一键改判（`set_character_life_status`）。
- **真机验收**（库副本，未触碰原库）：`苏会山`、`明成公主` → 第 2 章已死；真机第 10 章正文
  编译节拍卡：她不在 cast、在 dead 名单；写作包角色卡为「已死（第2章），不得作为活人行动」。
- **基线**：`cargo test --lib` 1730 passed / 4 ignored（+13）；vitest 607 / 3 skipped（+3）；
  clippy 0 error；fmt / prettier / guard / tsc 全绿。

### v0.64.6 - 人物称呼归一（2026-10-07）

- **问题**：同一人物的不同称呼各占一个角色行（景亲王/景亲王曹元寿、苏世子/苏亦铁、奉乾帝/奉乾皇帝），关系表与提示词出现"两个同一个人"。
- **根因（数据层，不是模型）**：抽取要求 `name` 取文本中出现的名字 + 建行按名精确匹配 + `characters` 无别称层 + 称号词表仅 11 词。
- **修复**：V140 别称表、建行前解析（精确名→别称→称号形态）、命中即合并（改线六个引用面 + 正文名字 token + 补齐空字段）、抽取 prompt 增 `aliases` 与归并要求、称号词表扩充与「称号在前」形态、V141 启动合并存量。
- **本机数据已修**：苏世子→苏亦铁、奉乾皇帝→奉乾帝、景亲王→景亲王曹元寿；关系 25 行无重复无悬空；备份 `cinema_ai.db.bak-v0.64.6-*`。
- 基线：Rust 1717 / 3 ignored（+8）；vitest 604 / 3 skipped；clippy 0 error。
- **未关闭**：字/号/官职靠 LLM aliases；同名候选多于一个时不猜。

### v0.64.5 - 同章重复续写不落 commit（2026-10-07）

- **事故**：第 2 章首次提交后，每次续写保存都报 `auto_commit failed … UNIQUE constraint failed: scene_commits.story_id, scene_commits.chapter_number`。
- **根因**：一章一条（唯一索引）却被 `init_commit` 用 INSERT 实现 → 第二步起必然冲突，那一轮的 review/摘要/履行度/KG/增量/投影全部不落。
- **修复**：`upsert_pending`（复用行、重置 pending、刷新挂载、清空派生字段，避免旧摘要被当当前事实）；`init_commit` 与命令层一并幂等。
- 基线：Rust 1708 / 3 ignored（+3）；vitest 604 / 3 skipped；clippy 0 error。
- **未关闭**：本机第 2 章 commit 待下次保存/续写重算；真机端到端未复跑。

### v0.64.4 - 模型失败可见性 + 探测超时韧性（2026-10-07）

- **事故**：加正文后续写崩在 `write_beat_once 过短（0 字符），续写回退仍失败`。
- **诊断**：四个端点中本机 `127.0.0.1:11500` 与局域网 `:17092` 不可达、deepseek 401，仅剩 `:17098` 健康（实测 0.68s）——但它在 5s 起跑探测中超时被跳过，全部候选失效。
- **修复**：模型失败立即带原因失败（不再吞成空文本 → 不再报「过短」）；探测超时若已是最后一个候选则真打一次；`StreamOutput` 渲染前合并悬挂闭合引号。
- **含 v0.64.3 全部内容**：下引号孤行根除（句读切分 + 段首并回 + V139 迁移），v0.64.3 未上传安装包。
- 基线：Rust 1705 / 3 ignored（+1）；vitest 604 / 3 skipped；clippy 0 error。
- **未关闭**：模型端点需用户恢复；真机端到端未复跑。

### v0.64.3 - 下引号孤行根除（2026-10-07，未发布，内容并入 v0.64.4）

- **根因**：`splitChineseSentences` 在句末标点处断开，收尾引号被切给下一句；段落组装正好在那里断段 → `<p>”\n正文…</p>`（真机《帝国的烟火》第 2 章两处）。此前三次修复都只覆盖「整段仅闭合标点」，引号后带正文的漏掉。
- **修复**：句末标点后的收尾符归属本句（源头）；新增「段首并回」规则（前端 + Rust 同规则），段首只认有方向的收尾符（ASCII 直引号保持）；`autoFormatText` 三条路径与 `textToParagraphsHtml` 统一走「孤段 + 段首」合并；V139 存量迁移幂等修库。
- 基线：Rust 1704 / 3 ignored（+6）；vitest 604 / 3 skipped（+10）；clippy 0 error。
- **未关闭**：存量修复依赖新版本启动时迁移；真机端到端未复跑。

### v0.64.2 - 续写人物关系错乱修复（2026-10-07）

- **事故**：《帝国的烟火》续写第二章台词错位——「景亲王江顾然」两人并成一体、景亲王对大执事说「苏爱卿，你儿子娶的是公主」。
- **根因**：配偶启发式整串 `contains("配偶")` 致笛卡尔积（一处「一并坐下」把角色与全部在场者写成夫妻）；`persist_inferred_relationships` 的覆盖条件把「类型不同」当覆盖理由，父子/兄妹/同僚被改写成夫妻；同一份清单既进提示词又落库。
- **修复**：逐段匹配 + 去内部标记泄漏 + 落库只修脏/填空；`sanitize_relations`/`sanitize_bundle_relations` 覆盖【本拍人物关系】与【角色情感关系】两条注入路径；拦下行与探针遗留缺口入质量债（`continue_relations` / `continue_probe`）。
- **本机数据修复**：32 行误写夫妻 → 回填 6 / 删除 26；幻影人物「景亲王江顾然」清除（备份 `cinema_ai.db.bak-v0.64.2-*`）。
- 基线：Rust 1698 / 3 ignored（+7）；vitest 594 / 3 skipped；clippy 0 error。
- **未关闭**：运行中的 0.64.1 需升级；第二章正文错乱台词待作者决定；同名重复角色行未合并；真机端到端未复跑。

### v0.64.1 - 发布链路恢复（2026-10-07）

- **0.64.0 已上线**：latest.json=0.64.0；dmg/msi/AppImage/deb 全 200（Apple 公证协议签署生效）。
- landing 兜底版本 0.58.0 → **0.64.0**。
- 分章自动切换用例三处等待显式 5s（CI 抖动曾阻塞发布）。
- v0.60.0–v0.63.0 补推到 GitHub（此前只在 Cursor 代理），CI 恢复运行。
- 基线：Rust 1691 / 3 ignored（无改动）；vitest 594 / 3 skipped；landing 24。

### v0.64.0 - 运行维护页 + 声明式投影路由表（2026-10-06）

- **P3-F**：`PROJECTION_ROUTES` 声明式路由表（产物 × writer），注册顺序与状态键从表派生，commit 记录路由摘要；6 项契约测试。
- **运行维护页**：质量债 / 待确认 / 文风偏好 / 成本 四 Tab（补齐 P2/P3 的 UI 缺口）；+4 vitest。
- **修复**：`clippy::redundant_comparisons`（v0.63.0 CI 失败根因）；`cargo clippy` 纳入每版验证。
- 基线：`cargo test --lib` 1691 passed / 3 ignored（+6）；vitest 594 passed / 3 skipped（+4）；clippy 0 error。
- **未关闭**：真机端到端未复跑；v0.63.0 tag 保留不回改；网站发布待本版 tag 跑通。

### v0.63.0 - 工程纪律（P0–P3 收官，2026-10-06）

- **P3-A 质量债**（V138）：质检降级/未解决问题入账（含建议回收窗口），幂等，可结清/忽略。
- **P3-C 检查点 + 时间旅行**（V138）：每 10 章快照；`query_story_as_of` 回溯「截至第 N 章」的角色已知与真相揭示（物品账本标注 current_only）。
- **P3-D 终局指南针**：确定性派生并注入续写（零额外 LLM）。
- **P3-B 待确认队列**（V138）：ingest 新增规则类资产（importance ≥7）入队待作者确认。
- **P3-E 三把尺子组合契约**：同一故事内组合回归 玉佩/知识边界/级联。
- 基线：`cargo test --lib` 1685 passed / 3 ignored（+14）；vitest 590 / 3 skipped（无前端改动）。
- **未关闭**：P2-B/P2-D/P3-A/P3-B 无 UI；P3-F 路由表未实施；真机端到端未复跑；**不得宣称续写质量已修复**。

### v0.62.0 - 文本质量与成本（2026-10-06）

- **P2-A prose_lint**：确定性两档规则（注入术语泄漏/否定排比/章尾预告腔 blocking；破折号密度/重复句/极短收尾 advisory），接入 commit review 与 editor_qc 预注入。
- **P2-B 文风逆向学习**（V137 `style_preferences`）：手改 → 防抖 120s 提炼 → 续写【作者文风偏好】。
- **P2-C 伏笔增强**（V137 增列）：证据锚定、强度/隐藏度、伏笔链、单章上限 5、注入话术窗口分档。
- **P2-D 成本账本**：按故事聚合 + 阈值提示 + 计费盲区哨兵；命令 `get_story_cost_summary`。
- 基线：`cargo test --lib` 1671 passed / 3 ignored（+18）；vitest 590 / 3 skipped（无前端改动）。
- **未关闭**：真机验证；P2-B/P2-D 无 UI；**不得宣称续写质量已修复**。

### v0.61.0 - 分层记忆金字塔（2026-10-06）

- **P1-A 语义摘要**：`summary_text` 从 1000 字截断升级为 LLM 100-150 字语义摘要（资产 `chapter_summary`，失败回退截断）。
- **P1-B 分层金字塔**（V136 `story_segment_summaries`）：每 10 章段摘要（数据不足一半跳过）+ 段数 ≥3 全书纲要；commit 后后台补齐。
- **P1-C 自适应窗口**：≤15→10 / 16-50→5 / >50→3 章窗口 + 段摘要/全书纲要注入；续写新增【故事纲要】块。
- 基线：`cargo test --lib` 1653 passed / 3 ignored（+10）；vitest 590 / 3 skipped（无前端改动）。
- **未关闭**：真机 10+ 章验证摘要质量；**不得宣称续写质量已修复**。

### v0.60.0 - 三把尺子：知识边界 / 物品归属 / 改稿级联影响报告（2026-10-06）

- **V135 四表**：`story_timeline_events`（世界真相/读者认知/揭示状态机）、`character_knowledge_log`、`item_holdings`、`cascade_impacts`。
- **知识边界**：ingest 抽取 `knowledge_updates`/`timeline_events`（修 secrets COALESCE 冻结断链）；续写注入【本拍信息差】【未公开真相】（计划内揭示豁免）；泄密探针 + editor_qc 疑点清单；Agency 快照保留 secrets。
- **物品归属**：`item_holdings` upsert + 续写注入【在场物品】+ 归属矛盾探针（非持有者使用 / 遗失物再现；当场转手豁免）。
- **级联影响报告**：re-ingest 后自动确定性影响分析（下游章 + 无处不在实体过滤）＋ LLM 冲突扫描 → `SyncEvent::CascadeImpactDetected` → 幕后「级联中心」四动作（去查看/重跑分析/触发改写/忽略）。**只报告不改写后文。**
- 基线：`cargo test --lib` 1643 passed / 3 ignored（+15）；`npx vitest run` 590 passed / 3 skipped（+5）；tsc / nightly fmt / prettier / guard 全绿。
- **未关闭**：真机三把尺子端到端复跑（P3 收口）；网站发布待 Apple 公证解阻；**不得宣称续写质量已修复**。

### v0.59.4 - 发布纪律门禁与网站链路修复（2026-10-06）

- 新增 `docs-guard`（tag 推送校验 8 份必需文档都已更新）；补齐 ARCHITECTURE.md 的 v0.59.1–v0.59.3 记录。
- landing 兜底版本回退 0.58.0（0.59.x 线上 404，兜底不得指向不存在版本）。
- **线上现状**：latest.json=0.58.0；0.59.x 全 404；0.58.0 无 deb。阻塞点＝Apple 公证 403（协议未签署）。
- 基线：Rust 1628 / 3 ignored；vitest 585 / 3 skipped；landing 24 tests；E2E 39 passed / 5 skipped。

### v0.59.3 - 手写大纲不再被机器改写（2026-10-06）

- V134 `story_outlines.source`：作者手写/确认（user_created）的大纲不再被创世 materialize 覆盖、不再被 ingest 追加；存量行为 unknown（保持原语义）。
- 删除死模块 `memory/hybrid_search.rs`（410 行）与 capability 死权限 `http:default`。
- 基线：`cargo test --lib` 1628 passed / 3 ignored（+5）；vitest 585 / 3 skipped；Playwright 39 passed / 5 skipped。

### v0.59.2 - 修静默清空、清死代码、归档旧文档（2026-10-06）

- 修 P1：载入期空文档（`<p></p>`）覆盖整章正文；新增载入后空写保护 + 单测 + E2E 复现用例。
- 修 JSON `,` + 换行 + 闭合括号的尾随逗号解析失败（字符串内部原样保留）。
- E2E 提升为阻塞门；删 5 个零引用编辑器扩展 + 4 个孤儿 hook（前端测试 −24）；根目录 .md 44 → 11。
- landing 字体 CDN 版本上锁 `@3.0.0` + SRI + crossorigin。
- 基线：`cargo test --lib` 1626 passed / 3 ignored；`npx vitest run` 585 passed / 3 skipped；Playwright 39 passed / 5 skipped。

### v0.59.1 - 构建修复：对齐新版 nightly rustfmt（2026-10-06）

- CI 浮动 nightly 升级后中文注释折行规则变化，106 个文件在格式步失败（v0.59.0 安装包因此未产出）；已整仓按新规则格式化，纯折行无逻辑改动。
- 行为与测试基线不变：`cargo test --lib` 1624 passed / 3 ignored；`npx vitest run` 609 passed / 3 skipped。

### v0.59.0 - 验收证据链、数据层治理与续写质检闭环（2026-10-06）

- **CI**：`cargo test --lib` 恢复阻塞；弃用「49 个 V092 基线失败」过时注释。新增 provider 故障注入测试 + golden 续写 harness（`#[ignore]`）。
- **数据层**：`schema_migrations` 内容校验和（V132）+ 集合水位线（低版本补丁可执行）；迁移目录剔除构建产物路径；V133 六个热查询索引；删故事级联 agency_*/llm_calls；活动日志 30 天剪枝。
- **续写质检闭环**：质检事件带 mode/chapter；幕前「按审查意见修订本章」（`revision_type=editor_qc`）；后台 ingest/QC 纳入 run 预算与取消传播。
- **提示词**：补齐 4 个占位资产（writer/inspector/outline_planner/style_mimic）。
- **安全/发布**：server JWT 无缺省密钥、DEV_UPGRADE 默认 false；导出 ZIP 默认剔除 API key；发布白名单补 .deb。
- **工程**：AGENTS.md 1208→190 行；FrontstageApp 抽 `useScenePersistence`（−149 行）；新增全面检视报告 docs/audits/2026-10-06-*。
- **未关闭**：真机续写未复跑（不得宣称质量已修复）；新发现载入期空保存竞态（E2E 门禁暂留非阻塞）；src-server 无 DB 不可编译、CI 未覆盖。

### v0.58.0 - 戏剧工艺 + 短剧格式（2026-08-29）

- 节拍卡 `change_delta`；续写合同禁原地踏步；编辑审计 impact/fix；复述近文探针。
- V131 `story_format` 默认 novel；幕后长篇/短剧选择器。
- **验证**：`cargo test --lib` 1583 passed / 2 ignored（+11）；`npx vitest run` 607 passed / 3 skipped（+1）。
- **未关闭**：真机须再跑创世/续写/短剧；不得宣称续写质量已修复。

### v0.56.2 - 下引号不再单独成段；编辑审计顶栏不再报失败（2026-08-28）

- 悬挂合并跳过换行与引号之间的空白/全角缩进；空行分段与存量 HTML 都并回上一句。
- 后台编辑审查 done 固定「后台审查」；`friendlyText` 失败/超时不加「已完成」。
- **验证**：`cargo test --lib` 1572 passed / 2 ignored（+1）；`npx vitest run` 606 passed / 3 skipped（+4）。
- **未关闭**：真机须再打开该章或再续写；不得宣称续写质量已修复。

### v0.56.1 - 拆人探针认抱衣角；死人不得再用眼睛锁定（2026-08-28）

- 同一人两个称呼独立出现即缺口；已死者点名后 80 字内眼睛/锁定/审视即缺口。
- **验证**：`cargo test --lib` 1571 passed / 2 ignored（+2）。
- **未关闭**：真机须从「飞身扑上」再跑；不得宣称续写质量已修复。

### v0.56.0 - 续写导演锁 / 管理 Agent 必写人物关系（2026-08-27）

- 续写主创仍 `complete()` 零工具。拍前编译人物锁（头衔+名、近文亲缘），冻结含锁。
- 探针拦拆身/亲缘写反；沉默在场不罚「丢掉」。
- 管理 Agent 写角色后 upsert 关系；≥2 角色空表则补写。角色表脏行不自动删。
- **验证**：`cargo test --lib` 1569 passed / 2 ignored（+20）。
- **未关闭**：真机须从「飞身扑上」再跑；不得宣称续写质量已修复。

### v0.55.0 - 资产渐进展开 / 续写冻结 / 短操作合同（2026-08-25）

- Producer/Editor catalog 名+一行；`asset_read` 按名取全卡。续写零工具，在场/冲突全卡，其余半卡。
- `write_beat_once` 冻结节拍卡/阵容，返回后解冻。
- `CONTINUE_BEAT_SYSTEM` 11 行合同 + 三条对错范例。
- **验证**：`cargo test --lib` 1549 passed / 2 ignored（+7）。
- **未关闭**：真机创世/续写；不得宣称 JSON 熔断或续写质量已修复。

### v0.54.0 - Agency ToolLoop 原生 function calling（2026-08-25）

- 角色白名单以 JSON Schema 发给模型；原生 `tool_calls` 优先，文本 JSON 回退。
- 续写 `write_beat_once` 不带 tools。
- **验证**：`cargo test --lib` 1542 passed / 2 ignored（+16）。
- **未关闭**：真机创世/资产路径；不得宣称 JSON 熔断或续写质量已修复。第二至四期未做。

### v0.53.6 - 已写完的行刺不再被续写重演（2026-08-25）

- 死人退出本拍行动阵容；已完成高潮不再当下一拍；探针拦再刺一次。
- **验证**：`cargo test --lib` 1526 passed / 2 ignored（+7）。
- **未关闭**：须用「飞身扑上」同一开头再跑真机；不得宣称唱反调已修复。

### v0.53.5 - 大纲重写确认框（2026-08-25）

- 生成后弹出可编辑对话框；确认才写库；取消废弃；重写再生成。
- **验证**：`cargo test --lib` 1519 passed / 2 ignored（+2）；vitest 602 passed / 3 skipped（+5）。
- **未关闭**：原句真机；不得宣称唱反调已修复。

### v0.53.4 - 写后续大纲不进续写（2026-08-24）

- 「写后续的故事大纲，同时生成后续的场景大纲」走按正文重写，不 Append。
- **验证**：`cargo test --lib` 1517 passed / 2 ignored（+2）。
- **未关闭**：原句真机；不得宣称唱反调已修复。

### v0.53.3 - 按正文重写大纲幕前预览（2026-08-24）

- 该句会落库；幕前弹出「已按正文重写设定」含大纲正文；纸面不变；后续指令从章末往下写。
- **验证**：`cargo test --lib` 1515 passed / 2 ignored（+3）。
- **未关闭**：原句真机弹窗；不得宣称唱反调已修复。

### v0.53.2 - 键值散文与场景大纲（2026-08-23）

- Gemma `story_outline:` / `scene_outline：` 无花括号也会落库。
- **验证**：`cargo test --lib` 1512 passed / 2 ignored（+7）。
- **未关闭**：原句真机；不得宣称唱反调已修复。

### v0.53.1 - 按正文重写 JSON 形状（2026-08-21）

- Gemma 4 把大纲做成对象或散文时不再整段丢弃。
- **验证**：`cargo test --lib` 1505 passed / 2 ignored（+6）。
- **未关闭**：同一句真机；不得宣称唱反调已修复。

### v0.53.0 - 按正文重写生产资产（2026-08-21）

- **路由**：`smart_execute` 在 Append 之前识别 `asset_refresh`，Producer JSON 按靶落库。
- **纸面**：`scenes.content` 只读；无正文 / 续写中拒绝。
- **靶**：点名故事大纲、角色、世界观、场景大纲；未点名请用户说明。
- **验证**：`cargo test --lib` 1499 passed / 2 ignored（+19）；vitest +1。
- **未关闭**：真机同一开头；不得宣称唱反调已修复。

### v0.52.0 - 续写拍级分层与准入轨迹（2026-08-21）

- **近文 1500**：`PRIOR_CAST_CHAR_CAP` 500→1500；散文双窗不变。
- **漏债**：`mentioned_from_continue_tasks` 把大纲/配额/伏笔点名并入准入。
- **膨胀**：回流大纲最多 5 个转折；准入者分层 L2/L1。
- **轨迹**：`format_admission_trace` 写 `continue_assets: shot=…`。
- **验证**：`cargo test --lib` 1480 passed / 2 ignored（+7）。
- **未关闭**：真机续写；不得宣称唱反调已修复。P3 freshness 节流 ingest、P4 ContextPrioritizer 未做。

### v0.51.6 - 工具档/后台档不再被创作模型挤到同一台机（2026-08-20）

- **根因（executed）**：`select_candidates` 已按 Tool/Background 置顶，`generate()` 再把 `active_llm_profile` 插回首位。
- **修复**：`apply_active_model_front` 对工具档/后台档直接返回；创作档行为不变。
- **验证**：`apply_active_front_*` 3 passed。

### v0.51.5 - 进行中的续写不再弹前台中断卡（2026-08-20）

- **根因（inspected）**：同一故事已有 Agency run 被标成 UserAction，中断卡盖住正在写的纸面。续写状态已在底栏。
- **修复**：冲突不 `setShowInterruptionModal`；弹窗对 `active_run` 渲染空；二次点击静默。
- **验证**：vitest 弹窗空渲染 + FrontstageApp 不出现「前往设置」。

### v0.51.4 - 「已有创作任务」不再打发去设置（2026-08-20）

- **根因（inspected）**：`VALIDATION_FAILED` + UserAction 一律走「前往设置」。底栏已在 Agency 续写时，再点一次被当成设置缺项。
- **修复**：进行中冲突专用文案；取消当前续写；二次点击不清理真正那次生成态。
- **验证**：vitest 弹窗契约；Rust `field=active_run`。

### v0.51.3 - 续写规划污染不再把 600 秒耗尽（2026-08-20）

- **根因（executed）**：`creative_workflow.log` 23:55:46 Qwren127 390s 写出 9821 字规划；sanitize 清空后 00:02:16 立刻第二轮；00:02:55 前端 600s 取消后网关仍试 Qwen 3.8。规划粘在 story_outlines 转折点块。
- **修复**：`condense_story_outline` 切断规划；剩余 <90s 不重试；`CANCELLATION` 停候选链。
- **验证**：`cargo test --lib` 1470 passed / 2 ignored（+4）。

### v0.51.2 - 续写切断节拍卡/约束规划泄露（2026-08-19）

- **根因（executed）**：裸 CoT 检测只认旧思维链套话、只扫前 2000 字；Qwen 把节拍卡规划写进 content，或接在复述正文之后。
- **修复**：节拍卡行话全文切断；文首规划清空以重试；续写 system 禁止输出任务分析。
- **验证**：`cargo test --lib` 1466 passed / 2 ignored（+3）。

### v0.51.1 - 幕前取消键去掉系统原生凸起（2026-08-17）

- **根因（executed）**：macOS WKWebView 给未设 `appearance-none` 的 `<button>` 画 Aqua 凸起灰块；取消键休息态无透明底。
- **修复**：取消键 / 发射键 `appearance-none border-0 shadow-none`；取消键 `bg-transparent` + 顶栏陶土 hover；flush CSS 双杀 UA 按钮。
- **验证**：vitest 取消键 / 发射键契约。无 Rust 逻辑变更。

### v0.51.0 - 手写/粘贴正文触发三角色观察（2026-08-17）

- **根因（executed）**：三角色只在创世/点续写建 run；`update_scene` 30s 空闲只跑分章与 Ingest。
- **修复**：`agency/observe.rs` 同窗观察编排；观察 run `observing`/`idle` 不撞 V109；主创不改正文；编辑 `bg-observe-editor` 静默。
- **验证**：`cargo test --lib` 1463 passed / 2 ignored（+9）；vitest 592 / 3 skipped（+1）。
- **未关闭**：真机未跑；整章替换未多 200 字不重跑；分章新章等下次保存。

### v0.50.2 - 自动分章后章节名跟随章号（2026-08-17）

- **根因（executed）**：`split_chapter_in_tx` 重排只 +1 `chapter_number`；`persist_append` 在客户端旧全文更长时用客户端做底稿，把溢出写回已截断章。
- **修复**：派生标题跟随新号；`displayChapterTitle` 按章号显示；Append 前缀守卫；V130 修存量标题。
- **验证**：`cargo test --lib` 1454 passed / 2 ignored（+4）；vitest 591 / 3 skipped（+1）。
- **未关闭**：已重复的第 3–6 章正文不自动删。

### v0.50.1 - 自动分章后续写不再误报「请先打开一个章节」（2026-08-17）

- **根因（executed）**：`SCENES_PAGE_SIZE=5`，自动分章切到第 6 章后分页首页没有新章 scene；`selectChapter` 把 `sceneId` 回落成 `chapter.id`；Agency Append `get_by_id` 在 scenes 表找不到，误报 `no_scene`。文思活跃只是立刻发续写，把这条路径打出来。
- **修复**：分章补拉 `get_chapter_scenes`；`resolve_append_scene_id` 与 heal 同口径解析 chapter→scene，贯穿 `run_continue_inner` 与 `persist_append`。
- **验证**：`cargo test --lib` 1450 passed / 2 ignored（+1）；vitest 590 / 3 skipped。
- **未关闭**：真机同一开头再续写未跑，不得宣称唱反调已修复。

### v0.50.0 - 续写三角色闭环（2026-08-16）

- **根因（executed）**：回流不写当前 run 黑板；spawn 裸 emit 不落库；`start` 在信号量之后；审查 revise 不进下一拍 BeatCard。
- **修复**：活动日志 start/done 全覆盖；节拍卡投影资产栏可点；`【当前场大纲】` 落库并优先作下一拍；revise 最多 2 条进卡，兑现后 resolved。
- **验证**：`cargo test --lib` 1449 passed / 2 ignored（+13）；vitest 590 / 3 skipped（+2）。
- **未关闭**：真机同一开头再续写未跑，不得宣称唱反调已修复。

### v0.49.1 - 卸掉幕前划词润色浮条（2026-08-16）

- **根因**：v0.39.0 划词条挡住打字；v0.48.1 改成够长才出，用户仍觉得完全无用。
- **修复**：幕前编辑器不再挂载；删除 `AiSelectionActions`。改写走底部指令栏。
- **验证**：`npx vitest run` 588 passed / 3 skipped（−17）。无 Rust 逻辑变更。

### v0.49.0 - 续写大纲以正文为真相源（2026-08-16）

- **根因（executed）**：空角色表 → Producer 按标题发明费迪南；`ensure_story_outline` 不读章节；熔断仍 materialize；书大纲点名即可换 POV。
- **修复**：正文门闩；场景结构默认方法论；熔断不 Err；未接地大纲不注入；场外开篇探针；热路径 ingest。
- **验证**：`cargo test --lib` 1436 passed / 2 ignored（+18）。
- **未关闭**：真机同一开头再续写未跑，不得宣称唱反调已修复。

### v0.48.1 - 划词浮条不再挡住手工写作（2026-08-16）

- **根因**：v0.39.0 `AiSelectionActions` 任意选区即出条，拖选中浮条接住 mouseup，输入框抢焦点。
- **修复**：≥4 字 + 鼠标松开后才出；idle 无输入框；Esc 塌选区。
- **验证**：`npx vitest run` 605 passed / 3 skipped（+4）。

### v0.48.0 - 续写按镜头在场、禁止旧快照覆盖、未确认幽灵先写入（2026-08-16）

- **根因（executed）**：v0.47.0 真机《帝国的烟火》三次续写：1800 字近文当本拍在场、书大纲未落地当前席、幽灵丢弃 + 旧快照覆盖上一拍。
- **修复**：镜头 500 字阵容；去掉角色表补位；下一节点须点名本拍在场者；落库取更长底稿；末句禁复述；NewScene 不罚丢人；连续续写先写入未确认幽灵。
- **验证**：`cargo test --lib` 1418 passed / 2 ignored（+5）；vitest 601 / 3 skipped。
- **未关闭**：真机 8 次须在 0.48.0 上重跑；不得宣称五症状已修复。

### v0.47.0 - 续写质量闭合（债务/节点/阵容/状态网）（2026-08-15）

- **P0**：债务旗标、进度行累积、节点不回绕、冲突看阵容、事实写回、续写回退不走创世模板。
- **P1**：别名点名、沉寂/张力入场门闩、地点 shift、活跃冲突/目标进筛选器。
- **P2**：BeatState 状态网、末句降权、探针一次重试、角色 location 规则回写。
- **P3**：`eight_beat_append_quality_contract` CI 替代物。真机 §8.2 未跑。
- **验证**：`cargo test --lib` 1413 passed / 2 ignored（+22）。
- **未关闭**：真机 8 次幕前续写；不得宣称三症状已修复。

### v0.46.0 - 传统色主题（纸帘印 + 幕前幕后分选）（2026-08-15）

- **十二套**：竹青/朱红/群青/藤黄/绛紫/菱锰红/荷叶绿/粉绿/黛紫/鷃蓝/皮弁/汉绣绿；默认朱红。
- **分选**：顶栏色点只改幕前；设置两列；旧四套自动迁移。
- **印=锚色**：`--gold === terracotta`；幕后 cinema-gold 为暗面 brand；`--ai-accent-tint` 跟随当前窗。
- **验证**：`npx vitest run` 601 passed / 3 skipped（+11）。无 Rust 逻辑变更。
- **未关闭**：全界面截图回归；v0.42.0 §8 真机探针。

### v0.45.1 - 续写前文改为开篇+近文双窗（2026-08-15）

- **根因**：v0.42.0 只注入当前章末 800 字；HTML 标签再吃预算；节拍卡按整章点名。
- **修复**：短章全文；长章开篇 600 + 近文 1800；剥 HTML；在场只看近文；预算裁前文保章末。
- **验证**：`cargo test --lib` 1391 passed / 2 ignored（+6）。
- **未关闭**：不叠更早几章全文；v0.42.0 §8 真机探针。

### v0.45.0 - 提示词运行时组装（创世/续写/ToolLoop）（2026-08-14）

- **组装**：`assemble()` 哑拼接；创世 `writer_first_chapter` / `writer_prose_fallback`、续写 `write_beat_once`、ToolLoop head 走工厂。`to_prompt()` 不动。
- **预览**：幕后场景组合默认 Agency 续写；`timesliced`/`trishot_call3` 映射热路径。
- **P1/P2**：三工具「用法:」行；内置模板残留 `{{ident}}` CI fail-closed，运行时仍 fail-open。
- **验证**：`cargo test --lib` 1385 passed / 2 ignored（+18）；`npx vitest run` 590 passed / 3 skipped。
- **未关闭**：空资产/空末句 trim 金标；ToolLoop head 双构造；v0.42.0 §8 真机探针；P3 producer/concept_pack。

### v0.44.1 - 幕前输入框去掉系统原生描边（2026-08-14）

- **根因**：v0.44.0 拆卡片后 WKWebView 仍画 textarea 原生 inset 边；测试只查外壳。
- **修复**：`appearance-none border-0 shadow-none` + flush CSS 双杀。
- **验证**：`npx vitest run` 590 passed / 3 skipped（+1）。无 Rust 逻辑变更。

### v0.44.0 - 墨纸 / 机械视觉定向进化补齐（2026-08-14）

- **幕前**：输入无框、Medium woff2、纸 hue 95、选区 22%、顶栏 press/淡彩。
- **幕后**：warm 850–500 同色相、Panel inset 高光、弹簧 500ms（减动冻结）、侧栏选中无金框。
- **验证**：`npx vitest run` 589 passed / 3 skipped（+11）。无 Rust 变更。
- **未关闭**：全界面截图回归未做；v0.42.0 §8 真机探针仍未跑。

### v0.43.0 - 墨纸 / 机械视觉定向进化（2026-08-14）

- **幕前**：输入条 `flush`、陶土淡彩发射、取消去 pulse、霞鹜文楷本地加载。
- **幕后**：色板/阴影收软、press、Panel bezel、侧栏徽章、EmptyHint。
- **验证**：`npx vitest run` 578 passed / 3 skipped（+22）。无 Rust 变更。

### v0.42.0 - 续写按拍选取创作资产（2026-08-14）

- **筛选**：`continue_assets.rs` 确定性编译；完整卡 ≤8；未上场一行名单；脏名不进；大纲去重；前文 1 场×800 字；资料预算 6000。
- **范围**：Agency `write_beat_once` / `write_chapter`；不改 `to_prompt()`。
- **验证**：`cargo test --lib` 1367 passed / 2 ignored（+13）。
- **未关闭**：规格 §8 真机探针；表内大纲无界追加；ContextPrioritizer 未接 Agency。

### v0.41.2 - 续写 600s 超时：跳过超窗候选、散文失败不再进 tool_loop（2026-08-14）

- **网关**：`candidate_fits_prompt` 在候选循环跳过装不下当前提示的模型（Gemma 8k 不再接约 1.2 万 token 的续写）。
- **主创**：`write_beat_once` 散文回退失败直接报错，单章不再回落 `write_chapter` tool_loop。
- **验证**：`cargo test --lib` 1354 passed / 2 ignored（+4）。
- **未关闭**：本地连接超时仍可能 60s×2；`story_outlines` 膨胀；设计 §13 真机探针未跑。

### v0.41.1 - Agency 续写上线核验加固（2026-08-13）

- **核验缺口**：主创正文 `sanitize_novel_output` + 8% 自重复重试；改写路径 `resolve_rewrite_generation_mode` 永不选 TimeSliced/TriShot；划词选区不走 Append；测试环境 `finalize_session` 跳过 LLM 摘要。
- **验证**：`cargo test --lib` 1350 passed / 2 ignored（+5）；`npx vitest run` 556 passed / 3 skipped。
- **未关闭**：设计 §13 连续 8 次幕前续写真机探针未跑，不得宣称四症状已修复。

### v0.41.0 - Agency 唯一续写路径 + 幕前同章追加（2026-08-13）

- **唯一路径**：创世/幕前/幕后续写只走 Agency 三角色；幕前续写与文思活跃同章 Append（不再新建 `scenes` 行）；划词改写仍走 PlanExecutor Full/Fast。
- **硬任务**：SceneBeatCard（0 LLM）编译本拍必须完成的任务；Bundle 补情感四元组与关系；落库写回出场名/冲突/地点；债务按拍计数。
- **切断**：TimeSliced/TriShot 不再路由续写；设置 `generation_mode` 仅管改写；熔断 ≥200 必写回 / <200 拒落库。
- **验证**：`cargo test --lib` 1345 passed / 2 ignored（+17）；`npx vitest run` 556 passed / 3 skipped。
- **已知债务**：ContextPrioritizer 未接 Agency 热路径；`characters_present` id/名字混杂。

### v0.40.0 - AI 原生组件库 P3（数据展示六件套）+ P4（项目收尾）（2026-08-13）

- **P3 六组件入库** `components/ui/ai/`：AiSearchList（PromptsPanel 搜索计数区）、AiCodeBlock（六文件七处裸 pre/JSON 批量替换）、AiDiffTable（AgencyEval 检查点对比，metrics_json 解析补基准/对比列）、AiFilterTable（UsageStats 分组 tabs + 最近调用表；AiFilterChipsBar 可选接 Logs 级别筛选）、AiRecordsTable（PromptsPanel 分组行列表保留展开编辑器 + AgencyEval 判定历史/token 用量双表）、AiInsightCards（UsageStats/AgencyEval 统计卡，内嵌 MiniLineChart 静态快照替代 liveline）。
- **AiChat 关闭**：ChatComposer 为 AiPromptBar 严格子集、无多轮对话场景，设计文档 P3「AiChat」以勘察结论关闭，差异特性记录备选。
- **P4 清理**：P1-P3 替换残留 TS 13 处 + 死 CSS 约 40 类；历史死件 8 件（AiSuggestionBubble/AiHintOverlay/HelpPanel/ZenModeExit/useLlmStream/useStudioConfig/hetiAddon/Toggle，含自带测试/barrel/级联 CSS）。
- **P4 修正**：`--ai-on-accent` 令牌（契约扩至 17 变量）替换 text-white ×4；/N 透明度失效 13 处 color-mix 修复；Tasks 裸 pre → AiCodeBlock；AiDiffTable testid per-row key。
- **P4 令牌化**：AgencyEval / AgencyStudio / AgencyLearning 浅色切口关闭（AgencyLearning 裸表 → AiRecordsTable）；gray 映射固化为约定（gray-600 → `text-ai-ink-2`、gray-500/400 → `text-ai-ink-3`、表单控件 → `border-ai-line bg-ai-field text-ai-ink`）。
- **验证**：`npx tsc --noEmit` / `npx vitest run`（556 passed / 3 skipped）/ `format:check` / `architecture_guard.py` 全绿；Rust 无改动（1328 passed / 2 ignored 不变）。

### v0.39.0 - AI 原生组件库 P1+P2（共 10 组件）+ 保存 UNIQUE 修复（2026-08-12）

- **P1 生成体验五件套**入库 `components/ui/ai/`：AiLoading（幕后 3 处加载指示）、AiThinking（AgencyStudio 当前执行轨迹）、AiStreamingText（幕前幽灵续写，中文词级分词）、AiPromptBar（幕前底部指令条 + / 命令菜单）、AiApprovalCard（创建向导四选项步骤）；`--ai-*` 语义令牌 16 个双窗口各自定义，tailwind 注册 ai 色组 + 9 个动画工具；删除幕前死代码 `StreamingText.tsx` + `useStreamingGeneration.ts`。
- **P2 代理与任务五件套**入库 `components/ui/ai/`：AiContextCards（PromptCoverageBar 槽位清单）、AiToolChips（Tasks/Skills 筛选条）、AiRecommendationCard（级联改写逐段确认卡）、AiTaskRows（Tasks 任务行外壳）、AiSelectionActions（幕前划词浮条，smartExecute + insertContentAt 选区替换）；frontstage.css 补 `--shadow-float`。
- **保存修复**：幕前保存 UNIQUE 失败（scenes.story_id, sequence_number）根因修复——scene 自愈补建重定向既有关联 scene（不再补建重复行），序号被占时取 MAX+1 避让。
- **验证**：`cargo test --lib` 1328 passed / 2 ignored（+2）；`npx vitest run` 523 passed / 3 skipped（+68）；`npx tsc --noEmit` / `format:check` / `architecture_guard.py` 全绿。

### v0.38.2 - 幕后工作台深色调主题 + 代理工作室实时动态持久化（2026-08-12）

- **幕后主题底座（beautifului AI 原生改造 P0）**：4 套深色调主题（暖金/冷青/琥珀/靛紫）与幕前色调同 id 同 localStorage key 双向同步；`backstageThemes.ts` 16 变量运行时重写 + `useBackstageTheme` 全局接线（storage/Tauri 双通道）+ 设置页双预览色点选择器；warm 与现状色值逐一核对零视觉回归；删除 `useWritingStyle` 死代码。
- **问题**：v0.38.0 将 agency 事件监听提升到常驻顶层 + 全局 store，但用户仍看不到实时动态。根因：活动事件纯内存（Zustand 无 persist），macOS 隐藏 WKWebView 窗口事件送达不可靠，事件丢失即永久丢失。
- **DB 持久化**：新增 `agency_activity_log` 表（V129 迁移），`emit_activity` / `emit_progress` 在 `app.emit()` 后 fire-and-forget 写 DB（`spawn_blocking`，不阻塞创世，失败仅 warn）。
- **后端命令**：新增 `agency_list_activities`（`run_id` -> 按 `id ASC` 返回活动日志，limit 200）。
- **前端轮询**：`AgencyStudio.tsx` 新增 3s 轮询 `useQuery(['agency-activities', runId], listActivities)`；DB 活动事件为主源，live store 事件补充轮询间隔内新事件（按业务键去重）。
- **验证**：`cargo test --lib` 1326 passed / 2 ignored（+1）；`npx vitest run` 455 passed / 3 skipped（无前端测试变更）。

### v0.38.1 - 修复续写伏笔账本多字节中文切片 panic（文思活跃模式）（2026-08-12）

- **问题**：文思活跃模式续写弹 Fatal `[TimeSliced] bundle 加载任务失败: ... "end byte index 30 is not a char boundary; it is inside '指' (bytes 29..32)"`。
- **根因**：`foreshadowing_service.rs` 构造伏笔账本 title 预览用 `&content[..30]` 按字节切片，中文 content 的 byte 30 落在三字节字符「指」内部 -> Rust UTF-8 panic -> 续写 bundle 加载失败。文思活跃连续续写读伏笔账本，每次必炸。
- **主修复**：title 截取从字节语义改字符语义（`chars().count() > 30` + `chars().take(30).collect()`）。
- **同类预防**：`post_process.rs` 两处 `&draft_content[..8000/6000]` + `intent.rs` `&content[..min(200)]` 改 `floor_char_boundary`（保留字节预算，切点回退最近字符边界）。
- **回归测试**：`service_ledger_title_multibyte_no_panic` 用报错原文验证不 panic。
- **验证**：`cargo test --lib` 1325 passed / 2 ignored（+1）；`cargo +nightly fmt` ✅。纯 Rust 修复。

### v0.38.0 - 代理工作室实时显示修复与三 Agent 完善（2026-08-12）

- **问题**：幕后代理工作室（AgencyStudio）未打开时创世/续写事件丢失、打开后空白等待——事件监听挂在条件挂载的页面上，随卸载销毁。
- **实时显示修复**：事件监听提升到常驻 `App.tsx` 顶层 + 新增全局 `agencyActivityStore`（cap 200，单例无 persist），页面未开不再丢实时动态，打开即见；跨故事切换时 activeRunId 按 storyId 校正。
- **三 Agent 事件信号补齐**：概念/资产/首章/资产补齐/装配 start/done 全路径配对（含 legacy 与快速路径单点覆盖）；修复 legacy 概念完成信号角色标注（LeadWriter→Producer）；后台质检黑板写入实时推 `agency-board-changed`。
- **前端打磨**：幕前动词映射补全；幕后时间线去重改业务键，同源重复事件不再显示两次。
- **续写熔断不丢稿**：行为已由 65d90b5（v0.30.30）实现（≥600 字符降级放行/<600 丢稿），本档补齐流程级测试。
- **验证**：`cargo test --lib` 1306 passed / 2 ignored（+5）；`npx vitest run` 421 passed / 3 skipped（+17）。

### v0.37.0 - 资产回流：后台资产 agent 对已生成正文生效（2026-08-11）

- **问题**：IngestPipeline 从正文提取的角色/关系只写 kg 记忆层，续写 writer 只读生产资产表，两不相通；提取 prompt 字段名与 schema 错配、新登场角色被丢弃、Agency 续写路径不跑提取。
- **提取 prompt 写作级升级**（`resources/prompts/memory/memory_content_analysis.md`）：角色画像（情感内核/触发/创伤/需求）、双向情感关系、世界观增量（规则/历史/文化）、场景大纲、故事增量（核心冲突/转折点），与 schema 严格对齐。
- **新增资产桥**（`src-tauri/src/memory/asset_bridge.rs`）：提取结果 upsert 进生产资产表（characters / character_relationships / world_buildings / scenes.outline_content / story_outlines），新角色自动注册；源感知合并——只精炼机器来源（ingest/agency/auto_placeholder），手工编辑（user_created/manual）永不覆盖。
- **Agency 续写接入**：每章正文落库后后台自动跑提取（`spawn_asset_ingest`，含 KG 持久化）；orchestrator/TriShot 路径经 `run_ingest` 自动生效。并发安全：per-story 进程内锁 + `BACKGROUND_LLM_SEMAPHORE` 后台串行化；失败不致命，绝不影响正文落库。
- **验证**：`cargo test --lib` 1301 passed / 2 ignored（+14）；`npx vitest run` 404 passed / 3 skipped（无前端逻辑变更）。

### v0.30.46-48 - 创世持久化链路审计修复 + issue #13/#14/#15 批量修复（2026-07-31）

- **v0.30.46 创世正文未即时保存与资产缺失**：前端两条创世路径补 `setTimeout(flushSceneSave, 0)` 补偿保存；场景装配 create+update 合成单事务 + 空正文校验；`generate_chapter_outline` 写黑板身份 Producer→LeadWriter（修 `scenes.outline_content` 恒 None）；创世成功臂回读空正文即报错；空串 content 归一 None 防 COALESCE 覆盖；`create_scene` 吞错上抛；materialize 新增 foreshadowing 落库 + item_type 别名归一化 + characters upsert。
- **v0.30.47 角色谱静默失败 + llm_calls 空表（issue #13/#14）**：角色谱/文风/首场景三路径改 `extract_and_sanitize_json` 健壮解析 + 去 unwrap + warn 日志；`llm/service.rs` `prompt[..200]` 字节切 UTF-8 panic（llm_calls 永不落库根因）改 `chars().take(200)`；向导三卡片防重入；拆书页 4 处 toast 改 `extractMessage`。
- **v0.30.48 向导策略加载误报 + 快速创作空输入（issue #15）**：策略推荐加载中误显「策略加载失败」改转圈动画；快速创作简介为空先确认"仅根据标题自由发挥"。
- **验证**：`cargo test --lib` 1098 passed / 2 ignored；`npx vitest run` 352 passed / 3 skipped；tsc/fmt 全绿。

### v0.30.45 - 修复文思活跃模式续写提示词泄露（LLM 思维链泄露到正文）（2026-07-31）

用户报告文思活跃模式续写返回 LLM 思维链推理而非小说正文（提示词泄露）。根因四层叠加：①`llm/openai.rs` 的 `resolve_content` 在 `content` 为空时错误回退到 `reasoning_content`（CoT），把思维链当正文返回；②`max_tokens: 2048` 对推理模型过小，CoT 耗尽全部 token 预算导致 `content` 恒为空、整段被 CoT 占据；③`sanitize_novel_output` 仅清洗 markdown/元评论，无法识别裸 CoT 思维链；④writer 提示词从未显式禁止推理输出。修复：①移除 `resolve_content` 的 `reasoning_content` 回退（`content` 为空即返回空，不再用 CoT 兜底）；②`max_tokens` 2048 -> 4096，给推理模型留足正文预算；③新增 `detect_and_strip_bare_cot`（检测 ≥3 条 CoT 信号行触发剥离），接入 `sanitize_novel_output` 后处理；④writer 提示词新增反推理指令（禁止输出思考过程/推理链）。验证：`cargo test --lib` 1091 passed / 2 ignored（+4）；`npx vitest run` 352 passed / 3 skipped；`cargo clippy --lib` 539（零新增）；tsc/fmt/architecture_guard/format:check 全绿。

### v0.30.44 - 修复文思活跃模式续写报"生成过程异常结束，未收到有效内容"（2026-07-29）

用户报告"开启了文思活跃模式后，出现了报错的诊断信息"。诊断数据显示 LLM 成功返回 2460 字符，但前端 `generatedText` 仅剩 3 字符，打字机动画被中断，最终弹出"生成过程异常结束，未收到有效内容"。根因：`smartExecuteInFlightRef.current = false` 在 smartExecute resolve 后、内容处理前被提前清除--后台活动同步回调（100ms 防抖）在内容处理期间把 `isGenerating` 置 false，触发安全网 effect 误报；`handleRequestGeneration` 活跃模式分支错误地走了打字机幽灵文本（3 字符/帧）而非直接 `appendAiContent`。修复：移除 `handleRequestGeneration` 和 `handleSmartGeneration` 中 smartExecute resolve 后的提前清除，改为在各内容交付退出路径统一清除两标志；活跃模式分支在打字机之前直接 `appendAiContent` 绕过打字机。纯前端修复，无 Rust 变更。验证：`npx vitest run` 352 passed / 3 skipped（+2）；tsc/fmt/clippy（538 零新增）/architecture_guard/format:check 全绿。

### v0.30.43 - 修复续写内容丢失根因：flushSceneSave 读取滞后的 latestContentRef + onChapterUpdated 覆写未保存内容（2026-07-30）

v0.30.33/v0.30.34 的关闭前 flush + 序列化持久化仍未能完全解决续写内容丢失。根因：①`flushSceneSave` 读取 `latestContentRef`（RichTextEditor 200ms HTML 防抖可能滞后）而非编辑器实际 HTML，关闭/切章时最后 200ms 输入丢失；②`onChapterUpdated` 用 DB 旧内容覆写编辑器但不更新 `latestContentRef`，用户未保存输入不可逆丢失。修复：`flushSceneSave` 改读 `editorRef.getHTML()`；`onChapterUpdated` 新增守卫跳过覆写 + 同步 `latestContentRef`。纯前端修复，无 Rust 变更。验证：`cargo test --lib` 1087 passed；`npx vitest run` 350 passed / 3 skipped（+1）。

### v0.30.42 - 修复世界观生成失败（LLM 返回 markdown 代码块包裹的 JSON + 未转义引号 + 静默失败 + prompt 字段名不匹配）（2026-07-30）

issue #14 用户报告"世界观生成失败，请重试"，但日志显示 LLM API 调用成功返回内容，失败发生在下游 JSON 解析且完全无错误日志。根因：模型将 JSON 包裹在 ` ```json ... ``` ` 代码块中、或在字符串值内直接换行/使用裸双引号，`serde_json::from_str` 静默失败；`novel_creation.rs` 严格解析全量响应直接失败；prompt 要求"concepts 数组"但代码读 `world_buildings`，即使解析成功也找不到数组。三层修复：`parse_lenient` 复用 `extract_and_sanitize_json`（剥离围栏/修复裸换行/括号深度匹配）；`novel_creation.rs` 提取 `parse_world_options_response` 纯函数先剥离围栏再解析 + 失败时 `log::warn!` 记录片段；两份 prompt 修正字段名 + 新增格式约束。

### v0.30.41 - 修复续写内容被假阳性去重静默丢弃（模型回显指令 + 短文本假阳性 + 内容丢失）（2026-07-30）

- 用户诊断报告显示续写生成时 LLM（deepseek-v4）成功返回 2511 字符，但前端仅显示 6 字符（"续写\n黑暗。"），随后报"生成过程异常结束，未收到有效内容"。
- **根因链**：①模型在生成内容开头回显用户指令"续写"（非正文）；②打字机动画首帧仅 3 字符（"续写\n"），归一化后 2 字符"续写"几乎必然出现在 9656 字已有正文中；③`isTextDuplicate` 假阳性返回 true，`setGeneratedText` 跳过赋值并 `markAccepted` 存入 2 字符指纹；④生成内容被静默丢弃。
- **Fix 1·`isTextDuplicate` 最小长度守卫（`textCleanup.ts`）**：归一化后 < 30 字符的生成文本直接返回 false，不进行去重检查。
- **Fix 2·`stripInstructionEcho` 指令回显剥离（`textCleanup.ts` + `FrontstageApp.tsx`）**：新增 `stripInstructionEcho(generated, userInput)` 剥离模型回显的用户指令前缀。在 `handleRequestGeneration` 和 `handleSmartGeneration` 的 `sanitizeContinuationOutput` 后调用。
- 验证：`npx vitest run` 349 passed / 3 skipped（+13）；`tsc`/`format:check`/`architecture_guard` 全绿。纯前端修复，无 Rust 变更（cargo 基线 1082 不变）。

### v0.30.40 - 修复代理工作室不显示活动记录数据（activeRunId 仅从事件捕获 + 无 list_runs 命令）（2026-07-29）

- 用户报告"前端后台的代理工作室，没有显示代理活动的记录数据"。
- **根因（`AgencyStudio.tsx`）**：`activeRunId` 仅从实时事件捕获（三个 `listen`），IPC 查询 `enabled: !!activeRunId`--页面后开时无事件到达，`activeRunId` 恒 null，永远显示"暂无活动"。无 `list_runs` 命令发现已有 run，activity 事件 fire-and-forget 不持久化。
- **后端·`agency_list_runs` 命令（`agency/repository.rs` + `agency/commands.rs` + `handlers.rs`）**：`list_runs_for_story(story_id, limit=20)` 按 `created_at DESC` 列出 story 的全部 run。
- **前端·activeRunId 水合（`AgencyStudio.tsx`）**：新增 `listRuns` 查询 + `useEffect` 取最新 run 水合 `activeRunId`，不依赖实时事件。
- **前端·历史时间线重建（`AgencyStudio.tsx`）**：时间线三源合并（live 事件 + board items 历史重建 + run 生命周期），去重排序。无需新表/迁移。
- **前端·Run 选择器（`AgencyStudio.tsx`）**：新增 `<select>` 下拉框切换浏览历史 run。
- 验证：`cargo test --lib` 1082 passed（+1）；`npx vitest run` 339/3 skipped（+3）；`cargo clippy --lib` 538（baseline 540，-2 修复既有）；`tsc`/`fmt`/`architecture_guard`/`format:check` 全绿。

### v0.30.39 - 修复续写不按故事大纲推进剧情（TimeSliced 路径缺失 build_progression_anchor）（2026-07-29）

- 用户报告"续写和故事大纲仍然缺乏强关联"、"没有按照故事大纲来写剧情和推进剧情"。
- **根因（`agents/orchestrator.rs`）**：v0.30.31 引入的 `build_progression_anchor`（注入故事大纲硬约束 + 已推进进度指针 + 世界观规则 + 显式调和指令）**只在 TriShot 路径（`execute_trishot`）调用，从未移植到 TimeSliced 路径（`execute_time_sliced`）**。而 TimeSliced 是默认续写路径（`generation_mode = "auto"` 路由续写到 TimeSliced）。TimeSliced writer 有完整大纲但无进度指针，无法判断当前在故事大纲哪个节点 -> 偏离大纲、原地踏步、仅复述设定。
- **Fix（`agents/orchestrator.rs` `execute_time_sliced`）**：在 prompt 模板渲染后、`ending_anchor` 注入前插入 `build_progression_anchor(&bundle, pool.inner(), &task.context.story.story_id, chapter_number, &user_instruction)` 调用，与 TriShot 路径完全对齐。`story_id` 在 `spawn_blocking` 闭包中被 move，改用 `&task.context.story.story_id`。
- 验证：`cargo test --lib` 1081 passed；`cargo check`/`tsc`/`vitest`（336/3 skipped）/`fmt`/`clippy`（539 零新增）/`architecture_guard`/`format:check` 全绿。

### v0.30.38 - 修复续写输出被编辑器元评论污染（is_prose_request 被 serde 默认 false）（2026-07-30）

- 用户报告"第三次续写时出的错"--续写产出正文后紧接 AI 文学编辑元评论（"好的，作为一名专业的文学编辑，我将根据您提供的问题列表和总体评分…"）。续写误路由 bug 第 6 次复发。
- **根因（三层叠加）**：①分类提示词"继续写"示例省略 `is_prose`，LLM 若遵循示例返回合法 JSON 但缺该字段，serde `#[serde(default)]` 填 `is_prose_request=false`；②serde 默认值（false）与 LLM 失败兜底值（true）相反，且 partial-but-valid JSON 走 `parse_classification_json` 成功解析、`is_fallback=false` 被缓存，后续相同输入持续返回毒化 false；③`sanitize_plan_for_prose_request` 门控仅检查 `is_prose_request`，false 时跳过全部净化 -> SING 多步计划 `[writer, inspector, builtin.style_enhancer]` 未拦截 -> `final_content` = style_enhancer 元评论覆盖 writer 正文。
- **Fix 1·后置不变量（`intent.rs`）**：`parse_classification_json` 成功反序列化后若 `is_continuation || is_new_novel` 但 `is_prose_request=false`，强制设 `true`。
- **Fix 2·提示词示例补全（`intent.rs`）**："继续写"示例补 `is_prose=true`。
- **Fix 3·sanitize 门控扩展（`planner/mod.rs`）**：门控从 `is_prose_request` 扩展为 `is_prose_request || is_continuation`（纵深防御）。
- 验证：`cargo test --lib` 1081 passed（+4 回归）；`cargo check`/`tsc`/`vitest`（336/3 skipped）/`fmt`/`clippy`（540->539）/`architecture_guard`/`format:check` 全绿。

### v0.30.37 - 修复创作生成失败时 toast 显示 "[object Object]"（issue #12）（2026-07-29）

- 用户反馈 issue #12：创作/生成失败时错误提示显示 `[object Object]`。根因与 issue #11（v0.30.31 修复"获取模型列表"）同源：后端 `AppError` 自定义 `Serialize` 产出普通 JSON 对象 `{ code, message, severity, data? }`，Tauri v2.4 作为普通对象（非 JS `Error` 实例）投递到前端 catch 块；前端用 `String(err)` 或 `err instanceof Error ? err.message : String(err)` 转字符串，对普通对象产出 `[object Object]`，可读 `message` 被丢弃。v0.30.31 的 `extractMessage` helper 只覆盖"获取模型列表"，创作/生成错误路径未迁移。
- **主修复·统一改用 `extractMessage`（10 个前端文件，36 处）**：`FrontstageApp.tsx`（5 处：smart_execute 主/次 catch + 修稿/审稿/定稿）/ `SceneEditor.tsx`（2 处：生成大纲/草稿）/ `Stories.tsx`（4 处：快速创作/向导创作/风格保存/风格生成）/ `RichTextEditor.tsx`（2 处：文思生成/排版）/ `WenSiPanel.tsx`（2 处：自动续写/修改）/ `usePipeline.ts`（6 处）/ `CharacterStatePanel.tsx`（1 处）/ `Skills.tsx`（7 处）/ `PromptsPanel.tsx`（5 处）/ `useUpdater.ts`（2 处）。`extractMessage` 依次尝试结构化 AppError 对象取 `.message` -> `Error.message` 内嵌 JSON 解析 -> 普通 Error `.message` -> 字符串 -> 带 `.message` 对象 -> 兜底 `'Unknown error'`。不动 `main.tsx`/`ErrorBoundary.tsx`（已优先取 `.message`）。
- **回归测试（`src/utils/__tests__/errorHandler.test.ts`，+8）**：AppError 普通对象提取 `message`（断言不等于 `[object Object]`）/ 带 `data` / `parseStructuredError` 识别 / `Error.message` 内嵌 JSON / 普通 Error / 字符串 / 带 `.message` 对象 / 兜底文案。
- 验证：`npx tsc --noEmit` ✅；`npx vitest run` 336 passed / 3 skipped（+8）；`npm run format:check` ✅；`architecture_guard` ✅。纯前端，cargo 基线 1077 不变。

### v0.30.36 - 修复首次创世指令不保存到输入历史（按↑调取不到）（2026-07-29）

- 用户报告输入框历史输入内容没保存、按↑调取不到。根因：首次创世（无已有故事）时 `currentStory=null`，`handleInputSubmit` 的 `if (sid) saveInputHistory(...)` 跳过保存，创世指令从未持久化；isBootstrap 分支 `setCurrentStory(null)` 清空历史，创世成功后新故事历史为空。v0.30.23 修复意图分类后创世指令正确走 isBootstrap 路径，暴露了此前被续写误分类掩盖的缺陷。
- **主修复（`FrontstageApp.tsx`）**：`handleSmartGeneration` 的 `story_created` 处理块在 `setCurrentStory(新故事)` 后同步 `saveInputHistory(新故事ID, [创世指令, ...])`，useEffect 随后 `loadInputHistory` 即可读到。关键时序：写入在 useEffect 触发前同步执行（同一同步块无 await）。
- 验证：tsc ✅；vitest 328 passed / 3 skipped（+2）；format:check ✅；architecture_guard ✅。纯前端，cargo 基线 1077 不变。

### v0.30.35 - editor 质检后台异步化：首章立即显示 + 后台质检 + toast 反馈（2026-07-29）

- 用户报告创世顶满 600s 超时无产出。根因：editor 质检（`review_and_assemble` 中的 `evaluate_gate`）在 Scene 装配落库**之前**同步执行，被 `tokio::time::timeout(600s)` 包裹；producer（深度资产 ~30-60s）+ writer（tool_loop ~4-5min）花约9分钟后 editor 只剩约1分钟，其 `editor_verdict_prose_fallback` 用固定 300s timeout 发起 LLM 调用，34s 后被硬 600s 砍掉，既未完成质检也无法走 `salvage_failed_gate` 保产出，整 run 超时无首章返回。
- **后端·装配与质检分离（`coordinator.rs`）**：①新增 `assemble_only`（pub(crate)）从 `review_and_assemble` 提取纯装配部分（`cleanup_prose_for_persist` 抗重复三件套 + `SceneRepository::create/update` 落库），不含 editor 质检与修订。②新增 `spawn_editor_qc`--测试环境 `app_handle=None` 时 no-op；生产环境 `tokio::spawn` 后台任务，用 `Some(Instant::now() + 300s)` 独立 deadline（不受 smart_execute 600s 限制）调 `evaluate_gate_impl`，结果三态分支：`Passed` -> `{passed:true,salvaged:false}`；`RevisionRequired` -> `{passed:false,issues}`；`Failed` -> 先 `salvage_failed_gate`（草稿≥600字保产出）-> `{passed:true,salvaged:true}` 或 `{passed:false,issues}`；`Err` -> 降级放行 `{passed:true,salvaged:true}`。emit `genesis-qc-result` 事件 + `emit_activity(EditorAuditor,"后台审查")`。③`genesis_fastpath` / `run_genesis_legacy_inner` Phase C 改为 `assemble_only` + `spawn_editor_qc`，返回 `revised:false, verdict:EditorVerdict::pending()`。④删除无用 `review_and_assemble`；`EditorVerdict` 新增 `pending()`；新增 `EVENT_GENESIS_QC_RESULT` 常量。
- **前端·后台质检结果 toast（`FrontstageApp.tsx`）**：`setupEventListeners` 新增 `genesis-qc-result` 监听，三态：质检通过 -> `toast.success`；降级放行（审计超时/失败但首章已保留）-> `toast.warning`；不合格 -> `toast.warning('质检不合格，建议重新创世。问题：…')`。后台 editor 不影响 `isGenerating`，用户可继续写作；不自动重新创世，由用户手动决定。
- **producer 深度资产保持前台**：`producer_depth_assets` 已是单次 `complete_json` 调用（约30-60s）非瓶颈，且保障首章不脱节（v0.30.29 修复点）。移 editor 后台后用户在 writer 完成即可见首章（约5-6min vs 此前10min 超时）。
- 验证：`cargo test --lib` 1077 passed（+2；移除 3 个不适用的 genesis 同步质检测试，`test_editor_verdict_prose_fallback` 改为直接测 `evaluate_gate`）；clippy 539 零新增；tsc/vitest(326/3 skipped)/fmt/architecture_guard/format:check 全绿。

### v0.30.32 - 增强性指令纳入世界观/故事大纲/场景大纲/上下文强关联（2026-07-28）

- 承接 v0.30.31 让资产彼此强关联后，补齐增强性指令（logline 后缀）未纳入强关联的缺口：增强后缀生成时不看世界观，进入管线后又与资产各居一隅、互不交叉引用。
- **P0-A 增强生成纳入世界观**：`build_logline_context_sync` 新增拉 `world_buildings`（concept+rules前3+history 截断1000）为 `world_setting` 字段；`agency_logline_suffix_contextual.md` 新增 `## 世界观设定` 段 + "后缀须与世界观规则一致"输出要求。
- **P0-B TriShot 指令纳入 `build_progression_anchor` + 显式调和**：签名加 `user_instruction`，指令非空时作为首个段注入；收尾改为显式调和（资产=硬约束，指令=创作方向，在硬约束内落实指令核心意图，冲突时调整指令以符合约束但保留核心意图，不得因约束丢指令也不得因指令违反约束）。
- **P1-C 创世指令-资产调和**：`writer_first_chapter`/`writer_prose_fallback` 写作要求增"故事前提是创作方向；创作资产是硬约束，须在硬约束内落实前提核心意图"；fallback 补回"资产区为准"系统提示。
- **P1-D TimeSliced 指令-资产调和**：`orchestrator_timesliced_writer.md` + fallback 字符串加"写作指令须与上下文协调一致；冲突时在遵循硬约束前提下落实指令核心意图"。
- 验证：`cargo test --lib` 1078 passed（+1）；clippy 540 零新增；tsc/vitest(322/3 skipped)/fmt/architecture_guard/format:check 全绿。

### v0.30.31 - 续写链路修复：世界观/故事大纲/场景大纲注入与剧情推进方向（2026-07-28）

- 幕前续写实际走 Legacy TriShot，但故事大纲/场景大纲/世界观三者均不到达 writer（TriShot `final_prompt = Call1 LLM 合成`，manifest 不含 story_outline）。新增 `build_progression_anchor` 确定性注入【剧情推进方向】段（故事大纲 + 场景大纲 + 已推进进度 + 世界观 + 推进约束），无论 Call1 合成质量如何都到达 Call3 writer。
- WriteTimeBundle 新增 `world_setting` 字段（读 world_buildings 表 concept/rules/history/cultures），manifest 增加 story_outline/world_setting 清单项，scene_outline 纳入 outline_content。
- 进度指针：用现有 `scenes.outline_content` 回读最近 3 章作为"已推进到哪"，无 DB 迁移、无 schema 变更。
- `scene_outline.md` 修"按序号定位节点"伪前提为"按已推进进度定位"；Legacy（`creation_commands.rs`/`service.rs`）与 Agency（`generate_chapter_outline`）双路径注入 world + progress。
- Agency `build_continue_writer_context` 世界观全字段 + 前文保底（修复阈值倒挂 >8000->>12000）+ 进度指针；`ensure_world_building` concept 存全文 + rules 解析落库；editor 质量门预注入参照资产。
- 验证：`cargo test --lib` 1077 passed（+2）；clippy 540 零新增；tsc/vitest/fmt/architecture_guard/format:check 全绿。

### v0.30.26 - 统一 Logline 增强提示为内联幽灵文本 + 修复分时预检缺少角色（2026-07-27）

- 将 v0.30.24 的独立 `.frontstage-logline-hint` 建议条改为输入框内跟在已输入内容后的幽灵后缀
- 新增 `agency_logline_suffix` prompt，后端只返回应追加的后缀
- 按 `→` 追加后缀，Enter 提交“原输入 + 增强后缀”组合文本
- 简化 `FrontstageApp`：移除 `originalInputForLoglineRef` 与 `intentClassificationInput` 透传
- 修复分时预检缺少角色：意图分类兜底按输入文本判断创世意图；`QuickPreflightChecker` 自动创建占位主角；前端接受 logline 提示后用原输入做意图分类
- 验证：`cargo test -p storymoss` 1060 passed；`npx vitest run` 310 passed / 3 skipped

### v0.30.23 - 意图分类 Bug 修复（LLM 分类去偏 + 失败兜底上下文化）（2026-07-23）

- 修复"写一部现代间谍的长篇小说"被误分类为续写导致 `VALIDATION_FAILED`
- 提示词去偏：移除 `已有故事=true` 上下文注入 + 新增正例 + 移除保守措辞
- 上下文感知兜底：LLM 失败时无故事返回创世，有故事返回续写
- 不缓存失败结果：仅 LLM 成功解析写入缓存
- 前端兜底上下文化：LLM 失败兜底用 `stories.length === 0` 替代硬编码 `false`
- 设计原则：LLM 是意图判断的唯一权威，不回到硬编码关键词匹配

### v0.30.22 - PROBLEM 七元素框架集成（Logline 生成 + 故事大纲增强）（2026-07-22）

- 新增 Erik Bork PROBLEM 七元素（Punishing/Relatable/Original/Believable/Life-Altering/Entertaining/Meaningful）作为后端创作资产
- 新增提示词文件 `agency_problem_logline.md` / `agency_problem_outline.md`
- DB V114 迁移新增 `stories.logline` 列；Story 模型与 StoryRepository 同步改动
- `generate_logline`：简单 premise（< 100 字符）触发 logline 生成并替换原 premise
- `ensure_story_outline`：从注册表加载 PROBLEM outline 提示词 + 注入 logline 上下文
- `producer_depth_assets` outline 字段注入 PROBLEM 指导；`build_continue_writer_context` 以【故事Logline】注入
- `cargo test --lib` 974 passed（+3 logline 测试）；clippy baseline 550 无新增告警

### v0.30.21 - 续写资产层级生成：世界观 -> 故事大纲 -> 章节大纲 -> 正文（2026-07-22）

- 续写 `ensure_assets` 扩展：角色检查后追加 world_buildings / story_outlines 检查，缺失时调 `ensure_world_building` / `ensure_story_outline` 单次 Producer LLM 调用生成并落库（不抢主创 LLM）
- `build_continue_writer_context` 注入故事大纲；`generate_chapter_outline` 在 writer tool_loop 前生成章节大纲（服从故事大纲），strict writer task 含故事大纲 + 本章大纲 + 写作要求
- `handle_gate` 存 `scenes.outline_content`，形成"世界观 -> 故事大纲 -> 章节大纲 -> 正文"层级约束链
- `cargo test --lib` 971 passed

### v0.30.20 - Agency 续写效率优化与质量门硬化（2026-07-22）

- 续写 run_deadline（`run_continue`/`run_continue_batch` 调 `setup_run_deadline`）
- 续写 writer 散文回退（`writer_prose_fallback` 参数化 `chapter_key`；`write_chapter` 熔断回退）
- 续写 writer 上下文预注入（`build_continue_writer_context` 读 DB 角色/世界/场景）
- Editor 质量门 deadline（`evaluate_gate_impl` 加 deadline，v0.30.19 fallback 使安全）
- Editor 草稿预注入（task 注入 `draft.content`，省 1 轮 board_read）
- 连接超时调优（`llm_connect_timeout_secs` 60s -> 15s）
- `cargo test --lib` 967 passed（+2）

### v0.30.19 - 修复质量门编辑审计 Agent 熔断（2026-07-23）

- **问题**：Agency 创世/续写质量门 editor_auditor 的 ReAct tool_loop 在本地模型（Qwen 3.6）不遵从 JSON action 格式时连续解析失败/达最大轮数（6 轮）熔断，原实现直接返回 `GateOutcome::Failed` 导致整 run 失败。
- **Fix（两层兜底，`coordinator.rs`）**：①salvage--熔断时仍先 `parse_lenient` 尝试从末轮输出提取裁决 JSON；②散文回退--新增 `editor_verdict_prose_fallback`，单次 `llm.complete()` 直接请求裁决 JSON（不经 tool_loop/工具），与 `writer_prose_fallback`（v0.30.3）同理。回退失败才降级 Failed。
- **验证**：`cargo test --lib` 965 passed（+1 正向回归）；fmt / clippy / architecture_guard 全绿。

### v0.30.18 - 修复幕前意图分类 null 崩溃（2026-07-23）

- **根因**：`handleSmartGeneration` 调 `classifyIntent` 后直接读 `classification.is_new_novel`；`classifyIntent` resolve 为 null 时不抛异常，catch 无法拦截，`null.is_new_novel` 崩溃。E2E mock 对未注册命令返回 null（`classify_intent` 未 mock）触发，v0.30.16 两次 CI 均 hit，连带 6 个 E2E 失败。
- **Fix（FrontstageApp.tsx）**：catch 后新增 post-catch null 兜底（续写语义，与 catch 一致）+ 不缓存 null。
- **macOS 构建失败（v0.30.16 tag）**：`Info.plist Io(code 5)` runner 瞬时 I/O flake，已 `gh run rerun --failed` 重建。
- 验证：tsc ✅；vitest 307 passed / 3 skipped；format:check ✅。纯前端，cargo 964 不变。

### v0.30.17 - 幕前顶部创世状态显示三 Agent 动作/进度（2026-07-23）

- **背景**：用户反馈幕前顶部创世流程状态提示信息不足，看不出「主创在干嘛、做完了什么工作」。底部 LLM 连接状态未改动。
- **新增 `useAgencyAgentActivity` hook**：幕前订阅后端已有的 `agency-agent-activity` 事件（此前仅幕后 AgencyStudio 消费），按 主创/管理/编辑审计 顺序聚合各角色最新活动，产出文案（进行中「主创正在写第一章」、已完成「管理已完成深度资产」）；run 结束自动清空。
- **接线 FrontstageHeader**：顶部状态栏在 orchestratorStatus 之后渲染各 Agent 进度（进行中琥珀 saving、已完成绿色 saved），无活动时不占位。
- **附带**：AGENTS.md 强制构建规则 #2 改为「本地构建仅在用户明确要求时执行」（用户级永久指令）。
- 验证：tsc ✅；vitest 307 passed / 3 skipped（+2）；format:check ✅。纯前端，cargo 基线 964 不变。

### v0.30.16 - 故事资产手动编辑（补齐编辑缺口）（2026-07-22）

- **背景**：审计后台发现 故事大纲/故事摘要 只读展示（update hook 零调用），伏笔无内容编辑+删除，角色关系无编辑。角色/世界构建/场景已有完整编辑。
- **Gap 1 故事大纲编辑**：Stories.tsx 只读 `<p>` 改为 查看/编辑 切换，调 useUpdateStoryOutline。
- **Gap 2 故事摘要编辑**：KnowledgeGraph.tsx 抽取 SummaryCard 组件，查看/编辑 切换，调 useUpdateStorySummary。
- **Gap 3 伏笔内容编辑+删除**：后端 ForeshadowingTracker 新增 update/delete 方法 + 命令 + 注册；前端 useUpdate/DeleteForeshadowing hook + Foreshadowing.tsx 编辑表单/删除按钮。
- **Gap 4 角色关系编辑**：前端 useUpdateCharacterRelationship hook（后端已存在）+ RelationshipCard 编辑表单。
- **验证**：cargo test --lib 964 passed；vitest 305 passed；tsc/fmt/clippy(零新增,baseline 550)/arch_guard 全绿。

### v0.30.15 - 场景围绕故事大纲生成（创作原则加固）（2026-07-22）

- **根因 A**：`generate_scene_outline` 复用故事级 `outline_planner.md` 提示词且不注入 story_outlines.content，模型幻觉新角色"金敏秀"（不在角色卡），场景大纲与故事大纲冲突。
- **根因 B**：续写走 TimeSliced/TriShot，prompt 从不包含故事大纲（只在 Full/Fast 路径计算），导致内容偏离大纲。
- **Fix A（场景大纲生成锚定故事大纲）**：新增场景级提示词 `scene_outline.md`（强制复用已登场角色、禁止发明新角色、围绕故事大纲对应节点展开）；`generate_scene_outline` 加载 story_outlines.content + 场景序号注入 task.parameters；`build_outline_prompt` 分流（场景模式用 scene_outline，workflow 故事级仍用 outline_planner）。
- **Fix B（writer 锚定故事大纲）**：WriteTimeBundle 新增 story_outline 字段，load_sync 加载 story_outlines.content，to_prompt 在红线之后插入权威段【故事大纲（本场景必须围绕此大纲展开，禁止偏离）】；冲突时以故事大纲为准并使用已登场角色。一处覆盖 TimeSliced+TriShot。
- **验证**：`cargo test --lib` 964 passed（+4）；fmt / architecture_guard 全绿；clippy 零新增（baseline 550）。

### v0.30.14 - 续写返回风格增强模板修复（多步 plan 尾部非 writer 覆盖正文）（2026-07-22）

- **根因（结构性）**：`execute_plan`（executor.rs:685-687）用**最后产出 `content` 的步骤**作为 `final_content` 返回用户。force-correction（防线 2）只修正首步，无法拦截多步 plan **尾部**的 `style_enhancer`/`inspector`--尾部非 writer 的模板/报告覆盖 writer 正文。用户报告"增强第二章"得到 `[inspector, style_enhancer]` 多步 plan，style_enhancer 收到 inspector 报告后抱怨"这是一份质量检查报告而非章节原文"。这是该误路由 bug 第 5 次复发（v0.30.10/11/12/13 各堵一条路径，多步尾部漏网）。
- **Fix（防线 3，`planner/mod.rs` + `planner/executor.rs`）**：新增 `PlanGenerator::sanitize_plan_for_prose_request`，在咽喉点 `execute_with_context`（force-correction 之后）对所有 `is_prose_request` plan 统一净化：①移除 `builtin.style_enhancer`/`text_formatter`/`character_voice`/`emotion_pacing` 等绝不产出正文的技能；②续写塌缩单 writer；③其余 prose 请求弹出尾部非 writer，保证末步 writer（保留 `[inspector, writer]` Rule 9 流）；④空则补 writer。非 prose（Audit）不净化。
- **验证**：`cargo test --lib` 960 passed（+12 sanitize 回归）；fmt / architecture_guard 全绿；clippy 零新增（baseline 550）。

### v0.30.13 - 续写返回风格增强模板修复（SING 路径绕过 force-correction）（2026-07-22）

- **根因**：planner force-correction（防线 2）只在 `PlanGenerator::generate_plan` 内施加，而 `PlanExecutor::execute_with_context` 的 SING（IntentionGraphPlanner）路径直接返回 plan、完全绕过 `generate_plan`。当 SING 把续写路由到 `builtin.style_enhancer`（Skill 资产）作为首步时，force-correction 从不执行，style_enhancer 收到空 content 返回"请提供需要增强的原始文本"模板。v0.30.11 禁用模板重放消除了模板路径，但 SING 路径的绕过漏洞仍在。
- **Fix（结构修复，`planner/mod.rs` + `planner/executor.rs`）**：提取 `PlanGenerator::force_correct_first_step_to_writer` 为 `pub(crate)` 方法，在 `generate_plan` 与 **plan 执行咽喉点** `execute_with_context`（所有 plan 来源 SING/PlanGenerator/fallback 必经，`execute_plan` 之前）统一施加。SING 路径产生的 `builtin.style_enhancer`/`inspector`/`outline_planner` 等首步经咽喉点修正为 `writer`。幂等：已为 writer 的首步不受影响，两处重复调用安全。
- **验证**：`cargo test --lib` 948 passed（+4 咽喉点回归）；fmt / architecture_guard 全绿；clippy 零新增（baseline 550 -> 549）。

### v0.30.12 - 续写返回审查报告修复（force-correction 漏拦 inspector）（2026-07-22）

- **根因**：planner force-correction（planner/mod.rs 防线2）的"强制改 writer"capability 列表漏掉 `inspector`；planner 提示词 Rule 9/21 也允许 inspector 用于有内容的请求。本地模型(Gemma)把续写误路由到 inspector，输入"继续写当前这部小说"后得到 inspector 质检员的审查报告而非续写正文。
- **Fix A（planner/mod.rs）**：提取纯函数 `PlanGenerator::should_force_correct_to_writer`（可单测），将 inspector 纳入 swap-to-writer 列表，按 LLM 分类分流：续写/创世/无分类/审查+prose 强制 writer；纯 Audit(非prose)/Rewrite 保留 inspector。
- **Fix B（提示词·mod.rs）**：Rule 9 澄清续写≠refine、Rule 21 加入 inspector 禁用。
- ✅ **验证**：`cargo test --lib` 944 passed（+8）；`npx vitest run` 305 passed；tsc / fmt / clippy / format 全绿。

### v0.30.11 - LLM 意图分类器替换朴素子串匹配（6 处高危路由点修复）（2026-07-20）

- **背景**：全代码库用朴素子串匹配（`user_input.contains(pattern)`）做意图路由，误路由频发（如"这部小说"误匹配"继续写当前这部小说"、否定句"不要新建"仍判为新建等）。
- **新增 IntentParser::classify_writing_intent**：单次 LLM 调用产出全部路由决策（is_new_novel / is_continuation / task_type / is_prose_request / input_clarity / detected_genre / confidence）；8s 超时 + 保守回退（is_new_novel=false=续写）+ 会话 LRU 缓存。
- **修复 6 处高危路由点**：is_novel_creation_intent 子串误判 / find_template 被 disabled 误禁 / from_instruction_and_context 优先级 bug / force-correction 扩展 / extract_genre 否定句漏判 / intention_graph builder。
- **前端**：新增 classifyIntent API，删除 isNovelCreationIntent / isContinuationIntent；修复字段名别名 bug（提示词 is_prose 与结构体 is_prose_request 不一致）。
- ✅ **验证**：`cargo test --lib` 936 passed；`npx vitest run` 305 passed；tsc / fmt / clippy / architecture_guard 全绿。

### v0.30.10 - 续写返回风格增强模板修复（模板匹配误路由 + content 空兜底）（2026-07-20）

- **根因**：`PlanTemplateLibrary::find_match` 用朴素 substring 匹配，之前记录的 style_enhancer 计划的触发词（如"这部小说"）会匹配"继续写当前这部小说"，导致续写请求跳过 planner LLM 和所有安全规则，直接重放 style_enhancer 计划。style_enhancer 收到空 content 后返回"在您提供文本后，我将从以下几个方面进行增强"模板而非续写正文。
- **Fix A（executor.rs 主修复）**：`execute_with_context` 在 `find_template` 前检测续写意图词，命中则跳过模板匹配，强制走 planner LLM 路径。
- **Fix B（mod.rs 防线 2 扩展）**：force-correction 扩展到 `style_mimic` / `plot_analyzer` / `builtin.style_enhancer` 等，prose/续写关键词触发时强制改为 `writer`。
- **Fix C（executor.rs content 兜底）**：新增 `inject_content_fallback`，为 `style_mimic` / `plot_analyzer` / `builtin.*` 在 content 为空时按 depends_on -> step_outputs -> current_content_preview 注入文本。
- **Fix D（mod.rs Rule 21 强化）**：Rule 21 新增"继续"/"续写"关键词，禁止 `style_mimic` / `builtin.style_enhancer` 用于 prose 请求。
- ✅ **验证**：`cargo test --lib` 929 passed（+5）；fmt / clippy 无新增告警。

### v0.30.9 - 续写返回 Inspector 审查模板修复（draft 空内容兜底注入）（2026-07-20）

- **根因**：legacy planner 的 LLM 生成的 ExecutionPlan 中 inspector 步骤常遗漏 `"draft": "{{step_N}}"` 参数。`execute_inspector` 仅从 `params["draft"]` 读取待检查正文，缺失时 `task.input` 为空串，`build_inspector_prompt` 渲染出"【待检查内容】部分为空"的模板文本，Inspector 直接将该模板作为"审查结果"返回，用户看到审查模板而非续写正文。
- **Fix A（主修复·executor.rs）**：`resolved_params` 块新增 inspector draft 兜底注入--当 `capability_id == "inspector"` 且 `draft` 为空时，按 `depends_on` 顺序查找 writer 步骤的 `step_outputs["content"]`，找不到则扫描全部 `step_outputs`，自动注入非空 content 作为 `draft`。提取为可测静态方法 `inject_inspector_draft_fallback`。
- **Fix B（提示词·mod.rs）**：planner 提示词 Rule 9 强化--明确要求 inspector 必须使用 `"draft": "{{step_id}}"` 传参；JSON 示例增加 inspector 步骤示范 `"draft": "{{step_1}}"` + `depends_on: ["step_1"]`。
- ✅ **验证**：`cargo test --lib` 924 passed（+5：inspector draft 兜底注入 5 场景）；fmt / clippy 无新增告警。

### v0.30.8 - 全面修复 nullable 列读取（Invalid column type Null 系列）（2026-07-20）

- **根因**：`world_buildings.cultures`（index 5）/ `rules`（index 3）在基础 schema 为 nullable TEXT，旧数据该列为 NULL，repository 用 `row.get(N)?` 读非空 `String` 即报 `Invalid column type Null`。与 v0.30.6 `dynamic_traits` NULL 同类。
- **全面排查**：系统性审查全部 27 个 repository 文件，发现并修复所有 nullable 列被当作非空 `String` 读取的问题（共 8 个文件、31 处）：`world_building_repository` / `scene_repository`（× 4 方法）/ `scene_version_repository`（× 2 方法）/ `studio_config_repository` / `writing_style_repository` / `knowledge_graph_repository`（attributes × 4 / evidence × 2）/ `user_preference_repository`（6 列 × 2 方法）。全部改为 `Option<String>` + 兜底。
- **迁移**：V112 回填 `world_buildings.cultures/rules`；V113 全面回填 scenes/scene_versions/studio_configs/writing_styles/kg_entities/kg_relations/user_preferences 所有 nullable JSON/TEXT 列。
- ✅ **验证**：`cargo test --lib` 919 passed（+2）；fmt / architecture_guard 全绿。

### v0.30.7 - 计划执行失败修复（LLM 在 depends_on 写入上下文名）（2026-07-20）

- **根因**：LLM 生成的 ExecutionPlan 在 `depends_on` 中混入上下文名（如 `"Story Context"`、`"writer"`）而非 plan 内 step_id。`topological_sort`（swarm.rs）已正确跳过非 step_id 依赖，但 `PlanExecutor::execute` 的依赖校验未对齐--遇到非 step_id 依赖直接判 `not found`，导致 step_1 被跳过 -> step_2 依赖 step_1 也 not found -> step_3 链式失败，整 plan 崩溃。
- **Fix（executor.rs）**：依赖校验前收集 `plan_step_ids` 集合，对不在集合中的依赖（非 step_id）跳过校验并 `log::warn`，与 `topological_sort` 行为一致。
- **Fix（mod.rs）**：Rule 3 强化--明确 `depends_on` MUST ONLY contain step_id values of OTHER steps in this same plan，NEVER put context names / capability names / free text。
- ✅ **验证**：`cargo test --lib` 917 passed（+2：topological_sort 非 step_id 依赖跳过 + 混合依赖排序）；fmt / tsc / architecture_guard 全绿。

### v0.30.4 - 幕前输入历史持久化（按故事隔离）（2026-07-20）

- 幕前底部输入框已输入内容现长久保留，关闭窗口/重启后不丢失，与编码工具一致。每条提交按故事 ID 隔离存入 `localStorage`（`frontstage:inputHistory:<storyId>`，最近 20 条），切换故事自动加载该故事的历史。
- 保留既有 ghost-hint 交互（↑/↓ 切换 LLM 建议 <-> 历史记录，-> 确认填充），持久化对导航无侵入。localStorage 不可用时静默降级为内存态。
- ✅ **验证**：`npx vitest run` 297 passed（+2：持久化写入 + 重载召回）；tsc / prettier 通过。纯前端，无 Rust 变更。

### v0.30.1 — 创世提速（Genesis Fastpath）（2026-07-19）

- 创世从 12-18 次串行 LLM 调用压缩为三阶段 4 次：Phase A 概念包单调用 → Phase B 主创首章 ∥ 管理深度资产（多模型 `tokio::join!` 并行）→ Phase C 编辑质量门/修订/装配（与 legacy 共用），典型远程模型首章 ≤3 分钟。
- 主创模型优先：多模型时 Tool 档自动分配排除 active/creative 模型（TTFB 排序与健康回退两分支均生效，无候选时回退允许 active 不饿死 Tool 档），管理/编辑不再与主创同模型；单模型时主创先出首章，资产与审查随后串行。
- 单调用解析失败自动回退原串行多轮流程（概念包结果复用）；取消信号直接传播收敛为 cancelled，不误入 legacy 回退、不产生 fallback 遥测。
- smart_execute 超时回退统一为 600s（原配置加载失败时回退 180s）。
- ✅ **验证**：`cargo test --lib` 883 passed；`npx vitest run` 295 passed；`npm run type-check` 通过；architecture_guard PASSED；`cargo +nightly fmt --check` 通过。

### v0.30.0 — Agency P5：持续学习 + 代理可视化（2026-07-19）

- 持续学习双轨：观察层（`observations.jsonl`，10MB 轮转，label 过滤防自观察）→ 后台 analyzer（Background 档模型，`agency_analyze_learning`）→ instinct（trigger/action/confidence 文件层）。
- 置信度引擎：按证据初始化 + 采纳 +0.05 / 纠正 −0.1 / 周衰减 −0.02 / 低置信度 prune。
- 晋升管线：置信度 ≥0.8 且跨 story 复现 → 学习中心确认 → 物化为 `skill.yaml` 技能（重启自动 reload）。
- 学习中心页（`AgencyLearning`）：模式列表 + 置信度 + 晋升提案 + 观察流 + 手动分析；代理工作室页（`AgencyStudio`）：三角色实时状态卡 + 黑板视图（事件驱动刷新）+ 活动时间线。
- eval 场景纳入 CI 专用门禁 step；检查点对比 UI；story 级 token 聚合；rule grader 追读力口径对齐生产实现。
- 修复：rusqlite 启用 `unlock_notify` feature，根治 shared-cache 内存库跨连接 SQLITE_LOCKED 导致的两个测试 flake。
- ✅ **验证**：`cargo test --lib` 875 passed（连跑 3 次全绿）；`npx vitest run` 295 passed；`npm run type-check` / `npm run build` 通过；architecture_guard PASSED。

### v0.29.0 — Agency P4：验证循环（2026-07-19）

- 四级 grader：code（字数/自重复/合同禁则）→ rule（合同兑现/追读力/规则复检）→ model（rubric 化编辑裁决 1-5 须引证据，旧格式回退兼容）→ human（用户修改率后置信号，字符二元组 Jaccard，不进 gate）。
- Gate v2 统一加权评分（code 0.2 / rule 0.3 / model 0.5，阈值 0.75）取代二元判定。
- V110 里程碑检查点：`agency_checkpoints` 指标快照 + `agency_compare_checkpoints` 现在 vs 当时对比。
- eval harness：JSON 场景 + pass@k/pass^k + baseline 回归门（确定性模式随 `cargo test` 纳入 CI）。
- 评估仪表盘：`agency_eval_overview` 五段聚合 IPC + 侧栏诊断组「创作评估」页（通过率/加权分 SVG 趋势/判定历史/角色 token 用量，零图表依赖）。
- migration runner 按最高版本选目（修复陈旧副本遮蔽）；resume 改 spawn 模式。
- ✅ **验证**：`cargo test --lib` 855 passed；`npx vitest run` 293 passed；`npm run type-check` / `npm run build` 通过；architecture_guard PASSED；landing `npx vitest run` 19 passed。

### v0.28.0 — Agency P3：代币优化 + 记忆持久性（2026-07-17）

- 角色×任务模型路由：主创 Creative / 管理 Tool / 编辑 Background（经 ModelRole 体系，用户可按角色指派模型）。
- 全局 agency LLM 并发闸门（跨 run 上限 3）+ request_id RAII 注册。
- 上下文注入 token 预算（tiktoken 计数截断）+ 黑板三档目录（catalog/summary/full）+ ToolLoop 会话窗口。
- `agency_sessions` 会话快照（机械提取 + Background 档五段摘要双层）；跨会话恢复 `agency_resume_run`（黑板复制 + stale-replay 防护 + `.storymoss` sessions/ 归档）。
- 同 story 并发 run 原子护栏（V109 部分唯一索引）；创作角色落库去重；质量门判定轮次可追溯；清理 T8 遗留创世专属死代码。
- ✅ **验证**：`cargo test --lib` 830 passed；`npx vitest run` 292 passed；architecture_guard PASSED；landing `npx vitest run` 19 passed；src-frontend / landing 构建成功。

### v0.27.0 — Agency 多代理创作框架（创世 2.0）P1+P2（2026-07-17）

- 新增 `src-tauri/src/agency/` 模块：黑板协作 + ReAct 工具循环 + 三角色（主创/管理/编辑审计）。
- 质量门：编辑裁决 + 规则复检 + 至多 1 轮修订，未过门不装配。
- 并行稳态循环：编辑审第 N 章与主创写第 N+1 章并发；按角色并发预算与 run 级 token 预算。
- request_id 定点取消（不再全局取消）；续写循环 `agency_continue_chapter` / `agency_continue_batch`。
- 创作资产自动落库（characters / world_buildings / story_outlines）。
- `smart_execute` 创世路径切换到 agency；旧 GenesisPipeline 移除（TriShot 续写保留）。
- ✅ **验证**：`cargo test --lib` 834 passed；`npx vitest run` 292 passed；architecture_guard PASSED。

### v0.26.59 — StoryForge → StoryMoss 品牌收尾，官网落地页上线（2026-07-11）

- 完成仓库 tracked 文件 StoryForge → StoryMoss 全局替换；GitHub Release 标题更新为 StoryMoss。
- `landing/` 官网站点部署至 `https://ai.91z.net`，重写 Hero / ValueProp 产品介绍，加入 Logo，新增平台感知下载按钮。
- ✅ **验证**：landing `npx vitest run` 19 passed。

### v0.26.58 — 修复 OpenAI/Deepseek 因 top_p=0 健康检测失败（2026-07-09）

- 根因：OpenAI 兼容 API（Deepseek）要求 `top_p ∈ (0, 1.0]`，配置中 `top_p: 0.0` 导致健康探测/生成直接报错。
- 修复：`OpenAiAdapter` 序列化前过滤 `top_p`，非法值自动省略。
- ✅ **验证**：`cargo test --lib` 770 passed；新增 `llm::openai` 单元测试。

### v0.26.57 — 自动划分章节、本地导出保存与提示词目录（2026-07-09）

- 后台设置新增「划分章节方式」：`word_count` 按字数（上限留空默认 3000 字）、`plot` 按情节；场景保存空闲 30s 后仅对最新章自动切分。
- 导出结果走系统原生保存对话框，文本格式直接写 UTF-8，pdf/epub 复制后端临时文件；取消时不关闭导出弹窗。
- 提示词注册表新增「打开目录」按钮，直接打开 bundled prompts 资源目录；编辑器改为原生 textarea，避免 Monaco CDN 被 CSP 拦截。
- ✅ **验证**：`cargo test --lib` 769 passed；`npx vitest run` 292 passed；tsc / fmt / format:check 全绿。

### v0.26.56 — 网关契约测试串行化（2026-07-09）

- mock app_data_dir 写 config 契约加锁，消除并行污染。

### v0.26.55 — 幕后模型列表开启/关闭（2026-07-09）

- 模型卡片「开启/关闭」开关；仅轮询已启用模型；复用 v0.26.54 fail-closed。
- `is_promotable_user_model` 要求仍在网关注册表。

### v0.26.54 — 修复创作模型被粘性降级绕过（2026-07-09）

- 显式创作角色不受连续失败 demotion 拦截；粘性 Unhealthy 在 resolve 清一次再探。
- `set_active_model` / `save_settings` 调用 `clear_model_demotion`；`generate()` 再提升用 `is_promotable`。
- ✅ **验证**：gateway/health/commands 契约 6 passed；architecture_guard。

### v0.26.53 — 故事名取消单击回幕后（2026-07-09）

- 故事名仅双击改名；设置按钮为回幕后入口（禅模式保留）。
- ✅ **验证**：Header 单击不调 backstage；设置按钮可回幕后。

### v0.26.52 — 修复模型新增与默认创作模型即时生效（2026-07-09）

- 幕前 `gateway-status` 随 `model_config` 失效；状态栏含 Unknown。
- 创作角色允许 Unknown 置顶；同步 `active_llm_profile`。
- ✅ **验证**：Rust 4；useSyncStore 5；tsc/fmt/architecture_guard。

### v0.26.51 — 幕前故事名与章节名内联改名（2026-07-09）

- 故事：草苔/未命名展示 + 粘贴自动建故事；双击改名。
- 章节：`.chapter-header` + 顶栏状态统一双击改名；`update_scene` 持久化 title。
- ✅ **验证**：相关 vitest 30；tsc / format / architecture_guard。

### v0.26.50 — 修复打字触发后台运行与深度思考假超时（2026-07-09）

- AutoIngest 30s 防抖 + 后台信号量；contract-auto 静默；活动不同步拉高 isGenerating；超时看门狗弹诊断。
- ✅ **验证**：scene_service 6；contract gate 2。

### v0.26.49 — 修复续写与正文脱节（末句硬锚点）（2026-07-09）

- Call3/TimeSliced prompt 最末尾注入末 2 句硬锚点，覆盖开场大纲。
- ✅ **验证**：ending_anchor 3 passed。

### v0.26.48 — 修复自动更新：GitHub Releases + latest.json（2026-07-09）

- `createUpdaterArtifacts` + AppImage；CI 上传签名包；tag 后校验 `latest.json`。
- ✅ **验证**：updater 2 passed。

### v0.26.47 — CI 热修复：Rust fmt（2026-07-09）

- 修复 v0.26.46 rust-check 失败；无逻辑变更。

### v0.26.46 — 创世方法论全链路、题材 match-or-create 与拆书持久化（2026-07-09）

- Background 模板恢复方法论占位符；Genesis 分步注入 + step 推进；HDWB ID 统一。
- EnsureGenreProfile match-or-create；拆书 StoryArc/作者/伏笔 + 分块止血。
- ✅ **验证**：genesis/methodology/prompt 契约 20+ passed。

### v0.26.45 — Genesis 人物卡强制落地（姓名 + 欲望/阻力）（2026-07-09）

- ProtagonistCard 双重注入 + 三信号探针 + 软重试；零新 LLM。
- ✅ **验证**：narrative 61；protagonist_card 6。

### v0.26.44 — Genesis 首章质量：开篇骨架与提示词加厚（2026-07-09）

- quick_phase 四步；OpeningSkeletonStep（≤10s fail-open）；概念加厚；strategy 中文；四元组；占位角色去硬编码；纪律单源。
- ✅ **验证**：`narrative::genesis` 12 passed；extract_story_meta 2 passed。

### v0.26.43 — 修复底部状态栏 emoji 显示为方框（2026-07-09）

- 阶段文案去 emoji；StatusIcon 渲染；状态解析修复。
- ✅ **验证**：StatusIcon/BottomBar 相关 18+；vitest 全绿。

### v0.26.42 — 修复续写 Tab 提示可见但无幽灵文本（2026-07-09）

- 新续写清零 hideGhostUntil / postAcceptHideUntil；接受中不误解除。
- ✅ **验证**：RichTextEditor.duplicate 6 passed（+1）。

### v0.26.41 — 记忆统一读模型与 Finalize scene_id 根治（2026-07-09）

- Finalize 按 scene_id 直写；story_memory_facts VIEW + kg_entity_id；表不 DROP。
- ✅ **验证**：cargo 701；finalize 3；facade 7；vitest 261。

### v0.26.40 — 幕后资产闭环 P0–P3（2026-07-09）

- 侧栏影响徽章；SceneEditor 管线轨；KG→Bundle；MCP→设置扩展；MemoryFacade；prompt 覆盖率。
- ✅ **验证**：memory::facade 5；相关 vitest 15+。

### v0.26.39 — 幕后信息架构全面重排（2026-07-09）

- 侧栏五组分类 + 中文命名；数据洞察三 Tab；设置七 Tab；拆书设置就近；账号死链修复。
- ✅ **验证**：vitest 249；tsc/format 通过。

### v0.26.38 — 提示词面板修复与组合智能化（2026-07-09）

- 面板：textarea 替代 Monaco CDN；原生打开目录；导出覆盖/完整包。
- 运行时：Call 1 `methodology`/`contextual_injectors` 回灌 Call 3；场景组合预览。
- ✅ **验证**：cargo test 690；vitest 244；tsc/fmt/architecture_guard 通过。

### v0.26.37 — 修复幕前「保存中」常亮与字数不更新（2026-07-09）

- 幕前 `update_scene` 参数改为 `{ scene_id, updates }`；AI 追加后刷新字数并自动保存。
- ✅ **验证**：vitest 242；tsc/format 通过。

### v0.26.36 — 后台配置变更即时生效（超时/字体/主题热同步）（2026-07-09）

- `save_settings` 热重载 LLM + 广播 `app_settings`；幕前/幕后 Query 即时失效。
- `llm_first_chunk_timeout_secs` 接入适配器；TriShot 预算与 writer prompt 读真实配置。
- 字体/色调主题经 Tauri 事件跨窗口即时同步。
- ✅ **验证**：cargo test 685；vitest 240；fmt/tsc/architecture_guard 通过。

### v0.26.35 — 全面落地幕后工作室审计残留 R1–R11（2026-07-09）

对照 `docs/AUDIT_BACKSTAGE_STUDIO_v0.26.34.md` 残留项一次性关闭：

- **R1**：`list_stories` → `StoryListItem.scene_count`；Dashboard「场景」用真实场景数。
- **R2**：CreationPathGuide 快速创作 → `runCreationWorkflow`；导航统一 `appStore.currentView`。
- **R3**：后端 `apply_wizard_to_story`（去重 + KG）；前端单 IPC。
- **R4**：幕后监听 `genesis-warnings` + GenesisPanel 刷新。
- **R5/R6**：Pipeline/SceneEditor 场景序号语义标注。
- **R7–R11**：文风 Tab、UsageStats 启发式、伏笔 Kanban、角色→场景跳转、拆书转故事导航。
- ✅ **验证**：见 CHANGELOG / AGENTS 本版本门禁结果。

### v0.26.34 — 修复提示词导入参数并新增「打开本地目录」功能（2026-07-09）

- **修复批量导入静默失败**：`PromptsPanel.handleImportAll` 参数键由 `promptId` 修正为 `prompt_id`，与后端命令字段命名对齐。
- **新增「打开目录」功能**：后端新增 `get_prompts_directory` 命令；前端标题栏新增按钮，使用系统文件管理器打开当前 prompts 资源目录。
- **新增「刷新」按钮**：重新加载提示词列表与目录路径。
- **改善错误展示**：加载失败时页面显示具体错误信息。
- **导出/导入按钮归位**：移至页面标题栏，避免与重置操作混淆。
- ✅ **验证**：`cargo test --lib` 685 passed；`npx vitest run` 237 passed / 3 skipped；`cargo +nightly fmt -- --check`、`npx tsc --noEmit`、`architecture_guard.py`、`npm run format:check`、`npm run build` 均通过。

### v0.26.33 — 补齐阶段 2/3/4 具体缺口：KG/角色关系删除、前端解耦（2026-07-08）

- **知识图谱实体归档与关系删除 UI**（Stage 4）：后端新增 `archive_entity` / `delete_relation` 命令；实体详情面板与关系列表新增删除/归档按钮。
- **角色关系删除 UI**（Stage 2）：`useDeleteCharacterRelationship` hook + `Characters.tsx` 关系卡片删除按钮。
- **前端 `frontstage ↔ components` 解耦**（Stage 3）：新增 `hooks/contracts/useEditorConfig.ts`；`FrontstageApp` / `RichTextEditor` 不再直接 import `EditorSettings.tsx`；循环依赖数为 0。
- ✅ **验证**：`cargo test --lib` 684 passed；`cargo +nightly fmt -- --check` 通过；`cargo clippy --lib` 通过；`npx vitest run` 234 passed / 3 skipped；`npx tsc --noEmit` / `architecture_guard.py` / `npm run format:check` 通过。

### v0.26.32 — 完成阶段一剩余项：L1 创作入口、仪表盘统计卡、memory/ingest 测试（2026-07-08）

- **L1 创作入口 UX 统一**：`CreationPathGuide` 卡片可点击；Dashboard “AI 创建故事”主按钮进入幕前 Genesis 流程。
- **仪表盘统计卡修正**：“章节”改为“场景”，新增“字数”统计卡，数据源对齐 `useStories`。
- **`memory/ingest` 测试补齐**：新增 5 条 happy/error 路径测试，不依赖 LLM。
- **新增文档**：`docs/plans/2026-07-08-storymoss-phase1-execution-plan.md` 记录与综合优化计划的对照及执行方案。
- ✅ **验证**：`cargo test --lib` 682 passed；`cargo +nightly fmt -- --check` 通过；`cargo clippy --lib` 通过；`npx vitest run` 222 passed / 3 skipped；`npx tsc --noEmit` / `architecture_guard.py` / `npm run format:check` 通过。

### v0.26.31 — 修复幕前状态栏体验、策略解析鲁棒性与新数据库 schema（2026-07-08）

- **幕前顶部状态栏字数统计滞后**：章节加载后 `wordCount` 始终为 0，直到首次自动保存成功才更新；切章时 diff 基准也未重置。
  - `selectChapter` 加载正文后即时计算并设置当前章节字数。
  - `handleContentChange` 中字数变化时同步更新 `wordCount`。
  - 新增回归测试验证章节加载后立即显示非零字数。
- **顶部状态栏字体大小不可点击**：字号显示无点击响应。
  - `FrontstageHeader` 新增 `onOpenFontSettings` 回调，字号显示可点击。
  - 扩展 `show_backstage` 命令支持 `view` / `panel` 参数，点击后打开幕后通用设置并滚动到编辑器设置卡片。
- **底部状态栏后台任务图标 tofu**：emoji 图标在部分系统字体下显示为缺字符号。
  - 8 个活动类别图标全部替换为 `lucide-react` SVG 图标。
  - 新增回归测试验证图标渲染为 SVG。
- **策略选择 JSON 解析失败**：LLM 输出仍可能使用 `reasoning` 或缺失 `rationale`。
  - `SelectedStrategy.rationale` 增加 `#[serde(default, alias = "reasoning")]`。
  - 新增回归测试覆盖 `reasoning` 别名与缺失默认值。
- **新数据库 schema 列缺失**：v0.26.30 兜底修复未覆盖新库建表。
  - `create_tables` 中 `characters` / `scenes` / `world_buildings` / `kg_entities` 新增 `source` / `is_auto_generated` 列。
- ✅ **验证**：`cargo test --lib` 677 passed；`cargo +nightly fmt -- --check` 通过；`cargo clippy --lib` 通过；`npx vitest run` 213 passed；`npx tsc --noEmit` / `architecture_guard.py` 通过。

### v0.26.30 — 热修复旧数据库缺失 source/is_auto_generated 列（2026-07-08）

- **问题**：部分旧数据库在 v0.26.28 迁移框架切换后，`characters` / `scenes` / `world_buildings` / `kg_entities` 表缺失 `source` / `is_auto_generated` 列，Genesis 与资产查询报 `no such column: source`。
- **修复**：
  - 新增 Rust migration `V103__ensure_source_columns`，幂等补回缺失列。
  - `init_db` 新增 `ensure_source_columns` 启动兜底修复。
  - 新增回归测试覆盖 `schema_migrations=102` 但列缺失场景。
- ✅ **验证**：`cargo test --lib` 674 passed；`cargo +nightly fmt -- --check` 通过；`npx vitest run` 210 passed；`npx tsc --noEmit` / `architecture_guard.py` 通过。

### v0.26.29 — 热修复策略选择 JSON schema 不匹配（2026-07-08）

- **问题**：v0.26.28 将 prompts 外部化后，`strategy_selector.md` 模板字段与 `selector.rs` 的 `SelectedStrategy` schema 不一致，Genesis「选择创作策略」步骤报 `VALIDATION_FAILED: missing field rationale`。
- **修复**：
  - 重写 `resources/prompts/strategy/strategy_selector.md`，对齐 `rationale`/`genre_profile_id`/`methodology_id`/`style_dna_ids`/`skill_ids`/`workflow_id`/`parameters` 字段。
  - `selector.rs` 新增 `LegacyStrategyResponse` 兜底解析，兼容旧格式（`selected_strategy`/`reasoning`/`asset_combination`）。
  - 新增 `test_parse_strategy_response_legacy_schema` 单元测试。
- ✅ **验证**：`cargo test --lib` 673 passed；`cargo +nightly fmt -- --check` 通过；`npx vitest run` 210 passed；`npx tsc --noEmit` / `architecture_guard.py` 通过。

### v0.26.28 — Phase 4 架构债务与工程体验（2026-07-07）

- **知识图谱手动 CRUD UI**：Graph 页图例面板新增「新建实体」按钮；实体详情面板新增「添加关系」按钮，支持从当前故事已有实体中按名称搜索并建立关系。
- **世界构建 AI 生成**：`WorldBuilding` 页新增「AI 生成」按钮与 `AiWorldBuildingModal`，基于当前故事调用 `generateWorldBuildingOptions` 一键生成世界观并回写。
- **角色 AI 扩展**：`Characters` 页新增「AI 扩展」按钮与 modal，基于当前世界观调用 `generateCharacterProfiles`，选择角色组后批量 `createCharacter`。
- **叙事分析图表**：`NarrativeAnalysis` 页新增 SVG `ReadingPowerChart` 折线/面积图，替代原有条形图展示追读力趋势。
- **策略选择移入 Quick Phase**：`genesis.rs` 中 `StrategySelectionStep` 从 `background_steps()` 前移至 `quick_phase_steps()`，位于 `ConceptGenerationStep` 之后、`FirstChapterGenerationStep` 之前；同步更新所有步骤的 `step_number`/`total_steps`/`progress_percent` 与前后端测试契约。
- **外部化 prompts**：`prompts/registry.rs` 中 95 个内置提示词迁移至 `resources/prompts/{category}/{id}.md`，运行时从 Tauri 资源目录加载；保留用户覆盖能力。
- **迁移脚本拆分**：`db/connection.rs` 中 2,650 行 inline `run_migrations` 拆分为 `src/db/migrations/V028__*.rs` … `V099__*.rs` 共 70 个编号 Rust 迁移文件；`MigrationRunner` 扩展 `RustMigration` trait，统一排序、过滤、执行 SQL 与 Rust 迁移。

#### 下一 milestone 已识别项

- 无

- ✅ **验证**：`cargo test --lib` 672 passed；`cargo +nightly fmt -- --check` 通过；`npx vitest run` 210 passed；`npx tsc --noEmit` / `architecture_guard.py` 通过。

### v0.26.27 — L4 诊断互链、文档与依赖解耦（2026-07-07）

- **诊断页互链**：GenesisPanel ↔ TracingPanel 双向跳转；Genesis 失败运行 → Logs 深链并预填 `session_id`。
- **用量统计 operation 分组**：全部 / bootstrap / smart_execute / 其他 标签（启发式分组）。
- **伏笔看板 UX**：`setup_scene_id` 场景下拉；可编辑 `target_start_scene` / `target_end_scene`。
- **循环依赖解耦**：前端 `components ↔ stores ↔ hooks ↔ frontstage` 解耦；Tauri `creative_engine ↔ llm`、`model_gateway ↔ router` 解耦。
- **文档补齐**：`USER_GUIDE.md` 补 L4 诊断页、修正过度承诺；元文档同步。
- ✅ **验证**：`cargo test --lib` 672 passed；`cargo +nightly fmt -- --check` 通过；`npx vitest run` 210 passed；`npx tsc --noEmit` / `architecture_guard.py` 通过。

### v0.26.26 — L2 资产补齐与领域层止血（2026-07-07）

- **角色编辑与关系 CRUD**：新增 `CharacterEditModal` / `CharacterRelationshipForm`；角色资料与关系 Tab 均可编辑/添加。
- **L2 创世溯源徽章**：世界观、角色、场景、KG 实体显示「创世」徽章；后端写入时标记 `source` / `is_auto_generated`。
- **Story System 合同播种状态卡**：Contracts Tab 显示 `MASTER_SETTING` + `CHAPTER_1` 合同状态；失败 run 显示错误摘要。
- **Scenes 续写跳转幕前**：`ExecutionPanel` 主行动打开幕前窗口。
- **StorySystem.tsx 拆分**：8 个独立标签组件，主文件 125 行。
- **Repository 层 trait 化与拆分**：`db/repositories.rs` 拆分为模块文件；`creative_engine/context_builder.rs` 依赖 trait。
- ✅ **验证**：`cargo test --lib` 672 passed；`npx vitest run` 210 passed；`architecture_guard.py` 通过。

### v0.26.25 — Backstage Genesis 可观测性与测试基线（2026-07-07）

- **GenesisPanel 动态步骤**：对齐后端 Quick(2) + Background(6)，展示非致命 `errors[]`，支持 story/幕前跳转。
- **L1 创作路径引导**：Dashboard / Stories 新增 `CreationPathGuide`，消除三路径误判。
- **Wizard 重复建故事修复**：已有故事走 update 资产路径，ID 不变。
- **仪表盘统计卡可点击**：跳转 stories / characters / scenes。
- **测试基线**：`genesisSteps.ts` 18 单测；`model_gateway/executor`、`db/repositories`、`memory/ingest` 首批特征测试。
- ✅ **验证**：`cargo test --lib` 677 passed；`npx vitest run` 210 passed；`npx tsc --noEmit` / `architecture_guard.py` 通过。

### v0.26.24 — 修复续写重复、截断与跨内容复述（5 项根因）（2026-07-07）

对照 `creative_workflow.log` 2026-07-07 08:44–09:05 续写会话：

- **散布式句子块重复**：`trimInterspersedRepeatedBlocks`（Rust + TS golden 双跑）。
- **跨内容重叠复述**：`stripExistingOverlap`（尾部 3000 字比对，≥25 归一化字剥离）。
- **截断末句污染**：`trimDanglingTail`（极短末句裁剪）。
- **续写 8% 重试闸门**：TriShot anti-repeat 重试（对齐 Genesis）。
- **前端管线**：`sanitizeContinuationOutput` 全路径接入。
- ✅ **验证**：`cargo test --lib` 666 passed；`npx vitest run` 192 passed。

### v0.26.23 — 修复续写卡死与幽灵文本混乱（4 项根因）（2026-07-07）

对照 `creative_workflow.log` 2026-07-07 续写会话时间线，定位并修复 4 个根因：

- **Bug B（卡死主因）**：`auto_contract` 4 个 LLM 调用加入 `is_silent_background` 列表，后台补齐合同不再阻塞 `isAnyBackendActive`（原 6 分钟阻塞）。
- **Bug D（混乱主因）**：`handleSmartGeneration` 入口加重入守卫，存在未接受幽灵时先丢弃并提示。
- **Bug A**：`RichTextEditor` 新增 `bodyForceHideGhost` state 镜像 `force-hide-ghost` 类，消除 10s 渲染延迟。
- **Bug C**：续写 call3 超时上限从 120s 降至 60s，慢模型 fail-fast 回退到快模型。
- ✅ **验证**：`cargo test --lib` 655 passed；`npx vitest run` 183 passed；fmt/tsc 通过。

### v0.26.21 — 修复 Windows MSI 构建（迁移文件名重命名）（2026-07-07）

- 🎯 **背景**：v0.26.17 起将 `src/db/migrations/` 打包为 Tauri resource，但 24 个迁移文件名含中文/全角逗号/破折号且最长 102 字符，导致 WiX `light.exe` 从文件名生成 `File/@Id` 标识符时失败。v0.26.14/v0.26.16（resources 引入前）Windows MSI 曾成功，根因确凿。v0.26.20 尝试的 `wix.language: zh-CN` 无效（问题在标识符生成而非代码页）。
- 🎯 **修复**：将 24 个迁移文件重命名为 ASCII 短名（保留 `V###` 前缀与排序）。`schema_migrations` 按 version 跟踪，已应用迁移不受影响；`parse_filename` 仅解析 `V###` 前缀，无逻辑变更。
- ✅ **验证**：`cargo test --lib migrations` 8 passed；本地 `cargo tauri build`（macOS）通过；CI Windows MSI 待验证。

### v0.26.20 — 修复 v0.26.19 CI 格式检查失败与 Windows 打包（2026-07-06）

- 🎯 **修复**：v0.26.19 的 `ParallelWorldOutlineCharacterStep` doc 注释行超过 `max_width=100`，运行 `cargo +nightly fmt` 自动换行。仅注释格式变更。
- 🎯 **macOS 公证**：随 Apple Developer 协议续签已恢复成功。

### v0.26.19 — Genesis 创世流程全面审计与测试加固（2026-07-06）

- 🎯 **背景**：对照项目文档对「智能创作流程-创世」进行全面审计，分 Phase 1–4 执行修复、加固与测试补齐。
- 🎯 **Phase 1（P0 竞态与契约）**：
  - **Gap B**：`isFirstChapterReady` 路径在 `finalContent` 为空时不锁 `delivered`，避免编辑器永久空白。
  - **P0-2 角色世界观上下文**：`ParallelWorldOutlineCharacterStep` 中 character 提示词读取 `bundle.world_building` 恒为空（闭包捕获竞态），改为先 await world 拿真实 `world_concept` 再构造 character；提取 `world_concept_for_character_prompt` 纯函数 + 单测。
  - **P0-3 ChapterSwitch delivered 时序**：`selectChapter` 懒加载失败时不标记 `delivered`（`markDeliveredOnLoad` 仅在 `setContent` 成功后标记）。
- 🎯 **Phase 2（P1 架构对齐）**：
  - **后台错误可观测性**：`GenesisContext.errors` 共享错误集合 → `genesis_runs.steps_json` + `genesis-warnings` 事件 → 前端 toast 区分 warning/error。
  - **mutex 中毒锁加固**：`pipeline.rs` cancel flags 与 `model_gateway/executor.rs` registry 锁改用 `unwrap_or_else(|e| e.into_inner())` 恢复中毒锁 + 单测。
  - **策略移入 quick phase**：经评估暂缓，记录为债务。
  - **文档/类型对齐**：`window/mod.rs` 与 `FrontstageEvent.ts` 注释重写，明确创世第一章 `ChapterSwitch` 不携正文。
- 🎯 **Phase 3（测试加固）**：
  - 8% 重试闸门 + ChapterSwitch payload 提取纯函数 + 边界/契约测试。
  - 前端 Gap C 专用测试 + 状态机端点契约测试。
  - **跨层共享 trim golden fixture**：`tests/fixtures/trim_golden.json`，Rust + TS 双跑锁定跨层一致性。
- 🎯 **Phase 4（代码整洁）**：重命名 `*_future` → `*_gen`；去重 `AppConfig::load`；`appendAiContent` skip 路径不 `markAccepted`；Gap C 重复入站也跳过 setContent；评估不合并 `isGenesisSettingUpRef`。
- ✅ **验证**：`cargo test --lib` 655 passed（+10）；`npx vitest run` 183 passed（+17）；`npx tsc --noEmit` 零错误；fmt 通过。

### v0.26.18 — Genesis 第一章重复：竞态路径加固（2026-07-06）

- 🎯 **背景**：用户报告 v0.26.16 后新写小说第一章仍有内容重复。代码审查发现三个残留竞态缺口。
- 🎯 **修复**：
  - **Gap A**：ChapterSwitch `auto_accept=true` 但 content 为空时 `skipContent=true`（不从 DB 加载），不标记 `delivered`（让 smart_execute 投递）。
  - **Gap B**：`isFirstChapterReady` 路径仅在已 append 或编辑器已有内容时标记 `delivered`，避免空内容误锁。
  - **Gap C**：`selectChapter` 咽喉点新增 `delivered` + 编辑器已有内容守卫。
- ✅ **验证**：`npx vitest run` 167 passed（+1 Gap A 回归测试）；`npx tsc --noEmit` 零错误。

### v0.26.17 — Issue #4 启动加固：打包 SQL 迁移与 init_db 诊断增强（2026-07-06）

- 🎯 **背景**：v0.26.16 已修复 `init_db` 失败时的二级 panic（GatewayExecutor `state::<DbPool>()`），但 Windows 用户仍可能因 `init_db` 本身失败或 Release 缺 SQL 迁移而进入降级模式。
- 🎯 **修复**：
  - 打包 `src/db/migrations/` 到 `$RESOURCE/db/migrations/`。
  - `setup` 解析 bundled migrations 并传入 `init_db`。
  - `init_db` 启动前 `create_dir_all`；失败日志含 DB 路径与 migrations 目录。
  - 新增 `init_db_succeeds_on_fresh_directory` 回归测试。
- ✅ **验证**：`cargo test --lib init_db` 2 passed；`cargo check` 通过。

### v0.26.16 — 根治 Genesis 第一章重复、Issue #4 启动稳定性与代码格式修复（2026-07-06）

- 🎯 **症状**：v0.26.14 后 Genesis 第一章重复问题在部分模型/路径上仍偶发；部分 Windows 用户在应用数据目录不可写时遇到启动闪退/ panic。
- 🎯 **根因 1（重复）**：LLM 可能生成自身首尾重复的正文；前端 Genesis 自动接受流程使用布尔守卫，多处赋值导致状态机混乱，多路径并发下内容被叠加。
- 🎯 **根因 2（启动 panic）**：`init_db` 失败后 `setup` 仍构造 `GatewayExecutor`，其通过 `state::<DbPool>()` 读取未 manage 的 pool 导致启动 panic。
- 🎯 **修复**：
  - 生成侧验证闸门：自重复比例 ≥8% 时 anti-repeat 重试；prompt 新增「结构纪律」段。
  - 前端单写者状态机：`idle → generating → delivered`，阻塞外部投递与幽灵恢复。
  - `GatewayExecutor::new` 显式传 pool，`setup` 仅在 pool 可用时初始化网关。
  - 全局代码格式化，修复 CI `fmt`/`prettier` 检查失败。
- ✅ **验证**：`cargo test --lib` 637 passed / 0 failed / 2 ignored；`npx vitest run` 166 passed / 3 skipped；`npx tsc --noEmit` 零错误；`cargo +nightly fmt -- --check` 通过；`npm run format:check` 零差异；`python3 scripts/architecture_guard.py` 通过。

### v0.26.14 — 修复 Genesis 第一章模型输出自重复与降低幕前诊断日志压力（2026-07-05）

- 🎯 **症状**：v0.26.13 日志显示 `append_ai_done` 只触发一次、`append_text_check.occurrences=1`，但用户仍看到第一章「开头段落与结尾段落相同」的内容重复。
- 🎯 **根因**：前端没有追加两次；LLM 生成的正文自身存在首尾段落重复（模型级循环/自重复）。
- 🎯 **修复**：新增 `trimSelfRepetition` 工具，段落级检测「后半段 == 前半段」或「末段 == 首段」，字符级使用 KMP 最长 border 检测长尾重复；在 `appendAiContent` 入口及 `smart_execute.finalContent` 写入编辑器/幽灵文本前统一清理。同时降低 `RichTextEditor` 渲染诊断日志频率（前 20 帧 + 幽灵状态变化 + 200ms IPC 节流），缓解长时间写作后页面卡顿/崩溃。
- ✅ **验证**：`cargo test --lib` 632 passed / 0 failed / 2 ignored；`npx vitest run` 151 passed / 3 skipped；`npx playwright test` 36 passed / 5 skipped；`npx tsc --noEmit` 零错误；`python3 scripts/architecture_guard.py` 通过。

### v0.26.13 — 修复 Genesis 第一章渲染层视觉重复（幽灵容器残留）（2026-07-05）

- 🎯 **症状**：v0.26.12 后日志显示 `append_ai_done` 只触发一次、`hasDuplicate: false`，但用户仍看到第一章「前一段分行、后一段挤成一大段」的虚假重复。
- 🎯 **根因**：数据层只写一次；`RichTextEditor` 的 `shouldShowGhostTree` 条件为 `!!(generatedText || isGenerating)`，当 `generatedText` 为空但 `isGenerating=true` 时会渲染空幽灵容器。该容器若残留旧内容或 React 复用 DOM 节点异常，就会导致「正文 + 幽灵文本」同框。
- 🎯 **修复**：`shouldShowGhostTree` 改为 `!!generatedText`；`FrontstageApp` Genesis 自动接受路径先 `setIsGenerating(false)` 再清空 `generatedText` / 追加正文；增强 `frontstage:rich_editor_diag` 诊断字段；E2E 回归测试新增 `ghost-paragraph` 隐藏断言。
- ✅ **验证**：`cargo test --lib` 632 passed / 0 failed / 2 ignored；`npx vitest run` 148 passed / 3 skipped；`npx playwright test --project=chromium` 35 passed / 5 skipped；`npx tsc --noEmit` 零错误；`python3 scripts/architecture_guard.py` 通过。

### v0.26.12 — 修复角色列表为空/未加载时的幕前崩溃与订阅状态空值（2026-07-05）

- 🎯 **症状**：打开已有故事或新写小说后，幕前界面偶尔白屏崩溃，ErrorBoundary 显示 `Cannot read properties of null (reading 'length')`；订阅状态接口返回异常时日志出现 TypeError。
- 🎯 **根因**：`RichTextEditor`「角色名点击」effect 在初始化时直接访问 `characters.length`，而 `useCharacters` 的 `data` 可能为 `null`（React Query 默认值仅对 `undefined` 生效）；`useSubscription` 未对 `getSubscriptionStatus()` 返回 `null` 做空值防护。
- 🎯 **修复**：`RichTextEditor` 角色点击 effect 增加 `!characters || characters.length === 0` 守卫；`useSubscription` 使用 optional chaining 读取 `status?.tier`、`status?.status` 并回退默认值；新增 Playwright E2E 回归测试 `e2e/genesis-duplicate.spec.ts` 覆盖「已有故事 + 新写末世小说」完整流程。
- ✅ **验证**：`cargo test --lib` 632 passed / 0 failed / 2 ignored；`npx vitest run` 148 passed / 3 skipped；`npx playwright test --project=chromium` 35 passed / 5 skipped；`npx tsc --noEmit` 零错误；`python3 scripts/architecture_guard.py` 通过。

### v0.26.11 — 修复 Genesis 第一章 store-editor 失步与崩溃隐患（2026-07-05）

- 🎯 **症状**：v0.26.10 后日志显示单次 `append_ai_done`，但用户仍看到第一章内容重复；写完后过一会儿页面可能崩溃。
- 🎯 **根因**：追加后 store 依赖 200ms onChange debounce 回写，当 `latestContentRef` 与编辑器 HTML 指纹相同时 `handleContentChange` 提前返回，store 长期为空，导致后续外部同步/章节切换出现视觉重复或状态漂移；`RichTextEditor.appendText` 空文档 setContent 未更新 `lastExternalContentRef`，content prop 到达后外部同步 effect 可能再次 setContent；开发模式下可能加载陈旧 `dist`。
- 🎯 **修复**：`appendAiContent` 追加后立即用 `editorRef.getHTML()` 同步 store 与 `latestContentRef`；`RichTextEditor.appendText` 空文档分支标记外部同步并更新 `lastExternalContentRef`；`RichTextEditorRef` 新增 `getHTML()`；确认 `tauri.conf.json` `devUrl` 指向 dev server。
- ✅ **验证**：`cargo test --lib` 632 passed / 0 failed / 2 ignored；`npx vitest run` 147 passed / 3 skipped；`npx tsc --noEmit` 零错误；`python3 scripts/architecture_guard.py` 通过。

### v0.26.9 — 根治 Genesis 第一章重复（DOM 竞态与追加去重）（2026-07-04）

- 🎯 **症状**：v0.26.8 后用户反馈第一章内容仍会重复显示，日志显示重复检测在 `appendAiContent` 与 `setGeneratedText` 路径上失效。
- 🎯 **根因**：所有重复检测与前缀去重都依赖 `editorRef.current.getText()`，而 TipTap DOM/Text 状态滞后于 React `content` prop。在 ChapterSwitch / pipeline-complete 刚加载正文后、`onChange` debounce 触发前，`getText()` 返回空/旧文本，导致已有正文被当成新内容追加或恢复为幽灵文本。
- 🎯 **修复**：`isTextAlreadyInEditor`、`handleRequestGeneration`、`handleSmartGeneration`、`appendAiContent` 统一改用 `latestContentRef.current` 作为内容基准；`appendAiContent` 追加后立即同步 `latestContentRef`；`RichTextEditor` 幽灵文本直接包含检测剥离 HTML 标签。
- ✅ **验证**：`cargo test --lib` 632 passed / 0 failed / 2 ignored；`npx vitest run` 146 passed / 3 skipped；`npx tsc --noEmit` 零错误。

### v0.26.8 — 彻底修复 Genesis 第一章重复（竞态路径覆盖）（2026-07-04）

- 🎯 **症状**：v0.26.7 后，在 pipeline-complete 先加载 DB 正文、smart_execute 后返回 final_content 的竞态下，新小说第一章仍会重复显示。
- 🎯 **根因**：`genesisAutoAcceptedRef` 仅在 ChapterSwitch 自动加载正文时设置，无法覆盖 pipeline-complete 先完成的路径；后续 smart_execute 把 `final_content` 恢复为幽灵文本，与编辑器正文叠加。
- 🎯 **修复**：新增 `isTextDuplicate` 归一化去重工具；提取 `isTextAlreadyInEditor` helper；`pipeline-complete` 加载正文后标记 Genesis 已自动接受；`handleRequestGeneration` / `handleSmartGeneration` 设置 `generatedText` 前检测编辑器是否已包含该内容，已包含则跳过。
- ✅ **验证**：`cargo test --lib` 632 passed / 0 failed / 2 ignored；`npx vitest run` 138 passed / 3 skipped；`npx tsc --noEmit` 零错误。

### v0.26.7 — 修复 React #185 无限循环与 Genesis 第一章重复（2026-07-04）

- 🎯 **症状**：新写小说后过一会儿页面崩溃（React #185 Maximum update depth exceeded）；新小说第一章内容重复显示。
- 🎯 **根因**：`pipeline-complete` effect 依赖未 memo 的 `selectChapter`，每次渲染重复触发；Genesis 异步装配期间 `loadStories` 自动选择新 story 并把 DB 正文加载进编辑器，与 `generatedText` 幽灵文本叠加。
- 🎯 **修复**：关键回调全部 `useCallback`/ref 稳定化；`pipeline-complete` effect 增加单次处理守卫并改用 ref 读状态；新增 `isGenesisSettingUpRef` 禁止装配期间自动选择 story。
- ✅ **验证**：`cargo test --lib` 632 passed / 0 failed / 2 ignored；`npx vitest run` 138 passed / 3 skipped；`npx tsc --noEmit` 零错误。

### v0.23.49 — 推理模型思考链导致 JSON 提取出空对象修复（2026-06-26）

- 🎯 **症状**：用推理模型（如 MN-Oblivion-26B-UNCENSORED）创世时报 `missing field 'title' at line 1 column 2`，LLM 实际成功返回 5191 字符，失败在 JSON 提取阶段。
- 🎯 **根因**：推理模型在正文前输出 `önh...` / `<thinking>...</thinking>` 思考链，思考链里含花括号（如 "用 {} 格式表示"），`extract_first_json_object` 把第一个 `{}` 当成 JSON 对象提取出空对象，serde 找不到必填 `title`。
- 🎯 **修复**：新增 `strip_reasoning_blocks` 剥离配对思考链块；`extract_first_json_object` 跳过空对象 `{}` 继续向后扫描。
- ✅ **验证**：`cargo test --lib` 571 passed / 0 failed / 2 ignored

### v0.23.48 — JSON 提取用括号匹配修复 trailing characters 解析失败（2026-06-25）

- 🎯 **根因**：LLM 返回故事概念 JSON 后附带额外说明文本（含 `}`），`extract_and_sanitize_json` 用 `rfind('}')` 找 JSON 结尾会误提取过多内容 → serde_json "trailing characters" 错误。
- 🎯 **修复**：新增 `extract_first_json_object` 用括号匹配（跟踪 `{`/`}` 深度 + 跳过字符串字面量）精确提取第一个完整 JSON 对象。
- ✅ **验证**：`cargo test --lib` 568 passed / 0 failed / 2 ignored

### v0.23.47 — 调用模型前实时连接探测（5s），跳过失效死模型（2026-06-25）

- 🎯 **根因**：模型列表里可能存在已失效但健康状态仍为 Healthy 的死模型（本地 llama.cpp/MLX 服务已停止但缓存未更新），直接调用浪费 30-300s 直到 LLM 超时。
- 🎯 **修复**：`GatewayExecutor::generate` 候选循环中，每个候选模型在实际 LLM 调用前先执行 5s 超时实时探测；探测失败/超时则标记 `HealthStatus::Unhealthy`，跳到下一候选。

### v0.23.46 — AI 状态提示使用模型名称（2026-06-25）

- 🎯 `generation-status` 和 `llm-generating-progress` 心跳事件状态文案追加模型名称（格式：`准备上下文... · gemma4-e2b (OpenAI) (15s)`）。

### v0.23.45 — IngestPipeline LLM 调用静默化，根治正文后活动卡死与页面崩溃（2026-06-25）

- 🎯 **根因（日志确认）**：创世正文返回后，IngestPipeline 并发发起多个"记忆-内容分析"LLM 调用，`context_label` 未匹配 `is_silent_background` 静默列表，进度事件覆盖前端主活动状态（"准备上下文"卡住）。本地模型无法处理并发请求返回 `INTERNAL_ERROR`，大量错误事件涌入导致前端页面崩溃空白。
- 🎯 **修复**：将 IngestPipeline 的三个 `context_label` 加入 `is_silent_background` 静默列表。
- ✅ **验证**：`cargo check` 零错误

### v0.23.44 — AI 状态提示使用模型名称（2026-06-25）

- 🎯 `generation-status` 和 `llm-generating-progress` 心跳事件状态文案追加模型名称（格式：`准备上下文... · gemma4-e2b (OpenAI) (15s)`）。

### v0.23.43 — 前端诊断日志 + log_frontend_event 命令（2026-06-25）

- 🎯 新增 `log_frontend_event` Tauri 命令，前端关键路径可写入 `creative_workflow.log`。

### v0.23.42 — 根治创世卡在"最终输出"：BGP-4 自死锁修复（2026-06-25）

- 🎯 **根因（日志确认）**：`execute_trishot` 在 Call 3 成功返回后用 `spawn_blocking().await` 同步等待 BGP-4 `should_trigger` DB 查询，与 BGP-1/BGP-3 后台任务竞争 `std::sync::Mutex` 导致自死锁，`execute_trichot` 永不返回。
- 🎯 **修复**：BGP-4 改为 `tokio::spawn`（fire-and-forget）。
- ✅ **验证**：`cargo test --lib` **563 passed / 0 failed / 2 ignored**

### v0.23.40 — 参照现有诊断机制添加 WorkflowLogger 日志点（2026-06-25）

- 🎯 Bug A/B 诊断日志点接入 WorkflowLogger（`genesis.chapter_switch.sent`、`trishot.call3.done`、`trishot.bgp4` 等）。

### v0.23.37 — Genesis 活动清理（2026-06-25）

- 🎯 Genesis 成功路径补发 `smart-execute-progress` completed/error；`smart-execute-progress` 处理器把 timeout/error 映射为 failed。

### v0.23.36 — 创世正文清洗 + 后台作业不阻塞输入（2026-06-25）

- 🎯 **创世正文质量优化**：TriShot Call 3 的 `final_prompt` 追加 `NOVEL_OUTPUT_DISCIPLINE` 输出纪律段（禁元评论/markdown/小节标题/幕结束批注）+ 新增 `sanitize_novel_output` 后处理兜底（逐行去 markdown 符号→截断尾部元评论→剥离前导过渡语→去整行小节标题/批注）。7 个单元测试覆盖各场景。
- 🎯 **后台作业不阻塞输入**：Genesis 后台阶段 `pipeline-progress` 事件打 `metadata: {background: true}` 标记，前端 `useBackendActivityListener` 检测到后跳过注册 running activity，不禁用输入框。状态文案仍由 `novel-bootstrap-progress` 监听器独立更新。
- ✅ **验证**：`cargo test --lib` **563 passed / 0 failed / 2 ignored**（新增 7 个 sanitize 测试，零回归）；`npx tsc --noEmit` 零错误

### v0.23.35 — 采摘 Step1 JSON 解析容错（2026-06-23）

- 🩹 **Ingest Step1 `missing field entity_type`**：`memory/ingest.rs` 6 个反序列化结构体补 `#[serde(default)]`，LLM 返回 JSON 缺失字段时不再解析失败。

### v0.23.34 — 修复 select_candidates 中 std::sync::Mutex 自死锁（根因彻底查明）（2026-06-23）

- 🎯 **v0.23.31-33 全链路 15 个诊断标记精确定位**：自死锁发生在 `select_candidates` 内部
- 🔧 **自死锁根因**：第125行 `let health = health_registry.lock().ok()` 获取 MutexGuard，变量存活到函数末尾。第188行 `is_model_available` 再次 `lock()` 同一 `std::sync::Mutex`（不可重入）→ 线程永远等待自己释放 → 600s 超时
- 🔧 **修复**：`health` 锁移入嵌套块作用域，块结束时 MutexGuard 自动释放。后续 `is_model_available` 可安全重新锁定
- 🔧 **Call 1 为何不受影响**：Call 1 走 `select_fastest_profile`，不调 `select_candidates`
- ✅ **验证**：`cargo test --lib` **556 passed / 0 failed / 2 ignored**

### v0.23.33 — 全链路 15 个精确定位诊断标记（2026-06-23）

- 🔍 从 `trishot.call3.start` 到 `llm.generate.start` 共 15 个 workflow_log 标记

### v0.23.30 — Genesis 全线阻塞点修复：genesis_default + select_candidates spawn_blocking + Chapter 保存 spawn_blocking（2026-06-23）

- 🏛️ **`GenerationMode::genesis_default()`**：显式化 Genesis 模式选择。Genesis 始终走 TriShot（需资产选择 + 快速出章），用户模式设置影响日常续写/改写
- 🔧 **`select_candidates` spawn_blocking**：`GatewayExecutor::generate` 中 `CapabilityStore::load_all()` 用 `spawn_blocking` 预加载，修复 Call 3 卡死
- 🔧 **Chapter 保存 spawn_blocking**：`FirstChapterGenerationStep` 中所有 `ChapterRepository` 操作移入 `spawn_blocking`
- 🔧 **Genesis 跳过 Call 2 精修器**：第 1 章 + 无已有内容时直接进 Call 3
- 🖥️ **前端显示 "[创世]"**：Genesis 期间底部栏显示创世状态而非"三击模式"
- ✅ **验证**：`cargo test --lib` **556 passed / 0 failed / 2 ignored**

### v0.23.28 — select_candidates spawn_blocking + v0.23.29 — Chapter 保存 spawn_blocking（2026-06-23）

- 🔧 **Call 3 不再卡在 gateway 路由**：`select_candidates` 中 `CapabilityStore::load_all()` 用 `spawn_blocking` 包裹
- 🔧 **第一章内容写入不再卡在 DB**：ChapterRepository 操作移入 `spawn_blocking`
- ✅ **验证**：`cargo test --lib` **556 passed / 0 failed / 2 ignored**

### v0.23.24 — setContent 内容比较 + v0.23.23 — RichTextEditor isExternalSyncRef（2026-06-23）

- 🔧 **从根源杜绝伪"保存中"**：`setContent` 内容未变化时不标记未保存
- 🔧 **从入口杜绝伪"保存中"**：编辑器外部 `setContent` 跳过 `onChange`
- ✅ **验证**：`npx tsc --noEmit` ✅ / `npx vitest run` ✅ 126 passed

### v0.23.22 — 诊断增强 + v0.23.25 — 信号竖条（2026-06-23）

- 🔍 `select_candidates` 慢查询标记（>100ms 输出工作流日志）
- 📊 模型状态指示器改为信号竖条组（3px 宽，4-16px 高，得分低→高排列）
- ✅ **验证**：`cargo test --lib` **556 passed / 0 failed / 2 ignored**

### v0.23.19 — 根治 600s 超时：record_llm_call DB 写入不再阻塞 tokio worker（2026-06-22）

- 🎯 **根治概念 LLM 秒回但 pipeline 阻塞 600s**：v0.23.18 行级工作流日志定位卡点——概念生成 LLM 1.1s 完成，但 `record_llm_call` 同步 DB INSERT 卡住 600s 永不返回
- 🔧 **Fix 1 生产连接池加 `connection_timeout(5s)`**：`init_db` 的 `Pool::builder()` 补 `.connection_timeout(Duration::from_secs(5))`，防止 `pool.get()` 无限阻塞
- 🔧 **Fix 2 `record_llm_call` 改为 fire-and-forget `spawn_blocking`**：DB 写入提交到阻塞线程池立即返回，永不阻塞生成主流程
- ✅ **验证**：`cargo test --lib` **556 passed / 0 failed / 2 ignored**；`cargo +nightly fmt --check` 通过；`npx tsc --noEmit` 零错误；`npm run format:check` 零差异

### v0.23.18 — 行级诊断：execute_generation Ok 分支 12+ 标记（2026-06-22）

- 🔍 **行级工作流日志**：`execute_generation` Ok 分支每步插入标记（`record_call.start` → `try_state` → `db_write` → `db_done` → `emit_completed.start` → `generate.return_ok`）
- 🧪 **5 个独立模块测试**：心跳 abort 不阻塞、阻塞 emit 由 5s 超时保护、TASK_START_TIMES Mutex 无死锁、pool.get 超时、record_llm_call 非阻塞
- ✅ **验证**：`cargo test --lib` **556 passed / 0 failed / 2 ignored**

### v0.23.17 — 心跳阻塞 + 连接池超时双保险（2026-06-22）

- 🔧 `heartbeat_handle.await` 用 `tokio::time::timeout(5s)` 包裹；测试连接池补 `connection_timeout(10s)`
- 🔍 `record_llm_call` 内部添加 `try_state` / `db_write` / `db_done` 诊断标记
- ✅ **验证**：`cargo test --lib` **556 passed / 0 failed / 2 ignored**

### v0.23.16 — Genesis 快速阶段卡死修复 + E2E 集成测试（2026-06-22）

- 🔧 `story_repo.create()` 改用 `tokio::task::spawn_blocking` 异步化，防止 DB 锁/连接池满阻塞 tokio worker
- 🧪 新增 `scripts/test_trishot_e2e.py` 端到端集成测试：Gemma4-e2b 真实 LLM **73.2s 完成，1852 中文字**
- ✅ **验证**：`cargo test --lib` **551 passed / 0 failed / 2 ignored**

### v0.23.15 — TriShot 管线 4 处缺陷修复（2026-06-22）

- 🔧 P0 预检失败时调 `AutoContractBuilder::auto_fill` 补齐角色；P1 消息改名 `novel_bootstrap_first_chapter_ready`；P2 Call 1/2 预算守卫用 `total_start`、Call 3 超时 30-120s + 空内容检查
- ✅ **验证**：`cargo test --lib` **551 passed / 0 failed / 2 ignored**

### v0.23.14 — 干净健康的模型池 + 统一身份 + 实时健康报告（2026-06-22）

- 🔧 模型池净化 L1-L4：启动归零清空 `llm_calls`、级联清理死模型、拒绝 disabled 设为活跃、健康报告数据源切换为实时探测快照
- 🔧 Genesis 两阶段：`quick_phase_steps()`（概念+第一章 TriShot）+ `background_steps()`（策略+世界观/大纲/角色）
- ✅ **验证**：`cargo test --lib` **551 passed / 0 failed / 2 ignored**

### v0.23.13 — 强制所有生成路径使用活跃模型（2026-06-22）

- 🎯 **彻底修复“当前模型是 A，实际调用 B”**：`LlmService::select_profile_for_request`、`GatewayExecutor::select_candidates`、`GatewayExecutor::select_fastest_profile` 全部优先返回/置顶用户当前设置的活跃模型
- 🧭 **Genesis 故事概念、TriShot Call 1、普通路由生成统一走活跃模型**：只要活跃模型健康（Healthy/Degraded），不再被 TTFB 阈值或三维打分绕开
- 🩹 **新增模型即时可用**：`create_model` 完成后立即刷新网关注册表并执行健康探测，探测通过即刻进入可用模型池
- ✅ **验证**：`cargo test --lib` **540 passed / 0 failed / 2 ignored**；`cargo +nightly fmt --check` 通过；`npx tsc --noEmit` 零错误；`npm run format:check` 零差异

### v0.23.12 — 彻底修复长超时：活跃模型优先 + 智能创作流程日志（2026-06-22）

- 🎯 **修复长超时根因**：模型网关现在强制把用户当前设置的活跃模型放到候选链首位，避免连接到历史/错误模型导致挂起
- 🧭 **`select_fastest_profile` 活跃模型兜底**：即使活跃模型没有算力档案，也优先使用它
- 📝 **新增 `WorkflowLogger`**：记录 TriShot Call 1/Call 3、LLM 调用起止、模型网关候选链与选择原因、错误等详细步骤
- 📋 **诊断卡片增强**：新增 `工作流日志路径` 与 `智能创作流程最近日志`，可直接查看后端执行轨迹
- ✅ **验证**：`cargo test --lib` **540 passed / 0 failed / 2 ignored**；`npx tsc --noEmit` 零错误；`npm run format:check` 零差异

### v0.23.11 — 诊断提示词过滤探测/静默调用（2026-06-22）

- 🛡️ **过滤探测/静默调用**：`LlmService::execute_generation` 只在非静默调用时更新诊断提示词
- 🐛 **修复诊断提示词被 probe 覆盖**：避免 `model_gateway_probe` 的 `Respond with exactly the word OK.` 覆盖用户真正关心的生成提示词
- ✅ **验证**：`cargo test --lib` **540 passed / 0 failed / 2 ignored**；`npx tsc --noEmit` 零错误；`npm run format:check` 零差异

### v0.23.10 — 模型网关优先使用当前活跃模型（2026-06-22）

- 🎯 **修复 AI 连到旧模型的问题**：`select_fastest_profile` 现在优先使用当前设置的活跃模型（只要健康且 TTFB 不比最快模型差太多）
- 🔗 **`select_candidates` 兜底活跃模型**：候选链中若不存在活跃模型，自动注入，保证用户设置的模型始终有机会被选中
- ✅ **验证**：`cargo test --lib` **540 passed / 0 failed / 2 ignored**；`npx tsc --noEmit` 零错误；`npm run format:check` 零差异

### v0.23.9 — 运行时创作资产能力清单 + TriShot 路由增强（2026-06-22）

- 📚 **运行时创作资产能力清单**：应用启动后自动生成并刷新全部系统资产（methodology、genre_profile、style_dna、skill、beat_card、story_engine、pressure_relationship、workflow 等）的紧凑目录
- 🎯 **TriShot Call 1 可见全局资产**：`PromptSynthesizer` 的 prompt 中新增【系统可用创作资产目录】，让最快模型在选资产时知道可调用的系统级资产
- 🔀 **Call 3 资产透传**：TriShot Call 3 通过 `generate_for_task_with_tags` 把 Call 1 选中的资产 ID/标签透传给 `ModelGateway`
- 🧭 **ModelGateway 识别更多资产标签**：`methodology`、`beat_card`、`story_engine`、`pressure_relationship`、`style_dna`、`skill` 等标签会触发 `HeavyCreation`，优先使用创作能力强的模型
- 🐛 **修复 TriShot request_id 错误**：不再把 `gen_response.model` 当作 `request_id`
- 🛡️ **Call 1 预算守卫**：剩余时间不够完成 Call 1 + Call 3 时直接回退本地 `bundle_prompt`，避免前端长时间无响应
- ✅ **验证**：`cargo test --lib` **540 passed / 0 failed / 2 ignored**；`npx tsc --noEmit` 零错误；`npm run format:check` 零差异

### v0.23.8 — AI 进度指示精细化 + 提示词诊断可靠性提升（2026-06-22）

- 🎯 **LLM 进度阶段具体化**：每个 LLM 调用都会显示连接模型 ID/提供商、组合提示词规模、等待模型回应、模型回应 token 数、解析结果，不再只显示“构思故事”
- 📊 **`LlmGeneratingProgress` 字段扩展**：新增 `model_id`、`provider`、`prompt_chars`、`prompt_tokens`、`response_tokens`
- 🛡️ **提示词诊断兜底机制**：新增 `diagnostics::DiagnosticStore` Tauri State 与 `get_last_llm_prompt` 命令，解决大提示词事件可能丢失的问题
- 🩹 **修复诊断卡片“未捕获提示词”**：即使 `llm-prompt-sent` 事件未送达，诊断时也会主动通过命令读取完整提示词
- ✅ **验证**：`cargo test --lib` **538 passed / 0 failed / 2 ignored**；`npx tsc --noEmit` 零错误；`npm run format:check` 零差异

### v0.23.7 — 诊断信息增强 + 超时文案去硬编码（2026-06-22）

- 🩹 **修复诊断版本号硬编码**：`__STORYFORGE_VERSION__` 改为从 `package.json` 动态读取，不再显示 `0.16.0`
- 🩹 **修复超时文案硬编码**：`handleRequestGeneration` / `handleSmartGeneration` 现在从 `settings` 读取 `frontend_timeout_secs` / `smart_execute_total_timeout_secs`，错误提示与诊断卡片均显示实际配置值
- 📋 **诊断卡片新增 AI 生成模式**：显示 `settings.generation_mode`（`auto` / `time_sliced` / `fast` / `full` / `tri_shot`）
- 🤖 **诊断卡片新增当前模型信息**：模型 ID / 名称 / 提供商 / 端点
- 📝 **诊断卡片新增最后发给模型的提示词全文**：后端通过 `llm-prompt-sent` 事件广播，前端实时捕获并展示（上限 12000 字符）
- ✅ **验证**：`cargo check` 零错误；`npx tsc --noEmit` 零错误；`npm run format:check` 零差异

### v0.23.6 — 修复 macOS 启动崩溃：VectorStore State 初始化顺序（2026-06-22）

- 🐛 **修复启动 panic**：解决 `state() called before manage() for Arc<dyn VectorStore>` 导致的 macOS 启动崩溃
- 🔧 **根因**：`init_task_system_and_automation` 在 `app.manage(vector_store)` 之前通过 `app_handle.state()` 获取向量存储
- 🔧 **方案**：将 `LanceVectorStore` 创建与 `app.manage(vector_store)` 提前到依赖组件之前，异步 `init()` 保留原地
- ✅ **验证**：`cargo check` 零错误；`cargo test --lib` **538 passed / 0 failed / 2 ignored**；`npx tsc --noEmit` 零错误；`npm run format:check` 通过；`python3 scripts/architecture_guard.py` 通过

### v0.23.5 — CI 格式化修复（2026-06-21）

- 🎨 **Rust nightly fmt**：修复 import 顺序、函数参数折行、单行化等格式化差异
- 🎨 **前端 Prettier**：修复 `GeneralSettings.tsx` 类型断言单行化差异
- 📋 **无业务逻辑变更**：仅代码风格修复，使 GitHub Actions `rust-check` / `frontend-check` 通过

### v0.23.4 — 智能层闭环落地（2026-06-21）

- 🧠 **LLM JSON mode 原生支持**：新增 `llm::adapter::ResponseFormat::JsonObject`，OpenAI/Ollama 适配器分别附加 `response_format` / `format`，模型网关可透传
- ✍️ **Review/Refine Pipeline 结构化输出**：调用 JSON mode 并解析 `{ refined_content, change_summary, refinement_notes }`
- 💰 **MemoryPack 预算语义强类型化**：`MemoryBudget::for_task_type` 接收 `MemoryTaskType { Write, Plan, Review }`
- 📚 **拆书存储统一**：删除 `reference_characters` / `reference_scenes`，人物/场景数据全部汇入 `narrative_*` 表；迁移 `V100__拆书存储统一_删除_reference_表.sql`
- ✅ **验证**：`cargo check` 零错误；`cargo test --lib` **538 passed / 0 failed / 2 ignored**；`npx tsc --noEmit` 零错误；`python3 scripts/architecture_guard.py` 通过

### v0.23.3 — 测试基线修复 + 工程化（2026-06-21）

- 🐛 **MigrationRunner 交错执行**：`run_with_legacy` 按版本将 SQL 文件 migration 与 inline Rust migration 交错执行，避免高版本 SQL 文件跳过低版本 inline migrations
- 🗂️ **SING migration 版本上调**：`V095__意图图_SING_数据层.sql` → `V099__...`，确保其跑在所有 inline migrations 之后
- 🗂️ **`narrative_*` 表补 status 列**：`narrative_characters` / `narrative_scenes` / `narrative_world_buildings` 加入 `status TEXT NOT NULL DEFAULT 'active'`，新增 inline Migration 98 为已存在表补列
- 🔄 **ElementSource/ElementStatus round-trip 修复**：`domain/narrative_elements.rs` 新增 `as_str()` / `from_str()`（snake_case 英文）；`db/repositories_narrative.rs` 存储与解析统一使用英文键
- ✅ **验证**：`cargo check` 零错误；`cargo test --lib` **538 passed / 0 failed / 2 ignored**（新增 3 个测试，零回归）；`npx tsc --noEmit` 零错误；`python3 scripts/architecture_guard.py` 通过

### v0.23.2 — 事件总线与状态同步治理（2026-06-21）

- 📡 **后端 `SyncEvent::ChapterCommitted`**：携带 `projection_status`，`SceneCommitService::apply_commit` 在 projections 完成后统一发射
- 🖥️ **前端 `content/isSaved` 迁移到 `frontstageStore`**：移除本地 `useState`，保留 `isSaved` + editor focus 双重保护
- 🧹 **清理遗留事件/hack**：删除所有 `backstage-data-refreshed` 废弃注释；`useWebViewRedrawFix` 改为 `FIXME` 标记
- ✅ **验证**：`cargo check` 零错误；`cargo test --lib` 487 passed / 48 failed（零新回归）；`npx tsc --noEmit` 零错误；`npx vitest run` 126 passed / 3 skipped

### v0.23.1 — 架构债务清偿：全局单例治理 + 模块依赖解耦（2026-06-21）

- 🗑️ **全局单例清零**：彻底移除 14 个全局 `static`/缓存，全部改为 Tauri State 注入或每次调用重新加载
- 🏗️ **domain 领域层扩展**：新增 `agent_context` / `agent_types` / `foreshadowing` / `search` / `write_time_bundle` / `asset_snapshot` / `continuity` / `adaptive` / `prompt_synthesis` / `agent_service` / `creative_engine` 等共享类型与端口
- 🔗 **模块循环依赖斩断**：`memory → agents`、`narrative → memory`、`narrative → creative_engine` 数据类型下沉到 `domain`；`agents ↔ creative_engine` 行为依赖通过 `CreativeEnginePort` / `AgentServicePort` 双向反转
- ✅ **验证**：`cargo check` 零错误；`cargo test --lib` 486 passed / 48 failed（零新回归）；`npx tsc --noEmit` 零错误；`python3 scripts/architecture_guard.py` 通过

### v0.23.0 — TriShot 三击生成管线：关键路径压缩至最多 3 次 LLM（2026-06-21）

- 🎯 **TriShot 三击管线**：新增 `GenerationMode::TriShot`（三击），Call 1 最快模型选资产+合成提示词 → Call 2(可选) 精修 → Call 3 Writer 生成。质检/改写/入库/洞察全部下沉后台静默执行
- ⚡ **快速模型选取**：`GatewayExecutor::select_fastest_profile()` 按算力档案 TTFB 升序选最快可用模型，`LlmService::generate_with_fastest()` 捷径
- 🧩 **prompt_synthesis 模块**：`AssetManifest` 把 ~17 段资产打包为紧凑清单（4000 字符预算）+ `PromptSynthesizer` JSON 结构输出 + `PromptRefiner` 可选精修（预算守卫跳过）
- 🏎️ **PlanExecutor 快速路径**：TriShot 跳过 SING/PlanGenerator，`PlanStep::long_running` 跳过 90s 步超时
- 🤖 **BGP-2 智能改写**：`auto_rewrite_executor.rs` 按严重度分流——HIGH 自动改写+可撤销，LOW 仅建议
- 📡 **SyncEvent 扩展**：`ContentAutoRevised`（toast 通知）+ `RevisionSuggested`（审阅面板）
- 🖥️ **前端配置**：设置页面新增「三击模式」下拉选项
- ✅ **验证**：`cargo check` 零错误；`cargo test --lib` 486 passed（新增 TriShot 19 测试全部通过，零回归）；`npx tsc --noEmit` 零错误

### v0.22.4 — 「异星球末世生存」智能创作流程优化 + 后台资产审计（2026-06-21）

- 🧩 **GenreResolver 题材解析**：精确/别名/子串/同义词/复合题材解析，解决自然语言题材词断链
- 🗺️ **意图图资产发现增强**：`AssetNode` tags + `discover_assets` 复合题材补充发现
- 🌉 **模型网关资产感知调度**：`asset_tags`/`discovered_asset_ids` 全链路透传，任务类别按标签校准
- ✍️ **TimeSliced 复合题材补强**：`secondary_genre_profile_strategy` 注入次要题材画像
- 📋 **后台资产全面审计**：新增 `docs/CREATIVE_ASSETS_AUDIT_v0.22.4.md`，梳理全部 22 类创作资产、智能创作流程注入点、12 项断链/断环问题与 10 条修复建议
- 🗺️ **项目流程图技术文档**：新增 `docs/PROJECT_PROCESS_FLOWCHARTS_v0.22.4.md`，覆盖创世、拆书、智能创作主路径、79+ 提示词、43 个网文题材模板、40+ 创意资产、Story System 全子系统流程图
- 🏗️ **架构审计报告**：新增 `docs/BROOKS_LINT_ARCHITECTURE_AUDIT_v0.22.4.md`，模块依赖图 + 6 大 decay risks 诊断，Health Score 18/100
- ✅ **验证**：新增 targeted tests 39 passed；`cargo check` 零错误；`npx tsc` 零错误

### v0.22.3 — 钥匙串彻底移除 + 模型健康报告自动刷新（2026-06-21）

- 🔐 **钥匙串彻底移除**：删除 keyring crate、secure_storage 模块、store_api_keys_securely 配置项
- 🧹 **移除 ~260 行钥匙串读写逻辑**：load/save 中全部钥匙串访问已清除
- 📊 **模型健康报告自动刷新**：前端每 30 秒自动刷新，后端改为 async
- ⚡ **冗余 load 消除**：execute_writer 2→1 次、FirstChapterGenerationStep 3→1 次
- ✅ **零回归**：cargo check 零错误，425 passed，tsc 零错误

- GenreProfile 推荐资产种子：7 个题材写入推荐风格/方法论/技能
- 策略选择硬约束：体裁画像有推荐时跳过 LLM 直接使用
- 算力档案默认值修正：capability_score 未测试时默认 0.0

### v0.22.1 — 5 条建设性意见（2026-06-21）

- StrategySelector 题材推荐映射：7 种题材→风格推荐
- StyleDNA 句长偏差检测：>30% 偏差记录建议
- Inspector 方法论动态 prompt：5 种方法论全覆盖
- GenreProfile 推荐字段：4 新列 + Migration 96
- 算力档案质量分权重：HeavyCreation→quality80%

### v0.22.0 — 提示词与后台资产深度结合（2026-06-21）

- Phase A：TimeSliced 路径全资产注入（StyleDNA六维+方法论+题材画像+策略）
- Phase B：Inspector 全资产注入（体裁画像+角色状态+冲突+四元组）
- Phase C：意图感知调度接线（agent_type→intent 自动推导）
- Phase D：算力档案消费闭环（TTFB/TPS 参与候选排序）
- Phase E：资产→生成参数规则映射（asset_params.rs）

### v0.21.0 — 提示词全量可配置化（2026-06-21）

- 79 个提示词全部前端可编辑（21 个分类）
- 假接入修复：15 个 key 改为 resolve_prompt（含 DB 覆盖）
- 旁路接线：40+ 个硬编码提示词全部接入 registry
- 前端 Monaco 编辑器 + 批量导入导出

---

## 🔧 编译状态

| 检查项                                    | 状态                                                |
| ----------------------------------------- | --------------------------------------------------- |
| `cargo check`                             | ✅ 零错误                                           |
| `cargo test --lib`                        | ✅ 974 passed / 0 failed / 2 ignored                |
| `cargo test --lib intention_graph`        | ✅ 21/21                                            |
| `cargo test --lib adaptive::asset_params` | ✅ 3/3                                              |
| `cargo test --lib genre_resolver`         | ✅ 5/5                                              |
| `cargo test --lib selector`               | ✅ 6/6                                              |
| `cargo test --lib write_time_bundle`      | ✅ 13/13                                            |
| `cargo test --lib dispatcher`             | ✅ 5/5                                              |
| 真实模型测试（Gemma4-e2b）                | ✅ 6/6                                              |
| `npx tsc --noEmit`                        | ✅ 零错误                                           |
| `npx vitest run`                          | ✅ 305 passed                           |
| `cargo +nightly fmt -- --check`           | ✅ 零差异                                           |
| `npm run format:check`                    | ✅ 零差异                                           |
| `python3 scripts/architecture_guard.py`   | ✅ 通过                                             |
| 后台资产审计                              | ✅ 完成，见 `docs/CREATIVE_ASSETS_AUDIT_v0.22.4.md` |
| 已知测试失败                              | ✅ 无（V092 基线问题已在 v0.23.3 清零）             |

---

## 📊 提示词覆盖统计

| 类别                         | 数量   | 状态            |
| ---------------------------- | ------ | --------------- |
| Writer/Inspector/Commentator | 5      | ✅ 全部可覆盖   |
| Planner/Analyzer             | 4      | ✅ 全部可覆盖   |
| Pipeline（审稿/修稿/后处理） | 4      | ✅ v0.22.0 新增 |
| Audit（质量审计）            | 1      | ✅ v0.22.0 新增 |
| Intent（意图解析）           | 1      | ✅ v0.22.0 新增 |
| Deconstruction（拆书）       | 5      | ✅ v0.22.0 新增 |
| Creation（创世流程）         | 14     | ✅ v0.22.0 新增 |
| Strategy（策略选择）         | 1      | ✅ v0.22.0 新增 |
| Methodology（方法论）        | 19     | ✅ 全部可覆盖   |
| Skill（技能）                | 5      | ✅ 全部可覆盖   |
| Memory/Knowledge/Probe       | 7      | ✅ 全部可覆盖   |
| Narrative（叙事）            | 2      | ✅ 全部可覆盖   |
| World/Character（世界/角色） | 6      | ✅ 全部可覆盖   |
| System/Other                 | 5      | ✅ 全部可覆盖   |
| **总计**                     | **79** | ✅              |
