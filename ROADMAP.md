# StoryMoss (草苔) 开发路线图

> 最后更新: 2026-12-10（**v0.99.41：日志巡检（服务端日志包列表为空）——训练逐章编审不再被 CoT 吃光额度 / 预调用探测超时不再误踢忙模型**：本机 12-09（v0.99.36 运行）约 1.05 万行，0 ERROR / 575 WARN（心跳 343、本地端点 keepalive 106、大提示词/网络为主，环境）。10 章训练（《阴脉先生》1449–1458→1459–1468）完整跑完，报告 `7bfb4bc7` 加权 0.627，编审 0 pass/10 revise/0 不可用。修复：①逐章编审 10/10 章在 3200 tokens 上被 reasoning 吃满（9.4k–14.4k 字符），适配器 ×4 到 12800 才出裁决——编审额度改为 12288（第三轮短采样 8192）；②预调用探测实际 30s 却写「5s」，且超时记 Unhealthy 把忙模型滤出候选池（Ds10 真机）——改为 Degraded、保留候选资格，文案统一 30s。Rust **2356/17**（+2），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier/architecture_guard 全绿。**未关闭**：安装后确认编审首轮不再 3200→12800、探测超时不再判 Unhealthy；v0.99.37–40 待安装回归；Qwen/Ds10/GitHub 网络属环境。
> 历史（2026-12-09 / **v0.99.40：日志巡检（服务端日志包列表为空）——主创未写稿不再中断整批 / action+结果回显与扁平参数动作可恢复**：本机 12-08（v0.99.36 运行）9,461 行，1 ERROR / 290 WARN（心跳 121、Qwen keepalive 128、大提示词/网络为主，环境）。唯一 ERROR 是《阴脉先生》训练批第 388 章「草稿区缺少」，后 6 章全丢：writer 原生 board_read 后输出 action+`<result>` 回显（解析失败），再思考 37,764 tokens 只 final 44 字符，黑板无稿；旧 `write_chapter` 非 aborted 分支直接报错。修复：①正常 final 无稿→散文直出兜底（批不中断）；②`extract_json_objects`+`parse_action_full` 第 4 层顺序恢复首个 action；③扁平 args 收编（12-03 白写案）。Rust **2354/17**（+4），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier/architecture_guard 全绿。**未关闭**：安装后确认三修复；大纲 20 字符不重试、聚合 brief 单对象重试、网络环境只记录。
> 历史（2026-12-08 / **v0.99.39：日志巡检（服务端无新包）——工具调用空正文不再误判失败 / `<result>` 包裹动作可恢复**：本机 12-07（v0.99.36 运行）10,370 行，0 ERROR / 513 WARN（心跳 283 条 + 本地端点不可达 116 条）。10 章训练完整跑完（987–996，报告 `889f6bc2`）加权 **0.755**（style 7.15/plot 7.87/voice 7.25/承接 8.92/reference_gap 7.3），编审 5 pass / 5 revise、0 不可用。修复：①26 条「content 为空但 reasoning_content」WARN 与 writer 23 次 `empty content` 假失败均为原生 tool_calls（gateway 零「返回空内容」）——解析层先取 tool_calls，不再告警/不从 reasoning 捞正文；`llm_calls` 只记「无正文且无工具调用」失败。②`<result>` 包裹/裸 `{` 前导的 action JSON 用平衡扫描兜底恢复，不再白丢一轮。Rust **2350/17**（+3），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier/architecture_guard 全绿。**未关闭**：安装后确认两项生效；本机仍 0.99.36，v0.99.37/38 待安装回归；CoT-only 成本只记录。
> 历史（2026-12-07 / **v0.99.38：构建稳定性——分章自动切换测试不再偶发超时**：v0.99.37 tag 构建 `frontend-check` 唯一失败为 `FrontstageApp.split-auto-switch.test.tsx`「分章命中当前章」waitFor 10s 超时（CI 高负载，10,349ms）；同提交 master 构建与 rust-check 三平台全绿，本机同文件 1.4–1.6s；v0.99.25/v0.99.30 tag 构建亦栽过同类时序。修复（纯测试）：asyncUtilTimeout 5s→15s、6 条用例 30s + retry 1（Vitest 4 options 第二参数）、显式 waitFor 5s/10s→15s。Rust **2347/17**（不变），tsc 0，Vitest **733/3**（不变），Playwright **144/5**，fmt/clippy/guard/prettier/architecture_guard 全绿。**未关闭**：v0.99.38 tag 构建确认 frontend-check 不再红；若 15s 仍不够，下一步 CI 层 retry 或降并行度。历史（**v0.99.37：日志巡检（服务端无新包，转读本机 12-06）——JSON 截断重试 / 学习分析器额度 / 生产探针状态变化证据**：本机 12-06（v0.99.36 运行）10,136 行，0 ERROR / 410 WARN（本地端点不可达与心跳为主）。真机验证 v0.99.36：stop 空正文重试触发并产出 5,074 字、场契约 1.00；取名 10/10；训练摘要 20 次 0 失败；探针钩子 10/10；第一人称 10/10；trace 0 running。12-06 训练报告 `74d9865e` 加权 0.74（style 6.9 / plot 7.8 / voice 7.2 / 承接 8.7 / reference_gap 7.5）。修复：①JSON mode 截断输出（content 非空、finish_reason=length）旧实现不重试，半截 JSON 交调用方导致编审解析失败/资产 salvage；新增 `should_retry_truncated_json`（仅可补全的截断 JSON，×4 封顶 32768 + low effort，一次）；②学习分析器 1500→4800（reasoning 3,227–3,420 字符吃满）；③`plot_state_delta` 复用叙事契约五轴证据词，修正第 82/84/85/87 章 4/10 误报。Rust **2347/17**（+3），tsc 0，Vitest **733/3**，Playwright **144/5**，fmt/clippy/guard/prettier/architecture_guard 全绿。**未关闭**：安装后确认三项生效；12-06 writer 21/34 空正文（CoT 烧满 32k）仍是最主要浪费，涉及创作 effort 质量权衡，本轮只记录；编审 JSON 解析失败完整 raw 未落库；本地端点不可达属环境。历史（**v0.99.36：日志巡检（服务端新增 v0.99.35 / v0.99.33 两个包）——生产探针钩子误报 / 取名与训练摘要额度**：12-05 全日 v0.99.35 运行 0 ERROR / 1,089 WARN，12-01 0 ERROR / 123 WARN（WARN 主体为心跳/大提示词/本地端点不可达）。真机验证 v0.99.34 第三人称修复生效（《从姑获鸟开始》「原文第三人称，续写保持第三人称（10 章核对）」）、v0.99.35 段摘要聚合生效（12-01 的 55 条逐段 → 12-05 汇总 6 条）。修复：①生产探针 `hook_ending` 对《阴脉先生》10 章全误报「章末无强钩」，抽出 `narrative_contract::verify::tail_has_hook`（问号 + 36 个未决压力词，补「回来」）与场末契约共用，命中 0/10 → 9/10；②`[chapter-title]` 单日 20 次 256-token 撞额度，取名预算 256→2048；③训练逐章摘要 1200 tokens 被 CoT 吃满，预算 1200→4800。Rust **2344/17**（+3），tsc 0，Vitest **733/3**，Playwright **144/5**，fmt/clippy/guard/prettier/architecture_guard 全绿；`gitnexus impact` `verify_contract`/`run_production_probes` LOW。**未关闭**：安装后确认三项生效；v0.99.35 stop-empty 重试在 12-04/12-05 窗口未触发，仍待复现；编审直连 JSON 每日 3–4 次解析失败仍靠第二次全量调用兜底（完整 raw 未落库，根因未确认，只记录）；本地端点不可达 / Qwen3.8 model_not_found 属环境。历史（**v0.99.35：日志巡检（本机 12-03/12-04，服务端无新包）——stop 空正文不再吞大纲 / 段摘要不再刷屏 / 章节摘要预算 400→1024**：两天 1 条 ERROR（训练沙盒后台写入与幕前保存的真实 `scene_conflict`）、3,492 条 WARN（约 2/3 本地端点不可达与心跳）。修复：①`finish_reason=stop` + 空正文 + reasoning>0 补一次重试并降 effort（第 16 章大纲 11,713 字符 CoT 后 stop、0 字符被跳过）；②`segment_summary` 部分回填逐段告警汇总为一条、分段质量债按段起始章去重；③`chapter_summary` 预算 400→1024（单日 103 次撞额度）。Rust **2341/17**（+3），tsc 0，Vitest **733/3**，Playwright **144/5**，fmt/clippy/guard/prettier/architecture_guard 全绿。**未关闭**：安装后确认三项生效；v0.99.34 第三人称训练复测待安装后执行。历史（**v0.99.34：续写训练叙述人称按原文判定——第三人称原著不再被整批改写成第一人称「我」**：《从姑获鸟开始》原著第 1 章为第三人称（李阎视角），12-03/12-04 四轮训练的第 11–20 章却全以「我」叙述；`StyleDNA` 早已判 `close_third`。根因是训练红线第 7/2 条、名册主角标识、前情提要、上一轮改进、编审语体基线与门禁 POV 核对共同写死第一人称。修复 `NarrationPov`（剥离对白后逐章投票）、POV-aware 红线/名册/样本/brief/报告/审稿 prompt、`pov_drift_issue` 硬门禁与生产红线；Rust **2338/17**（+6），tsc 0，Vitest **733/3**，Playwright **144/5**，fmt/clippy/guard/prettier/architecture_guard 全绿。**未关闭**：安装后重跑《从姑获鸟开始》10 章训练，确认第三人称红线/探针/门禁生效。历史（**v0.99.33：续写训练 random 策略对 MCP 源生效——每日 cron 不再固定重训第 1 章起**：服务端新到 2 个包（`f5da3cfe` v0.99.30、`30762ee4` v0.99.31，覆盖 11-29～12-02 23:42Z）；新增窗口 12-02 08:02Z–23:42Z 0 ERROR，WARN 全为本地端点 keepalive，唯一 ERROR 是 v0.99.31 已修的 same-scene 假冲突。对账 12-02 01:00–02:27Z 的 10 章训练（chapter 11–20）发现任务 `续写训练 · 阴脉先生`（cron `0 1 * * *`）`strategy=random`、`est_total_chapters=0`，但 MCP 源直接 `start_chapter.unwrap_or(1)` 完全忽略 strategy（只有文件源走 `pick_start`），源书 legado `total_chapter_num=1497`——每日 cron 实际固定训练第 1–20 章。修复：MCP 源先 `resolve_mcp_book_meta`（同一次 `get_book` 解析 book_url + total_chapter_num）→ `pick_start`（估计值/源总章数取上界，随机窗口不越界）；取不到总章数回退配置起点并 WARN；任务日志打印本轮起点与源总章数。Rust **2332/17**（+3），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**，fmt/clippy/guard/prettier/architecture_guard 全绿。**未关闭**：安装后观察 cron 训练起点落在 1–1476 随机窗口；v0.99.30/31/32 真机回归项仍待一次导入/训练/编辑活动；本地端点/GPU/GitHub 不可达属环境。历史（**v0.99.32：日志上传加固——直连优先 + 系统代理兜底**：本机 12-03 07:42:55 / 07:44:24 两次 `upload_log_report` 失败（50.5s / 82.0s，`error sending request for url https://storymoss.top/api/logs/upload`）；两个日志包已在本地打好、服务端 health 200、curl 直连上传 201（1.6s）、reqwest 系统代理 201/409（1.5s）——端点正常，问题在应用请求路径。根因：reqwest 默认 `auto_sys_proxy=true` 走 macOS 系统代理（xray 10808 → vmess 节点），节点瞬时故障时上传悬挂 50–82s；`ServerClient` 用裸 `Client::new()`，无 connect/总超时、无重试、无代理兜底。修复：新增 `direct_client`（`no_proxy()`）与系统代理客户端，二者 `connect_timeout=8s` / `timeout=60s`；上传按「直连 → 系统代理」尝试，仅传输层错误与 5xx 换路，409 幂等重复/401/其它 4xx 不重试；失败信息带 source chain 与前序路线原因。Rust **2329/17**（+4），tsc 0，Vitest **733/3**（Rust-only），Playwright **144/5**，fmt/clippy/guard/prettier/architecture_guard 全绿。**未关闭**：安装 v0.99.32 后确认日志页手动/自动上传成功；系统代理节点抖动属环境。历史（**v0.99.31：日志巡检（本机 12-01/12-02，服务端 3 个包均已处理）**：①`storymoss.2026-12-02` 07:21:08 `[Ingest Step1] Attempt 1/2: JSON parse error: missing field 'sentiment'`——190 章导入书的知识抽取（prompt 7,254 字符、输出 17,469 字符、单次 98s）因模型漏一个描述性字段被判整份 JSON 失败，两次 ~100s 调用白跑；`ContentAnalysis` 唯独 `sentiment` 没有 `serde(default)`。②同日 43 次「空正文撞额度」横跨 256–4096：`[chapter-title]` 与场契约核对用 256 tokens 且无 `response_format`，旧逻辑不算结构化 → 不给声明 Reasoning 的 deepseek-v4 发 `reasoning_effort`，服务端默认 high，CoT 先烧光 256（305–328 字符）→ 空正文 → ×4 重试才出结果。③07:21:13.402/408 同一 scene 两笔 `update_scene` 相隔 6ms：第一笔成功后第二笔仍带入口旧指纹 → `scene_conflict`，前端误报「另一窗口已更新」并停止保存。修复：`SentimentAnalysis` 默认 + `#[serde(default)]`；新增 `UTILITY_TOKEN_BUDGET=1024` 与 `structured_for_reasoning_effort`（≤1024 工具型调用按结构化给 low，创作长文不变）；`persistSceneContent` 在 `await prev` 后用仍跟踪本 scene 的最新基线，跨 scene 仍不发指纹。Rust **2325/17**（+2），tsc 0，Vitest **733/3**（+1），Playwright **144/5**，fmt/clippy/guard/prettier/architecture_guard 全绿，三个改动符号 impact 均 LOW。**未关闭**：安装后确认导入不再因缺 sentiment 重跑、标题/契约核对单次通过、快速编辑不再假冲突；v0.99.30 已于 12-02 07:53Z 安装（之后 763 行 0 ERROR/12 WARN 全为本地端点保活，暂无训练可验证段摘要/裁决收口）；v0.99.27–29 仍待安装回归；Qwen 端点/GPU OOM/GitHub 不可达属环境。
> 历史（v0.99.30：日志巡检——编辑裁决裸 JSON 不再熔断 / 导入书分层摘要不再刷屏。服务端新增 3 个包，均 v0.99.27 / macOS；去重后 ERROR 仅 2 条（cron 5 字段，v0.99.28 已修）。①`storymoss.2026-11-27` 06:40–06:42 与 06:44–06:45 两次 `EditorAuditor … missing field 'type'` 熔断，末轮 raw 是完整裁决 `{"verdict":"revise",…}`；`action_from_value` 只认 `name`/`content`，裸裁决被判格式错误，只能多两轮散文回退。②同一故事（约 190 章导入书）每次 commit 18–19 条 `[segment_summary] 第N段数据不足（0/10）` + 逐段质量债（每章 18–19 行）；全书仅第 186 章有逐章摘要。修复：终态裁决字段按 `Final` 收下；`has_any_chapter_summary` 短路为单条告警（提示数据维护「重算」回填）。Rust **2323/17**（+2），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿；`parse_action_full`/`refresh_summaries` LOW。**未关闭**：安装后确认裁决单轮收下、导入书不刷屏；v0.99.28/29 仍待安装验证；CoT-only/GPU OOM/端点不可达属环境。）历史（v0.99.29：日志巡检——保活探测超时被外层 guard 取消后不记失败，慢端点每 30s 重打且永不退避。本机 v0.99.27 `storymoss.2026-11-28`（973 行，0 ERROR / 53 WARN）12:20:58–12:32:28 `keepalive model-0a2ffdd2 超时 (30s)` 连续 24 次、间隔 30.000s；12:32:51 端点 22.5s 正常应答，说明只是慢。11-27 同签名 42 次（Qwen 21 连/994s）、11-25 8 次。根因：`tokio::time::timeout(30s, probe_model)` 外层与内层同为 30s 且更早起表，永远先取消 future，「失败 +1 / 刷新 last_checked_at」的 `apply_probe_result` 不执行 → `keepalive_due` 恒真、连续失败恒 0，永不退避。修复：新增 `HealthRegistry::record_probe_timeout`（连续失败 +1、`last_checked_at=now`、状态 Degraded、不写 `last_real_activity_at`），超时后按闲置 5 分钟重探，3 次后交给退避。Rust **2321/17**（+2），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿；`keepalive_due`/`run_keepalive_probe` LOW。**未关闭**：安装后确认超时不再 30s 连打；v0.99.28 cron/心跳/关系归一仍待安装验证；Qwen 端点/11234 GPU OOM 属环境。）历史（v0.99.28：日志巡检——cron 5 字段任务从不执行 + 心跳 0 秒刷屏 + 关系类型复合值降级。本机 v0.99.27 `storymoss.2026-11-27` 2 ERROR/960 WARN：①前端 5 字段 cron `0 9 * * *`/`0 1 * * *` 被 `cron` crate 拒绝，`续写训练 · 阴脉先生`（enabled=1）从未注册执行；②`[Heartbeat] fired: elapsed=0s` 431 条（WARN 45%）——tokio interval 首个 tick 立即完成；③Ingest Step2 31 次把 `Family/Partner`、`敌对/控制`、`同伙分账/推诿`、`同门师兄妹` 等可归一关系降级 RelatedTo。修复：解析前 5 字段补 0 秒；心跳先消费立即 tick；新增关系类型归一（英文枚举/复合后缀/中文关键词）并收紧 Step2 prompt。Rust **2319/17**（+5），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿；`parse_cron_schedule`/`de_relation_type_lenient` LOW。**未关闭**：安装后确认既有 cron 任务注册触发、0s 心跳归零、复合关系落枚举；Qwen keepalive/GPU OOM 属环境。历史（v0.99.27：修复任务心跳与 finish 的落库竞态——v0.99.26 tag 构建 macOS `rust-check` 唯一失败 `test_reporting_llm_heartbeats_and_finish`（0≠1）暴露真实时序：`heartbeat` 是 `spawn_blocking` fire-and-forget，`finish` 另起阻塞任务写完成状态，后到心跳被 `WHERE status IN ('running','waiting')` 静默丢弃、`turn_count` 少计。修复：`TaskReporter` 登记未落库心跳，`finish` 先 drain（每个上限 5s）再写完成状态，心跳仍不阻塞 LLM。Rust **2314/17**（+1），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿；`TaskReporter::finish`/`heartbeat` MEDIUM（各 5 调用方，签名不变）。**未关闭**：v0.99.27 tag 构建 macOS 转绿 + `latest.json`。历史（v0.99.26：日志巡检——保活探测闲置降频 + 探测提示词缓存。本机 v0.99.25 一天 33,819 行日志中约 29,000 行（86%）是健康探测（`prompt_len=33` 15,529 次、`response_len=2` 13,700 行、`[AppConfig] Loaded from SQLite` 3,324 行），真实生成仅 45 次；WARN 907 条中 685 条是 keepalive 失败。①`keepalive_due`：只保活 Healthy/Degraded，连续失败 ≥3 交给退避重试，闲置模型（2 分钟无真实生成）5 分钟一次、活跃模型 10s 一次；②`HealthRecord.last_real_activity_at` 仅真实调用写入；③`ProbePromptCache`（60s TTL）消除每次探测的 SQLite/AppConfig 读取。Rust **2313/17**（+5），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：安装后观察探测与 `AppConfig` 读取下降。历史（v0.99.25：日志巡检修复——健康探测 `probe_model` 失败以 `Ok(success=false)` 返回，调度器只判 `Err` 导致退避永不翻倍（三模型 24h 各重试 93–97 次、恒 30s）；改为按真实 success 判定并 30→…→3600s 退避。自动上传错误计数加行级时间过滤（append-only 工作流日志旧 ERROR 不再当新错误）；Step2 关系类型枚举外值降级 RelatedTo。Rust **2308/17**（+4），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：安装后退避递增/探测日志量/自动上传计数复测。历史（v0.99.24：训练报告通用规则提升层 + 生产回归探针——新增 `training_rules.rs`/V165，8 类通用规则按 key 累计；规则注入 writer/gate/auto_write，装配后 `[ProductionProbes]` 核对；旧报告幂等补齐。Rust **2304/17**（+5），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：真机训练→生产续写验收。历史（v0.99.23：续写训练能力全量复用——`agency/production_context.rs` 从故事大纲/CHAPTER 合同/卷纲/Blueprint 派生生产主线，从前文 scene 抽语体样本/基线并确定性构建 StoryBrief；genesis fastpath、单章/批量/导演续写、修订、章纲、GateRunner/后台 QC 全部接入，生产默认直连编审 JSON，genesis 自动绑定题材推荐风格 DNA。批量主线只有首章用「下一节点」，后续章用合同/卷纲 beat。Rust **2299/17**（+9），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：真机创世首章与普通续写复测。
> 历史（v0.99.22：v0.99.21 真机验证通过——10 章报告 `018e787e`（13:20–14:12）加权 **0.734**（历轮最高），style **7.01**/plot **7.67**/voice **7.11**/pacing **7.17**/hooks **7.28**，承接 8.9、`reference_gap` **7.07**（最初问题轮 2.9），编审 **6 pass/4 revise/0 unavailable**，质量门 3 通过/7 修订/0 降级，主线探针 9/10 ✓，10 章全部落库 2.7–3.8k。承接近乎无缝、145/150/151 主线节点与真实章几乎逐一对应、148「妖孽，看我法宝」与 151 碑线/152 身世落地。**仍未根治**：146 小梅诊室试探改村口跪求、149 玉碟敕神/宋辨经考据压成三件套、147 周成荤腔纯情化、148/152/153 偶发格言/预告腔；文风探针句长仍 9.6–14.0（原文 19.2）。测试 **2290/17**（文档验证版），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：146/149/147 下一轮训练验证；空稿重试已生效，CoT 仍偶发。
> 历史（v0.99.21：创作 effort 回滚 + 封顶空稿降 effort 重试 + 文风门禁建议化——v0.99.20 报告 `21b15629` 0.689/style6.75/voice6.5（上轮 0.7169/6.875/7.125），低 effort 让 10/10 编审可用但压低声口；144 editor style8 被确定性 style gate 强制修订后报告 style 6.5；空 content 仍因 writer 32768 封顶且重试条件 `<cap` 失效。本版创作 effort 回滚、封顶空稿重试并临时 low、style/AI 腔 issue 只在 editor 已判修订且 style<7 时并入。Rust **2290/17**（数量不变），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：v0.99.21 重跑 10 章训练，确认 voice/style 回升、空稿重试有效、editor pass 不被误改；148–150 主线钩/小梅身份落地。
> 历史（v0.99.20：推理模型创作调用默认 low，空 content 止血——v0.99.19 真机启动段 12:05–12:08 连续 5 次 agency_writer 空 content，prompt 37,899 tokens/completion 29,773–31,978/finish_reason=length；writer 32768 已是上限，×4 重放无效，144 草稿仅靠 tool_loop 已写 board draft（2691 字）救回。本版 default_reasoning_effort 对声明 Reasoning 的模型结构化与创作都默认 low（profile 显式优先，Qwren 不发参数）。Rust **2290/17**（数量不变，断言更新），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：v0.99.20 重跑 10 章训练，确认 writer 空 content 归零、144–153 产出与报告完整。
> 历史（v0.99.19：训练二次收敛——v0.99.18 报告 `29f3107d`（0.7169/style 6.875/voice 7.125/`reference_gap` 6.5/主线探针 9/10 ✓）显示 voice 回升但句长仍 11.3–13.0，149/150 纪年与玉碟、146 时间线硬伤；gate 2 通过/8 修订，144 因第一人称正文无「周成」判 POV 缺失、动作钩「把门关上」不被识别。本版 POV 接受第一人称、钩子证据词扩容；语体样本 1 口语+2 叙述（compact 1+1），句长阈值 0.75×、口语 0.65×、比喻 >3/千字。Rust **2290/17**（+1），tsc 0，Vitest **732/3**（数量不变），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：v0.99.19 重跑同一 10 章训练，确认句长收敛、gate 不再误判、149/150 纪年与玉碟落地；编审 2 章 unavailable 属本地模型环境。
> 历史（v0.99.18：训练「声音」修复——v0.99.17 真机报告 `5a3fb41e`（0.7175/`reference_gap` 6.5/主线探针 9/10 ✓/style 6.95/voice 6.85）证明叙述长句样本生效（144 句长无报警、145/147/148/149/150/152/153 11.6–14.2），但 editor 仍判冷硬 noir/铺陈明喻、市井碎嘴下降；145 立威丢失吐烟定身机制、148/151 关键台词与身体反应套语未被逐章 gate 抓住、146 夜总会写成吧台/门厅触发误判修订。本版 `MainlineBeat` 增 `key_turn`/`voice_cues`，地点匹配加场景同义词，`style_probe::ai_ism_issue` 单章判 AI 腔并接入 gate，语体样本全章节取最高 2 口语+1 叙述，红线每章 3 处碎嘴/比喻≤3，risk/emotion 证据词扩容。Rust **2289/17**（+4），tsc 0，Vitest **732/3**（数量不变），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：v0.99.18 重跑同一 10 章训练，确认 voice/style 回升、145 立威机制/148「看我法宝」落地、146 不再因地点名误判、151 类套语减少且不拖出 deadline。
> 历史（v0.99.17：训练文风硬核对——v0.99.16 真机 10 章报告 `7b878237` 主线已修复（`reference_gap` 2.9→6.67、主线探针 9/10 ✓、AI 腔未检出），但句长 9.5–13.3（原文 19.2）、口语词 1.1–1.4/千字（原文 3.3），149 章 editor 判 style 5。本版在原文语体样本中加入「叙述样本」（平均句长不低于基线、对白 <25%，首/中/尾章各一段），要求口语与叙述两类都模仿；新增 `severe_drift_issue`（句长 <0.65×基线 + 口语词 <0.6×基线，或对白低 20pt、比喻 >2.5×基线）与 coordinator `with_style_baseline`/gate `style_issue`，训练中即使 editor 放行也强制修订一次，修订直出带原文样本。Rust **2285/17**（+2），tsc 0，Vitest **732/3**（数量不变），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：v0.99.17 重跑同一 10 章训练，确认漂移收敛、冷硬章减少且不拖出 deadline；连续两轮观察。
> 历史（v0.99.16：日志巡检三处应用侧收口——日志包 `14356f2f`（v0.99.14）自身窗口 0 ERROR；①GPU 容量学习存服务端 token、闸门比 `chars/2`，中文差约 40%，11-24 连续 8 次 Qwren OOM，容量路由从未触发；改为按客户端估算折算并让 `prompt_tokens_est` 含 system prompt。②记忆探针把 `往桌上一/周老师/明天中午/穿灰夹克/一件事/两半灰/三道横/出一点/半根烟/指甲盖/摸出烟` 当新专名；补首字介词/动词/数词、时间词、称谓后缀与器物收尾过滤。③6 条 trace 重启后永久 running；`TraceStore::new` 启动清扫 30 分钟以上遗留 running。本版含上一轮未发版的 v0.99.15。Rust **2283/17**（本轮 +4），tsc 0，Vitest **732/3**，Playwright **144/5**，fmt/clippy/guard/prettier 全绿。**未关闭**：真机重跑 10 章训练验证容量跳过/探针/ trace 收尾。
> 历史（v0.99.15：续写训练原著主线投影 + 原文语体样本常驻——11-24 两轮 10 章训练（0.696/0.706）编审反复点名「原著主线被弃、144 章把福摩萨推明日、另起老曹—法林寺平行支线」「风格逐章冷硬 Noir、碎嘴自嘲稀释」。根因：资产重建的故事大纲「下一节点」只由上下文归纳（审问护士），writer 按硬大纲推迟原书主线；StyleDNA 六维指标替代不了原文语体，10 章批量每章只喂上一章生成稿，风格自我稀释；节拍卡仍用上一章 cast（杨晓雯），正确主线的章被规则复检打回。本版新增 `agency::mainline`（真实后续章逐章摘要→逐章主线任务/must_terms/落地探针，写进故事大纲并注入章纲/writer/gate，确定性缺失强制修订一次）、`agency::style_probe`（原文语体样本+量化基线每章常驻，文风漂移/AI 腔探针）、`SceneBeatCard::align_to_mainline`、训练红线下沉市井自嘲/反冷硬/AI 腔/赌注/单一强钩、批量 premise 去掉「第N章起」。真机 18:17 训练已确认 144/145 章按福摩萨—邵卫江主线落地，editor 直接写「主线事件全部实现」。Rust **2278/17**（+11），tsc 0，Vitest **732/3**（数量不变），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：完成 10 章报告，确认主线探针逐章 ✓、漂移/AI 腔下降、总分与 reference_gap 回升。
> 历史（v0.99.14：续写训练沙盒章号沿用原书——训练沙盒 `1122-1829` 上下文 scene 1–10 对应原书第 134–143 章，续写落库却是第 11/12 章，10 份报告 `generated_chapter` 全为 11；`seed_scenes` 用 `(i+1)` 丢弃源章号、续写起点固定 `context_n+1`，报告/总评按内部序号派生。本版 scene/chapter 序号改原书真实章号，新增 `sandbox_continuation_start`（续写首章取真实后续基准首章，143 章后起续写 → 第 144 章），指令/报告/总评章号统一。Rust **2267/17**（+2），tsc 0，Vitest **732/3**（数量不变），Playwright **144/5**（全量复跑）。**未关闭**：安装 v0.99.14 后重跑同一 10 章训练，确认新沙盒第 144 章起、报告 `generated_chapter=144`；旧沙盒不迁移。历史（v0.99.13：切章 CAS 基线与更新检查裁决——日志巡检 v0.99.10/macOS 包 `db37e769`：10 次保存冲突 10/10 发生在切章后 10–50ms 且对象都是上一章，根因是 CAS 基线只存裸正文、`await prev` 后才读共享 ref，切章已换成新章正文 → 上一章保存拿错指纹被后端正确拒绝、前端误报「另一窗口更新」并丢末次编辑；`check_update` 12 + `install_update` 3 次假失败：GitHub 源不可达、官网明确「无更新」仍整体报错。本版基线改 `SceneBaseline{sceneId, content}` + 入口同步捕获 + 跨 scene 不发指纹 + 在途保存不覆盖新章基线 + 视觉空稿不写库；更新检查有源成功即采用、另一源失败降 warning、全失败才报错。Rust **2265/17**（+2 净增），tsc 0，Vitest **732/3**（+4），Playwright **144/5**（全量复跑）。**未关闭**：安装后连续切章确认无 `scene_conflict`、末次编辑不丢；官网无更新时不再报错。历史（v0.99.12：续写训练真机复盘——11-22 的 10 章训练报告 `aa70a919` 总分 0.688 / 承接 9.1，但编审 6 章判修订却「0 章真正修订、7 章判修订未完成」；修复修订完成判定（必须拿到与首稿不同且 ≥300 字的新稿），训练批量改为「完整正文+问题」直出修订并复查 r2（round-2 跟随直连 JSON），LeadWriter 写作上限 2 稿避免单章 9 稿轮询，首稿 pass→修订 revise 时回退首稿；`cleanup_old_logs` 条件反转导致每次启动删掉当日 tracing（重启后日志窗口整段丢失）；主角按原文自称识别并把「我/主角/阴脉先生」合并到权威姓名（确定性 cast 兜底首项不再被误标为主角）；记忆探针长串优先并过滤称谓/器物碎片；红线补主角身份/配角互动/禁用比喻排比。Rust **2263/17**（+10），tsc 0，Vitest **728/3**（数量不变），Playwright **144/5**。**未关闭**：安装 v0.99.12 后重跑同一 10 章训练，确认主角标注、修订完成数、探针与 tracing 保留；直出修订成功率需连续两轮观察。历史（v0.99.11：模型调度止血——本机 11-22 实机对账：writer 只申请 8192 输出，推理模型 CoT 吃满后 `content` 为空（`finish_reason=length`），08:38–08:44 连续 8 次被判主创熔断；`LlmProfile.reasoning_effort` 从未发送；`candidate_count=1` 时一次空正文冷却唯一候选 10 分钟。本版：适配器解析 finish_reason/reasoning tokens，撞额度 ×4（封顶 32768）重试一次；创作角色输出上限 8192→32768；打通 reasoning_effort（JSON 默认 low、未声明 reasoning 的端点不发送）；全冷却恢复候选兜底；keepalive/pre-call 探测 5s/4 tokens → 30s/64 tokens、空正文告警 60s 节流。本机 mlx-serve 换 mixed-4-8bit/ctx 65536/os-reserve 8G/batching：15-token 200、12.6k prompt 6.9s、并发 2 总 3.56s vs 串行 4.45s、空闲内存 8.2→23.6 GB。Rust **2253/17**（+8），tsc 0，Vitest **728/3**（数量不变），Playwright **144/5**（全量 141 + 3 个视口用例并行抢 CPU 超时，空闲后该 spec 75/75 通过），fmt/clippy/guard/prettier 全绿。**未关闭**：安装后重跑 10 章训练确认 writer 空正文归零；`app_config.Qwren127` 仍写旧模型名与 11234（mlx-serve 不校验 model 字段，旧名仍可服务），方便时可改 mixed 名 + 直连 11235 并重启以绕过单并发代理；删重复 iQ 目录与 2-bit pack 按分析文档有条件执行。历史（v0.99.10：训练报告/标题落库/记忆探针收尾——11-21 本机两轮 10 章训练（第二轮总分 0.86 / 承接 9.9 / 编审 10/10），①报告「0 章质检降级（编辑审计未完成，已放行保产出）」矛盾文案改为仅在确有降级时追加；②第 12/13 章自动取名 DB_LOCKED：`apply_title` 的 Deferred 事务在 WAL 下先读后写升级为 `SQLITE_BUSY_SNAPSHOT`，该错误绕过 `busy_timeout`，改用 Immediate 先取写锁；③记忆探针按白名单子串排除长词碎片（宏达投/达投资）、重叠窗口只保留最长串（深蓝夹克）、过滤方位收尾与虚词窗口（条案上/像是有/缕青烟）。Rust **2245/17**（+1），tsc 0，Vitest **728/3**（数量不变），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装后重跑同一 10 章训练，确认并发落库时标题不再 DB_LOCKED、报告降级文案消失；空 content/tool_loop 熔断/大纲 0 字符仍属模型环境。历史（v0.99.9：训练报告与编审裁决健壮性——11-20 真机 10 章训练总分 0.70（承接 9.1、编审 10/10 可用），但仍有 2 章质检降级；日志显示模型返回合法 JSON 却被判解析失败，根因是 `EditorVerdict.suggestions` 只接受字符串，模型按 `blocking_issues` 同形返回 `[{issue,evidence,impact}]`。本版让 `suggestions` 接受字符串/对象/单值、`score` 接受数字字符串、`dimension_scores` 忽略 null/非数字；诊断维度 `reference_gap` 不再进入短板、跨章阈值句与下一轮空修正；记忆探针输出可读线索描述并过滤跨词边界垃圾专名。Rust **2244/17**（+6），tsc 0，Vitest **728/3**（数量不变），Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装后重跑同一 10 章训练，确认质检降级 → 0、下一轮改进不再出现空「原书差距」行。历史（v0.99.8：章节标题统一——历史库/训练沙盒并存 `第 134 章`/`第12章`/裸标题/中文数字；新增 `utils::chapter_title`，`parse_chapter_number` 支持中文数字与空格，训练源章标题从正文首行恢复，自动取名写「第二章 雨夜叩门」，幕前统一展示「第二章 铜钱与脚印」，V164 迁移归一旧库标题。Rust **2238/17**（+7），tsc 0，Vitest **728/3**（+3），Playwright **144/5**（全量复跑）。**未关闭**：安装重启确认迁移；重跑训练确认沙盒上下文「第一百三十四章 …」、生成章「第十一章 …」。历史（v0.99.7：续写训练 v0.99.6 真机复盘修复——10 章训练总分 0.683/承接 8.89/情节 7.0，但 0 通过/0 修订/9 章质检降级，10 章仅 1 行门禁记录；editor tool_loop 连续解析失败后散文回退也失败（Ds10/deepseek-v4 CoT-only、Qwren GPU OOM），第 17 章起 run deadline（2520s）熔断。本版训练质检直连 JSON（资产内嵌 + CoT 提取，成功跳过 tool_loop）、失败门禁统一落库、deadline 600s/章+600s（上限 4h）、`chapter_chars` 真实进度、资产世界观/角色确定性兜底、编审第三次短采样换路由。Rust **2231/17**（+6），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑）。**未关闭**：安装 v0.99.7 后重跑同一 10 章训练，确认审计 10/10 可用、门禁 10 行、后 4 章不撞 deadline、进度真实字数、资产非空、编审 unavailable=0。历史（v0.99.6：日志巡检——批量/续写训练 trace 终态收尾。v0.96.1 的 `RunTraceGuard::finish` 只覆盖创世/续写/单角色，`run_continue_batch_body` 启动 trace 后从未收尾；11-17 的 250 步、11-18 的 530 步训练 trace 在结束 1 天后仍为 running。批量路径改为按结果与取消标记写 completed/failed/cancelled，与 agency_runs 同源；+1 单测锁三态。Rust **2225/17**（+1），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装后在「运维 → Tracing」跑一次批量续写，确认新 trace 不再停在 running。历史（v0.99.5：日志巡检——数据洞察「用量统计」查询 `llm_calls.cost`（该列从未存在）导致每次加载报 `no such column: cost`，改为只聚合次数/token、金额字段恒 0，`'global'` 恢复跨故事汇总；「功能使用」调用的 `get_feature_usage_stats` 命令从未注册，补齐并注册（默认 30 天/限幅 1–365）。Rust **2224/17**（+4），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑），fmt/clippy/guard/prettier 全绿。**未关闭**：安装后打开数据洞察确认两个页签不再报错；`check_update` 平台/网络失败结合发布清单复核。历史（v0.99.4：官网 Release 保留策略 5→3——v0.99.2 三平台构建成功但 upload-to-website 在 macOS `.sig` 报 552 Disk full；retention=5 且服务器正好 5 版，pre-upload cleanup 无可清理；脚本默认 RELEASE_RETENTION_COUNT 5→3、Cleanup Releases keep 默认 5→3；Cleanup keep=3 释放空间，v0.99.2 上传重跑中。**未关闭**：官网 latest.json 最终版本与 macOS 更新包签名校验。历史（v0.99.3：训练 compact/blind/probes + brief 预览 + 模型 GPU 诊断——compact prompt（预算 6000/brief 2200/ledger 600/progress 900）、训练页盲测/紧凑勾选、资产逐章进度（35→40）+日志心跳、记忆探针（人物留存/线索未推进/地点跳切/疑似新专名）、V163 摘要缓存 30 天 TTL、`training_get_story_brief` 报告详情预览、`ModelHealthReport.prompt_limit_tokens` 模型页诊断。Rust **2220/17**（+5），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑）。**未关闭**：真机复测 compact Qwren OOM=0、blind A/B、资产逐章进度、brief 预览、模型页 GPU 上限。历史（v0.99.2：续写训练资产分阶段 + 网关容量路由 + 进度/评分口径收口——v0.99.1 真机 0.63/承接 7.2，但资产重建仍失败（deepseek CoT-only 23k completion、Qwren GPU OOM、Ds10 空），brief 2042 字首尾摘要/0 白名单/0 cast；改为逐章摘要（小 prompt 并发 3/V163 缓存）→ 聚合 brief；JSON mode 补全 reasoning 截断 JSON；GPU OOM 学习 `prompt_limit_tokens≈N*Y/X` 并按 prompt 跳过本地小模型；确定性事件摘要 + key_terms/cast 兜底；batch progress sink 每章写 progress/log/heartbeat；judge continuity 只对沙盒上一章 + reference_gap 分列；blind 反馈模式。Rust **2215/17**（+12），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑）。**未关闭**：真机重跑 10 章训练确认资产两阶段/缓存、brief 中段铺垫、Qwren 大 prompt OOM=0、进度逐章、承接/reference_gap 分列；blind A/B。历史（v0.99.1：续写训练长程记忆——11-17/11-18 两轮 10 章训练 0.24/0.40，承接 1.2/3.1；根因不是资产没生成，而是逐章梗概只被最近 3 章消费、outcomes 整体替换上下文、planner 只读 3 条梗概且承接锚点被 3200 字 directive 截掉；资产失败时 `ensure_story_outline` 用头 600+尾 1800 生成「单章回顾+下一拍规划」伪大纲。新增 `StoryBrief`（逐章事实/未结线索/人物态/设定白名单）+ V162 `story_briefs`，protected 全量注入 writer/planner/编审；`progress_lines_from_parts` 全量梗概；批次滚动账本；`with_assets_seeded(true)` 跳过伪大纲；通用大纲兜底改逐章摘要归纳。Rust **2203/17**（+12），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑）。**未关闭**：真机重跑 10 章训练确认承接/情节回升、10/10 章进入 prompt、无新体系名词。历史（v0.99.0：续写训练「跨章复制/原地踏步」根修——本机最新报告 0.40（承接 3.1）复核发现 scene 13/14、16/17、19/20 正文哈希相同；黑板 draft 11–20 本身连续，但落库 scene 是 draft12、13、14、14、16、17、17、19、20、20（draft11/15/18 未装配）。根因是 `handle_gate` 修订熔断后按任意 key 取黑板最新稿（并行批量里即下一章）；新增 `latest_draft_for_chapter`（严格按章号 + `item_type=chapter`），修订三层兜底第 2 层同步收敛；训练新增 5 条写作红线（设定/语体/推进/承接/设定白名单）、资产字段顺序前置 + 逐章梗概首尾兜底、跨章复制判不可用、质量门逐章单归类（含「判修订未完成」）、writer/修订一次成稿纪律、正文首行章名裁切。Rust **2191/17**（+10），tsc 0，Vitest **725/3**，Playwright **144/5**（全量复跑）。**未关闭**：安装 v0.99.0 后真机重跑 10 章训练，确认 scene 11–20=draft 11–20、相邻章不再重复、承接/情节分回升；风格与设定红线连续两轮观察。历史（v0.98.9：任务进度与执行日志展示不一致——任务列表 5s 轮询已把头部进度刷到 40%，`useTaskLogs` 却只在 `task-status-changed` 时失效，展开的日志面板停在展开时刻的「进度 5%」；新增 `useTaskProgressSync` 订阅 `task-progress`，每个事件同时失效任务列表与对应日志。Vitest **725/3**（+2），Playwright **144/5**（全量复跑），Rust 数量不变（前端-only）。**未关闭**：真机展开运行中训练任务确认日志与进度同步推进。历史（v0.98.8：日志自动上传提议链路根修——`maybe_propose_log_upload` 扫描目录缺 `logs/` 子目录、轮转文件名按 legacy `storymoss.log` 前缀匹配、tracing 按纯文本 ` ERROR ` 匹配（生产为 JSON `"level":"ERROR"`），三处叠加使错误计数恒 0、授权弹窗永不出现；新增 `log_scan_dir` 契约并兼容 legacy/开发格式。Rust **2181/17**（+1），Vitest **723/3**，Playwright **144/5**（全量复跑）。**未关闭**：真机确认启动弹窗与官网上传；仅开幕前窗口时提示可能延迟 24h。历史（v0.98.7：续写训练报告驱动修复——批量在途上一章承接（PriorChapterContext 进 writer/章纲）、编辑审计轮数/额度与内嵌直裁、报告区分质检降级、StyleDNA 注入续写 prompt、训练 ingest 隔离与幻觉名册过滤、编审 JSON mode+截断修复。Rust **2180/17**（+8），Vitest **723/3**，Playwright **144/5**（全量复跑）。**未关闭**：真机复跑 10 章训练确认连续承接/编审可用/分数回升。
>
> **历史版本文档**：以下为 v0.98.6 及更早版本的路线图记录。历史（v0.98.6：docs-guard 重跑比较修复——PREV 只选稳定 tag，排除 nightly，修复 nightly/stable 同 commit 时空 diff 误判；Apple 协议续签后重新发版。Rust **2172/17**（数量不变），Vitest **723/3**，Playwright **144/5**，Swift MCP 29/29。**未关闭**：确认 macOS 公证、官网上传、updater 校验成功。历史（v0.98.5：训练源章节缓存 + 栗子读书 MCP 读竞态服务端修复——V161 `continuation_training_chapter_cache` 按 server_id/book_ref/chapter_index 缓存源章节，命中跳过 MCP 调用；栗子读书 v0.14.26 accept 后清除 O_NONBLOCK，分离 header/body 不再 400「请求不完整」。Rust **2172/17**（+2），Vitest **723/3**，Playwright **144/5**，Swift MCP 29/29。**未关闭**：真机复跑训练确认次轮缓存全命中；缓存过期/清理入口待做。历史（v0.98.4：Legado 回环 HTTP「请求不完整」重试——本机续写训练取章报 400/-32600；Legado MCP reader 在 accept 后立即读请求，connect→write 延迟 ≥1ms 即判 body 未到达；`is_request_not_executed_error` 让回环 `tools/call` 安全重发一次，只读工具在客户端层保留退避重试，写工具不重发。Rust **2170/17**（+3），Vitest **723/3**，Playwright **144/5**。**未关闭**：真机复跑训练取章 20 章、编审与报告落库。历史（v0.98.3：训练风格 DNA / 资产重建的推理模型 JSON 容错——`utils/json.rs` 提供 CoT 末段 JSON 提取与截断括号补全；OpenAI 适配器仅 JSON mode 下从 reasoning_content 取最终 JSON；风格分析 4096→8192 两次尝试 + 部分字段 salvage；资产重建 JSON mode + 8192 + 空 bundle 拒绝；Rust **2167/17**（+14），Vitest **723/3**，Playwright **144/5**。**未关闭**：真机复测同书训练风格/资产重建与报告落库。历史（v0.98.2：agency run 级 token 硬熔断暂停——续写训练 10 章批量共用 300k 预算，gate 阶段累计 314,545 即报「预算耗尽」判死整批；`AgencyBudget::check()` 恒放行，记账/检查点保留；Rust **2153/17**（测试数不变），Vitest **723/3**，Playwright **144/5**。**未关闭**：真机复测 10 章训练完成与报告落库。历史（v0.98.1：本地书籍训练源取章起点修复——`file` 源 1-based 起始章转 0-based 切片（此前跳过指定章并错一位）；`file_slice_bounds` + 越界错误；Rust **2153/17**（+1），Vitest **723/3**，Playwright **144/5**。**未关闭**：真机复测本地/MCP 完整 10 章训练链路。历史（v0.98.0：续写训练多章化 + 编审 Agent 全面对比——默认 10 章上下文 + 10 章续写，逐章对照原书后 10 章六维裁决 + 跨章总评生成质量分析报告；上一轮低分维度自动加码本轮修正（承接/文风/钩子等），报告改进项注入下一轮；V160 报告表扩续写章数/真实基准章/逐章编审 JSON；训练页配置续写章数与逐章对比表。Rust **2152/17**，tsc 0，Vitest **723/3**，Playwright **144/5**。**未关闭**：真机复测完整 10 章训练；长批量续写配额稳定性。历史（v0.97.0：Gate 单一权威——V159 `editor_gate_records.run_id` + `apply_gate_records_to_run` 幂等回填 run.result（batch 逐章）；导航单一 registry——`views.ts` 六组 IA/label/icon/impact/fullHeight + `viewComponents.tsx` 穷举页面，App 删除 renderView switch。Rust **2145/17**，Vitest **723/3**，Playwright **144/5**。**未关闭**：真机复测 Gate verdict/导航全页；V159 存量库迁移。历史（v0.96.1：日志巡检修复——生成链路 trace 终态收尾、update_scene 错误语义化；Rust **2141/15**（+2）。**未关闭**：Tracing 面板真机复验。历史（v0.96.0：未尽状态机债务——租约续期/回收、agency waiting/stale、V158 状态触发器、正文 CAS、入口互锁、TrainingStage、auth 死模块、窗口/automation 显式状态、Falling 叙事阶段、布局单源。Rust **2139/17**，Vitest **720/3**，Playwright **144/5**。**未关闭**：Gate verdict 三副本、Sidebar/renderView 未完全单源；真机复测租约/CAS/入口互锁。）

> 最后更新: 2026-11-10（v0.95.0：隐式状态机治理——`lifecycle` 转移表/终态守卫/RAII CancelHub；任务/agency/聊天/审批收尾单一化；前端生成协议唯一解释器、活动 reducer、章节 epoch、幽灵/保存/切书恢复；拆书/Prompts/日志/导出/Tasks/Training/向导状态收敛；MCP 权限保守化、updater 多源、日志重复包、projection 前缀、运行集合 RAII、订阅过期门控、拆书终态重试。Rust **2130/17**，Vitest **719/3**，Playwright **144/5**。**未关闭**：真机复测取消/审批/训练/日志上传；租约续期与 DB CHECK、P2/P3 窗口/自动化/叙事阶段/视图单源。）

> 最后更新: 2026-11-10（v0.94.0：续写训练资产重建——训练先用上下文章重建世界观/故事大纲（含下一节点）/角色卡/角色关系/逐章梗概，再走既有 writer→gate/revision→assembly；资产分析只使用前文实际人名、未接地人名跳过；JSON 失败复用资产刷新 salvage；判官增加上一章结尾承接基准；报告记录「资产重建→编审→对比」三段流程。Rust **2107/17**（+6），Vitest **706/3**，Playwright **144/5** 基线不变。**未关闭**：升级后真机跑第 97 章训练验证资产重建/编审/承接评分；旧沙盒空稿正文恢复。）

> 最后更新: 2026-11-10（v0.93.16：续写训练连贯性——基准章不再泄漏进文风锚点（只用上下文章）；训练指令携带上一章结尾 900 字硬承接锚点（同场/同人/同时代，禁新主角/新委托）；上轮建议按承接区间过滤；资产缺失 writer 硬兜底拒绝话术；续写散文回退改用带前文的 continue prompt；判分前拒绝 `<p></p>`/短稿/拒绝话术；`update_scene` 视觉空 HTML 不再覆盖已有正文。Rust **2101/17**（+5），Vitest **706/3**，Playwright **144/5** 基线不变。**未关闭**：升级后真机重跑第 97 章训练；被空稿覆盖的两个沙盒正文恢复。）

> 最后更新: 2026-11-09（v0.93.15：续写训练稳定性——MCP 只读工具瞬时故障重试（ECONNRESET/超时，写工具不重发）；判官五维评分校验/重试/降级报告，修掉判官缺失评分却落库 0.00 的假报告；报告标清沙盒/真实章号对应；修「上一1轮」文案。Rust **2096/17**（+10），Vitest **706/3**，Playwright **144/5**。**未关闭**：真机重跑第 97 章训练验证取章与评分。）

> 最后更新: 2026-11-09（v0.93.14：任务进度/日志时间统一——进度、日志、心跳共用同一 now；UI 全量本地日期时间显示并清除诊断页 raw slice。Rust **2086/17**，Vitest **706/3**，Playwright **144/5**。**未关闭**：真机核对 Tasks 页时间链。）

> 最后更新: 2026-11-09（v0.93.13：CI AppImage 工具预热——Ubuntu tauri-build 前置重试下载 AppRun/linuxdeploy/插件脚本到 `~/.cache/tauri`，修 GitHub 504 连累 Linux 打包。Rust **2085/17**，Vitest **703/3**，Playwright **144/5**。**未关闭**：v0.93.8 错误 Release 清理待确认。）

> 最后更新: 2026-11-09（v0.93.12：续写训练失败根修 + 任务状态可见性——handle_gate 修订熔断保留首轮草稿继续装配、StyleDNA 小数/字符串平均句长宽容解析、训练页常驻状态横幅、全局任务 toast「查看任务」聚焦具体任务行。Rust **2085/17**，Vitest **703/3**，Playwright **144/5**。**未关闭**：安装升级后真机复测训练报告落库。）

> 最后更新: 2026-11-09（v0.93.11：CI protoc 下载 504 重试——两步安装补外层重试并验证二进制。Rust **2083/17**，Vitest **701/3**，Playwright **144/5**。**未关闭**：v0.93.8 错误 Release 清理待确认。）

> 最后更新: 2026-11-09（v0.93.10：发布门禁修复——docs-guard 校验 tag 与四处版本号一致，并阻塞 tauri-build / 官网上传 / 清单校验；修复「门禁红仍发布」与 v0.93.8 误传 0.93.7 产物。Rust **2083/17**，Vitest **701/3**，Playwright **144/5**。**未关闭**：v0.93.8 错误 Release 是否清理待确认。）

> 最后更新: 2026-11-09（v0.93.9：侧栏「任务」提升为一级菜单——创作之后新增任务组（全部任务/拆书/指导书提炼/续写训练）；指导书提炼独立入口且与页签高亮双向同步。Rust **2083/17**（无 Rust 改动），Vitest **701/3**，Playwright **144/5**。**未关闭**：真机复测六组布局与窄态手感。）

> 最后更新: 2026-11-09（v0.93.7：StyleDNA 宽容解析根修 + 训练任务行复用。Rust **2083/17**，Vitest **699/3**，Playwright **138/5**。**未关闭**：真机下一轮训练验证。）

> 最后更新: 2026-11-09（v0.93.5：续写评估落地——硬承接约束 + 风格锚点降级 + src-server 编译修复。Rust **2081/17**，Vitest **699/3**，Playwright **138/5**。**未关闭**：真机下一轮训练对比 overall 回升。）

> 最后更新: 2026-11-09（v0.93.4：agency 失败链 log::error 全覆盖、修订主创熔断三层兜底、网关闪断 LlmRequestFailed(Retry)、日志上传免登录+自动授权弹窗。Rust **2078/17**，Vitest **699/3**，Playwright **138/5**。**未关闭**：deploy-server 后真机复测。）

> 最后更新: 2026-11-09（v0.93.3：导出格式修复——export/content.rs 规范化 tiptap HTML 存量、EPUB 对齐幕前阅读样式、PDF 内嵌 Noto Serif SC 子集字体修中文乱码；幕后切书死端加固（flush 超时/失败降级/落地校验重试/懒加载兜底）。Rust **2074/17**，Vitest **699/3**，Playwright **138**。**未关闭**：真机复测 EPUB/PDF 导出与切书全路径。）

> 最后更新: 2026-11-08（v0.93.1：CI 分章用例 20s 超时加固；功能随 v0.93.0——MCP 自动连接与界面简化。Rust **2055/17**，Vitest **699/3**，Playwright **135/5**。**未关闭**：原生安装包真机复测自动连接与训练自动选工具。）
>
> 最后更新: 2026-11-08（v0.93.0：MCP 自动连接与界面简化——启动/打开页面自动 ensure enabled 保存服务器、MCP 页状态与完整工具目录、续写训练自动选服务器/工具/参数。）
>
> 最后更新: 2026-11-08（v0.92.0：学习与数据闭合——C1 instinct/C2 skill_execute/C3 写作策略、D1 节奏/D2 洞察/D3 追读债/D4 KG 重采；Rust +5 测试。**未关闭**：原生安装包真机复测。）
> 最后更新: 2026-11-08（v0.91.1：MCP 映射层 v1——协议/Legado 0.14.x 版本门、字段 alias（inputSchema/mimeType）、权限快照（Network/Write/Private）、回环原生 HTTP 修复 Legado 400 与工具列表 0；Rust **2047/16**，Vitest **696/3**，Playwright **134/5**。**未关闭**：CI 安装包真机复测 MCP 页与权限撤销错误。）
>
> 最后更新: 2026-11-08（v0.91.0：调度闭合——质量债进导演巡检、级联/编辑器/场景快捷动作接导演、Tasks 代理任务；Rust **2035/15**，Playwright **134/5**。**未关闭**：原生安装包真机复测。）
>
> 最后更新: 2026-11-08（v0.90.0：主工作流观测闭合——agency 角色 step 进生成链路、仪表盘代理运行+创世入口、角色用量卡；Playwright **130/5**，Vitest 696/3。**未关闭**：原生安装包真机复测。）
>
> 最后更新: 2026-11-08（v0.89.9：task_system/叙事/风格 DNA 三族 IPC 参数契约修复（真机 `get_task_logs missing required key taskId` 实证）；FALLBACK_VERSION 补正。Rust **2033/15**，前端基线全绿。**未关闭**：真机复验任务页日志/创建任务。）
>
> 最后更新: 2026-11-07（v0.89.0：日志压缩上传官网（两步显式授权、双 sha256 去重、服务端 3 天滚动保留）+ ZCode 每日下载分析修复自动化，Rust **2033/15**（+3）。**未关闭**：deploy-server 部署 + LOG_OPS_TOKEN secret；栗子读书真机接入实测；幕前路由误判率观察。）
>
> 历史（v0.86.0：导演主工作流三项修复——完整 ID/短 ID 解析、瞬时网络故障退避重试、导演 `target_end_chapter` 续写到目标章自动停（≤5 章/批，串行分批）；Rust **2021/15**（+8），E2E/Vitest 基线不变。**未关闭**：真机复测 60 章全流程与串行分批等待行为。）
>
> 最后更新: 2026-11-07（v0.85.2：修复中窄屏场景面板错位——`100% auto` 行契约、执行区自然高度、九场景五档几何/滚动/缩放验收；Playwright **127/5**，前端基线全绿。**未关闭**：CI 安装包原生缩放复测。）
>
> 最后更新: 2026-11-07（v0.85.1：双源自动更新——GitHub 优先、官网备用；清单/下载网络故障转移，同版本限制，验签后完成事件；Rust **2013/15**，前端与 E2E 基线全绿。**未关闭**：CI 产物的原生升级与平台安装/重启复测。）
>
> 最后更新: 2026-11-07（v0.85.0：幕后“暗夜编辑台”精修——全局高度/滚动、Panel 裁切、双导航、Dashboard、Settings、Scenes 与工作台响应式重建；Vitest **686/3**；Playwright **126/5**。**未关闭**：CI 全平台构建与安装包原生交互复测。）
>
> 最后更新: 2026-11-06（v0.84.2：V155 计划线程匹配扩展——收后 3 字专名 + 人称过滤；碎片窗口模拟命中 9→19。Rust **2010 / 15**；vitest **684 / 3**；playwright **97 / 5**。**未关闭**：仍有碎片未命中数值线程（保持无窗口）；卷号无法映射场景序号；安装包 UI 交互复测。）
>
> 最后更新: 2026-11-06（v0.84.1：弹窗壳收尾 + 伏笔计划窗口补齐——StyleDnaModal/ExportDialog 迁 Modal；卷号计划/12 条上限；V155 碎片线程继承。Rust **2010 / 15**；vitest **684 / 3**；playwright **97 / 5**。**未关闭**：126 条碎片仅少数命中数值线程（其余不伪造窗口）；卷号无法映射场景序号；安装包 UI 交互复测。）
>
> 最后更新: 2026-11-06（v0.84.0：Cinzel 字体自托管——400/600 TTF + @font-face；幕后字体零外部依赖。playwright **97 / 5**；vitest 679/3。**未关闭**：StyleDnaModal/ExportDialog 壳；安装包 UI 交互复测。）
>
> 最后更新: 2026-11-06（v0.83.9：Login 弹窗迁 Modal + 暗色化；邀请码 Input、OAuth 与法律声明保留。vitest **679 / 3**；playwright **97 / 5**。**未关闭**：StyleDnaModal/ExportDialog 壳；安装包 UI 交互复测。）
>
> 最后更新: 2026-11-06（v0.83.8：启动可靠性修复——移除 Google Fonts 阻塞，本地 LXGW + loading 挂 React 挂载；playwright **97 / 5**；vitest 679/3。**未关闭**：Cinzel 系统 serif 兜底；真机离线复测。）
>
> 最后更新: 2026-11-05（v0.83.7：设置控件组件化完成——13 面板标准控件全迁 Input/Select/Textarea；滑块/复选框/文件/代码 textarea 豁免。vitest **679 / 3**；playwright **97 / 5**。**未关闭**：StyleDnaModal/ExportDialog/Login 壳；安装包 UI 交互复测。）
>
> 最后更新: 2026-11-05（v0.83.6：GeneralSettings 9 控件迁 Input/Select/Textarea；滑块/开关豁免。vitest **679 / 3**；playwright **97 / 5**。**未关闭**：UnifiedModelManager 等剩余面板仍作用域样式。）
>
> 最后更新: 2026-11-05（v0.83.5：AgentConfig/RouteSimulator/PromptsPanel 控件迁共享组件；checkbox/代码 textarea 豁免。vitest **679 / 3**；playwright **97 / 5**。**未关闭**：GeneralSettings/UnifiedModelManager 等大面板仍作用域样式。）
>
> 最后更新: 2026-11-05（v0.83.4：模型编辑 13 控件迁 Input/Select/Textarea（设置逐字段样板）；复选框豁免。vitest **679 / 3**；playwright **97 / 5**。**未关闭**：其余 12 面板仍作用域样式。）
>
> 最后更新: 2026-11-05（v0.83.3：升级/角色编辑/模型编辑弹窗壳迁 Modal；字段与约束全部保留。vitest **679 / 3**；playwright **97 / 5**。**未关闭**：Settings Field 逐字段迁移；StyleDnaModal/ExportDialog/Login 壳不动。）
>
> 最后更新: 2026-11-05（v0.83.2：伏笔清单 blob 紧凑计划摘要——F1–F6 埋/收进 prompt；真机命中 3/8。Rust **2008 / 15 ignored**（+1）；前端基线不变。**未关闭**：跨卷计划无章号；最多 6 条。）
>
> 最后更新: 2026-11-05（v0.83.1：弹窗视口回归探针——3 个 Modal @800×600 boundingBox+内滚断言；playwright **97 / 5**（+3）；vitest 679/3。**未关闭**：Settings Field 逐字段迁移。）
>
> 最后更新: 2026-11-05（v0.83.0：剩余手写弹窗全迁 Modal——体裁/角色/世界观六处；约束与校验保留。vitest **679 / 3**；playwright **94 / 5**。**未关闭**：Settings Field 逐字段迁移；专用组件壳。）
>
> 最后更新: 2026-11-05（v0.82.9：Dashboard/Stories 弹窗迁统一 Modal——新建故事×2+风格样例；约束/校验保留。vitest **679 / 3**；playwright **94 / 5**。**未关闭**：Characters/WorldBuilding/GenresTab 自绘弹窗；Settings Field 逐字段迁移。）
>
> 最后更新: 2026-11-05（v0.82.8：真机探针——导演场景目标 target_scene=9（7.6s）；伏笔实际使用命中 3/7（5.9s）；V154 回填 1/127；v0.82.7 CI 全绿含三平台安装包。Rust **2007 / 15 ignored**。**未关闭**：126 条伏笔碎片无窗口；安装包交互复测。）
>
> 最后更新: 2026-11-05（v0.82.7：补交遗漏新增文件——ui 组件/单测/V154 迁移入库；仓库完整性修复。本地全绿。**未关闭**：确认 CI 转绿。）
>
> 最后更新: 2026-11-04（v0.82.6：V154 伏笔计划文本回填结构化窗口——阿拉伯/中文/多条取最早/幂等。Rust **2007 / 13**（+1）；前端基线不变。**未关闭**：仅启动跑一次；真机复测。）
>
> 最后更新: 2026-11-04（v0.82.5：伏笔文本计划解析补齐——中文数字+多条计划优先逾期。Rust **2006 / 13**（+1）；前端基线不变。**未关闭**：跨行拆字不解析；真机复测。）
>
> 最后更新: 2026-11-04（v0.82.4：伏笔文本回收计划「收：第N章」进窗口提示——逾期/临期/远期分档；仅阿拉伯数字。Rust **2005 / 13**（+1）；前端基线不变。**未关闭**：中文数字不解析；真机复测。）
>
> 最后更新: 2026-11-04（v0.82.3：导演场景调度可用化——快照 scenes 最近 24 场 + prompt Scenes 区块 + 审批卡目标显示。Rust **2004 / 13**（+1）；vitest **679 / 3**；playwright **94 / 5**。**未关闭**：真机复测；快照只取最近 24 场。）
>
> 最后更新: 2026-11-04（v0.82.2：导演 target_scene 场景级修订——场景序号、scene override、gate 只更新目标 scene。Rust **2003 / 13**（+1）；前端基线不变。**未关闭**：导演快照无场景编号；真机复测。）
>
> 最后更新: 2026-11-04（v0.82.1：续写主路径伏笔限额修正——WriteTimeBundle 3/1→8/2。Rust **2002 / 13**；前端不变。）
>
> 最后更新: 2026-11-04（v0.82.0：伏笔进入续写热路径——排序/去重/配额8/预算前置/硬指令；本机 127 条未回收实证。Rust **2002 / 13**（+3）；前端基线不变。**未关闭**：结构化回收窗口样本全空；真机复测。）
>
> 最后更新: 2026-11-04（v0.81.6：设置控件作用域统一+页面级错误边界——13 面板原生控件一次覆盖并豁免 range/checkbox；每视图 ErrorBoundary。vitest **679 / 3**；playwright **94 / 5**。**未关闭**：自定义向导弹窗。）
>
> 最后更新: 2026-11-04（v0.81.5：弹窗限高内滚补齐+圆角契约——8 处手写弹窗 85dvh 内滚；Card 圆角 xl、幕后 rounded-2xl 清零。vitest **679 / 3**；playwright **94 / 5**。**未关闭**：Settings Field/Input 逐面板迁移。）
>
> 最后更新: 2026-11-04（v0.81.4：P3 确认体系收口+UserMenu暗色化+Settings文案删除+Agency页头——confirmDialog 全局入口+20 处迁移；探针 23 视图 46 用例。vitest **679 / 3**（+2）；playwright **94 / 5**（+14）。**未关闭**：设置面板 Field/Input 逐面板迁移。）
>
> 最后更新: 2026-11-04（v0.81.3：P2 数据诊断页模板化+文案删除——10 页 PageHeader；Logs/Tracing 高度魔法数清除；hex 令牌化；探针 21 页 42 用例。vitest **677 / 3**；playwright **80 / 5**（+20）。**未关闭**：P3 设置+工作台+confirm 迁移。）
>
> 最后更新: 2026-11-04（v0.81.2：核心六页模板改造+文案删除+视口验收探针——PageHeader×4、Scenes 800px 溢出修复、EmptyState×7、Dashboard token/圆角修复、12 用例双档视口探针。vitest **677 / 3**；playwright **60 / 5**（+12）。**未关闭**：P2 数据诊断页、P3 设置+工作台。）
>
> 最后更新: 2026-11-04（v0.81.1：侧边导航重组+双壳视觉统一——创作5/资产7/运维5/分析5/系统1，23 条目 label 零改动；Sidebar/NavRail 统一左侧金条 active；Sidebar 令牌化。vitest **677 / 3**（+1）；playwright **48 / 5**；tsc/prettier 全绿。**未关闭**：P1-2 核心页模板改造与文案删除。）
>
> 最后更新: 2026-11-04（v0.81.0：幕后 UI 重设计 P0 基建——设计文档 `docs/plans/2026-11-04-backstage-ui-redesign-design.md` 批准；新增 Modal/ConfirmDialog/PageHeader/Field/controls/Table/EmptyState/Skeleton/layers 共享组件；Button 收敛 4 规范变体+兼容别名、修复未定义 token；Toaster 令牌化；z-index 五档契约。vitest **676 / 3**（+19）；playwright **48 / 5**；tsc/prettier 全绿。**未关闭**：P1 导航重组+双壳视觉统一+核心页模板；P2/P3 待做。）
>
> 最后更新: 2026-11-03（v0.80.8：幕后窗口关闭后重开白屏——`backstage` CloseRequested 补 `api.prevent_close()` 后再 `hide()`，保留同一 WebView 不再销毁；`show_backstage` 缺失窗口重建改用 tauri.conf.json 的 backstage 配置 `from_config`，与启动路径一致并记录 warn。Rust **1999 / 13**；cargo check / nightly fmt 全绿；前端未改动（vitest 657 / 3、playwright 48 / 5）。**未关闭**：原生窗口关闭/重开需安装包真机复测。）
>
> 最后更新: 2026-11-03（v0.80.7：章节名可改——章节下拉每行新增铅笔，任意章节就地改名且不切换当前章；编辑器大标题旁新增铅笔（双击保留）；`displayChapterTitle` 只让阿拉伯数字占位标题跟随章号，手写「第一章」「第八章」原样显示。Rust 未改动 **1999 / 13**；vitest **657 / 3**（+4）；playwright **48 / 5**（+1）；tsc/prettier/guard 全绿。**未关闭**：自动取名/自动分章仍将中文数字标题视为占位；真机安装包需重启后复测。）
>
> 最后更新: 2026-11-03（v0.80.6：导演修订既有章——`DirectorActionSpec.target_chapter` 仅 lead_writer 可用且 ≥1；调度器校验目标章存在后跳过新章号分配，`run_revise_chapter_with_cancel` 以目标章正文为修订基底，GateRunner/handle_gate 后更新原 scene，不创建新章、不推进 beat。Rust **1999 / 13**；vitest **653 / 3**；playwright **47 / 5**。**未关闭**：target_chapter 仅章级；修订后不重新 ingest KG；真机复测需重启安装包；人类 A/B、设置页灰度、真机样章。）
>
> 最后更新: 2026-11-03（v0.80.5：导演派发 LeadWriter 自动续写并装配——`directed_chapter` 派发语义、write lane 上限、`story_chapter_sequences` 原子章号、`run_continue_batch_with_cancel`（count=1）走 GateRunner/handle_gate/装配；导演指令经 `write_chapter` directive 注入 writer prompt，不覆盖世界观/章大纲/情感契约。Rust **1998 / 13**；vitest **653 / 3**；playwright **47 / 5**。**未关闭**：导演派发尚无显式目标章参数，lead_writer 派发按「下一章」处理（v0.80.6 已闭环）；真机复测需重启安装包；人类 A/B、设置页灰度、真机样章。）
>
> 最后更新: 2026-11-02（v0.80.4：按本机多代理日志修复——LeadWriter/Writer 熔断从黑板取回草稿并标 completed；调度器只在 cancel 令牌命中时标 cancelled，MaxTurns/Deadline/ParseFailures 落 failed 并带熔断主因；`gateway_content_is_empty` 认可空 content + tool_calls；ingest `Companion`/浮点整数宽容解析。Rust **1996 / 13**；vitest **653 / 3**；playwright **47 / 5**。**未关闭**：导演派发的 LeadWriter 仍只写黑板草稿，未自动装配进故事正文（v0.80.5 已闭环）；真机复测需重启安装包；人类 A/B、设置页灰度、真机样章。）
>
> 最后更新: 2026-11-02（v0.80.3：批量续写接入 LLM 章契约（确定性兜底）——chapter_contract 提示词；`generate_chapter_contract_llm` 生成 JSON 并覆盖确定性章契约，失败/通用/空字段回退；仅批量 `write_chapter` 调用，生产默认开启、测试默认关闭，`STORYMOSS_LLM_CHAPTER_CONTRACT` 可强制开关。Rust **1991 / 13**；vitest **653 / 3**；playwright **47 / 5**。**未关闭**：人类 A/B、设置页灰度、真机样章、LLM 契约质量复测。）
>
> 最后更新: 2026-11-02（v0.80.2：复合姓解析 + 姓名候选池 + 作者编辑称呼规则——账本按复姓表切分；`suggest_candidates` 按语义域生成候选；新增 `get_character_name`/`update_character_name` IPC；`CharacterEditModal` 可编辑字/号/小名/绰号/公开/私下/敌对称呼/取名故事并写回 AddressRule。Rust **1991 / 13**；vitest **653 / 3**；playwright **47 / 5**。**未关闭**：LLM 章契约、称呼 UI 仅一条规则、候选池小样本、人类 A/B。）
>
> 最后更新: 2026-11-02（v0.80.1：SceneOutcome 结构化落库 + 姓名账本/称呼块——V152 `scene_outcomes`（结果/状态变化/未决问题）+ 仓库；Append/NextChapter/批量装配后写回，进度块优先读最近 3 章结果；V153 `character_names` + 仓库，角色创建同事务落账、旧故事按需回填；`render_parts` 注入【本场称呼】。Rust **1988 / 13**；vitest **653 / 3**；playwright **47 / 5**。**未关闭**：LLM 章契约、称呼规则仍默认全名、候选池/作者编辑 UI、人类 A/B。）
>
> 最后更新: 2026-11-02（v0.80.0：章契约 + 1–3 场投影 + legacy 资产接线 + 回滚开关 + 多故事切换 E2E——`ChapterContract` 从节拍卡 + 章纲切 1–3 场；批量 writer 注入章契约 + 场简报；`render_continue_assets` 消费 methodology/narrative_quartet；`STORYMOSS_NARRATIVE_CONTRACT`/`STORYMOSS_NAMING` 回滚开关；新增多故事切换 E2E。Rust **1984 / 13**；vitest **653 / 3**；playwright **47 / 5**。**未关闭**：LLM 章契约、完整 NameLedger/称呼图、SceneOutcome 落库、人类 A/B。）
>
> 最后更新: 2026-11-02（v0.79.0：叙事契约 P0 + 多作品切换 + 姓名校验——新增 `narrative_contract`（SceneContract/StateDelta/EmotionChain/编译/场简报/核对）；单拍/批量 writer 注入场契约，gate 接契约并对具名阻力缺席/正文过短/契约无效硬拦截；情感最小链默认启用；后端 active story 持久化 + 幕前 StorySwitchController（删除生成中拒绝切换守卫、旧故事事件隔离）；`naming` 校验重名/同用字/同姓/长度塌缩/陈词组合。Rust **1981 / 13**；vitest **653 / 3**；playwright **46 / 5**。**未关闭**：章契约 LLM 生成、完整 NameLedger/称呼图、legacy 资产映射、人类 A/B。）
>
> 最后更新: 2026-11-01（v0.78.0：图片语料接入视觉模型——OpenAI 兼容适配器 `generate_with_images`，语料提炼/转资产优先视觉（deepseek-v4.1-flash），失败回退摘要+标签。Rust **1953 passed / 13 ignored**；vitest 647 / 3；playwright 45 / 5。**未关闭**：视觉仅 OpenAI 兼容 provider。）
>
> 最后更新: 2026-11-01（v0.77.1：资产引导租约 + 图片语料可用化——`ensure_assets` 加 `write:assets` 租约防重复生成；图片导入读取尺寸并生成摘要，提炼/转资产/固定上下文使用结构化图片信息。Rust **1952 passed / 12 ignored**；vitest 647 / 3；playwright 45 / 5。**未关闭**：未接视觉模型/OCR。）
>
> 最后更新: 2026-11-01（v0.77.0：多 write 并行 + 固定语料 + 真机端到端——V151 放开 write lane 多活跃（上限 3），`story_chapter_sequences` 原子分配章号区间；Append 场景租约；beat/资产历史 `BEGIN IMMEDIATE`；固定语料只读注入单拍/批量 writer prompt；新增真机导演规划与语料提炼探针并实跑通过。Rust **1950 passed / 12 ignored**；vitest 647 / 3；playwright 45 / 5。**未关闭**：并行 write 的 ensure_assets 仍可能重复生成资产；固定语料仅文本摘要；探针样本单一。）
>
> 最后更新: 2026-11-01（v0.76.0：批量续写接情感回路——`ChapterEmotionPlan` 按章纲关键事件生成 1–3 幕；`write_chapter` 返回 `BatchChapterArtifacts` 并注入【本章情感回路（批量续写）】；GateRunner/evaluate_gate/run_rule_grader 使用同一计划，revision 保留情感弧；装配后 `persist_chapter_plan` 写 N 行 `scene_emotion_beats`/状态/张力/探针；`last_written_plan` 把上一章末幕 `to` 作为下一章起点。Rust **1946 passed / 10 ignored**（+11）；vitest 647 / 3；playwright 45 / 5。**未关闭**：人类 A/B 与真实模型端到端批量情感目标达成率待复测。）
>
> 最后更新: 2026-10-31（v0.75.0：情感回路（Story Emotion Circuit）落地 P0–P3——新增 `emotion_circuit` 领域模块与 V150 七张表；12 维情绪向量/OCC 评估/8 类载体/压力场选拍/调制器/确定性探针/读者面板/题材契约建议/白盒适配端口；续写先选最高压「角色-关系-债务」组合，writer prompt 注入【本拍情感回路】；每拍落库情感链/状态/张力，ingest 回流，债务可兑现/延期/忽略；编辑第 9 维 emotion；代理工作室「情感」页签与角色情感四元组编辑。Rust **1935 passed / 10 ignored**（+45）；vitest **647 passed / 3 skipped**（+1）；playwright 45 / 5。**未关闭**：人类 A/B 未跑，不得宣称「已能感动读者」；批量续写 `write_chapter` 未接；真实模型情感目标达成率待复测。）
>
> 最后更新: 2026-10-31（v0.74.3：稳定/变动前缀拆分 + 冷预填充超时校准——`render_continue_assets` 拆 stable pack（红线 → 故事大纲 → 世界观 → Logline → 本章大纲）与 dynamic tail（下一节点、角色卡/名册/关系/冲突/目标/进度/前文/伏笔/检索）；`condense_story_outline_stable` 不注入/不按 next_node 筛选，`condense_world_setting_stable` 保持原文顺序；缓存契约测试断言改变 next_node/地点/在场角色时 `【下一节点】` 之前逐字节相同。超时豁免改为按 2,500 tok/s 冷预填充估算：1 万 token 仅警示，40 万 → 190s/310s，100 万 → 430s/550s，上限 600s/900s，只放大不缩小。进度/徽章改为冷缓存预估。撤回「删除 Ds10」建议——Ds10 是算力上限，不是死端点。Rust **1890 passed / 10 ignored**（+5）；vitest **646 passed / 3 skipped**；playwright 45 / 5。**未关闭**：安装包仍为旧版本；真实 Ds10 首字节与缓存命中率需安装后复测。）
>
> 最后更新: 2026-10-31（v0.74.2：Ds10 首字节超时治理——续写主创提示词改为稳定 bundle 在前、每拍变动内容在后；语料提炼 >12k 字符先按 12k 分段摘要再汇总；大提示词进度/心跳显式警示；幕前状态栏新增「大提示词 12.3k」徽章。Rust **1885 passed / 10 ignored**；vitest **646 passed / 3 skipped**；playwright 45 / 5。**v0.74.3 更正**：Ds10 不是死端点，不应删除；其慢是冷预填充算力上限。）
>
> 最后更新: 2026-10-31（v0.74.1：按本机运行日志修复 v0.74.0——导演不再进 ToolLoop（计划 JSON 被当 tool action 导致 8 轮熔断）、导演计划先校验 target_id/role（`retry_task 缺 target_id` 审批报错）、网关剔除连续空正文冷却候选（Ds10/死端点不再空转 100s+）、意图图 capability 旧 id 归一化（`Unknown capability: agent_writer/agent_inspector`）、关系名增加 `character_aliases` 回退（`陈砚 -> 小满` 不再跳过）。Rust **1879 passed / 10 ignored**（+5）；vitest 644 / 3；playwright 45 / 5。**未关闭**：安装包仍为 v0.74.0，需安装 v0.74.1 后复测；Ds10/本地 MLX 端点仍需用户在设置中处理。）
>
> 最后更新: 2026-10-30（v0.74.0：语料资产 + 导演 Agent + 幕后剧组对话 + lane/task/lease——新增故事级语料表与语料页（导入/提炼/转资产/交给导演）；`AgentRole::Director` + 导演区黑板 + inspect→plan→异步 dispatch→follow-up；代理工作室三栏对话（@管理/@编审/@主创、审批卡、任务/告警/租约/黑板/时间线）；V149 升级 V109 为 `(story_id, lane)` 并新增 `agency_agent_tasks`/`story_resource_leases`/TaskScheduler/TaskReporter/LeaseManager；对话/巡检不建 write run；所有 agency 角色获得只读 corpus 工具。Rust **1874 passed / 10 ignored**（+12）；vitest **644 passed / 3 skipped**（+14）；playwright **45 passed / 5 skipped**（+2）。**未关闭**：真实模型端到端导演规划/语料提炼未跑真机；多 write 并行与 pinned 语料进续写上下文属 P1。v0.73.14：角色改名去重 + 风格弹窗可确认——编辑后的 ingest 改 `save_entities_batch` 按链接 id upsert；`CharacterRepository::update` id 未命中按旧名回退更新 legacy 行；`get_by_story` 按名字排除重复；改名登记旧名别称并同步场景 token；V148 迁移合并存量同名重复角色。风格弹窗限高滚动、单一风格先选中再点确定、右上角可关闭。Rust **1844 passed / 10 ignored**（+6）；vitest **639 passed / 3 skipped**（+5）。v0.73.13：补回 `get_canonical_state` 命令——refactor 回滚后只剩 `handlers.rs` 一行注释，前端执行面板每次挂载打三条失败 IPC 并恒显「铺垫阶段」；新增 `canonical_state::commands::get_canonical_state`（`spawn_blocking` 聚合）并注册，白名单删除；`candidate_try` 日志加请求前缀、失败日志行带错误原因。Rust **1838 passed / 10 ignored**（+4）；vitest **634 passed / 3 skipped**（+7）。v0.73.12：文思活跃改用动态火焰——活跃态跳动 + 暖光，被动/关闭保持静态；vitest **627 passed / 3 skipped**（+2）。v0.73.11：手法落库竞态修复——v0.73.10 tag 构建偶发挂 `beat_technique_log` 空表断言；`record_beat_technique_log` 改为 await。目标用例连续 5 次通过；Rust **1834 passed / 10 ignored**。v0.73.10：空正文冷却阈值 2 → 1——死端点单次调用 155 秒才返回空正文，一次即冷却，不再重复消耗创世预算；该模型仍需在设置中删除。v0.73.9：多部小说切换修复——故事卡片点击现在会广播 `notify_frontstage_story_selected`；Stories/Sidebar 的「开幕前」与全局启动器携带当前故事；生成中切换改为 toast 提示。playwright **43 passed / 5 skipped**（+1）。v0.73.8：续写空正文跨档兜底——主创档两次空/过短后，后台档 → 工具档各兜底一次；最终错误提示切换模型。Rust **1834 passed / 10 ignored**（+1）。v0.73.7：空正文冷却 + 默认模型可删 + 上下文自动探测 + 日志本地时间——空正文连续 2 次进入 10 分钟冷却；默认模型可删除并提升剩余启用模型、清空角色引用；`detect_model_context` 自动探测上下文；日志/诊断时间转本地。Rust **1833 passed / 10 ignored**（+6）。v0.73.6：超时语义拆分——TCP 建连 / 响应头 / 正文三段分离；非流式与流式响应头等待改用首字节超时（默认 180s），新增 `LLM_RESPONSE_TIMEOUT`（可重试 1 次），后端连接超时默认 15→60。`cargo test --lib` **1828 passed / 10 ignored**（+1）。**未关闭**：真机创世未复跑。v0.73.5：幕前启动器移至右下角——原 `top-4 right-4` 会压住日志页「复制」等页头按钮并与右上 toast 重叠；改为 `bottom-6 right-6`，新增 Playwright 遮挡回归。playwright **42 passed / 5 skipped**（+1）。v0.73.4：E2E 任务固定 Ubuntu 24.04——GitHub `ubuntu-latest` 当天指向 26.04，当前 Playwright 不支持，`e2e-check` 误红；e2e 任务显式 `runs-on: ubuntu-24.04`，无应用代码变更。v0.73.3：创世管理 Agent 熔断 salvage + 单调用回退——legacy genesis 的 producer 熔断不再直接判死：先落库黑板已有资产并继续首章，后台补齐世界/大纲/关系；黑板无可用资产时单调用 JSON 回退产出最小资产包；Producer `max_turns` 12→16。`cargo test --lib` **1827 passed / 10 ignored**（+2 回归）。v0.73.2：CI 格式检查固定 rustfmt 版本——nightly 漂移导致 Windows 在未改 `.rs` 的提交上误报格式失败，CI 与 pre-commit 固定 `nightly-2026-10-05`，无应用代码变更。v0.73.1：模型超时设置回到「模型」页签 + 设置页健壮性修复——超时面板从「写作」页签最下方迁到「模型 → 超时」子页签（管理/路由模拟/健康/超时），`timeout`/`timeouts` 深链直达；`WorkflowSettings` 对非数组返回值兜底，不再整页被错误边界替换；文档同步标签结构。前端 vitest 625 / playwright **41 passed / 5 skipped**（+2 回归）。v0.73.0：后台 LLM 链条效率改造——Laya 决策引擎全线不采用（约 100 次实测：意图分类 64%、检索相关性 3/3 反向、`score` 缺 criteria 直接 500）；落地：同内容 ingest 结果复用（重复路径 0 次 LLM）、Step2/3 并发、摘要+mini review 合并一次调用（含回退与熔断）、死亡扫描去重。Rust 1826 passed / 10 ignored。**未关闭**：真机端到端未复跑。v0.72.3：真机换模复测工具链 + 换模决策入档（测试与文档）——探针三档路由修正（旧版把编辑档 `Proofreading` 误路由到创作档 → v0.72.2「发现 b」为假象）+ 连接超时对齐生产（10s→60s）+ gate 记录轮询 + 换模矩阵探针 + env 档位覆盖 + e2e mock 补 `check_update`（修既有 flake）；用户已换档（工具→Qwen3.5-27B / 后台→本地 MLX@11234 / 创作 deepseek 不变）并按真机配置复测全绿：章纲 1835 字 + 质量门裁决 + 落库。Rust 1816 passed / 10 ignored。**未关闭**：新编辑档宽严待数据、合同兑现 0.00 待单查、发现 c/d 未修。v0.72.2：真机功能探针 + 官网换实拍——`agency::real_machine_probes` 三项探针首次在真机跑通 v0.66–v0.72 新功能（检索召回第 1/2 章原文 / 卷纲 + 章纲注入 / 预览不落库 / 语料校准 0 误报）；四个发现（推理模型 content 空、编辑档不产出裁决、仪表盘窄屏竖排、图谱画布不渲染）见 `docs/audits/2026-10-14-real-machine-probe-report.md`；官网截图换真机实拍。Rust 1816 passed / 9 ignored。**未关闭**：a/b 需换模型复跑、c/d 未修。v0.72.1：文档与官网同步（无代码变更）——专题文档（FEATURES / CREATION_FLOW / MODULE_CHARTER / TROUBLESHOOTING / KIMI）对齐实现；Sherpa 与 ai-novel 审计补「落地状态」；16 份历史快照加横幅；官网新增「长篇」区块并修正过时文案；Rust 基线不变。**未关闭**：官网截图待重截。v0.72.0：人类语料校准（Sherpa 借鉴 P2-7）——公版语料 6 部/约 12 万字 + `corpus_calibration` 探针；`FLAT_RUN_LEN` 3→4（有证据）；指标与发现门解耦；校准报告入 docs/audits。Rust 1816 passed / 6 ignored（+1 ignored）；前端未改动。**未关闭**：明清白话 ≠ 现代网文语域。— 至此 Sherpa 借鉴清单 P0-1/P0-2/P1-3/P1-4/P1-5/P2-6/P2-7/P2-9 全部落地，P2-8（投稿/有声包）按既定触发条件待有分发渠道再做。v0.71.0：长篇稳定性回归门 + 创世概念体检（Sherpa 借鉴 P2-6/P2-9）——`serial_harness` 四拍串联回归门（跨拍状态约束 + 守卫测试）+ `agency_problem_logline` 三问与诊断切分。测试 +3 → 1816 passed / 5 ignored；前端未改动。**未关闭**：真机未复跑。v0.70.0：卷/弧中层计划（Sherpa 借鉴 P1-3）——VOLUME 合同真资产化：`volume_plan`（存取/状态机/注入块）+ `generate_volume_plan`（作者触发）+ 章纲注入「本卷计划与卷内进度」（无卷纲逐字不变）+ 指南针接卷 + 维护页「卷纲」页签。测试 +6 → 1813 passed / 5 ignored；vitest +3 → 625。**未关闭**：真机未复跑。v0.69.0：作者裁决回灌每拍手法池（Sherpa 借鉴 P1-5）——V147 `beat_technique_log` + `agency::technique_feedback` 时间窗归因 + `choose_technique_index` 加权选招 + 学习中心「章法偏好」与重置；只影响一条写作手段、不参与门限。测试 +10 → 1807 passed / 5 ignored；vitest +1 → 623。**未关闭**：真机未复跑。v0.68.1：v0.68.0 的 CI 收尾（分章切换用例超时加固，仅测试）——`FrontstageApp.split-auto-switch.test.tsx` Linux CI `waitFor` 超时偶发失败（v0.67.0 同内容全绿 / 本机重复全绿 / v0.66.0 未改前端同样红 → 纯时序抖动）：`asyncUtilTimeout` 统一 5s、三处显式等待 10s。产品零改动。v0.68.0：判官一致率（Sherpa 借鉴 P1-4）——V146 `editor_gate_records` + `agency::editor_agreement` 引用幸存判定（包含率 ≥0.8/引用 ≥6 字，被删被改写=采纳）+ `agency_eval_overview` 新段 + AgencyEval「判官一致率」卡（总采纳率/阻断命中/命中密度 + 每章对照，含作者修改率）。只报不改。测试 +5 → 1797 passed / 5 ignored；**未关闭**：真机未复跑（不得宣称判官质量已可量化到可信）。v0.67.0：纲层失效与局部重规划——Sherpa 借鉴 P0-2：`recompute` 新增 `KIND_CHAPTER_OUTLINE`（不入 `ALL_KINDS`，`should_auto_recompute` 过滤）+ `agency::outline_replan`（候选/标记/预览 ≤3 章不落库/只落库勾选条目并推进标记）；`update_scene` 覆盖已有正文且确有下游章纲时标记；维护页新旧章纲对照对话框（默认全不勾选）+「忽略」。测试 +4 → 1792 passed / 5 ignored；vitest +2 → 622。**未关闭**：真机端到端未复跑。v0.66.0：续写检索接线——Sherpa 借鉴 P0-1，见 `docs/audits/2026-10-14-sherpa-benchmark-analysis.md`：新增 `agency::retrieval` 检索门，续写前以节拍卡为查询源（在场角色/地点/冲突双方/下一节点/指令）做一次向量检索，把前文相关原文摘录作为**只读块**注入 writer prompt（排除当前章、≤4 条×≤240 字、块 ≤1200 字、摘录「【】」降级防段落标记混淆）；生产从 Tauri State `try_state` 取库、失败静默降级；开关 `continue_retrieval_enabled`（默认开）。召回探针（第 2 章玉佩 → 写第 40 章召回到）+ coordinator 注入/降级测试，`cargo test --lib` 1788 passed / 5 ignored（+8）。**未关闭**：真机端到端未复跑，不得宣称检索已改善续写质量。v0.65.4：v0.65.3 的 CI 收尾（用例隔离）；v0.65.3：幕前「续写后正文消失 / 章节点不开」真机缺陷修复（懒加载守卫可重试 / 切章以章 id 为文档身份 / 幽灵不静默丢弃）；v0.65.2：主续写 system 补文笔准则；v0.65.1：叙事架构层入章纲规划 + 删优于加改写纪律；v0.65.0：人类文笔基线（sepia 方法落地））

## ✅ v0.27.x–v0.58.x 已实施完成

### ✨ v0.84.0 - Cinzel 字体自托管 ✅ (2026-11-06)

- **资产**：cinzel-400/600.ttf + @font-face；保留品牌字形且离线可用。
- 验证：playwright **97 / 5**；vitest 679/3；tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：StyleDnaModal/ExportDialog 壳；安装包 UI 交互复测。

### ✨ v0.83.9 - Login 弹窗迁 Modal + 暗色化 ✅ (2026-11-06)

- **迁移**：LoginModal → Modal；邀请码 Input；OAuth 按钮/等待授权保留。
- **暗色**：stone/bg-white → ai-ink/cinema；法律声明逐字保留。
- 验证：vitest **679 / 3**；playwright **97 / 5**；tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：StyleDnaModal/ExportDialog 壳；安装包 UI 交互复测。

### ✨ v0.83.8 - 启动可靠性修复（字体外链阻塞） ✅ (2026-11-06)

- **真因**：Google Fonts 请求挂起 → DCL/load 不触发 → loading 屏永久停留。
- **修复**：移除外链，本地 LXGW @font-face；loading 挂 React 挂载（load+8s 兜底）。
- 验证：playwright **97 / 5**；vitest 679/3；tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：Cinzel 系统 serif 兜底；真机离线复测。

### ✨ v0.83.7 - 设置控件组件化完成 ✅ (2026-11-05)

- **迁移**：UnifiedModelManager 控件迁共享组件；13 面板标准控件全部完成。
- **豁免**：滑块/复选框/文件输入/提示词代码 textarea 保留原生。
- 验证：vitest **679 / 3**；playwright **97 / 5**；tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：StyleDnaModal/ExportDialog/Login 壳；安装包 UI 交互复测。

### ✨ v0.83.6 - GeneralSettings 控件组件化 ✅ (2026-11-05)

- **迁移**：9 个输入/下拉/多行控件 → Input/Select/Textarea；滑块/开关豁免。
- 验证：vitest **679 / 3**；playwright **97 / 5**；tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：UnifiedModelManager 等剩余面板仍作用域样式。

### ✨ v0.83.5 - 设置控件组件化继续 ✅ (2026-11-05)

- **迁移**：AgentConfig/RouteSimulator/PromptsPanel 下拉与输入 → Select/Input。
- **豁免**：checkbox 与提示词代码 textarea 保留原生。
- 验证：vitest **679 / 3**；playwright **97 / 5**；tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：GeneralSettings/UnifiedModelManager 等大面板仍作用域样式。

### ✨ v0.83.4 - 模型编辑控件迁 Input/Select/Textarea ✅ (2026-11-05)

- **迁移**：13 个控件迁共享控件组件；checkbox 保留原生。
- **保留**：register/valueAsNumber、API Key 显隐、参数范围、系统提示词。
- 验证：vitest **679 / 3**；playwright **97 / 5**；tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：其余 12 面板仍作用域样式统一。

### ✨ v0.83.3 - 专用弹窗壳迁 Modal ✅ (2026-11-05)

- **迁移**：UpgradeModal、CharacterEditModal、settings/ModelModal 外壳 → 共享 Modal。
- **保留**：邀请码/价格/登录、角色称呼规则与字段、模型类型/API Key 显隐/参数/系统提示词。
- 验证：vitest **679 / 3**；playwright **97 / 5**；tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：Settings Field 逐字段迁移；StyleDnaModal/ExportDialog/Login 壳不动。

### ✨ v0.83.2 - 伏笔清单 blob 紧凑计划摘要 ✅ (2026-11-05)

- **修复**：清单行压成「F1 代签笔迹（埋第1章 → 收第12章）」≤6 条，替代 240 字截断。
- **真机**：候选含 F1 代签笔；184 字续写命中 3/8（4.7s）。
- 验证：Rust **2008 / 15**（+1）；fmt/check 全绿；前端基线不变。
- **未关闭**：跨卷计划无章号；最多 6 条。

### ✨ v0.83.1 - 弹窗视口回归探针 ✅ (2026-11-05)

- **探针**：Dashboard/Stories/Characters 三 Modal @800×600，boundingBox 不超出视口 + `.overflow-y-auto`。
- 验证：playwright **97 / 5**（+3）；vitest 679/3；tsc/prettier 全绿。
- **未关闭**：Settings Field 逐字段迁移。

### ✨ v0.83.0 - 剩余手写弹窗全迁 Modal ✅ (2026-11-05)

- **迁移**：体裁模板、角色添加、AI 扩展角色、世界观规则/文化/AI 生成六处 → 共享 Modal。
- **保留**：label/必填/JSON 校验/loading/禁用与操作文案。
- 验证：vitest **679 / 3**；playwright **94 / 5**；tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：Settings Field 逐字段迁移；专用组件壳不动。

### ✨ v0.82.9 - Dashboard/Stories 弹窗迁统一 Modal ✅ (2026-11-05)

- **迁移**：Dashboard 新建故事、Stories 新建故事、Stories 风格样例 → Modal（统一关闭/内滚/footer）。
- **保留**：表单字段、必填、300 字下限禁用、loading、300-3000 字约束提示。
- 验证：vitest **679 / 3**；playwright **94 / 5**；tsc/prettier 全绿；Rust 基线不变。
- **未关闭**：Characters/WorldBuilding/GenresTab 自绘弹窗；Settings Field 逐字段迁移。

### ✨ v0.82.8 - 真机探针：导演场景目标 + 伏笔实际使用 ✅ (2026-11-05)

- **导演场景**：本机 Qwen3.8 返回 `target_scene=9`（7.6s）；prompt Scenes ✅。
- **伏笔使用**：资产伏笔块 ✅（3387 字），192 字续写命中 3/7 候选（5.9s）。
- **发现**：V154 仅回填 1/127（计划清单只在一条 blob）。
- 验证：Rust **2007 / 15 ignored**；fmt/check 全绿；前端基线不变。
- **未关闭**：126 条碎片无窗口；安装包交互复测。

### ✨ v0.82.7 - 补交遗漏新增文件 ✅ (2026-11-05)

- **修复**：补交 10 个 ui 组件、5 个单测与 V154 迁移（此前 `git add -u` 漏新增文件）。
- 验证：tsc / prettier / vitest 679/3 / playwright 94/5 / Rust 2007/13 全绿。
- **未关闭**：确认本次 tag CI 全平台构建转绿。

### ✨ v0.82.6 - V154 伏笔计划文本回填结构化窗口 ✅ (2026-11-04)

- **迁移**：target_end 为空的 setup 伏笔，从「收/回收：第N章」取最早计划回填；无计划不写、幂等。
- **效果**：看板窗口/逾期检测/续写 prompt 共用结构化数据。
- 验证：Rust **2007 / 13**（+1）；cargo check / nightly fmt 全绿。
- **未关闭**：仅启动跑一次；后续新增伏笔文本兜底；真机复测。

### ✨ v0.82.5 - 伏笔文本计划解析补齐 ✅ (2026-11-04)

- **中文数字**：第九章/一百零八章可解析。
- **多条计划**：含多个「收：第N章」时优先逾期的一条，否则最近未来窗口。
- 验证：Rust **2006 / 13**（+1）；cargo check / nightly fmt 全绿。
- **未关闭**：跨行拆字不解析；真机复测。

### ✨ v0.82.4 - 伏笔文本回收计划进窗口提示 ✅ (2026-11-04)

- **真因**：127 条伏笔 target 全空，计划只在文本「埋：第1章；收：第9章」里。
- **修复**：get_writing_hints 解析「收/回收：第N章」并按逾期/临期/远期分档。
- 验证：Rust **2005 / 13**（+1）；cargo check / nightly fmt 全绿。
- **未关闭**：中文数字不解析；清单多条计划取第一条；真机复测。

### ✨ v0.82.3 - 导演场景调度可用化 ✅ (2026-11-04)

- **快照**：CrewSnapshot scenes（最近 24 场：序号/章/标题/字数）；导演 prompt Scenes 区块标注可作 target_scene。
- **审批卡**：动作摘要显示 `场景N`（优先）或 `第N章`。
- 验证：Rust **2004 / 13**（+1）；vitest **679 / 3**；playwright **94 / 5**；tsc/prettier/fmt/guard 全绿。
- **未关闭**：真机复测；快照只取最近 24 场。

### ✨ v0.82.2 - 导演 target_scene 场景级修订 ✅ (2026-11-04)

- **动作**：target_scene（scenes.sequence_number，仅 lead_writer，与 target_chapter 互斥）。
- **链路**：调度器校验场景+映射章号 → run_revise_scene_with_cancel → 批量管线显式 scene override → gate 后只更新目标 scene。
- 验证：Rust **2003 / 13**（+1）；cargo check / nightly fmt 全绿。
- **未关闭**：导演快照无场景编号；真机复测。

### ✨ v0.82.1 - 续写主路径伏笔限额修正 ✅ (2026-11-04)

- **真因**：续写 writer 走 WriteTimeBundle，bundle 层仍 `pending(3)/overdue(1)`，二次截断。
- **修复**：bundle 改 8/2，与 snapshot/adapter 对齐。
- 验证：Rust **2002 / 13**；cargo check / nightly fmt 全绿。
- **未关闭**：结构化回收窗口样本全空；真机复测伏笔使用。

### ✨ v0.82.0 - 伏笔进入续写热路径 ✅ (2026-11-04)

- **真因**：127 条未回收伏笔（importance 全 5、窗口全空），旧实现取最老 3 条；伏笔块在预算末尾首选清空；指令为可选建议。
- **修复**：逾期/临期/窗口排序、去重截断、配额 8（逾期 2）、块前置与 900 上限、【本拍伏笔（必须使用）】硬指令。
- 验证：Rust **2002 / 13**（+3）；cargo check / nightly fmt 全绿；前端基线不变。
- **未关闭**：结构化回收窗口样本全空；真机复测伏笔使用。

### ✨ v0.81.6 - 设置控件作用域统一 + 页面级错误边界 ✅ (2026-11-04)

- **设置控件**：`.settings-panel-scope` 一次覆盖 13 面板原生 input/select/textarea，豁免 range/checkbox/radio/file；对齐 controlClass 视觉契约。
- **错误边界**：App 每视图 `<ErrorBoundary key={currentView}>`，单页崩溃可切走恢复。
- 验证：vitest **679 / 3**；playwright **94 / 5**；tsc/prettier/guard 全绿。
- **未关闭**：自定义向导弹窗；真机复测设置输入外观。

### ✨ v0.81.5 - 弹窗限高内滚补齐 + 圆角契约 ✅ (2026-11-04)

- **弹窗**：8 处手写弹窗补 85dvh 限高 + 内滚（WorldBuilding×2、Dashboard×2、Characters、Stories×3、GenresTab）。
- **圆角**：Card 默认 xl；UpgradeModal/ErrorBoundary/BookUploadPanel 同步；幕后 rounded-2xl 清零。
- 验证：vitest **679 / 3**；playwright **94 / 5**；tsc/prettier/guard 全绿。
- **未关闭**：Settings Field/Input 逐面板迁移；真机复测弹窗滚动。

### ✨ v0.81.4 - P3 确认体系收口 + UserMenu 暗色化 + Settings 文案删除 ✅ (2026-11-04)

- **确认体系**：`confirmDialog()` + `ConfirmPortal` 全局单一样式，20 处 confirm 迁移（文案逐字保留，未挂 Portal 回退 window.confirm）。
- **视觉**：UserMenu 暗色令牌化；Agency Studio/Eval/Learning 页头对齐、indigo 按钮改 Button primary。
- **文案**：Settings 七处机制说明删除/压缩（约束句保留）。
- **探针**：23 视图 ×2 档 = 46 用例（窄态折叠组程序化展开）。
- 验证：vitest **679 / 3**；playwright **94 / 5**；tsc/prettier 全绿。
- **未关闭**：设置面板 Field/Input 逐面板迁移。

### ✨ v0.81.3 - P2 数据诊断页模板化 + 文案删除 ✅ (2026-11-04)

- **模板**：Logs/Tasks/Corpus/Maintenance/Cascade/Skills/StorySystem/Tracing/NarrativeAnalysis/IntentionGraph 接 PageHeader；空态/骨架统一。
- **布局**：Logs/Tracing 撤 100vh 魔法数；NarrativeAnalysis 栅格断点；SVG hex→token。
- **文案**：附录 A 对应条目删除，安全承诺句（不会自动改写）与状态词保留。
- **探针**：扩到全导航 21 页 ×2 档 = 42 用例；playwright **80 / 5**。
- **未关闭**：P3 设置 13 面板 + Agency 工作台 + UserMenu 暗色化 + confirm 迁移。

### ✨ v0.81.2 - 核心六页模板改造 + 文案删除 + 视口验收探针 ✅ (2026-11-04)

- **模板**：Characters/Stories/WorldBuilding/Foreshadowing 接 PageHeader（meta 插槽承载状态行）；空态 7 处改 EmptyState。
- **溢出修复**：Scenes 改 grid 断点双栏（<lg 堆叠）；Foreshadowing/Dashboard/Stories 统计栅格加断点。
- **文案**：附录 A 对应条目删除，约束半句与「保存中...」等状态词保留。
- **验收**：`backstage-viewport-acceptance` 12 用例（无横向溢出断言+截图）；vitest **677 / 3**；playwright **60 / 5**（+12）。
- **未关闭**：P2 数据诊断页；P3 设置+工作台。

### ✨ v0.81.1 - 侧边导航重组 + 双壳视觉统一 ✅ (2026-11-04)

- **重组**：创作 5（并入技能/拆书）｜ 故事资产 7 ｜ 运维 5（默认折叠）｜ 分析 5（默认折叠）｜ 系统 1；23 条目 label 零改动。
- **视觉**：Sidebar/NavRail 统一 active = 左 2px 金条 + 金淡彩 + aria-current；Sidebar 灰阶走 ai-ink 令牌；删「打开幕前写作」冗余说明句。
- 验证：vitest **677 / 3**（+1）；playwright **48 / 5**（日志页 e2e 入口改「运维」）；tsc/prettier 全绿。
- **未关闭**：P1-2 核心页模板改造与文案删除（Dashboard/Stories/Characters/WorldBuilding/Scenes/Foreshadowing）。

### ✨ v0.81.0 - 幕后 UI 重设计 P0 基建 ✅ (2026-11-04)

- **设计总案**：`docs/plans/2026-11-04-backstage-ui-redesign-design.md`（诊断实证 + 四条铁律 + 4 页面模板 + 组件系统 + 布局契约 + 文案处置清单 + P0→P3 计划），经批准实施。
- **共享组件**：Modal / ConfirmDialog / PageHeader / Field / Input·Select·Textarea / Table / EmptyState / Skeleton / layers（z 契约）。
- **收敛**：Button 4 规范变体 + 3 兼容别名，修复未定义 cinema-100/300/50；Toaster 令牌化。
- 验证：vitest **676 / 3**（+19）；playwright **48 / 5**；tsc / prettier 全绿。
- **未关闭**：P1 导航重组（创作5/资产7/运维5/分析5/系统1）+ 双壳视觉统一 + 核心页模板；P2 数据诊断页；P3 设置+工作台。

### 🐛 v0.80.8 - 幕后窗口关闭后重开白屏修复 ✅ (2026-11-03)

- **根因**：`backstage` CloseRequested 只 `hide()`，未 `api.prevent_close()`，窗口被默认关闭销毁；再次 `show_backstage` 时重建的 WebView 在 Windows/WebView2 上空白。
- **修复**：关闭改为 `api.prevent_close()` + `hide()`，保留同一个 WebView。
- **重建兜底**：窗口缺失时用 tauri.conf.json 的 backstage 配置 `from_config` 重建，配置缺失才回退手写 builder。
- 验证：Rust **1999 / 13**；cargo check / nightly fmt 全绿；前端未改动（vitest 657 / 3、playwright 48 / 5）。
- **未关闭**：原生窗口关闭/重开需安装包真机复测（幕前点设置 → 关闭幕后 → 再点设置）。

### ✨ v0.80.7 - 章节列表就地改名 + 手写中文数字标题 ✅ (2026-11-03)

- **下拉列表改名**：章节切换下拉每行新增铅笔，任意章节就地改名；Enter/失焦保存，Esc 取消，菜单保持打开，不切换当前章节。
- **改名链路**：当前章优先 `update_scene`，非当前章走 `update_chapter`（后端同步关联 scene 标题）；`applyChapterTitleLocally` 统一刷新章节列表/场景/store。
- **大标题入口**：编辑器上方章节标题旁新增铅笔按钮，双击手势保留；AI 自动取名按钮保留。
- **展示规则**：`displayChapterTitle` 只让阿拉伯数字占位标题（`第2章`）跟随章号；手写 `第一章`/`第八章` 原样显示，不再被章号覆盖。
- 验证：Rust 未改动 **1999 / 13**；vitest **657 / 3**（+4）；playwright **48 / 5**（+1）；tsc/prettier/guard 全绿。
- **未关闭**：自动取名/自动分章仍把中文数字标题视为占位；真机安装包需重启后复测。

### ✨ v0.80.6 - 导演修订既有章（target_chapter） ✅ (2026-11-03)

- **目标章语义**：`DirectorActionSpec` 新增 `target_chapter`（仅 lead_writer，≥1）；填已有章号 → 修订该章，不填 → 续写下一章。非法动作在计划阶段被丢弃。
- **调度器**：校验目标章存在后跳过新章号分配，调用 `run_revise_chapter_with_cancel`；不存在则任务 failed 并回报。
- **修订 writer**：`write_revision_chapter` 以目标章现有正文为基底，加载本章大纲/资产/导演指令，board key `第N章修订`；不生成新章纲。
- **质量门 + 原 scene 更新**：gate/revision 仍走 GateRunner/handle_gate；通过后 `assemble_existing_chapter` 更新原 scene 的 content/outline，不创建新 scene、不推进 beat；gate 失败不覆盖。
- 验证：Rust **1999 / 13**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。
- **未关闭**：target_chapter 仅章级（不支持 scene/版本级）；修订后不重新 ingest KG；真机复测需重启安装包；人类 A/B、设置页灰度、真机样章。

### ✨ v0.80.5 - 导演派发 LeadWriter 自动续写并装配 ✅ (2026-11-03)

- **派发语义**：`DirectorExecutor` 对 lead_writer dispatch 写入 `directed_chapter=true`；`TaskScheduler` 检查 write lane 上限后，用 `story_chapter_sequences` 原子分配下一章，调用 `run_continue_batch_with_cancel`（count=1）走 GateRunner/handle_gate/装配。
- **质量门不绕过**：单章同样经 GateRunner → 修订/复审 → handle_gate；质量门失败任务 failed、不落库。
- **导演指令注入**：`write_chapter` 新增 directive 参数，在章契约/情感块后注入【导演派发指令】，不得覆盖世界观/本章大纲/情感契约；空指令时普通批量 prompt 逐字不变。
- **任务回报**：摘要带章号/scene/verdict，成功 follow-up；失败/取消回填聊天并同步 cancel flag。
- 验证：Rust **1998 / 13**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。
- **未关闭**：导演派发尚无显式目标章参数字段，lead_writer 派发按「下一章」处理（v0.80.6 已闭环）；真机复测需重启安装包；人类 A/B、设置页灰度、真机样章。

### ✨ v0.80.4 - 按多代理日志修复熔断/状态语义 ✅ (2026-11-02)

- **熔断不丢稿**：`run_role_task_reported` 对 LeadWriter/Writer 的 MaxTurns/Deadline/ParseFailures 熔断，从黑板 Draft 区取回 ≥200 字草稿，任务标 completed 并回报聊天。
- **状态语义**：`TaskScheduler::run_task` 只在 cancel 令牌命中时标 cancelled；自动熔断落 failed 并带主因；失败/取消回填聊天占位消息。
- **旧 agents 路径**：`run_role_task` 熔断时取回完整草稿，取不到返回 Err，不再把占位串拼进正文。
- **网关工具回合**：`gateway_content_is_empty` 认可「空 content + 非空 tool_calls」，减少候选冷却与旧路径二次调用。
- **ingest 宽容解析**：`Companion` 归一为 Ally；importance/age 接受浮点与数字字符串。
- 验证：Rust **1996 / 13**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。
- **未关闭**：导演派发的 LeadWriter 仍只写黑板草稿，未自动装配进故事正文（v0.80.5 已闭环）；真机复测需重启安装包；人类 A/B、设置页灰度、真机样章。

### ✨ v0.80.3 - 批量续写接入 LLM 章契约 ✅ (2026-11-02)

- **提示词资产**：`resources/prompts/planner/chapter_contract.md`（戏剧问题/欲望/反对者/赌注/转折/不可逆结果/进度目标）。
- **生成**：`generate_chapter_contract_llm` 用章纲、上一章末段、角色目标、关系、伏笔、下一节点生成 JSON，覆盖确定性章契约；失败/通用/空字段自动回退。
- **边界**：仅批量 `write_chapter` 调用（每章 1 次）；单拍 Append 仍确定性契约；生产默认开启、测试默认关闭；`STORYMOSS_LLM_CHAPTER_CONTRACT=0/1` 可强制开关。
- 验证：Rust **1991 / 13**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。
- **未关闭**：人类 A/B、设置页灰度、真机样章、LLM 契约质量复测。

### ✨ v0.80.2 - 复合姓解析 + 姓名候选池 + 作者编辑称呼规则 ✅ (2026-11-02)

- **复合姓**：`split_formal_name` 按欧阳/上官/诸葛/慕容等复姓表切分，账本与称呼规则使用完整复姓。
- **候选池**：`suggest_candidates(formal, count)` 保留姓氏、按语义域生成候选并避开模型陈词组合。
- **作者编辑**：新增 `get_character_name`/`update_character_name` IPC；旧角色首次打开称呼面板按需落账；`CharacterEditModal` 新增字/号/小名/绰号/公开/私下/敌对称呼/取名故事。
- 验证：Rust **1991 passed / 13 ignored**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。
- **未关闭**：LLM 章契约；称呼 UI 只编辑「众人」一条规则；候选池小样本；人类 A/B、设置页灰度、真机样章。

### ✨ v0.80.1 - SceneOutcome 结构化落库 + 姓名账本/称呼块 ✅ (2026-11-02)

- **SceneOutcome**：V152 `scene_outcomes` + `SceneOutcomeRepository`；Append/NextChapter/批量 `handle_gate` 装配后写回本场结果；`progress_lines_from_parts` 优先输出最近 3 章的「结果 + 状态变化 + 未决问题」。
- **姓名账本**：V153 `character_names` + `NameLedgerRepository`；角色创建同事务落账，旧故事账本按需从 `characters` 回填；失败非阻塞。
- **称呼块**：`render_parts` 过滤本场准入角色，生成【本场称呼（公开/私下）】并注入 writer 资产区。
- 验证：Rust **1988 passed / 13 ignored**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。
- **未关闭**：LLM 章契约生成/校验；完整字/号/绰号候选池与作者编辑界面；称呼规则仍默认全名；人类 A/B、真机样章。

### ✨ v0.80.0 - 章契约 + 1–3 场投影 + legacy 资产接线 + 回滚开关 + 多故事切换 E2E ✅ (2026-11-02)

- **章契约**：`ChapterContract`（戏剧问题/欲望/反对者/赌注/转折/不可逆结果/进度目标/1–3 场）；`compile_chapter_contract` 从节拍卡 + 章纲投影，上一场 `outcome` 成为下一场 `entry_state`；`render_chapter_contract` 注入稳定资产区。
- **批量续写**：`write_chapter` 注入章契约 + 1–3 场简报；gate 取第一场核对；`BatchChapterArtifacts` 保留第一场契约。
- **legacy 资产**：`render_continue_assets` 稳定区新增 `methodology_extension` / `narrative_quartet`，不再只留在 `to_prompt()`。
- **回滚开关**：`STORYMOSS_NARRATIVE_CONTRACT=0` / `STORYMOSS_NAMING=0`，默认开启。
- **多故事切换 E2E**：`mock-tauri.ts` 支持 `extraStories` + `emitSyncEvent`；新增 `frontstage-story-switch.spec.ts`。
- 验证：Rust **1984 passed / 13 ignored**；vitest **653 / 3**；playwright **47 / 5**；tsc/clippy/fmt/guard 全绿。
- **未关闭**：LLM 章契约、完整 NameLedger/称呼图/DB、SceneOutcome 落库、legacy 追读力/参考场景全量映射、人类 A/B、真机样章。

### ✨ v0.79.0 - 叙事契约 P0 + 多作品切换 + 姓名校验 ✅ (2026-11-02)

- **叙事契约 P0**：`agency/narrative_contract/` 新增 `SceneContract`/`StateDelta`/`EmotionChain`；节拍卡 → 场契约（目标/具名阻力/阻力目标/障碍/手段/转折/必须结果/状态变化/情感链/钩子/字数）；单拍 writer prompt 用「本场契约」替代四行卡，批量 `write_chapter` 也注入；契约核对（具名阻力缺席/正文过短/契约无效）接入 gate，硬失败强制修订。
- **情感最小链**：无作者契约时 `compile_emotion` 返回「事件→评估→情绪→行动→代价」；`load_emotion_plan`/`load_chapter_emotion_plan` 不再无契约就关闭。
- **多作品切换**：后端 `set_active_story/get_active_story` + `seq`；幕前 StorySwitchController（flush → 处置生成 → seq 加载 → 原子应用/清理）；删除生成中 toast-return 守卫；旧故事事件按 story_id/epoch 过滤；修复 `chaptersRef` 未更新时跨故事空正文懒加载。
- **姓名校验**：`naming` 模块校验重名/同用字/同姓扎堆/长度塌缩/模型陈词组合；创世角色谱逐组校验；修正「禁止常见姓/禁止单字名」反模式提示词。
- 验证：Rust **1981 passed / 13 ignored**；vitest **653 passed / 3 skipped**；playwright **46 passed / 5 skipped**；tsc/clippy/fmt/guard 全绿。
- **未关闭**：章契约 LLM 生成与 1–3 场投影、完整 NameLedger/称呼图与 DB 落库、legacy 方法论/追读力资产映射、人类 A/B、双窗口多故事切换 E2E。

### ✨ v0.78.0 - 图片语料接入视觉模型 ✅ (2026-11-01)

- `LlmAdapter::generate_with_images`；`OpenAiAdapter` 发送 `text + image_url` 多模态内容。
- `CorpusService::distill`/`promote` 对图片优先视觉 profile（deepseek-v4.1-flash），失败回退摘要/标签。
- 真机视觉探针：`deepseek-v4.1-flash` 3.9s 正确描述 logo.png。
- 验证：Rust 1953 / 13；vitest 647 / 3；playwright 45 / 5。
- **未关闭**：视觉仅 OpenAI 兼容 provider；图片提炼质量依赖模型。

### ✨ v0.77.1 - 资产引导租约 + 图片语料可用化 ✅ (2026-11-01)

- `ensure_assets` 获取 `write:assets` 租约（600s），多 write 同时启动时只让一个生成资产；等待超时返回 `resource_busy`。
- 图片导入纯 Rust 读取 PNG/GIF/JPEG/WebP/BMP 尺寸，生成可编辑摘要；无摘要的图片 create 也有兜底说明。
- `distill`/`promote` 无正文时使用标题/摘要/标签/文件/类型/大小，并明确「未启用视觉识别，不要编造画面」。
- 验证：Rust 1952 / 12（+2）；vitest 647 / 3；playwright 45 / 5。
- **未关闭**：未接入视觉模型/OCR，图片像素仍不可读。

### ✨ v0.77.0 - 多 write 并行 + 固定语料 + 真机端到端 ✅ (2026-11-01)

- V151：write lane 从单活跃放开为多活跃（命令层上限 3）；`story_chapter_sequences` 原子分配互不重叠章号；review/inspect/chat 仍单活跃。
- 幕前 Append 对同一场景加 `append:{scene_id}` 租约；beat 计数器/资产历史改 `BEGIN IMMEDIATE` 读改写。
- `CorpusRepository::list_pinned` + `pinned_context_block`：固定语料只读注入单拍/批量 writer prompt（≤4 条、≤1200 字）。
- 新增真机探针：导演规划（CrewSnapshot → 提示词 → Tool 档 → DirectorPlan）与语料提炼（同源提示词 → Background 档 → 写回 distilled_json）；本机实跑 5.1s / 66.1s。
- 验证：Rust 1950 / 12；vitest 647 / 3；playwright 45 / 5；tsc/clippy/fmt/guard/IPC 全绿。
- **未关闭**：并行 write 的 ensure_assets 仍可能重复生成资产；固定语料仅文本摘要；探针样本单一。

### ✨ v0.76.0 - 批量续写接情感回路（章节级 1–3 幕）✅ (2026-11-01)

- `ChapterEmotionPlan` / `plan_chapter_emotion` / `split_chapter_into_acts`：按章纲关键事件生成 1–3 幕，每幕复用 `EmotionBeat`；无契约返回 None。
- `write_chapter` 返回 `BatchChapterArtifacts`；writer task 注入【本章情感回路（批量续写）】≤900 字。
- `GateRunner`/`evaluate_gate`/`evaluate_gate_impl`/`run_rule_grader` 接收章节计划；editor 参照资产追加计划；`build_revision_task_with_emotion` 保留本章弧与每幕代价。
- 装配后 `persist_chapter_plan` 写 N 行 `scene_emotion_beats`、角色状态（source=batch）、张力累积、探针日志；card 仅在情感启用时回传，补齐批量 scene 元数据。
- `run_batch_inner` 用 `last_written_plan` 把上一章末幕 `to` 作为下一章第 1 幕 `from`。
- 验证：Rust 1946 / 10；vitest 647 / 3；playwright 45 / 5；tsc/clippy/fmt/guard/IPC 全绿。
- **未关闭**：人类 A/B 与真实模型端到端批量情感目标达成率待复测；批量探针仍 advisory。

### ✨ v0.75.0 - 情感回路：情感驱动情节 ✅ (2026-10-31)

- 新增 `src-tauri/src/emotion_circuit/`：`EmotionVector`（12 维）、OCC `Appraisal`、`ActionTendency`、`CarrierPlan`（8 类载体）、压力场 `select_next_beat`、`render_emotion_block`、确定性探针、读者面板聚合、题材契约建议、白盒适配端口。
- V150 七张表：`story_emotion_contracts` / `character_emotion_states` / `scene_emotion_beats` / `emotion_tensions` / `emotion_debts` / `reader_resonance_reviews` / `emotion_probe_log`。
- 续写主路径：作者设置情感契约后启用；首次从既有情感关系播种张力；按压力场选拍并替换敌意关键词冲突（保留冲突阶梯）；writer prompt 注入【本拍情感回路】；每拍落库情感链/状态/张力；ingest 回流 12 维状态；探针失败进质量债。
- 门禁：编辑审查第 9 维 `emotion`；rule grader 规则分 0.4/0.3/0.3；确定性探针 advisory，不阻断。
- 前端：代理工作室「情感」页签（契约编辑/按题材建议、角色情绪、关系张力、债务、本拍回路、探针、读者面板）；角色编辑弹窗情感四元组；5 个 IPC 命令。
- 验证：Rust 1935 / 10；vitest 647 / 3；playwright 45 / 5；tsc/clippy/fmt/guard/IPC 全绿。
- **未关闭**：人类 A/B 未跑；批量续写未接；真实模型端到端待复测。

### ✨ v0.73.14 - 角色改名去重 + 风格弹窗可确认 ✅ (2026-10-30)

- 编辑角色后的 ingest 改用 `save_entities_batch`（按实体链接对齐的 id upsert），不再每次编辑多插一行同名实体。
- `CharacterRepository::update` 在 kg id 未命中时按旧名回退更新 legacy `characters` 行；`get_by_story` 的 legacy 兜底按名字排除已有 kg 实体的行，同一人不再出现两张卡。
- 改名时登记旧名别称、同步场景「出场角色/角色冲突」token 与物品持有名；`link_entities` 支持别称解析，旧称呼回收原实体。
- 新增 **V148** 迁移：合并存量同名重复角色（属性补齐、关系/场景提及/`memory_items` 改线到保留行）；实体属性合并时空值不再覆盖作者已填内容。
- 风格弹窗抽成 `StyleDnaModal`：限高 + 内容区滚动 + 底部固定操作区；单一风格先选中（勾选 + 当前标记）再点确定；右上角关闭 / Esc / 保存失败 toast；混合面板按钮 sticky，已有混合配置异步加载后回填。
- 验证：Rust **1844 passed / 10 ignored**（+6）；vitest **639 passed / 3 skipped**（+5）；tsc / clippy / fmt / guard / IPC manifest 全绿。

### ✨ v0.73.13 - 补回 get_canonical_state 命令 + 日志可读性 ✅ (2026-10-29)

- 新增 `canonical_state::commands::get_canonical_state`（`spawn_blocking` 调 `get_snapshot_sync`）并注册进 `generate_handler![]`；`verify-ipc-manifest.py` 白名单删除该命令，并跳过 `__tests__`/`*.test|spec.*`。
- 源码契约测试防重演：`handlers.rs` 必须真有该命令、Canonical state 段落不能只剩注释。
- 日志：`candidate_try` 加 `req=<前 8 位>`；`loggedInvoke` 失败行带错误原因（超 300 字符截断）。
- 验证：Rust **1838 passed / 10 ignored**（+4）；vitest **634 passed / 3 skipped**（+7）；playwright 43 passed / 5 skipped；tsc / clippy / fmt / guard 全绿。

### ✨ v0.73.12 - 文思活跃改用动态火焰图标 ✅ (2026-10-29)

- 活跃态 Flame 加 `wensi-flame` 类：1.15s 缩放/旋转 + 陶土色暖光；被动/关闭态保持静态。
- `prefers-reduced-motion: reduce` 下停用动画与光晕。
- 验证：vitest 627 passed / 3 skipped（+2）；tsc / playwright 43 passed / 5 skipped；Rust 零改动。

### ✨ v0.73.11 - 手法落库竞态修复（v0.73.10 发布构建失败） ✅ (2026-10-28)

- `record_beat_technique_log` 改为 `async fn` + await，消除测试与真实链路的写库竞态。
- 目标用例连续 5 次通过；Rust 1834 passed / 10 ignored；clippy / fmt / guard 全绿。
- v0.73.10 tag 构建因该 flaky 失败未上传官网，以 v0.73.11 为准。

### ✨ v0.73.10 - 空正文冷却阈值 2 → 1 ✅ (2026-10-28)

- 空正文模型单次调用 155 秒才返回；改为一次空正文即进入 10 分钟冷却。
- 冷却期内不再显式角色置顶、候选评分 -1000；探测成功不清零、真实非空生成才清零。
- 验证：Rust 1834 passed / 10 ignored；clippy / fmt / guard 全绿。
- v0.74.3 更正：`Ds10`（`10.62.239.13:17098`）不是死端点，不需要删除；首字慢是 2×4090 冷预填充算力上限。

### ✨ v0.73.9 - 多部小说切换：卡片点击 / 开幕前同步到幕前 ✅ (2026-10-28)

- 新增 `notify_frontstage_story_selected`（只广播 `storySelected`，不弹窗）。
- 故事卡片点击、Stories/Sidebar 的「开幕前」、全局 `FrontstageLauncher` 均携带当前故事。
- 幕前生成中收到切换请求改为 toast 提示。
- 验证：playwright 43 passed / 5 skipped（+1）；tsc / vitest 625；Rust 基线不变。

### ✨ v0.73.8 - 续写空正文跨档兜底 ✅ (2026-10-28)

- 主创档两次未产出正文（<200 字符）后，按后台档（EditorAuditor）→ 工具档（Producer）各兜底一次。
- 时间不足时跳过；最终失败文案提示检查创作模型是否只输出思考或切换模型。
- 验证：Rust 1834 passed / 10 ignored（+1 回归）；clippy / fmt / guard 全绿；前端零改动。

### ✨ v0.73.7 - 空正文冷却 + 默认模型可删 + 上下文自动探测 + 日志本地时间 ✅ (2026-10-27)

- 网关空正文冷却：连续 2 次空正文后 10 分钟不再置顶/优先（探测成功不清零），避免每轮先空转一次耗尽 600s。
- 默认模型可删除：自动提升剩余启用模型为默认、清空 active/角色引用；配置加载自愈失效引用。
- `detect_model_context`：OpenAI 兼容 /models → Ollama /api/show → 内置型号目录；模型弹窗可自动检测，留空保存自动探测。
- 日志页/诊断卡片时间转本地。
- 验证：Rust 1833 passed / 10 ignored（+6）；tsc / vitest 625 / playwright 42 passed / 5 skipped；clippy 0 error。

### ✨ v0.73.6 - 超时语义拆分：TCP 连接 / 首字节 / 正文生成 ✅ (2026-10-26)

- 原因：非流式调用的「等待响应头」误用 `llm_connect_timeout_secs`，推理模型思考 15s 即被判连接失败。
- 修复：`send_with_response_timeout` 用首字节超时（默认 180s）等响应头；新增 `LLM_RESPONSE_TIMEOUT`（可重试 1 次）；后端连接超时默认 15→60。
- 回归：本地 TCP 只建连不回包 → 必须归类首字节超时。
- 验证：`cargo test --lib` 1828 passed / 10 ignored；clippy / fmt / guard 全绿。

### ✨ v0.73.5 - 幕前启动器移至右下角 ✅ (2026-10-26)

- `FrontstageLauncher` 从 `fixed top-4 right-4 z-50` 改为 `bottom-6 right-6 z-40`，不再遮挡页头按钮与 toast。
- 新增 Playwright 回归：1680px 日志页「复制」按钮 trial click（旧位置实测拦截、新位置通过）。
- 验证：playwright 42 passed / 5 skipped；tsc / vitest 625 全绿。

### ✨ v0.73.4 - E2E 任务固定 Ubuntu 24.04 ✅ (2026-10-26)

- `ubuntu-latest` 当天指向 Ubuntu 26.04，当前 Playwright 不支持 `ubuntu26.04-x64`，`e2e-check` 误红。
- `.github/workflows/build.yml` 的 e2e 任务显式 `runs-on: ubuntu-24.04`；经验入档 LESSONS 12。
- 验证：本地 playwright 41 passed / 5 skipped；应用代码零改动。

### ✨ v0.73.3 - 创世管理 Agent 熔断 salvage + 单调用回退 ✅ (2026-10-26)

- legacy genesis 的 Producer 熔断不再直接判死：已有黑板资产先落库，首章继续，后台 `spawn_producer_resume` 补齐世界/大纲/关系。
- 黑板无可用资产时 `producer_direct_fallback`（单调用 JSON）产出最小资产包（世界观/2 角色/关系/大纲/伏笔）。
- Producer `max_turns` 12 → 16；任务提示「写完必需资产立即 final」；熔断日志记录逐轮 action。
- 验证：`cargo test --lib` **1827 passed / 10 ignored**（+2 回归）；clippy / fmt / guard 全绿。

### ✨ v0.73.2 - CI 格式检查固定 rustfmt 版本 ✅ (2026-10-26)

- 现象：v0.73.1 推送后 Windows `rust-check` 在「Check Rust formatting」失败（16 处中文注释 diff），本次未改任何 `.rs`。
- 根因：CI 每次安装当日最新 nightly rustfmt（Windows 当天为 2026-10-25 版），`wrap_comments` 算法变化；属于工具链漂移。
- 修复：CI 与 `.githooks/pre-commit` 固定 `nightly-2026-10-05`；`AGENTS.md` / `TESTING.md` 记录版本；LESSONS 经验 11。
- 验证：`cargo +nightly-2026-10-05 fmt -- --check` ✅；应用代码零改动。

### ✨ v0.73.1 - 模型超时设置回到「模型」页签 + 设置页健壮性修复 ✅ (2026-10-26)

- `GeneralSettings` 新增 `timeouts` 区段：超时面板从「写作」页签拆出，五个超时项与 onBlur 保存逻辑不变。
- `Settings` 模型页签新增「超时」子页签（管理 / 路由模拟 / 健康 / 超时）；`timeout`/`timeouts` 深链直达。
- `WorkflowSettings` 对 `list_workflows` 返回非数组时用 `Array.isArray` 兜底：不再整页被错误边界替换为「应用出错」。
- `docs/USER_GUIDE.md` 同步设置页标签结构，删除已不存在的「通用设置」页签描述。
- 验证：tsc ✅ / vitest 625 passed / playwright **41 passed / 5 skipped**（+2 回归）/ prettier ✅。

### ✨ v0.73.0 - 后台 LLM 链条效率改造（Laya 全线不采用） ✅ (2026-10-15)

- 盘点：`docs/audits/2026-10-15-decision-points-inventory.md`（60+ 判断环节 + Laya 实测矩阵 + 改造判定）。
- ①`memory/ingest` 同内容结果复用（同故事+指纹，TTL 900s，命中 0 次 LLM；指纹变即不复用）。
- ②IngestPipeline Step2/Step3 `tokio::join!` 并发（三连 → 两轮）。
- ③提交链「摘要 + mini review」合并为一次调用（`chapter_commit_digest`；失败回退两步；连续失败 3 次熔断）。
- ④`life_status` 扫描去重（同故事/章/指纹 300s 内一次；`revive` 清备忘）。
- 验证：`cargo test --lib` 1826 passed / 10 ignored（+10）；clippy / fmt / guard / 前端门全绿。
- **未关闭**：真机端到端未复跑（不得宣称真机耗时已下降）。

### ✨ v0.72.3 - 真机换模复测工具链 + 换模决策入档 ✅ (2026-10-15)

测试与文档版（产品行为仅一处 `pub(crate)`）：

- `ProbeLlm` **三档路由**（`CreativeWriting`→创作 / `WorldBuilding|Analysis`→工具 / `Proofreading|Editing`→编辑）
  ——旧版只认 `TaskType::Editing`，编辑调用实际全打到创作档（旧「发现 b」即此假象）；
- `build_adapter` 连接超时 10s→60s（对齐生产；10s 会误杀本地模型大提示词的非流式调用）；
  gate 记录读取加 10s 轮询（detach 写时序假象）；
- 新探针 `real_machine_probe_role_model_viability`（每档直连跑 连通/章纲/编辑裁决 矩阵）+
  `STORYMOSS_PROBE_TOOL_MODEL` / `STORYMOSS_PROBE_EDITOR_MODEL` 覆盖；
- `e2e/mock-tauri.ts` 补 `check_update`/`get_current_version`（`useUpdater` 5s 自动检查在慢机下
  让「无 console 错误」断言偶发红——既有 flake 修掉）；
- 报告 `docs/audits/2026-10-14-real-machine-probe-report.md` 修正发现 a/b 归因 + §五 换模决策 + §5.6 换档后复测。
- **换档后复测**：章纲 1835 字 / 卷纲 ✅ / 质量门完整裁决 + 落库 ✅ / 续写 1515 字 + 检索 + 手法 ✅。
- **验证**：Rust 1816 passed / 10 ignored；clippy / tsc / vitest 625 / playwright 39 / fmt / prettier / guard 全绿。
- **未关闭**：新编辑档打分偏宽待判官一致率数据；「合同兑现 0.00」待单查；发现 c/d 未修。

### ✨ v0.72.2 - 真机功能探针 + 官网换实拍 ✅ (2026-10-14)

- 新增 `agency::real_machine_probes`（真机库副本 + 真机模型，写作/编辑档按 TaskType 路由）：
  续写（检索块 + 手法落库 + 质量门）/ 卷纲 + 章纲注入契约 / 重规划预览不落库
- `life_status` 真机探针加数据形态守卫（真机故事已重写为 3 章）
- 真机结论与四个发现见 `docs/audits/2026-10-14-real-machine-probe-report.md`
- 官网三张截图换真机实拍（幕前写作 / 幕后故事库 / 知识图谱-记忆健康）+ 文案同步
- 验证：Rust 1816 passed / 9 ignored（+3 ignored）；官网 25 passed / tsc / build ✅
- **未关闭**：发现 a/b 需换模型复跑；c（仪表盘窄屏竖排）/d（图谱画布不渲染）未修

### ✨ v0.72.1 - 文档与官网同步（无代码变更） ✅ (2026-10-14)

- 专题文档：FEATURES 新功能补充 / CREATION_FLOW 增补与更正 / MODULE_CHARTER agency 行与子模块登记 /
  TROUBLESHOOTING 新排查 / KIMI 版本 / USER_GUIDE 头部
- 审计：Sherpa「落地状态」表（八项→版本，P2-8 未落地）、ai-novel「落地状态补记」、project-review
  治理注记、laya 引用修正；16 份历史快照加「历史快照」横幅；ARCHITECTURE 顶部补八条版本注记
- 官网：新增「长篇」区块（按需检索/卷纲/改稿不漂/跨拍守卫）+ 修正「五维审查/模式卡/四级评分者」
- 验证：Rust 1816 passed / 6 ignored 不变；官网 vitest 25 passed（+1）、tsc/build/prettier 全绿
- **未关闭**：官网截图仍为 2026-07 旧版（需运行应用重截）

### ✨ v0.72.0 - 人类语料校准（Sherpa 借鉴 P2-7） ✅ (2026-10-14)

- `resources/voice_corpus/`（6 部 PG 公版中文小说、各 2 万字符 + 来源/许可说明）+
  `human_voice::corpus_calibration` 探针（ignore；逐篇命中与 SD/CV 分位；可落 JSON）
- `FLAT_RUN_LEN` 3→4（人类语料 5/6 篇命中「恰好 3 句」、机器腔样本该规则零命中）；
  句长离散度指标与发现门解耦（`SD_MIN_PARAGRAPH_SENTENCES=3`，防指标漂移）
- 报告 `docs/audits/2026-10-14-human-voice-corpus-calibration.md`（含未动规则理由：
  语气词规则不放宽、段落 CV 合取承重）
- 验证：Rust 1816 passed / 6 ignored（+1 ignored）；机器腔探针命中不降（5 条）、人类对照 0 误报；
  clippy/fmt/guard/tsc/vitest 全绿
- **未关闭**：明清白话 ≠ 现代网文语域（下限参照）；未断言人类命中率上限；探针不进 CI
- **Sherpa 借鉴清单状态**：P0-1 检索接线、P0-2 纲层重规划、P1-3 卷/弧层、P1-4 判官一致率、
  P1-5 手法回灌、P2-6 稳定性回归门、P2-7 语料校准、P2-9 概念体检**全部落地**；P2-8（投稿/
  有声就绪包）按审计文档触发条件（作者有分发渠道或明确要求）待启

### ✨ v0.71.0 - 长篇稳定性回归门 + 创世概念体检（Sherpa 借鉴 P2-6/P2-9） ✅ (2026-10-14)

- `agency::serial_harness`：同场景四拍串联（死亡落库 / 死亡重演被拦 / 物品归属被拦 /
  知识越界被拦；违规稿不落库、合规稿落库、死亡状态仍在）+ 守卫测试
- `agency_problem_logline` 三问（张力/赌注/心理）+ `split_logline_diagnostics`
  （advisory 只记日志、旧格式不误伤）+ registry 契约测试
- 验证：Rust 1816 passed / 5 ignored（+3）+ 守卫 2 项；前端未改动；clippy/fmt/guard/tsc 全绿
- **未关闭**：真机未复跑；harness 测回路非文笔；诊断依赖模型遵循格式且只进日志
- 后续：v0.72.0 语料校准（P2-7）

### ✨ v0.70.0 - 卷/弧中层计划：VOLUME 合同（Sherpa 借鉴 P1-3） ✅ (2026-10-14)

- 新模块 `story_system::volume_plan`：卷纲存 `story_contracts`（VOLUME；同卷号原地更新 /
  version 递增）、`volume_overview` 三态状态机、`render_volume_block_for_chapter` 注入块
- `AgencyCoordinator::generate_volume_plan`（Producer JSON + 新资产
  `agency_volume_planner_system.md`；卷号/起始章以请求为准）
- 章纲生成新增 `volume` 变量（`scene_outline.md` `{{#if volume}}` 条件块）；指南针规模接卷；
  命令 `volume_plan_overview` / `generate_volume_plan`；维护页「卷纲」页签 + 合同页展示
- 验证：Rust 1813 passed / 5 ignored（+6）；vitest 625（+3）；clippy/fmt/guard/tsc/playwright 全绿
- **未关闭**：真机未复跑（不得宣称中观计划已在真机生效）；卷纲不可手改；章号顺延不重编号卷范围
- 后续：v0.71.0 长篇稳定性回归门 + 创世概念体检（P2-6/P2-9）、v0.72.0 语料校准（P2-7）

### ✨ v0.69.0 - 作者裁决回灌每拍手法池（Sherpa 借鉴 P1-5） ✅ (2026-10-14)

- 手法池稳定 id（`Technique{id,label,text}`）；V147 `beat_technique_log` 每拍一行
- `agency::technique_feedback`：时间窗归因（≤1h、agent_type=writer）、统计、重置
- `human_voice::choose_technique_index`（纯函数）：样本<5 基准轮换 / 优选已被接受 /
  避开已被证明不佳 / 跳过近期用过
- 接线：`write_beat_once` 选招传 prompt（`render_writer_user_prompt_with_technique`）；
  Append/NextChapter 落库；`agency_learning_overview` 增统计；`agency_reset_technique_stats`；
  学习中心「章法偏好」区块
- 验证：Rust 1807 passed / 5 ignored（+10）；vitest 623（+1）；clippy/fmt/guard/tsc/playwright 全绿
- **未关闭**：真机未复跑（不得宣称作者偏好已真正改善续写）；归因时间窗近似；modify 未产生
- 后续：v0.70.0 卷/弧中层计划（P1-3）、v0.71.0 长篇稳定性回归门 + 概念体检（P2-6/P2-9）、
  v0.72.0 语料校准（P2-7）

### ✨ v0.68.1 - v0.68.0 的 CI 收尾（分章切换用例超时加固，仅测试） ✅ (2026-10-14)

- `FrontstageApp.split-auto-switch.test.tsx`：`configure({ asyncUtilTimeout: 5000 })` +
  三处随例等待 5s → 10s（Linux CI 时序抖动；v0.67.0 构建与本地重复跑均全绿）
- 验证：vitest 622 passed / 3 skipped；重复跑 3 次全绿；tsc / prettier ✅；未改 Rust
- **未关闭**：v0.66.0 / v0.68.0 的 tag 构建未产出安装包（不污染 latest.json）；以本版为发布版本

### ✨ v0.68.0 - 判官一致率（Sherpa 借鉴 P1-4） ✅ (2026-10-14)

- V146 `editor_gate_records`：每次 gate 判定落一行（outcome/verdict/score/weighted/
  dimension_scores_json/findings_json 含 evidence；`evaluate_gate_impl` 三条路径共用）
- `agency::editor_agreement`：引用幸存判定（确定性；char-bigram 包含率 ≥0.8、引用 ≥6 字；
  每章取最新记录）+ `human_signals` 修改率对照；`agency_eval_overview` 新段 +
  AgencyEval「判官一致率」卡（总采纳率/阻断命中/命中密度/每章表）。只报不改，不参与门限
- 验证：`cargo test --lib` 1797 passed / 5 ignored（+5）；vitest 622（卡渲染）；clippy 0 error /
  fmt / guard / tsc / playwright 39 passed / 5 skipped 全绿
- **未关闭**：真机未复跑（≥3 章后人工核对 1 样本）；误报维度待后续；一致率只报不改
- 后续（审计文档 P1-5/P1-3/P2）：作者裁决回灌每拍决策、卷/弧中层计划、长篇稳定性回归门等

### ✨ v0.67.0 - 纲层失效与局部重规划（Sherpa 借鉴 P0-2） ✅ (2026-10-14)

- `recompute`：`KIND_CHAPTER_OUTLINE`（**刻意不入 `ALL_KINDS`**：计划不是物料、不参与后台
  自动重算）+ `mark_stale_kind`/`clear_stale_kind` + `should_auto_recompute` 过滤非物料类
- 新模块 `agency::outline_replan`：`chapter_outline_candidates`（复用
  `chapter_plan_from_scene_outline`，手写大纲不误伤）/ `mark_outline_stale_for_edit`
  （确有下游章纲才标记，from=编辑章+1）/ `preview`（≤3 章新纲、不落库）/
  `apply`（只落库勾选条目；卡块保留；确认到第 M 章后标记清理后重标 M+1，全清才清除）
- `update_scene` 覆盖已有正文且确有下游章纲时标记；命令三件（preview/apply/dismiss）+
  维护页中文标签、新旧章纲对照对话框（默认全不勾选）、「忽略」；物料重算起始章与计划层解耦
- 验证：`cargo test --lib` 1792 passed / 5 ignored（+4）；vitest 622 passed / 3 skipped（+2）；
  clippy 0 error / fmt / guard / tsc / playwright 39 passed / 5 skipped 全绿
- **未关闭**：真机端到端未复跑；重规划手动触发不自动改写；每轮上限 3 章
- 后续：v0.68.0 判官一致率（Sherpa 借鉴 P1-4）

### ✨ v0.66.0 - 续写检索接线（Sherpa 借鉴 P0-1） ✅ (2026-10-14)

- 新增 `src-tauri/src/agency/retrieval.rs`：`build_retrieval_query`（节拍卡 → ≤200 字查询）+
  `render_retrieval_block`（排除当前章、score 降序同章去重、≤4 条 × ≤240 字、块 ≤1200 字、
  摘录「【】」→「「」」）+ `fetch_retrieval_block`（embed → `ports::VectorStore::search`，
  失败静默降级；`text_search` 前缀 LIKE 中文召回不了弃用）
- `AgencyCoordinator`：`try_state` 生产取库 + `#[cfg(test)] for_test_with_store` 注入；
  注入点在 `write_beat_once` 的 `continuity_blocks` 生成后、`render_parts` 前（Bundle 区受保护段，
  prompt 顺序契约不变）；开关 `AppConfig::continue_retrieval_enabled`（默认开）
- 验证：`cargo test --lib` 1788 passed / 5 ignored（+8：7 单测 + 召回探针 + coordinator
  注入/降级）；clippy 0 error / fmt / guard ✅；前端未改动（vitest 620 / playwright 39 沿用基线）
- **未关闭**：真机端到端未复跑（真机探针：≥10 章的书 + 远距离细节关键词，观察命中与
  token/延迟增量）；本地哈希 embedding 召回有限；无相关性阈值过滤（块头约束 + 字数上限控制）
- 后续（审计文档 P0-2/P1-4 已排期）：v0.67.0 纲层失效与重规划；v0.68.0 判官一致率

### ✨ v0.65.4 - v0.65.3 的 CI 收尾（用例隔离） ✅ (2026-10-09)

- v0.65.3 的 tag 构建挂 `frontend-check`：新增用例 Linux 红 / macOS 绿，根因是用例隔离
  （幕前 store 模块级单例，上一个用例的正文让新用例的断言提前通过）
- `FrontstageApp.latest-chapter.test.tsx`：`beforeEach` 复位 store；首次交互等候选出
- 验证：vitest 620 passed / 3 skipped；tsc ✅；重复跑 3 次稳定绿；pre-fix 代码下该用例仍红

### ✨ v0.65.3 - 幕前「续写后正文消失 / 章节点不开」真机缺陷修复 ✅ (2026-10-09)

- 症状（真机《帝国的烟火》）：续写后屏上续文消失 / 重启后进最新第 3 章续文又在 /
  点开第 2 章再点第 3 章打不开。日志留痕三处独立缺陷，逐条修
- 懒加载守卫（`lazyLoadingChapterIdsRef`）只 add 不 delete → 在途去重 + 可重试
  （结束即释放、重取而非缓存；`opts.lazyLoadRetried` 中止递归，防死循环契约不变）
- `RichTextEditor` 外部同步以**章 id 为文档身份**：切章优先于「有焦点不写」「Tab 接受后 30s
  不写」两道守卫，也不受 1s/3 次熔断计数影响；同章后台同步照旧让位于守卫
- `selectChapter` 不再无条件清空幽灵：`isGhostDeliveredInContent`（整体/前缀或幽灵结尾）
  判定已随新章正文呈现则清空，否则保留 + 顶栏提示（Tab 接受 / Esc 放弃）
- 验证：vitest 620 passed / 3 skipped（+11）；tsc ✅；playwright 39 passed / 5 skipped ✅；
  未改 Rust（沿用 1780 passed 基线）；回归探针修复前逐条为红

### ✨ v0.65.2 - 主续写 system 提示词补文笔准则 ✅ (2026-10-08)

- 核对链路发现：主续写路径的 system 是 `CONTINUE_BEAT_SYSTEM`（assembly.rs 内联常量、
  用户不可覆盖），非 `agency_lead_writer_system` → 补第 7 条文笔（人类文笔基线）+ 对照示例
- `DRAMA_BEAT_SYSTEM` 按剧本语域补第 6 条：情绪用可见动作与台词演；台词允许语气词与重复「说」
- 契约 2 项；行数上界 19→24（仍设界防膨胀）

### ✨ v0.65.1 - v0.65.0 收尾（叙事架构层 + 改写纪律） ✅ (2026-10-08)

- `agency_outline_planner_system` 写入叙事架构层：回声测试、因果松动一次、不要预支答案、
  不做「理解+接受+成长」三脚架收束、关系网稀疏、主题不直说、至多一条斜向呼应的次线
- `writer_rewrite` 写入删优于加的改写纪律（不得更长/更华丽，保留具体细节）
- 契约测试 `test_v0650_human_voice_doctrine_in_prompts`：六个提示词必须携带文笔基线要素

### ✨ v0.65.0 - 人类文笔基线（sepia 方法落地） ✅ (2026-10-08)

- 新增 `story_system::human_voice`（确定性 0 LLM）：只收跨语言/跨模型世代方向一致的形态
  （句长离散度、语气词缺失、情绪具身化独大、连词堆叠、双音节填充、花式对话标签、抽象包装、
  段落过匀），全部 advisory + 量化指标；方向矛盾项（标点密度/平均句长/段落数/词汇多样性）不入规则
- 写作端：每拍提示词注入 7 条固定准则 + 8 条手法池按篇幅轮换（Select, don't accumulate）；
  `writer_system` 追加不受用户覆盖影响的常驻准则；agency 两个写作角色提示词同步
- 审查端：editor 上下文新增【人类文笔基线】机器检出块 + 诊断纪律（分组核查/引用原文/白名单/优先删换）
- 校准：`prose_lint` 的「不是…而是」改为聚集（≥2 处）才报；`anti_ai` 修正三处反向判定
  （平直命名情绪不是缺陷、重复「说」是常态、感官密度低不是 AI 指纹），并修复「」引号对话漏检
- 验收探针：机器腔样本命中 5 条 / 人类腔样本 0 误报；句长 SD 6.24 对 14.97、语气词 0 对 4

### ✨ v0.64.12 - 自动后台重算 + 指纹感知 ✅ (2026-10-08)

- V145 摘要指纹（提交时写）+ `recompute_scoped` 指纹感知：只重算正文变过的章/段
- 提交防抖后自动触发（后台闸门 + 并发去重 + 12 章上限 + 开关），手动入口保留

### ✨ v0.64.11 - 物料失效重算 + 关系归一 + 摘要失败可见 ✅ (2026-10-08)

- V143 物料失效标记 + `recompute_from`（章节摘要/分层摘要/快照/关系支撑审计）+ 维护页页签
- V144 关系归一列（受控词表 + 标志位）接冲突阶梯与关系不变量；按 evidence 撤回幽灵关系
- 摘要与快照的所有失败路径入质量债（真机第 9 章空摘要、段摘要 0 行不再静默）

### ✨ v0.64.10 - 冲突升级/衰减：同一对峙不得连拍复述 ✅ (2026-10-08)

- `ConflictStage` 四阶梯 + `compile_beat_card_located_prev`（Append/observe/批量接入）
- 探针缺口：「冲突未升级」「冲突原地复述」（bigram 相似度）
- 真机探针：真机第 10 章正文连编译两拍 Press → Escalate

### ✨ v0.64.9 - 续写重演修复 + 投影 writer 恢复落库 ✅ (2026-10-08)

- F1 章纲合并（`_existing_outline` 终于被用上）／F2 兜底「下一拍」不落库不采信
- F3 只剥卡块形态的章纲提取／F4 新章（自动分章）补章纲并落库为前缀
- `normalize_delta_items`：state/index 投影兼容 KG 实体/关系形态，真机 250 行记忆落库
- 真机探针扩展：真机 commit 产物跑两个 writer 全部成功

### ✨ v0.64.8 - 称号幻影行随死者一并排除 ✅ (2026-10-08)

- `life_status::dead_names` 复用 `resolve_character_id` 解析策略扩展已死名单
- 真机 dead 名单：`[公主, 明成公主, 苏会山, 镇北王]`

### ✨ v0.64.7 - 死人不得复活：角色生死状态持久化 ✅ (2026-10-08)

- V142：`characters.life_status` / `death_chapter` + 按章序扫描正文回填（KG `status=Dead` 兜底）
- `utils::death_text` / `db::character_life` / `story_system::life_status` 三层落地，判定只有一份
- `auto_commit` / `update_scene` 整章即时刷新；`beat_card` cast 与下一拍排除已死
- 角色卡注入「已死（第 N 章），不得作为活人行动」；单调写回 + 人物页一键改判（假死情节）
- 真机验收探针（库副本）通过：明成公主不再进 cast、在 dead 名单、角色卡带标记

### ✨ v0.64.6 - 人物称呼归一 ✅ (2026-10-07)

- [x] **V140 别称表** `character_aliases`（UNIQUE(story_id, alias)）+ 仓库。
- [x] **建行前解析**：精确名 → 别称表 → 称号形态（`same_person` 新增「称号+名」形态 + 词表扩充到古代常见称谓）。
- [x] **命中即合并**：六个引用面改线 + 关系/场景关联去重 + 正文名字 token 改写 + 保留行空字段补齐。
- [x] **抽取归并**：prompt 增「人物称呼归并」段与 `aliases` 字段（字/号/官称靠它）。
- [x] **V141 启动迁移**：存量同名行按形态合并（幂等）。
- [x] **本机数据修复**：三对幻影合并 + 别称登记（备份保留）。
- **未关闭**：抽取质量决定字/号归并质量；同名多候选不猜。

### ✨ v0.64.5 - 同章重复续写不落 commit ✅ (2026-10-07)

- [x] **根因**：`UNIQUE(story_id, chapter_number)` × `init_commit` 的 INSERT → 同章第二次起自动提交第一步失败。
- [x] **修复**：`SceneCommitRepository::{get_by_story_chapter, upsert_pending}`（复用行 + 重置 pending + 刷新挂载 + 清空派生字段）；`init_commit` 与命令层幂等。
- [x] **用例**：同章复用/换章独立/重置清字段/挂载刷新共 3 项。
- **未关闭**：本机第 2 章 commit 待下次保存重算；真机端到端未复跑。

### ✨ v0.64.4 - 模型失败可见性 + 探测超时韧性 ✅ (2026-10-07)

- [x] **写入器不再伪装错误**：模型/网关失败立即带原因失败（此前吞成空文本 → 报「过短（0 字符）」且白跑一次回退）。
- [x] **探测超时韧性**：探测超时的候选若已是最后一个，不再跳过而真打一次（`should_attempt_after_probe_timeout` + 用例）。
- [x] **流式预览守卫**：`StreamOutput` 渲染前合并悬挂闭合引号。
- [x] **含 v0.64.3**：下引号孤行根除（句读切分收尾符归属 + 段首并回 + V139 存量迁移）；v0.64.3 未上传安装包。
- **未关闭**：模型端点需用户自行恢复（两个自建不可达 + 远程 key 401）；真机端到端未复跑。

### ✨ v0.64.3 - 下引号孤行根除（未发布，内容并入 v0.64.4）

- [x] **句读切分**：句末标点后紧跟的收尾符归属本句（段首孤引号的源头）。
- [x] **段首并回**：`mergeLeadingClosingPunctParagraphs`（前端）+ `TextUtils::merge_leading_closing_punct_paragraphs`（Rust），方向性收尾符限定、实体形态覆盖。
- [x] **路径统一**：`autoFormatText` 三条路径 + `textToParagraphsHtml` 走「孤段 + 段首」合并。
- [x] **V139 存量迁移**：已入库章节下次启动自动修好（幂等）。
- [x] **真机验收**：库内 2 处段首孤引号 → 修复后 0 处。
- **未关闭**：需新版本启动触发迁移；真机端到端未复跑。

### ✨ v0.64.2 - 续写人物关系错乱修复 ✅ (2026-10-07)

- [x] **配偶推导扩散**：`kin.contains("配偶")` 整串匹配 → 逐段匹配（同段含对方姓名 + 配偶信号），去掉 `（配偶向）` 内部标记泄漏。
- [x] **落库覆盖过宽**：`persist_inferred_relationships` 改为只修脏（叔/姑/侄）或填空，既有父子 / 兄妹 / 同僚不被改写。
- [x] **关系不变量**：`sanitize_relations` / `sanitize_bundle_relations` 覆盖两条注入路径；被拦下行入质量债 `continue_relations`。
- [x] **守卫缺口入账**：探针遗留缺口入质量债 `continue_probe`（此前只打日志）。
- [x] **本机数据修复**：32 行误写夫妻 → 回填 6 / 删除 26；幻影人物「景亲王江顾然」清除。
- **未关闭**：运行中的 0.64.1 需升级到本版才会生效；第二章正文错乱台词待作者决定是否重生成；同名重复角色行未合并；真机端到端未复跑。
### ✨ v0.64.1 - 发布链路恢复 ✅ (2026-10-07)

- [x] **0.64.0 上线确认**：latest.json=0.64.0，四个安装包全 200（含补齐的 `.deb`）；macOS 公证随协议签署解除。
- [x] **landing 兜底版本** 0.58.0 → 0.64.0（最近一次确认在线版本）。
- [x] **分章用例加固**（waitFor 显式 5s）＋ v0.60.0–v0.63.0 补推 GitHub。
- **未关闭**：真机端到端复跑（三把尺子 + 长篇 10+ 章）。

### ✨ v0.64.0 - 运行维护页 + 声明式投影路由表 ✅ (2026-10-06)

- [x] **P3-F 声明式投影路由表**：产物 × writer 纯数据表；注册顺序/状态键派生；路由摘要入日志；6 项契约测试。
- [x] **UI 缺口补齐**：幕后「运行维护」页四 Tab（质量债 / 待确认 / 文风偏好 / 成本）+ 文风偏好管理命令。
- [x] **CI 修复**：`clippy::redundant_comparisons` 阻塞 v0.63.0 发布；`cargo clippy` 纳入每版验证。
- **未关闭**：真机端到端复跑；网站发布待本版 tag 跑通后核对 latest.json。

### ✨ v0.63.0 - 工程纪律（P0–P3 收官）✅ (2026-10-06)

- [x] **P3-A** 质量债台账（V138）：降级/未解决问题入账 + 建议回收窗口 + 结清/忽略命令。
- [x] **P3-C** 检查点（每 10 章快照）+ 时间旅行查询 `query_story_as_of`。
- [x] **P3-D** 终局指南针（确定性派生 + 续写注入）。
- [x] **P3-B** 待确认队列（V138，规则类新增物）+ 确认/拒绝命令。
- [x] **P3-E** 三把尺子组合契约测试。
- [ ] **P3-F** 声明式投影路由表：未实施（架构级重构，留待后续）。
- [ ] 前端 UI（质量债/待确认/成本/文风偏好四处的界面）：后端命令已就绪，待接。
- **未关闭**：真机三把尺子端到端复跑；网站发布待 Apple 公证解阻。

### ✨ v0.62.0 - 文本质量与成本 ✅ (2026-10-06)

- [x] **P2-A** `prose_lint` 确定性两档规则 + 接入 commit/editor_qc。
- [x] **P2-B** V137 `style_preferences` + 防抖提炼 + 续写注入【作者文风偏好】。
- [x] **P2-C** 伏笔 evidence/strength/subtlety/链 + 单章上限 5 + 注入话术窗口分档。
- [x] **P2-D** `llm::cost` 聚合 + 阈值提示 + 零增量计费盲区哨兵 + 命令。
- **进行中**：P3 工程纪律（质量债 / 新增物审批 / 检查点与时间旅行 / Compass / 三测试套件）。

### ✨ v0.61.0 - 分层记忆金字塔 ✅ (2026-10-06)

- [x] **P1-A 语义摘要**：commit 摘要 LLM 化（100-150 字），解析拒绝 JSON/过短/过长，失败回退截断。
- [x] **P1-B 段摘要 + 全书纲要**（V136）：每 10 章一条段摘要，段数 ≥3 生成全书纲要，commit 后台补齐。
- [x] **P1-C 自适应窗口**：10 / 5 / 3 章窗口按书长切换；长篇续写注入【故事纲要】。
- [x] 契约测试 10 项（窗口/段数学/幂等 upsert/纲要块/摘要解析与回退）；全量 Rust 1653。
- **进行中**：P2 文本质量与成本（prose_lint / 风格逆向学习 / 伏笔增强 / 预算哨兵）→ P3 工程纪律与三测试套件。

### ✨ v0.60.0 - 三把尺子：知识边界 / 物品归属 / 改稿级联影响报告 ✅ (2026-10-06)

- [x] **P0-1 知识边界**（V135 `story_timeline_events` + `character_knowledge_log`）：世界真相/读者认知/揭示状态双栏；ingest `knowledge_updates` 修 secrets 冻结断链；续写注入信息差禁令（计划内豁免）+ 泄密探针 + editor_qc 疑点清单。
- [x] **P0-2 物品归属**（V135 `item_holdings`）：持有者账本 + 续写【在场物品】+ 归属矛盾探针（当场转手 / 遗失物再现豁免规则）。
- [x] **P0-3 级联影响报告**（V135 `cascade_impacts`）：re-ingest 后自动影响分析 + LLM 冲突扫描 + `CascadeImpactDetected` 事件 + 4 命令 + 幕后「级联中心」；只报告不改写后文。
- [x] 契约测试 15 项（含帖主测试③「改第 3 章 → 第 7 章冲突」）；全量 Rust 1643 / 前端 590。
- **进行中**：P1 记忆质量（语义摘要 + 分层金字塔 + 自适应窗口）→ P2 文本质量与成本 → P3 工程纪律与三测试套件。

### ✨ v0.59.4 - 发布纪律门禁与网站链路修复 ✅ (2026-10-06)

- [x] `docs-guard`：tag 推送机械校验 8 份必需文档（README/CHANGELOG/AGENTS/PROJECT_STATUS/ROADMAP/ARCHITECTURE/TESTING/USER_GUIDE）。
- [x] 补齐 ARCHITECTURE.md v0.59.1–v0.59.3；landing 兜底回退 0.58.0。
- **未关闭（需人工解阻）**：签署 Apple 开发者协议 → 重跑 macOS 构建 → upload-to-website，线上才会出现 0.59.x 与 `.deb`。

### ✨ v0.59.3 - 手写大纲不再被机器改写 ✅ (2026-10-06)

- [x] V134 source 列 + 三条写入路径分流（materialize 不覆盖 / ingest 不追加 / 用户保存打标）；机器来源仍可精炼。
- [x] 删死模块 hybrid_search.rs 与 capability 死权限 http:default。
- **未关闭**：真机续写；withGlobalTauri + CSP；FTP 明文；Agency↔agents 环依赖与 coordinator 拆分；llm_calls 保留；src-server CI。

### ✨ v0.59.2 - 修静默清空、清死代码、归档旧文档 ✅ (2026-10-06)

- [x] 载入期空文档保护（含 `isEmptyEditorHtml` 单测与 E2E 复现）；JSON 尾随逗号换行形态修复。
- [x] E2E 提升为阻塞门；删除零引用扩展/孤儿 hook；根目录陈旧 .md 归档 33 份；landing SRI。
- **未关闭**：真机续写；src-server CI 覆盖；withGlobalTauri/CSP；FTP 明文；story_outlines 覆盖语义；Agency↔agents 环依赖。

### ✨ v0.59.1 - 构建修复：对齐新版 nightly rustfmt ✅ (2026-10-06)

- [x] 整仓按新版 nightly 的注释折行规则格式化（106 文件，无逻辑改动），恢复 CI 格式门。
- **未关闭**：浮动 nightly 仍会漂移（CI 红时按 CHANGELOG 指令重跑 fmt）。

### ✨ v0.59.0 - 验收证据链、数据层治理与续写质检闭环 ✅ (2026-10-06)

- [x] CI：`cargo test --lib` 恢复阻塞；新增网关故障注入测试 + golden 续写 harness（`#[ignore]`）；新增幕前续写 E2E spec。
- [x] 迁移治理：checksum（V132）+ 集合水位线；迁移目录剔除 target 构建产物；V133 六个索引；故事删除级联；活动日志 30 天剪枝。
- [x] 续写质检闭环：QC 事件带 mode/chapter；幕前「按审查意见修订本章」；后台 ingest/QC 纳入预算与取消传播。
- [x] 安全/发布：server JWT/DEV_UPGRADE 缺省加固；导出 ZIP 默认剔除 API key；发布白名单补 .deb。
- [x] 工程：AGENTS.md 瘦身、FrontstageApp 保存链 hook、全面检视报告落盘。
- **未关闭**：真机续写未复跑；载入期空保存竞态（E2E 门禁暂留非阻塞）；src-server CI 覆盖；golden 基线需真机。

### ✨ v0.58.0 - 戏剧工艺 + 短剧格式 ✅ (2026-08-29)

- [x] `SceneBeatCard.change_delta`；`CONTINUE_BEAT_SYSTEM` 原地踏步范例；编辑审计 impact/fix。
- [x] 复述近文且未兑现改变项才探针 gap；旁白不误杀。
- [x] V131 `story_format` 默认 novel；`DRAMA_BEAT_SYSTEM`；幕后长篇/短剧选择。
- **未关闭**：真机创世/续写/短剧；不得宣称续写质量已修复。不分镜。

### ✨ v0.56.2 - 下引号不再单独成段；编辑审计顶栏不再报失败 ✅ (2026-08-28)

- [x] 悬挂闭合引号合并跳过全角缩进；空行/存量 HTML 并回上一句。
- [x] 后台审查 fail-open 不占顶栏失败文案。
- **未关闭**：真机须再打开该章或再续写；不得宣称续写质量已修复。

### ✨ v0.56.1 - 拆人探针认抱衣角；死人不得再用眼睛锁定 ✅ (2026-08-28)

- [x] 独立出现的两个称呼即拆人；死人目光/锁定缺口。
- **未关闭**：真机须从「飞身扑上」再跑；不得宣称续写质量已修复。

### ✨ v0.56.0 - 续写导演锁 / 管理 Agent 必写人物关系 ✅ (2026-08-27)

- [x] 拍前 `continue_director` 一人一号 + 近文亲缘；主创仍 `complete()` 零工具。
- [x] 探针拦拆身 / 亲缘写反；冻结含锁。
- [x] 管理 Agent 写角色后 upsert `character_relationships`；空表 `ensure_relationships`。
- **未关闭**：真机须从「飞身扑上」再跑；不得宣称续写质量已修复。角色表脏行仍不自动删除。

### ✨ v0.55.0 - 资产渐进展开 / 续写冻结 / 短操作合同 ✅ (2026-08-25)

- [x] Producer/Editor catalog 名+一行；`asset_read` 按名取全卡。续写零工具。
- [x] `write_beat_once` 冻结节拍卡/阵容，返回后解冻。
- [x] `CONTINUE_BEAT_SYSTEM` 短合同 + 三条对错范例。
- **未关闭**：真机创世/续写；不得宣称 JSON 熔断或续写质量已修复。

### ✨ v0.54.0 - Agency ToolLoop 原生 function calling ✅ (2026-08-25)

- [x] ToolLoop 发角色白名单 JSON Schema；原生 `tool_calls` 优先，文本 JSON 回退。
- [x] 续写 `write_beat_once` / `assemble_continue_beat` 不带 tools。
- **未关闭**：真机创世/资产路径；不得宣称 JSON 熔断或续写质量已修复。第二至四期已在 v0.55.0 落地。

### ✨ v0.53.6 - 已写完的行刺/死亡不再被续写重演 ✅ (2026-08-25)

- [x] 死人退出行动阵容；已完成高潮不再当下一拍；探针拦重演。
- **未关闭**：须用「飞身扑上」同一开头再跑真机；不得宣称续写质量已修复。

### ✨ v0.53.5 - 大纲重写确认框（确认 / 取消 / 重写） ✅ (2026-08-25)

- [x] 含大纲的按正文重写不立即落库，幕前可编辑。
- [x] 确认才写入；取消废弃；重写按原指令再生成。
- **未关闭**：原句真机；不得宣称续写质量已修复。

### ✨ v0.53.4 - 「写后续的故事大纲」不进续写正文 ✅ (2026-08-24)

- [x] 写/生成宾语是大纲时 `looks_like_asset_refresh_shape` 为真，覆盖续写兜底。
- [x] 「写后续」「按照故事大纲写后续」「重新生成下一章」仍不是本作业。
- **未关闭**：原句真机；不得宣称续写质量已修复。

### ✨ v0.53.3 - 按正文重写大纲幕前弹出落库预览 ✅ (2026-08-24)

- [x] 落库摘要带回【故事大纲】【场景大纲】；幕前弹「已按正文重写设定」。
- [x] 「后续 / 接下来 / 下一」从章末往下写，禁止复述开场。
- **未关闭**：原句真机弹窗；不得宣称续写质量已修复。

### ✨ v0.53.2 - 键值散文与场景大纲按正文重写 ✅ (2026-08-23)

- [x] 无花括号 `story_outline:` / 中文冒号 `scene_outline：` 解析落库。
- **未关闭**：原句真机；不得宣称续写质量已修复。

### ✨ v0.53.1 - 按正文重写不再丢对象 JSON ✅ (2026-08-21)

- [x] `story_outline` 对象走 `normalize_outline`；中文键；散文 salvage。
- **未关闭**：同一句真机；不得宣称续写质量已修复。

### ✨ v0.53.0 - 按正文重写生产资产 ✅ (2026-08-21)

- [x] 幕前「按正文重写」不改正文，只改点名的生产资产。
- [x] 分类后置纠正禁止当续写；`result_kind=asset_refresh`。
- [x] 接地过滤 + `user_created` 只填空；场景大纲保留手写前缀。
- **未关闭**：真机同一开头；不得宣称续写质量已修复。

### ✨ v0.52.0 - 续写拍级分层与准入轨迹 ✅ (2026-08-21)

- [x] `PRIOR_CAST_CHAR_CAP` 500→1500。
- [x] 大纲/配额/伏笔点名准入；L2/L1 分层卡。
- [x] `story_outlines` 回流保留核心冲突+最近 5 转折。
- [x] `continue_assets:` 准入轨迹日志。
- **未关闭**：真机续写；P3 ingest freshness；P4 ContextPrioritizer；不得宣称质量已修复。

### ✨ v0.51.6 - 工具档/后台档不再被创作模型挤到同一台机 ✅ (2026-08-20)

- [x] `generate()` 不再把当前/创作模型盖回工具档、后台档链头。
- [x] 设置页写明主创/管理/编辑审计与三档对应。
- **未关闭**：真机须用同一三档再点续写确认候选第一名；不得宣称续写质量已修复。

### ✨ v0.51.5 - 进行中的续写不再弹前台中断卡 ✅ (2026-08-20)

- [x] `active_run` 冲突不渲染中断卡，二次点击静默。
- [x] 底栏「Agency 续写中」是唯一状态面。
- **未关闭**：真机须再点续写确认不再弹卡。

### ✨ v0.51.4 - 「已有创作任务」不再打发去设置 ✅ (2026-08-20)

- [x] 进行中冲突弹窗改为等待/取消，不再去设置。
- [x] 二次点击不清理真正那次生成状态。
- **未关闭**：真机须再点续写确认弹窗。

### ✨ v0.51.3 - 续写规划污染不再把 600 秒耗尽 ✅ (2026-08-20)

- [x] 大纲注入前切断「故事大纲归纳」类规划。
- [x] 主创过短且剩余 <90s 不重试。
- [x] 取消后不再试下一个候选。
- [x] 契约 +4；`cargo test --lib` 1470 passed / 2 ignored。
- **未关闭**：真机须再点续写；库内旧规划不改表，靠读取切断。

### ✨ v0.51.2 - 续写切断节拍卡/约束规划泄露 ✅ (2026-08-19)

- [x] 节拍卡/状态网/约束清单行话全文切断；文首清空触发重试，文中切断保留前缀。
- [x] 续写 system 禁止输出任务分析。
- [x] 契约：Qwen dump 清空、正文后剥离、sanitize 空串；`cargo test --lib` 1466 passed / 2 ignored（+3）。
- **未关闭**：真机须用同一开头再点续写；不得宣称续写质量已修复。

### ✨ v0.51.1 - 幕前取消键去掉系统原生凸起 ✅ (2026-08-17)

- [x] 取消键 / 发射键卸掉 macOS Aqua 原生按钮外观。
- [x] 取消键透明底，hover 与顶栏设置键同脚印（陶土 18% tint）。
- [x] flush 输入条 CSS 双杀 UA `<button>`。

### ✨ v0.51.0 - 手写/粘贴正文触发三角色观察 ✅ (2026-08-17)

- [x] 与自动分章同一 30s 空闲窗口启动观察 run。
- [x] 管理回流、主创编译大纲/节拍卡（不改正文）、编辑审查只写审查区。
- [x] ≥200 字增长才重跑；创世/续写让路；observing 不挡住点续写。
- [x] 验证：`cargo test --lib` 1463 passed / 2 ignored（+9）；vitest 592 / 3 skipped（+1）。
- **未关闭**：真机须粘贴 ≥200 字停手 30s；整章替换未多 200 字不重跑；分章新章等下次保存；auto_commit 与观察管理可能各烧一轮 LLM。

### ✨ v0.50.2 - 自动分章后章节名跟随章号 ✅ (2026-08-17)

- [x] 重排后「第N章 / 第一章」跟随新章号；自定义标题不动。
- [x] 幕前按 `chapter_number` 显示派生名。
- [x] Append：DB 为客户端前缀且多出 ≥200 字时用 DB 做底稿。
- [x] V130 修存量派生标题。
- [x] 验证：`cargo test --lib` 1454 passed / 2 ignored（+4）；vitest 591 / 3 skipped（+1）。
- **未关闭**：已重复章节正文不自动删。

### ✨ v0.50.1 - 自动分章后续写不再误报「请先打开一个章节」 ✅ (2026-08-17)

- [x] 分章自动切换补拉 `get_chapter_scenes`，`sceneId` 不再回落 `chapter.id`。
- [x] `resolve_append_scene_id`：chapter id → 该章关联 scene（与 `update_scene` heal 同口径）。
- [x] 验证：`cargo test --lib` 1450 passed / 2 ignored（+1）；vitest 590 / 3 skipped。
- **未关闭**：真机须用同一开头再点续写，不得宣称唱反调已修复。

### ✨ v0.50.0 - 续写三角色闭环 ✅ (2026-08-16)

- [x] 后台回流/质检/补齐 start+done 落库（含失败/超时/未获得锁）。
- [x] 本拍资产投影到当前 run 资产栏，卡片可点进角色/故事/世界。
- [x] Append 写入 `【当前场大纲】`；下一拍优先读该块；ingest 不覆盖。
- [x] 未解决 revise 最多 2 条进入下一拍节拍卡。
- [x] 验证：`cargo test --lib` 1449 passed / 2 ignored（+13）；vitest 590 / 3 skipped（+2）。
- **未关闭**：真机须用同一开头再点续写，不得宣称唱反调已修复。

### ✨ v0.49.1 - 卸掉幕前划词润色浮条 ✅ (2026-08-16)

- [x] 幕前划选不再弹出润色/扩写/指令条；删除 `AiSelectionActions`。
- [x] 契约：划选长句不渲染 `ai-selection-actions`。
- [x] 验证：`npx vitest run` 588 passed / 3 skipped（−17）。

### ✨ v0.49.0 - 续写大纲以正文为真相源 ✅ (2026-08-16)

- [x] 有正文时禁止按书名发明角色/大纲；落库姓名门闩。
- [x] 空方法论落库 `scene_structure`；从章节+场景结构归纳大纲。
- [x] 管理熔断 salvage + 后台续跑；未接地书纲不注入；场外开篇探针。
- [x] 验证：`cargo test --lib` 1436 passed / 2 ignored（+18）。
- **未关闭**：真机须用同一开头再点续写，不得宣称唱反调已修复。角色表脏行不清理。

### ✨ v0.48.1 - 划词浮条不再挡住手工写作 ✅ (2026-08-16)

- [x] 选区 ≥4 字且鼠标松开后才弹出润色/扩写条；idle 无输入框；Esc 收起。
- [x] 验证：`npx vitest run` 605 passed / 3 skipped（+4）。

### ✨ v0.48.0 - 续写按镜头在场、禁止旧快照覆盖、未确认幽灵先写入 ✅ (2026-08-16)

- [x] 节拍卡在场改末 500 字镜头；去掉角色表「补位上场」。
- [x] `compile_next_node` 跳过不点名本拍在场者的书大纲句。
- [x] Append 底稿取 DB 与客户端更长者；连续续写先写入未确认幽灵。
- [x] 末句禁止复述已完成动作；`NewScene` 不罚丢掉已在场者。
- [x] 验证：`cargo test --lib` 1418 passed / 2 ignored（+5）；vitest 601 / 3 skipped。
- **未关闭**：真机 8 次须在 0.48.0 上重跑。v0.47.0 真机已失败，不得宣称五症状已修复。角色表脏行不清理。

### ✨ v0.47.0 - 续写质量闭合（债务/节点/阵容/状态网） ✅ (2026-08-15)

- [x] P0 编译器修洞：债务正文兑现、节点不回绕、冲突看阵容、事实写回、续写回退带节拍卡。
- [x] P1 身份与场次：别名、入场门闩、地点 shift、conflicts/goals 进筛选器。
- [x] P2 拍级状态网 + 探针一次重试 + location 规则回写。
- [x] P3 CI 八拍 mock 契约。
- [x] 验证：`cargo test --lib` 1413 passed / 2 ignored（+22）。
- **未关闭**：真机 8 次幕前续写未跑，不得宣称三症状已修复。

### ✨ v0.46.0 - 传统色主题（纸帘印 + 幕前幕后分选） ✅ (2026-08-15)

- [x] 十二套写作向传统色；幕前/幕后分选；旧四套迁移；印=锚色。
- [x] 验证：`npx vitest run` 601 passed / 3 skipped（+11）。
- **未关闭**：全界面截图回归；v0.42.0 §8 真机探针。

### ✨ v0.45.1 - 续写前文改为开篇+近文双窗 ✅ (2026-08-15)

- [x] 短章全文；长章开篇 600 + 近文 1800；剥 HTML；在场只看近文；预算保章末。
- [x] 验证：`cargo test --lib` 1391 passed / 2 ignored（+6）。
- **未关闭**：不叠更早几章全文；v0.42.0 §8 真机探针。

### ✨ v0.45.0 - 提示词运行时组装 ✅ (2026-08-14)

- [x] `prompts/assembly.rs` 哑拼接器 + 创世/续写/ToolLoop 工厂；P0 非空路径金标。
- [x] 场景预览改报 Agency 续写/创世；`prompts` ↛ `agency`；三工具用法行；内置模板 leftover CI。
- [x] 验证：`cargo test --lib` 1385 passed / 2 ignored（+18）；vitest 590 / 3 skipped。
- **未关闭**：空资产/空末句 trim 金标；ToolLoop head 双构造；v0.42.0 §8 真机探针；P3 producer/concept_pack。

### ✨ v0.44.1 - 幕前输入框去掉系统原生描边 ✅ (2026-08-14)

- [x] `AiPromptBar` textarea `appearance-none border-0 shadow-none`；flush CSS 双杀 UA 边。
- [x] 验证：`npx vitest run` 590 passed / 3 skipped（+1）。
- **未关闭**：全界面截图回归；健康探测钮仍 `scale(1.1)`。

### ✨ v0.44.0 - 墨纸 / 机械视觉定向进化补齐 ✅ (2026-08-14)

- [x] P0 幕前输入无框：底栏无顶边/毛玻璃/独立卡片壳。
- [x] P1 Medium 分文件、纸 chroma hue 95、选区 22%、顶栏 press/淡彩。
- [x] P2 暖金内芯同色相、Panel 高光、弹簧 500ms、侧栏去金框。
- [x] 验证：`npx vitest run` 589 passed / 3 skipped（+11）。
- **未关闭**：全界面截图回归；健康探测钮仍 `scale(1.1)`。

### ✨ v0.43.0 - 墨纸 / 机械视觉定向进化 ✅ (2026-08-14)

- [x] 幕前输入条 `AiPromptBar variant="flush"`：一层纸面、陶土淡彩发射、取消去 pulse。
- [x] 霞鹜文楷本地 woff2；幕后色板/阴影收软；press；EmptyHint。
- [x] 验证：`npx vitest run` 578 passed / 3 skipped（+22）。

### ✨ v0.42.0 - 续写按拍选取创作资产 ✅ (2026-08-14)

- [x] `agency/continue_assets.rs`：准入合并、名单、大纲去重、世界观截取、关系过滤、6000 字预算。
- [x] `write_beat_once` / `write_chapter` 先 BeatCard 再筛选渲染；`to_prompt()` 不动。
- [x] 验证：`cargo test --lib` 1367 passed / 2 ignored（+13）。
- **未关闭**：规格 §8 真机对照诊断故事再续一拍（需 LLM）。

### ✨ v0.41.2 - 续写 600s 超时：跳过超窗候选、散文失败不再进 tool_loop ✅ (2026-08-14)

- [x] `GatewayExecutor::generate`：窗口装不下则跳过候选（`candidate_fits_prompt`）。
- [x] `write_beat_once`：散文回退失败不再进入 `write_chapter` tool_loop。
- [x] 验证：`cargo test --lib` 1354 passed / 2 ignored（+4）。

### ✨ v0.41.1 - Agency 续写上线核验加固 ✅ (2026-08-13)

- [x] `write_beat_once`：`sanitize_novel_output` + 8% 自重复重试。
- [x] 改写 `resolve_rewrite_generation_mode`：永不选 TimeSliced/TriShot。
- [x] 划词选区不走 Agency Append；文思活跃测试断言 `scene_id`。
- [x] 测试环境跳过 finalize LLM 摘要，连续 Append 不再抽干 mock。
- [x] 验证：`cargo test --lib` 1350 passed / 2 ignored（+5）。

### ✨ v0.41.0 - Agency 唯一续写路径 + 幕前同章追加 ✅ (2026-08-13)

- [x] 创世/幕前/幕后续写只走 Agency 三角色；幕前续写/文思活跃 `PersistMode::Append` 同章追加；幕后「续写一章」仍 NextChapter
- [x] SceneBeatCard 0 LLM 编译本拍硬任务 + Bundle 情感四元组/关系 + 落库写回出场/冲突/地点 + 按拍债务
- [x] 切断 TimeSliced/TriShot 续写路由；`generation_mode` 仅管改写；划词改写路径不动
- [x] 验证：`cargo test --lib` 1345 passed / 2 ignored（+17）；`npx vitest run` 556 passed / 3 skipped
- **已知债务（本版登记）**：`ContextPrioritizer` 分级排序未接到 Agency 热路径（本版以 BeatCard 双锚点为 Critical，重评估条件：长篇续写仍出现 Lost-in-the-Middle）；`characters_present` 旧数据 id 与名字混杂

### ✨ v0.40.0 - AI 原生组件库 P3（数据展示六件套）+ P4（项目收尾） ✅ (2026-08-13)

- [x] P3 数据展示六件套：AiSearchList / AiCodeBlock / AiDiffTable / AiFilterTable / AiRecordsTable / AiInsightCards 入库 `components/ui/ai/` 并替换幕后落点（PromptsPanel/UsageStats/AgencyEval/Logs/TracingPanel/Mcp/Skills/IntentionGraphDiagnostics）；AiChat 经勘察关闭（ChatComposer 为 AiPromptBar 严格子集）
- [x] P4 清理：P1-P3 替换残留 TS 13 处 + 死 CSS 约 40 类；历史死件 8 件（AiSuggestionBubble/AiHintOverlay/HelpPanel/ZenModeExit/useLlmStream/useStudioConfig/hetiAddon/Toggle）
- [x] P4 修正：新增 `--ai-on-accent` 令牌（契约 17 变量）替换 text-white ×4；/N 透明度失效 13 处 color-mix 修复；Tasks 裸 pre → AiCodeBlock；AiDiffTable testid per-row key
- [x] P4 浅色页令牌化：AgencyEval / AgencyStudio / AgencyLearning 三页令牌化（AgencyLearning 裸表 → AiRecordsTable），gray 映射固化为约定
- [x] 验证：`npx vitest run` 556 passed / 3 skipped（P3 564 − 死件自带测试 8）；`cargo test --lib` 1328 passed / 2 ignored（无 Rust 改动）

### ✨ v0.39.0 - AI 原生组件库 P1+P2（共 10 组件）+ 保存 UNIQUE 修复 ✅ (2026-08-12)

- [x] P1 生成体验五件套：AiLoading / AiThinking / AiStreamingText / AiPromptBar / AiApprovalCard 入库 `components/ui/ai/` 并逐点接入幕后/幕前落点；`--ai-*` 语义令牌桥（16 变量）双窗口各自定义，tailwind 注册 ai 色组 + 9 个动画工具
- [x] P2 代理与任务五件套：AiContextCards / AiToolChips / AiRecommendationCard / AiTaskRows / AiSelectionActions 入库并接入落点；frontstage.css 补 `--shadow-float`
- [x] 保存修复：scene 自愈补建重定向既有关联 scene（不再补建重复行）+ 序号被占取 MAX+1 避让，根治幕前保存 UNIQUE 失败
- [x] 验证：`cargo test --lib` 1328 passed / 2 ignored（+2）；`npx vitest run` 523 passed / 3 skipped（+68）

### ✨ v0.38.2 - 代理工作室实时动态持久化 + 前端轮询 ✅ (2026-08-12)

- [x] DB 持久化：新增 `agency_activity_log` 表（V129 迁移），`emit_activity` / `emit_progress` 在 `app.emit()` 后 fire-and-forget 写 DB（`spawn_blocking`，不阻塞创世，失败仅 warn）
- [x] 后端命令：新增 `agency_list_activities`（`run_id` -> 按 `id ASC` 返回活动日志，limit 200）
- [x] 前端轮询：`AgencyStudio.tsx` 新增 3s 轮询 `useQuery`，DB 活动事件为主源，live store 事件补充轮询间隔内新事件（按业务键去重）
- [x] live 事件监听保留：`App.tsx` 事件监听 + `agencyActivityStore` 不变，提供轮询间隔内的即时更新（双保险）
- [x] 验证：`cargo test --lib` 1326 passed / 2 ignored（+1）；`npx vitest run` 455 passed / 3 skipped（无前端测试变更）

### ✨ v0.38.1 - 修复续写伏笔账本多字节中文切片 panic（文思活跃模式） ✅ (2026-08-12)

- [x] 主修复：`foreshadowing_service.rs` title 截取从字节语义（`&content[..30]`）改字符语义（`chars().take(30)`），中文 content 不再 panic
- [x] 同类预防：`post_process.rs` 两处 `&draft_content[..8000/6000]` + `intent.rs` `&content[..min(200)]` 改 `floor_char_boundary`
- [x] 回归测试：`service_ledger_title_multibyte_no_panic` 用报错原文验证 `get_ledger` 不 panic

### ✨ v0.38.0 - 代理工作室实时显示修复与三 Agent 完善 ✅ (2026-08-12)

- [x] 实时显示修复：agency 事件监听提升到常驻 `App.tsx` 顶层 + 新增全局 `agencyActivityStore`（cap 200，单例无 persist），页面未开不再丢实时动态，打开即见；跨故事切换时 activeRunId 按 storyId 校正
- [x] 三 Agent（主创/管理/编辑审计）事件信号补齐：概念/资产/首章/资产补齐/装配 start/done 全路径配对（含 legacy 与快速路径单点覆盖）；修复 legacy 概念完成信号角色标注（LeadWriter→Producer）；后台质检黑板写入实时推 `agency-board-changed`
- [x] 前端打磨：幕前动词映射补全（概念/装配/资产补齐/资产回流/第N章草稿/审查第N章等）；幕后时间线去重改业务键，同源重复事件不再显示两次
- [x] 续写熔断不丢稿：行为已由 65d90b5（v0.30.30）实现（≥600 字符降级放行/<600 丢稿），本档补齐流程级测试
- [x] 验证：`cargo test --lib` 1306 passed / 2 ignored（+5）；`npx vitest run` 421 passed / 3 skipped（+17）

### ✨ v0.37.0 - 资产回流：后台资产 agent 对已生成正文生效 ✅ (2026-08-11)

- [x] 提取 prompt 写作级升级（`memory_content_analysis.md`）：角色情感画像 / 双向情感关系 / 世界观增量 / 场景大纲 / 故事增量，字段与 schema 严格对齐
- [x] 新增资产桥 `memory/asset_bridge.rs`：提取结果 upsert 进生产资产表（characters / character_relationships / world_buildings / scenes.outline_content / story_outlines），新角色自动注册；源感知合并——只精炼机器来源，手工编辑永不覆盖
- [x] Agency 续写路径接入：每章正文落库后后台自动跑提取（`spawn_asset_ingest`，含 KG 持久化）；orchestrator/TriShot 路径经 `run_ingest` 自动生效
- [x] 并发安全：per-story 进程内锁 + `BACKGROUND_LLM_SEMAPHORE` 后台串行化；失败不致命，绝不影响正文落库
- [x] 验证：`cargo test --lib` 1301 passed / 2 ignored（+14）；`npx vitest run` 404 passed / 3 skipped（未动）

### ✨ v0.30.46-48 - 创世持久化链路审计修复 + issue #13/#14/#15 批量修复 ✅ (2026-07-31)

- [x] v0.30.46 创世正文未即时保存与资产缺失：前端创世后补偿 flushSceneSave；场景装配 create+update 单事务 + 空正文校验；outline 写黑板身份 Producer→LeadWriter；创世成功臂回读校验；空串 content 防覆盖；materialize 新增 foreshadowing 落库 + item_type 别名归一化 + characters upsert
- [x] v0.30.47 角色谱静默失败（issue #14）：角色谱/文风/首场景改 `extract_and_sanitize_json` 健壮解析 + 去 unwrap + warn 日志；`llm/service.rs` `prompt[..200]` 字节切 UTF-8 panic（llm_calls 永不落库根因）改 `chars().take(200)`；向导三卡片 `isGenerating` 防重入；拆书页 4 处 toast 改 `extractMessage`（issue #13）
- [x] v0.30.48 向导策略加载误报失败 + 快速创作空输入无确认（issue #15）
- [x] 验证：`cargo test --lib` 1098 passed / 2 ignored；`npx vitest run` 352 passed / 3 skipped；tsc/fmt 全绿

### ✨ v0.30.45 - 修复文思活跃模式续写提示词泄露（LLM 思维链泄露到正文）✅ (2026-07-31)

- [x] 根因（四层叠加）：①`llm/openai.rs` `resolve_content`（v0.30.25 引入，当时为修复 DeepSeek 推理模型空 content 静默失败而加的 `reasoning_content` fallback）在 `content` 为空时错误回退到 `reasoning_content`（CoT），把思维链当正文返回；②`max_tokens: 2048` 对推理模型过小，CoT 耗尽全部 token 预算导致 `content` 恒为空、整段被 CoT 占据；③`sanitize_novel_output`（v0.23.36 引入）仅清洗 markdown/元评论/小节标题，无法识别裸 CoT 思维链；④writer 提示词从未显式禁止推理输出
- [x] Fix 1（`llm/openai.rs` `resolve_content`）：移除 `reasoning_content` 回退，`content` 为空即返回空，不再用 CoT 兜底（v0.30.25 的 fallback 本为避免"空 content 静默失败"，但推理模型空 content 多因 CoT 耗尽预算，fallback 反而把 CoT 当正文，弊大于利）
- [x] Fix 2：`max_tokens` 2048 -> 4096，给推理模型留足正文预算
- [x] Fix 3：新增 `detect_and_strip_bare_cot`（检测 ≥3 条 CoT 信号行触发剥离），接入 `sanitize_novel_output` 后处理
- [x] Fix 4：writer 提示词新增反推理指令（禁止输出思考过程/推理链）
- [x] 验证：`cargo test --lib` 1091 passed / 2 ignored（+4）；`npx vitest run` 352 passed / 3 skipped；`cargo clippy --lib` 539（零新增）；tsc ✅；fmt ✅；architecture_guard ✅；format:check ✅

### ✨ v0.30.44 - 修复文思活跃模式续写报"生成过程异常结束，未收到有效内容" ✅ (2026-07-29)

- [x] 根因：`smartExecuteInFlightRef.current = false` 在 smartExecute resolve 后、内容处理前被提前清除--后台活动同步回调（100ms 防抖）在内容处理期间把 `isGenerating` 置 false，触发安全网 effect（`!isGenerating && smartExecuteNeedDiagnosticRef.current`）误报"生成过程异常结束"；`handleRequestGeneration` 活跃模式分支错误地走了打字机幽灵文本（3 字符/帧）而非直接 `appendAiContent` 追加到编辑器正文
- [x] Fix 1（`FrontstageApp.tsx` `handleRequestGeneration`）：移除 smartExecute resolve 后的 `smartExecuteInFlightRef.current = false`；改为在各退出路径（打字机完成 / displayText 空 bail / background bootstrap / genesis 首章 / aborted / active mode 追加后）统一清除
- [x] Fix 2（`FrontstageApp.tsx` `handleSmartGeneration`）：移除 smartExecute resolve 后的 `smartExecuteInFlightRef.current = false`；在各内容交付路径（aborted / isAlreadyPresent / isBootstrapCompleted&&delivered / active mode append / isFirstChapterReady / ghost text）统一清除 `smartExecuteInFlightRef` + `smartExecuteNeedDiagnosticRef`；`finally` 块兜底清除 flight 标志防泄漏
- [x] Fix 3（`FrontstageApp.tsx` `handleRequestGeneration`）：活跃模式分支在打字机之前直接 `appendAiContent(displayText, 'auto')` + 清除两标志，绕过打字机（与 `handleSmartGeneration` 活跃模式行为一致）
- [x] 回归测试（`FrontstageApp.wensi-active.test.tsx`）：+2 测试（活跃模式直追 + 不触发误报诊断）；RichTextEditor mock 修复 `getHTML()` 返回 stale props.content 问题
- [x] 验证：`npx vitest run` 352 passed / 3 skipped（+2）；`tsc`/`fmt`/`clippy`（538 零新增）/`architecture_guard`/`format:check` 全绿。纯前端修复，无 Rust 变更

### ✨ v0.30.43 - 修复续写内容丢失根因：flushSceneSave 读取滞后的 latestContentRef + onChapterUpdated 覆写未保存内容 ✅ (2026-07-30)

- [x] 根因：`flushSceneSave` 读取 `latestContentRef`（RichTextEditor 200ms HTML 防抖可能滞后 200ms）而非编辑器实际 HTML，关闭/切章时最后 200ms 输入丢失；`onChapterUpdated` 用 DB 旧内容覆写编辑器但不更新 `latestContentRef`，用户未保存输入不可逆丢失
- [x] Fix 1（`FrontstageApp.tsx` `flushSceneSave`）：改为直接读 `editorRef.current?.getHTML()`（编辑器实际 HTML），回退 `latestContentRef.current`，读后回写 `latestContentRef` 保持一致。覆盖关闭前 flush / 章节切换 / AI 追加 / 修稿全部 flush 路径
- [x] Fix 2（`FrontstageApp.tsx` `onChapterUpdated`）：`setContent` 前新增守卫--`latestContentRef` 非空且与 DB 内容不同时跳过（用户有未落库输入）；`setContent` 后补 `latestContentRef.current = formatted` 同步
- [x] Fix 3（`FrontstageApp.tsx`）：无章节时 `setContent('')` 后补 `latestContentRef.current = ''`
- [x] 验证：`cargo test --lib` 1087 passed（无 Rust 变更）；`npx vitest run` 350 passed / 3 skipped（+1）；`tsc`/`fmt`/`clippy`（538 零新增）/`architecture_guard`/`format:check` 全绿

### ✨ v0.30.42 - 修复世界观生成失败（LLM 返回 markdown 代码块包裹的 JSON + 未转义引号 + 静默失败 + prompt 字段名不匹配）✅ (2026-07-30)

- [x] 根因（issue #14）：用户报告"世界观生成失败，请重试"，但日志显示 LLM API 调用成功返回内容（7636 字符），失败发生在下游 JSON 解析且完全无错误日志。模型将 JSON 包裹在 ` ```json ... ``` ` 代码块中、或在字符串值内直接换行/使用裸双引号，`serde_json::from_str` 静默失败；`novel_creation.rs` 严格解析全量响应（含围栏）直接失败；prompt 要求"concepts 数组"但代码读 `world_buildings`
- [x] Fix 1（`agency/coordinator.rs` `parse_lenient`）：复用 `crate::narrative::extract_and_sanitize_json`（剥离 markdown 围栏 / 推理链、括号深度匹配跳过尾部杂散 `}`、修复字符串内未转义换行、移除 BOM/注释/尾随逗号），失败回退旧首尾花括号截取。覆盖 agency 全部 JSON 解析路径
- [x] Fix 2（`agents/novel_creation.rs`）：提取 `parse_world_options_response` 纯函数先剥离围栏再解析；失败时 `log::warn!` 记录错误 + 200 字片段（此前完全静默）；元素反序列化 `unwrap` 改 `map_err` 不再 panic
- [x] Fix 3（prompt）：`novel_creation_world_options.md` "concepts" -> `world_buildings`（与代码一致）+ 补全 schema；两份 prompt 新增格式约束（禁 markdown 围栏、引号转义、JSON 外无文字）
- [x] 验证：cargo test --lib 1087 passed / 2 ignored（+5）；tsc ✅；vitest 349 passed / 3 skipped；fmt / clippy（538 零新增）/ architecture_guard / format:check 全绿

### ✨ v0.30.41 - 修复续写内容被假阳性去重静默丢弃（模型回显指令 + 短文本假阳性 + 内容丢失）✅ (2026-07-30)

- [x] 根因：续写生成时 LLM（deepseek-v4）成功返回 2511 字符，但前端仅显示 6 字符（"续写\n黑暗。"）并报"生成过程异常结束，未收到有效内容"。根因链：①模型在生成内容开头回显用户指令"续写"（非正文）；②打字机动画首帧仅 3 字符（"续写\n"），归一化后 2 字符"续写"几乎必然出现在 9656 字已有正文中；③`isTextDuplicate` 假阳性返回 true，`setGeneratedText` 跳过赋值并 `markAccepted` 存入 2 字符指纹；④生成内容被静默丢弃
- [x] Fix 1（`textCleanup.ts` `isTextDuplicate`）：归一化后 < 30 字符的生成文本直接返回 false，不进行去重检查
- [x] Fix 2（`textCleanup.ts` + `FrontstageApp.tsx` `stripInstructionEcho`）：新增 `stripInstructionEcho(generated, userInput)` 剥离模型回显的用户指令前缀，在 `handleRequestGeneration` 和 `handleSmartGeneration` 的 `sanitizeContinuationOutput` 后调用
- [x] 验证：vitest 349 passed / 3 skipped（+13）；tsc ✅；format:check ✅；architecture_guard ✅。纯前端修复，无 Rust 变更（cargo 基线 1082 不变）

### ✨ v0.30.40 - 修复代理工作室不显示活动记录数据（activeRunId 仅从事件捕获 + 无 list_runs 命令）✅ (2026-07-29)

- [x] 根因：`AgencyStudio.tsx` 的 `activeRunId` 仅从实时事件捕获，页面后开时恒 null -> IPC 查询不触发 -> 永远"暂无活动"；无 `list_runs` 命令发现已有 run；activity 事件 fire-and-forget 不持久化
- [x] 后端：新增 `agency_list_runs` 命令（`list_runs_for_story` 按 `created_at DESC`，limit=20）
- [x] 前端：`useQuery` + `useEffect` 水合 `activeRunId`（取最新 run，不依赖实时事件）
- [x] 前端：历史时间线三源合并（live 事件 + board items 重建 + run 生命周期）
- [x] 前端：run 选择器 `<select>` 下拉框切换浏览历史 run
- [x] 验证：cargo test 1082 passed（+1）；vitest 339/3 skipped（+3）；clippy 538（baseline 540，-2 修复既有）；tsc ✅；fmt ✅；architecture_guard ✅；format:check ✅

### ✨ v0.30.39 - 修复续写不按故事大纲推进剧情（TimeSliced 路径缺失 build_progression_anchor）✅ (2026-07-29)

- [x] 根因：v0.30.31 引入的 `build_progression_anchor`（注入故事大纲硬约束 + 已推进进度指针 + 世界观规则 + 显式调和指令）只在 TriShot 路径调用，从未移植到 TimeSliced 路径，而 TimeSliced 是默认续写路径（`generation_mode = "auto"` 路由续写到 TimeSliced）-> writer 有完整大纲但无进度指针，无法判断当前在故事大纲哪个节点 -> 偏离大纲、原地踏步、仅复述设定
- [x] Fix（`agents/orchestrator.rs` `execute_time_sliced`）：在 prompt 模板渲染后、`ending_anchor` 注入前插入 `build_progression_anchor` 调用，与 TriShot 路径完全对齐
- [x] 验证：cargo test 1081 passed；tsc ✅；vitest 336/3 skipped；fmt ✅；clippy 539（零新增）；architecture_guard ✅；format:check ✅

### ✨ v0.30.38 - 修复续写输出被编辑器元评论污染（is_prose_request 被 serde 默认 false）✅ (2026-07-30)

- [x] 根因：分类提示词"继续写"示例省略 `is_prose`，LLM 若遵循示例返回合法 JSON 但缺该字段，serde `#[serde(default)]` 填 `is_prose_request=false`；serde 默认值（false）与 LLM 失败兜底值（true）相反，partial-but-valid JSON 被缓存后持续返回毒化 false；`sanitize_plan_for_prose_request` 门控仅检查 `is_prose_request`，false 时跳过全部净化 -> SING 多步计划 `[writer, inspector, builtin.style_enhancer]` 未拦截 -> style_enhancer 元评论覆盖 writer 正文
- [x] Fix 1（`intent.rs` `parse_classification_json`）：后置不变量--续写/创世缺 `is_prose` 时强制设 `true`
- [x] Fix 2（`intent.rs` `build_classification_prompt`）："继续写"示例补 `is_prose=true`
- [x] Fix 3（`planner/mod.rs` `sanitize_plan_for_prose_request`）：门控扩展为 `is_prose_request || is_continuation`（纵深防御）
- [x] 验证：cargo test 1081 passed（+4）；tsc ✅；vitest 336/3 skipped；fmt ✅；clippy 539（零新增）；architecture_guard ✅；format:check ✅

### ✨ v0.30.37 - 修复创作生成失败时 toast 显示 "[object Object]"（issue #12）✅ (2026-07-29)

- [x] 根因：后端 `AppError` 序列化为普通对象 `{ code, message, severity }`，Tauri v2.4 作为普通对象（非 `Error` 实例）投递到前端 catch 块；`String(err)` / `instanceof Error ? .message : String(err)` 对普通对象产出 `[object Object]`，可读 `message` 被丢弃。v0.30.31（issue #11）的 `extractMessage` 只覆盖"获取模型列表"，创作/生成路径未迁移
- [x] 修复（10 个前端文件，36 处）：`FrontstageApp`/`SceneEditor`/`Stories`/`RichTextEditor`/`WenSiPanel`/`usePipeline`/`CharacterStatePanel`/`Skills`/`PromptsPanel`/`useUpdater` 所有创作/生成错误路径统一改用 `extractMessage(err)`
- [x] 新增 `src/utils/__tests__/errorHandler.test.ts`（+8）：AppError 普通对象 / 内嵌 JSON / 普通 Error / 字符串 / 兜底文案
- [x] 验证：tsc ✅；vitest 336 passed / 3 skipped（+8）；format:check ✅；architecture_guard ✅。纯前端，cargo 基线 1077 不变

### ✨ v0.30.36 - 修复首次创世指令不保存到输入历史（按↑调取不到）✅ (2026-07-29)

- [x] 根因：首次创世（无已有故事）时 `currentStory=null`，`handleInputSubmit` 的 `if (sid) saveInputHistory(...)` 跳过保存；isBootstrap 分支 `setCurrentStory(null)` 清空历史，新故事历史始终为空
- [x] 修复（`FrontstageApp.tsx`）：`handleSmartGeneration` 的 `story_created` 处理块在 `setCurrentStory(新故事)` 后同步 `saveInputHistory(新故事ID, [创世指令, ...])`，useEffect 随后加载即可读到
- [x] v0.30.23 修复意图分类后创世指令正确走 isBootstrap 路径，暴露了此前被续写误分类掩盖的缺陷
- [x] 验证：tsc ✅；vitest 328 passed / 3 skipped（+2）；format:check ✅；architecture_guard ✅。纯前端，cargo 基线 1077 不变

### ✨ v0.30.35 - editor 质检后台异步化：首章立即显示 + 后台质检 + toast 反馈 ✅ (2026-07-29)

- [x] 根因：editor 质检（`review_and_assemble` 的 `evaluate_gate`）在 Scene 装配前同步执行，被 600s 硬超时包裹；producer+writer 花约9分钟后 editor 仅剩约1分钟，其 300s LLM 调用被硬 600s 砍掉，整 run 超时无首章
- [x] 新增 `assemble_only`（pub(crate)）：从 `review_and_assemble` 提取纯装配（抗重复三件套 + Scene 落库），不含 editor 质检
- [x] 新增 `spawn_editor_qc`：后台 `tokio::spawn` 用独立 300s deadline 调 `evaluate_gate_impl`（不受 600s 限制）；三态结果 emit `genesis-qc-result`；`app_handle=None`（测试）时 no-op
- [x] `genesis_fastpath` / `run_genesis_legacy_inner` Phase C 改为 `assemble_only` + `spawn_editor_qc`，返回 `verdict:EditorVerdict::pending()`
- [x] 删除无用 `review_and_assemble`；`EditorVerdict` 加 `pending()`；新增 `EVENT_GENESIS_QC_RESULT`
- [x] 前端 `genesis-qc-result` 监听 + 三态 toast（通过/降级放行/不合格建议重新创世）；后台不影响 `isGenerating`
- [x] producer 深度资产保持前台（单次 `complete_json` ~30-60s，非瓶颈，保障首章不脱节）
- [x] 验证：`cargo test --lib` 1077 passed（+2）；tsc / vitest（326/3 skipped）/ fmt / clippy（539 零新增）/ architecture_guard / prettier 全绿

### ✨ v0.30.34 - 序列化场景持久化 + 修稿 bypass 修复 + 关闭超时提升 ✅ (2026-07-29)

- [x] 序列化 `persistSceneContent`：Promise 链确保所有 `update_scene` 串行提交，消除并发覆写竞态（文思活跃连续续写时较早的小内容覆写较晚的大内容）
- [x] `handleContentChange` saveFn / 保护性保存统一走 `persistSceneContent`
- [x] 关闭超时 3s -> 6s（超过 SQLite `busy_timeout` 5s）
- [x] `handlePipelineRefine` `setContent` bypass：补 `latestContentRef` 同步 + `flushSceneSave`
- [x] `onReviseResult` `insertText` bypass：补 `latestContentRef` 同步 + `flushSceneSave`

### ✨ v0.30.33 - 修复关闭应用时续写内容丢失 ✅ (2026-07-28)

- [x] 关闭前 flush 协调：后端 `CloseRequested` -> `api.prevent_close()` + emit `frontstage-flush-requested` + 3s 超时兜底；前端监听 -> 立即 `update_scene` 落库 -> `invoke('graceful_quit')` 优雅关闭（WAL checkpoint）；`graceful_shutdown` 加 `AtomicBool` 幂等守卫
- [x] AI 追加立即落库：`appendAiContent` 的 `scheduleAutoSave(..., 2000)` 替换为 `void flushSceneSave()`，消除文思活跃连续续写防抖永不出火的丢失窗口
- [x] 章节切换前 flush：`selectChapter` 的 `cancelAutoSave()` 替换为 `void flushSceneSaveRef.current()`，切换前落库当前场景
- [x] 提取 `flushSceneSave` 共享落库逻辑

### ✨ v0.30.32 - 增强性指令纳入世界观/故事大纲/场景大纲/上下文强关联 ✅ (2026-07-28)

- [x] P0-A：增强生成纳入世界观--`build_logline_context_sync` 拉 `world_buildings`（concept+rules前3+history）为 `world_setting`；`agency_logline_suffix_contextual.md` 新增世界观段 + 输出要求"后缀须与世界观规则一致"
- [x] P0-B：TriShot `build_progression_anchor` 加 `user_instruction` 参数，指令作为首个段注入 + 显式调和（资产=硬约束，指令=创作方向，在硬约束内落实指令核心意图，冲突时调整指令以符合约束但保留核心意图）
- [x] P1-C：创世 `writer_first_chapter`/`writer_prose_fallback` 指令-资产调和
- [x] P1-D：TimeSliced `orchestrator_timesliced_writer.md` + fallback 指令-资产调和
- [x] 验证：`cargo test --lib` 1078 passed（+1）；tsc / vitest（322/3 skipped）/ fmt / clippy（baseline 540 零新增）/ architecture_guard / prettier 全绿

### ✨ v0.30.31 - 续写链路修复：世界观/故事大纲/场景大纲注入与剧情推进方向 ✅ (2026-07-28)

- [x] P0-A：Legacy TriShot 确定性注入--`build_progression_anchor` 在 `final_prompt = synthesized_prompt` 后注入【剧情推进方向】段（故事大纲+场景大纲+已推进进度+世界观+推进约束）；WriteTimeBundle 新增 `world_setting` 字段读 world_buildings 表；manifest 增加 story_outline/world_setting 清单项
- [x] P0-B：writer_system/timesliced_writer/trishot_synthesizer prompt 加"剧情必须推进到下一节点，不得原地踏步"
- [x] P0-C：scene_outline.md 修"按序号定位节点"伪前提为"按已推进进度定位"；Legacy（`creation_commands.rs`/`service.rs`）与 Agency（`generate_chapter_outline`）双路径注入 world + progress
- [x] P1-A：Agency `build_continue_writer_context` 世界观全字段 + 前文保底（阈值倒挂修复 >8000->>12000）+ 进度指针；`write_chapter` 三分支加推进约束
- [x] P1-C：`ensure_world_building` concept 存全文 + rules 解析落库；history 不再冗余存储
- [x] P1-D：`evaluate_gate_impl` editor 预注入参照资产（世界观红线+世界观设定+故事大纲）
- [x] 验证：`cargo test --lib` 1077 passed（+2）；tsc / vitest（322/3 skipped）/ fmt / clippy（baseline 540 零新增）/ architecture_guard / prettier 全绿

### ✨ v0.30.30 - Agency 创作链路结构性优化：抗重复闭环 + 质量门宽松度 + 熔断不丢稿 ✅ (2026-07-28)

- [x] D1：抗重复提示词补齐（lead_writer/editor_auditor 系统提示词 + 内联 writer prompts）+ 创世装配接入清理三件套（抽取 `cleanup_prose_for_persist` 共享 helper，创世 `review_and_assemble` 与续写 `handle_gate` 共用）
- [x] D2：失效 prompt_id 核查（占位 ID by-design 回退 `default_role_prompt`，仅加注释）
- [x] E1：质量门 scoreless pass 兜底 0.85 -> 0.7（editor 不给数值分时不再单凭 model 项过门）
- [x] E2：editor 连累整 run 修复（`salvage_failed_gate` helper：substantive 草稿 ≥600 字符降级放行保产出，4 个 Failed arm 不再直接丢稿）
- [x] E3：writer 熔断丢稿修复（MaxTurns/Deadline 先 `latest_draft`/`latest_draft_by_key` 取黑板已产出草稿，取不到才散文回退）
- [x] 验证：`cargo test --lib` 1069 passed（+4）；tsc / vitest（322/3 skipped）/ fmt / clippy（baseline 540 零新增）/ architecture_guard / prettier 全绿

### ✨ v0.30.26 - 统一 Logline 增强提示为内联幽灵文本 + 修复分时预检缺少角色 ✅ (2026-07-27)

- [x] 将独立 `.frontstage-logline-hint` 建议条改为输入框内跟在已输入内容后的幽灵后缀
- [x] 新增 `resources/prompts/agency/agency_logline_suffix.md` prompt 资产
- [x] 按 `→` 追加后缀，Enter 提交“原输入 + 增强后缀”组合文本
- [x] 简化 `FrontstageApp`：移除 `originalInputForLoglineRef` 与 `intentClassificationInput` 透传
- [x] 修复分时预检缺少角色：意图分类兜底按输入文本判断创世意图；`QuickPreflightChecker` 自动创建占位主角；前端用原输入做意图分类
- [x] 验证：`cargo test -p storymoss` 1060 passed；`npx vitest run` 310 passed / 3 skipped

### ✨ v0.30.23 - 意图分类 Bug 修复 ✅ (2026-07-23)

- [x] 提示词去偏：移除 `已有故事=true` 上下文注入（偏差来源）+ 移除 `仅当` 保守措辞 + 新增 3 个正例（"写一部科幻小说" -> is_new_novel=true）。
- [x] 上下文感知兜底：新增 `conservative_fallback_with_context(has_existing_story)`--LLM 失败时无故事返回创世，有故事返回续写。原 `conservative_fallback()` 标记 `#[deprecated]`。
- [x] 不缓存失败：仅 LLM 成功解析的结果写入缓存，兜底结果不缓存。缓存键简化为仅 `user_input`。
- [x] 前端兜底上下文化：catch 块和 null 防御用 `stories.length === 0` 替代硬编码 `is_new_novel: false`。
- [x] 设计原则：LLM 是意图判断的唯一权威；不回到硬编码关键词匹配；不用 `|| !has_existing_story` 覆盖 LLM 结果。
- [x] 验证：`cargo test --lib` 978 passed（+4）；`npx vitest run` 307 passed；clippy baseline 550 无新增告警。

### ✨ v0.30.22 - PROBLEM 七元素框架集成 ✅ (2026-07-22)

- [x] 新增 Erik Bork PROBLEM 七元素（Punishing/Relatable/Original/Believable/Life-Altering/Entertaining/Meaningful）作为后端创作资产；新增提示词 `agency_problem_logline.md` / `agency_problem_outline.md`。
- [x] DB V114 迁移新增 `stories.logline` 列，Story 模型与 StoryRepository 同步。
- [x] `generate_logline`：简单 premise（< 100 字符）触发 logline 生成并替换原 premise。
- [x] `ensure_story_outline`：从注册表加载 PROBLEM outline 提示词并注入 logline 上下文；`producer_depth_assets` outline 字段注入 PROBLEM 指导；`build_continue_writer_context` 以【故事Logline】注入。
- [x] 验证：`cargo test --lib` 974 passed（+3 logline 测试）；clippy baseline 550 无新增告警。

### ✨ v0.30.21 - 续写资产层级生成 ✅ (2026-07-22)

- [x] 续写 `ensure_assets` 扩展：角色检查后追加 world_buildings / story_outlines 检查，缺失时调 `ensure_world_building` / `ensure_story_outline` 单次 Producer LLM 调用生成并落库（不抢主创 LLM）。`build_continue_writer_context` 注入故事大纲。`generate_chapter_outline` 在 writer tool_loop 前生成章节大纲（服从故事大纲），strict writer task 含故事大纲 + 本章大纲 + 写作要求。`handle_gate` 存 `scenes.outline_content`。形成"世界观 -> 故事大纲 -> 章节大纲 -> 正文"层级约束链。`cargo test --lib` 971 passed。

### 🐛 v0.30.20 - 修复质量门编辑审计 Agent 熔断 ✅ (2026-07-23)

- [x] 修复 Agency 质量门 editor_auditor tool_loop 在本地模型不遵从 JSON action 时连续解析失败/达最大轮数熔断 -> 原直接 Failed 导致整 run 失败。Fix：①salvage（熔断时仍 `parse_lenient` 提取末轮裁决 JSON）；②散文回退（`editor_verdict_prose_fallback` 单次 `llm.complete()` 直接请求裁决 JSON，与 `writer_prose_fallback` 同理）。`cargo test --lib` 965 passed。

### 🐛 v0.30.18 - 修复幕前意图分类 null 崩溃 ✅ (2026-07-23)

- [x] 修复 `handleSmartGeneration` 中 `classifyIntent` resolve 为 null 时不抛异常导致 `null.is_new_novel` 崩溃（v0.30.16 CI E2E PAGEERROR 根因，连带 6 个 E2E 失败）。E2E mock 对未注册命令返回 null 触发。Fix：catch 后新增 post-catch null 兜底（续写语义）+ 不缓存 null。附带：v0.30.16 tag macOS 构建 Info.plist Io(code 5) 为 runner 瞬时 I/O flake，已 rerun 重建。

### ✨ v0.30.17 - 幕前顶部创世状态显示三 Agent 动作/进度 ✅ (2026-07-23)

- [x] 幕前顶部创世流程状态改进：新增 `useAgencyAgentActivity` hook 订阅后端 `agency-agent-activity` 事件（此前仅幕后 AgencyStudio 消费），FrontstageHeader 顶部状态栏渲染 主创/管理/编辑审计 三 Agent 的动作与进度（进行中「主创正在写第一章」、已完成「管理已完成深度资产」，进行中琥珀/已完成绿色），run 结束自动清空。底部 LLM 连接状态未改。附带：AGENTS.md 强制构建规则 #2 改为「本地构建仅在用户明确要求时执行」。

### ✨ v0.30.16 - 故事资产手动编辑（补齐编辑缺口）✅ (2026-07-22)

- [x] 后台故事资产手动编辑：故事大纲（Stories.tsx 查看/编辑 UI）、故事摘要（KnowledgeGraph.tsx SummaryCard 编辑）、伏笔内容编辑+删除（后端 update/delete 方法+命令+注册 + hook + UI）、角色关系编辑（hook + RelationshipCard 编辑表单）。角色/世界构建/场景已有完整编辑。

### 🐛 v0.30.15 - 场景围绕故事大纲生成（创作原则加固）✅ (2026-07-22)

- [x] 创作原则加固：有故事大纲时场景必须围绕大纲展开。根因 A：场景大纲生成 `generate_scene_outline` 复用故事级 outline_planner 提示词且不注入 story_outlines.content，幻觉新角色"金敏秀"；根因 B：writer（TimeSliced/TriShot）prompt 从不包含故事大纲。Fix A：新增场景级提示词 scene_outline.md（强制复用已登场角色、禁止发明新角色、围绕故事大纲节点）+ generate_scene_outline 注入故事大纲 + build_outline_prompt 分流；Fix B：WriteTimeBundle 加 story_outline 字段 + to_prompt 红线后插入权威段，一处覆盖两条 writer 路径。

### 🐛 v0.30.14 - 续写返回风格增强模板修复（多步 plan 尾部非 writer 覆盖正文）✅ (2026-07-22)

- [x] 修复续写返回风格增强模板（第 5 次复发）：`execute_plan` 用最后产出 content 的步骤作为 final_content，force-correction 只修正首步无法拦截尾部 style_enhancer/inspector；新增防线 3 `sanitize_plan_for_prose_request` 在咽喉点对所有 is_prose_request plan 净化（移除非 prose 技能 / 续写塌缩单 writer / 弹出尾部非 writer 保证末步 writer / 空则补 writer），保留 [inspector, writer] Rule 9 流，非 prose（Audit）不净化。

### 🐛 v0.30.13 - 续写返回风格增强模板修复（SING 路径绕过 force-correction）✅ (2026-07-22)

- [x] 修复续写返回风格增强模板：SING（IntentionGraphPlanner）路径直接返回 plan 绕过 `PlanGenerator::generate_plan` 内的 force-correction，续写被 SING 路由到 `builtin.style_enhancer` 返回空内容模板；提取 `force_correct_first_step_to_writer` 在 plan 执行咽喉点（`execute_with_context`）统一施加，覆盖 SING/PlanGenerator/fallback 所有来源。

### 🐛 v0.30.12 - 续写返回审查报告修复（force-correction 漏拦 inspector）✅ (2026-07-22)

- [x] 修复续写返回审查报告：force-correction 漏拦 inspector（planner 强制改 writer 列表漏 inspector，本地模型 Gemma 把续写误路由到 inspector；提取 `PlanGenerator::should_force_correct_to_writer` 纯函数按 LLM 分类分流，Rule 9/21 澄清续写≠refine 并禁用 inspector）。

### 🧠 v0.30.11 - LLM 意图分类器替换朴素子串匹配 ✅ (2026-07-20)

- [x] **IntentParser::classify_writing_intent**：单次 LLM 调用产出全部路由决策（is_new_novel / is_continuation / task_type / is_prose_request / input_clarity / detected_genre / confidence），8s 超时 + 保守回退（is_new_novel=false=续写）+ 会话 LRU 缓存。
- [x] **修复 6 处高危路由点**：is_novel_creation_intent 子串误判 / find_template 被 disabled 误禁 / from_instruction_and_context 优先级 bug / force-correction 扩展 / extract_genre 否定句漏判 / intention_graph builder。
- [x] **前端**：新增 classifyIntent API，删除 isNovelCreationIntent / isContinuationIntent；修复字段名别名 bug（提示词 is_prose 与结构体 is_prose_request 不一致）。
- [x] 验证：`cargo test --lib` 936 passed；`npx vitest run` 305 passed；tsc / fmt / clippy / architecture_guard 全绿。

### 🐛 v0.30.10 - 续写返回风格增强模板修复 ✅ (2026-07-20)

- [x] **Fix A（executor.rs）**：续写意图词检测跳过模板匹配，强制走 planner LLM 路径。
- [x] **Fix B（mod.rs）**：force-correction 扩展到 style_mimic/plot_analyzer/builtin.style_enhancer，prose 关键词触发强制改 writer。
- [x] **Fix C（executor.rs）**：`inject_content_fallback` 为 style_mimic/plot_analyzer/builtin 在 content 空时注入文本。
- [x] **Fix D（mod.rs）**：Rule 21 新增续写关键词，禁止 style_enhancer 用于 prose 请求。
- [x] 验证：`cargo test --lib` 929 passed（+5）；fmt / clippy 无新增告警。

### 🐛 v0.30.9 - 续写返回 Inspector 审查模板修复 ✅ (2026-07-20)

- [x] **Fix A（executor.rs）**：inspector draft 兜底注入--当 `capability_id == "inspector"` 且 `draft` 为空时，按 `depends_on` 顺序查找 writer 步骤的 `step_outputs["content"]`，找不到则扫描全部 `step_outputs`，自动注入非空 content 作为 `draft`。
- [x] **Fix B（mod.rs）**：planner 提示词 Rule 9 强化--inspector 必须使用 `"draft": "{{step_id}}"` 传参；JSON 示例增加 inspector 步骤示范。
- [x] 验证：`cargo test --lib` 924 passed（+5：inspector draft 兜底注入 5 场景）；fmt / clippy 无新增告警。

### 🤝 v0.30.4 - 幕前输入历史持久化 ✅ (2026-07-20)

- [x] 幕前底部输入框已输入内容按故事隔离持久化到 localStorage（最近 20 条），关闭窗口/重启后不丢失，↑/↓ 浏览历史、-> 确认填充。
- [x] 保留既有 ghost-hint UX（LLM 建议 <-> 历史记录切换），持久化对导航无侵入；localStorage 不可用时静默降级为内存态。
- [x] 验证：vitest 297 passed（+2）；tsc / prettier 通过。

### 🤝 v0.30.0 — Agency P5：持续学习 + 代理可视化 ✅ (2026-07-19)

- [x] 持续学习双轨：观察层（observations.jsonl，10MB 轮转、防自观察）→ 后台 analyzer（Background 档）→ instinct（trigger/action/confidence 文件层）。
- [x] 置信度引擎：按证据初始化 + 采纳 +0.05 / 纠正 −0.1 / 周衰减 −0.02 / prune（promoted 晋升产物豁免衰减与清理）。
- [x] 晋升管线：confidence ≥0.8 且跨 story 复现 → 学习中心确认 → 物化为 skill.yaml 目录技能（重启自动 reload）。
- [x] 学习中心页（模式列表/置信度/晋升提案/观察流/手动分析）+ 代理工作室页（三角色实时状态卡/黑板视图/活动时间线）。
- [x] eval 场景纳入 CI 专用门禁 step；检查点对比 UI；story 级 token 聚合；rule grader 追读力对齐生产口径。

### 🤝 v0.29.0 — Agency P4：验证循环 ✅ (2026-07-19)

- [x] 四级 grader：code（确定性）→ rule（合同/追读力/规则复检）→ model（rubric 化编辑裁决）→ human（修改率后置信号）。
- [x] Gate v2 加权评分（0.2/0.3/0.5，阈值 0.75）取代二元判定。
- [x] V110 里程碑检查点 + 现在 vs 当时对比（IPC）。
- [x] eval harness：JSON 场景 + pass@k/pass^k + baseline 回归门（随 `cargo test` 纳入 CI）。
- [x] 评估仪表盘页（`agency_eval_overview` 聚合 IPC + 侧栏「创作评估」）。
- [x] migration runner 按最高版本选目；resume 改 spawn 模式。

### 🤝 v0.28.0 — Agency P3：代币优化 + 记忆持久性 ✅ (2026-07-17)

- [x] 角色×任务模型路由：主创 Creative / 管理 Tool / 编辑 Background（经 ModelRole 体系，用户可按角色指派模型）。
- [x] 全局 agency LLM 并发闸门（跨 run 上限 3）+ request_id RAII 注册。
- [x] 上下文注入 token 预算（tiktoken 计数截断）+ 黑板三档目录（catalog/summary/full）+ ToolLoop 会话窗口。
- [x] `agency_sessions` 会话快照（机械提取 + Background 档五段摘要双层）。
- [x] 跨会话恢复 `agency_resume_run`（黑板复制 + stale-replay 防护 + `.storymoss` sessions/ 归档）。
- [x] 同 story 并发 run 原子护栏（部分唯一索引）；创作角色落库去重；质量门判定轮次可追溯；清理 T8 遗留创世专属死代码。

### 🤝 v0.27.0 — Agency 多代理创作框架（创世 2.0）P1+P2 ✅ (2026-07-17)

- [x] 新增 `src-tauri/src/agency/` 模块：黑板协作 + ReAct 工具循环 + 三角色（主创/管理/编辑审计）。
- [x] 质量门（编辑裁决 + 规则复检 + 至多 1 轮修订）；并行稳态循环；按角色并发预算与 run 级 token 预算。
- [x] request_id 定点取消；续写循环 `agency_continue_chapter` / `agency_continue_batch`；创作资产自动落库。
- [x] `smart_execute` 创世路径切换到 agency；旧 GenesisPipeline 移除（TriShot 续写保留）。
- [x] 验证：`cargo test --lib` 834 passed；`npx vitest run` 292 passed；architecture_guard PASSED。

## 🚀 下一步方向

Agency 多代理创作框架 P1–P5 已全部交付（v0.27.0 → v0.30.0），v0.41.0 已把续写收口到三角色同章追加。后续重点：

- **真机验收与学习飞轮调优**：三代理创世/续写的真机盲测；**v0.47.0 设计 §8.2 真机已失败**（《帝国的烟火》2026-08-16 晨，executed）；**须在 v0.48.0 上重跑连续 8 次幕前续写**（需 LLM；CI 仅有 mock），未通过前不得宣称人物丢失/错配、情节混乱、前后文断裂已修复；质量门阈值与 grader 权重校准；持续学习双轨（观察 → instinct → 晋升技能）的置信度参数与晋升质量跟踪。
- **ContextPrioritizer 接到 Agency 热路径**：v0.41.0 以 SceneBeatCard 双锚点为 Critical，分级排序仍仅 Full 路径；长篇续写若再出现 Lost-in-the-Middle 时重评估。
- **characters_present 身份归一**：旧数据 id 与名字混杂，写回/债务匹配可能漏人。
- **本地模型连接超时重试**：keepalive 显示健康时跳过 5s 预探测，死模型仍可能 60s×2 空转（v0.41.2 诊断登记）。
- **续写上下文膨胀（注入层已收口，表内未收口）**：Agency 续写已按拍筛选角色卡/名单/大纲去重/单场前文。`story_outlines` 仍无界追加、跨故事脏角色行不删除（v0.56.0 只 upsert 关系，不合并/删除角色行）；注入层忽略不能替代表内收口。
- **代理可视化深化**：代理工作室 / 学习中心 / 创作评估三页的交互深化（黑板实时性、检查点对比体验、学习飞轮透明度）。
- **云同步与协作**：用户账户、云存储、多设备同步与协作写作增强（沿用下方「后续路线图」方向，暂无具体排期）。

## ✅ v0.26.x 已实施完成

### 📝 v0.26.59 — StoryForge → StoryMoss 品牌收尾，官网落地页上线 ✅ (2026-07-11)

- [x] 完成仓库 tracked 文件 StoryForge → StoryMoss 全局替换。
- [x] GitHub Release 标题更新为 StoryMoss；下次 CI 构建产物名将自动为 StoryMoss。
- [x] `landing/` 官网站点部署至 `https://ai.91z.net`。
- [x] 重写 Hero / ValueProp 产品介绍，加入 Logo。
- [x] 新增平台感知下载按钮，按 OS 自动匹配安装包并直接触发下载。
- [x] 验证：landing `npx vitest run` 19 passed。

### 📝 v0.26.58 — 修复 OpenAI/Deepseek 因 top_p=0 健康检测失败 ✅ (2026-07-09)

- [x] 定位根因：配置中 `top_p: 0.0` 被 OpenAI 兼容 API（含 Deepseek）拒绝。
- [x] `OpenAiAdapter` 序列化前过滤 `top_p`，仅保留 `(0, 1.0]`。
- [x] 新增 `llm::openai` 单元测试。
- [x] 验证：`cargo test --lib` 770 passed。

### 📝 v0.26.57 — 自动划分章节 / 本地导出保存 / 提示词目录 ✅ (2026-07-09)

- [x] 后台设置新增「划分章节方式」：`word_count` 按字数（上限默认 3000 字）、`plot` 按情节。
- [x] 场景保存空闲 30s 后仅对最新章自动切分，避免中间章节改写重排。
- [x] 导出走系统原生保存对话框，文本写 UTF-8，pdf/epub 复制后端临时文件。
- [x] 提示词注册表新增「打开目录」按钮；编辑器改为原生 textarea，避免 CSP 拦截。
- [x] 验证：`cargo test --lib` 769 passed；`npx vitest run` 292 passed；tsc / fmt / format:check 全绿。

### 📝 v0.26.56 — 网关契约测试串行化 ✅ (2026-07-09)

- mock app_data_dir 写 config 测试加锁

### 📝 v0.26.55 — 幕后模型列表开启/关闭 ✅ (2026-07-09)

- 列表页「开启/关闭」；禁用不探测/不调用；活跃自动回退（复用 0.26.54）。

### 📝 v0.26.54 — 修复创作模型被粘性降级绕过 ✅ (2026-07-09)

- [x] 显式角色模型不受粘性 demotion 拦截；Unhealthy resolve 清一次再探
- [x] `set_active_model` / `save_settings` → `clear_model_demotion`
- [x] `generate()` 再提升对齐 `is_promotable_user_model`
- [x] 契约测试：demoted creative / sticky unhealthy / creative X overrides Y

### 📝 v0.26.53 — 故事名取消单击回幕后 ✅ (2026-07-09)

- [x] 故事名移除单击→回幕后；双击改名保留
- [x] 设置按钮为回幕后入口（禅模式也保留）
- [x] Header 测试：单击不调 onOpenBackstage

### 📝 v0.26.52 — 修复模型新增与默认创作模型即时生效 ✅ (2026-07-09)

- [x] `model_config`/`app_settings` 刷新失效 `gateway-status`
- [x] `get_gateway_status` 展示 Unknown；用户显式角色 `is_promotable_user_model`
- [x] `set_active_model(creative)` / `save_settings` 同步 `active_llm_profile`
- [x] `delete_model` 补齐 `emit_data_refresh`

### 📝 v0.26.51 — 幕前故事名与章节名内联改名 ✅ (2026-07-09)

- [x] `displayStoryTitle` / `ensureUntitledStory` / Header 双击改故事名
- [x] `displayChapterTitle` / `EditableChapterTitle` / 顶栏+编辑器上方双击改章节名
- [x] 章节 title 优先 `update_scene`（回写 chapter）

### 📝 v0.26.50 — 修复打字触发后台运行与深度思考假超时 ✅ (2026-07-09)

- [x] AutoIngest 30s 防抖 + BACKGROUND_LLM_SEMAPHORE
- [x] AutoContract 不再 emit contract-auto-progress；前端忽略 running
- [x] backendActivity 不得单独 setIsGenerating(true)
- [x] isGenerating 超时看门狗强制弹诊断

### 📝 v0.26.49 — 修复续写与正文脱节（末句硬锚点） ✅ (2026-07-09)

- [x] `last_n_sentences` + `build_ending_anchor`（末 2 句，最高优先级）
- [x] TriShot Call3 / TimeSliced 在输出纪律之后追加硬锚点
- [x] 契约测试：末句提取、锚点内容、纪律后置序

### 📝 v0.26.48 — 修复自动更新（GitHub Releases） ✅ (2026-07-09)

- [x] `createUpdaterArtifacts: true` + AppImage bundle
- [x] CI 上传 `.sig` / `.app.tar.gz` / AppImage；tag 后校验 `latest.json`
- [x] 下载进度累加；清单 404 可操作错误提示
- [ ] 发布后人工确认旧版客户端能检出并安装本版

### 📝 v0.26.47 — CI 热修复：Rust fmt ✅ (2026-07-09)

- [x] `cargo +nightly fmt` 修复 v0.26.46 rust-check

### 📝 v0.26.46 — 创世方法论全链路 + 题材 match-or-create + 拆书 Phase A/D0 ✅ (2026-07-09)

- [x] P0：5 个 background 模板恢复 `strategy_section` / `quartet_section` + 契约测试
- [x] P1：normalize_methodology_id；Selector 预填；WriteTimeBundle 别名
- [x] P2：Genesis 分步 notes + ContractSeeding 后 methodology_step 推进（雪花→4、HDWB→2）
- [x] EnsureGenreProfileStep match-or-create + 概念题材保真
- [x] 拆书：StoryArc→outline、作者、伏笔落库；chunker 12h/并发止血
- [ ] 拆书 Phase B/C（图表可视化等）— 见审计文档

### 📝 v0.26.45 — Genesis 人物卡强制落地 ✅ (2026-07-09)

- [x] `ProtagonistCard` merge/render/probe（真名 + 欲望/阻力）
- [x] first_scene Critical + TriShot Call3 双重注入
- [x] 与 8% 自重复共享一次额外 Call3 软重试；fail-open
- [ ] 发布后盲测「是谁/要什么/阻力」N≥5

### 📝 v0.26.44 — Genesis 首章质量：开篇骨架与提示词加厚 ✅ (2026-07-09)

- [x] Phase 1：概念提示加厚 + strategy_selector 中文化
- [x] Phase 2：`OpeningSkeletonStep`（≤10s，fail-open + 概念映射降级）
- [x] Phase 3：`infer_narrative_quartet` 接入 Genesis；TriShot 占位用骨架主角
- [x] Phase 4：first_scene 输出纪律单源化；`genesis.opening_skeleton.done` 观测
- [x] USER_GUIDE：创世 30–90s，先骨架后正文
- [ ] Phase 5 A/B 盲测（末世等 5 题材样本）— 发布后对照 `creative_workflow.log`

### 📝 v0.26.43 — 修复底部状态栏 emoji 显示为方框 ✅ (2026-07-09)

- [x] getMajorPhase 纯文案；FrontstageBottomBar 接入 StatusIcon
- [x] 状态解析先剥 emoji 再提取 (Ns)；回归测试

### 📝 v0.26.42 — 修复续写 Tab 提示可见但无幽灵文本 ✅ (2026-07-09)

- [x] 新续写入口 / setGeneratedText 清零 hideGhostUntil
- [x] RichTextEditor 新幽灵到达时清零 postAcceptHideUntilRef（接受中不解除）
- [x] 回归测试：接受后 30s 内新续写须显示幽灵段落

### 📝 v0.26.41 — 记忆统一读模型与 Finalize scene_id 根治 ✅ (2026-07-09)

- [x] V104 drafts.scene_id；run_finalize / SceneEditor / Frontstage 贯穿 scene_id 直写
- [x] V105 story_memory_facts VIEW；V106 memory_items.kg_entity_id；MemoryFacade::list_unified_facts
- [x] get_story_memory_facts IPC + MemoryTab 徽章
- [ ] 物理表 schema 硬合并（明确不做；读模型已统一）
- [ ] 前端孤儿 IPC：`auto_write_cancel` / `auto_revise_cancel` / `get_canonical_state`（已 allowlist）

### 📝 v0.26.40 — 幕后资产闭环 P0–P3 ✅ (2026-07-09)

- [x] P0 侧栏影响徽章 + 合同/KG 文案；诊断组默认折叠
- [x] P1a SceneEditor 收纳 Pipeline 轨（UI 统一；finalize chapter_number 语义另债）
- [x] P1b KG 轻量摘要进 WriteTimeBundle（top-5）
- [x] P1c MCP 降级至设置「扩展」；不进热路径
- [x] P2 MemoryFacade 统一读模型（表不合并）
- [x] quality_gate：**明确永不热路径 LLM**（仅日志 / 未来温路径）
- [x] P3 TracingPanel 资产→prompt 覆盖率
- [x] Schema 合并 kg_entities + memory_items → **读模型统一（v0.26.41）**；物理 DROP 不做
- [x] `run_finalize` chapter_number ↔ scene_id 根治（v0.26.41）
- [ ] 前端孤儿 IPC：`auto_write_cancel` / `auto_revise_cancel` / `get_canonical_state`（已 allowlist）

### 📝 v0.26.39 — 幕后信息架构全面重排 ✅ (2026-07-09)

- [x] 侧栏五组分类 + 中文重命名
- [x] 数据洞察合并（用量/写作/功能使用）
- [x] 设置七 Tab 重组；拆书设置就近；账号死链修复
- [x] SceneEditor vs PipelinePanel UI 统一（v0.26.40）
- [x] KG 记忆与故事合同记忆 **读模型** 统一（v0.26.41）；schema DROP 不做

### 📝 v0.26.38 — 提示词面板与组合智能化 ✅ (2026-07-09)

- [x] 面板 Loading / 打开目录 / 导出修复
- [x] FrameworkSelections methodology + contextual_injectors 回灌 Call 3
- [x] 场景组合预览（preview_prompt_composition）
- [x] quality_gate 策略：永不热路径 LLM（v0.26.40 文档化）
- [ ] 前端孤儿 IPC：`auto_write_cancel` / `auto_revise_cancel` / `get_canonical_state`（已 allowlist）

### 📝 v0.26.37 — 幕前保存与字数 ✅ (2026-07-09)

- [x] 修复 `update_scene` IPC 参数形状（「保存中」常亮）
- [x] `appendAiContent` 后刷新字数并调度自动保存

### 📝 v0.26.36 — 后台配置即时生效 ✅ (2026-07-09)

- [x] `save_settings` → `reload_config` + `app_settings` sync
- [x] `llm_first_chunk_timeout_secs` 接入适配器
- [x] 字体/主题跨窗口 Tauri 事件同步
- [x] TriShot 预算 / writer prompt 读真实配置

### 📝 v0.26.35 — 幕后工作室审计残留 R1–R11 ✅ (2026-07-09)

- [x] R1 Dashboard `scene_count` 真实口径
- [x] R2 CreationPathGuide 快速创作 → `runCreationWorkflow`
- [x] R3 `apply_wizard_to_story` 去重 + KG
- [x] R4 幕后 `genesis-warnings`
- [x] R5/R6 场景序号语义标注
- [x] R7 世界构建文风 Tab
- [x] R8 UsageStats 启发式加强
- [x] R9 伏笔三列 Kanban
- [x] R10 角色→场景跳转
- [x] R11 拆书转故事后导航到场景

### 📝 v0.26.28 Phase 4 — 架构债务与工程体验 ✅ (2026-07-07)

- [x] **外部化 prompts**：`prompts/registry.rs` 中 95 个内置提示词迁移至 `resources/prompts/{category}/{id}.md`，运行时从 Tauri 资源目录加载，保留用户覆盖能力。
- [x] **迁移脚本拆分**：`db/connection.rs` 中 ~2,650 行 inline `run_migrations` 拆分为 `src/db/migrations/V028__*.rs` … `V099__*.rs` 共 70 个编号 Rust 迁移文件；`MigrationRunner` 新增 `RustMigration` trait 统一执行 SQL 与 Rust 迁移。
- [x] **知识图谱手动 CRUD UI**：Graph 页支持新建实体与添加关系。
- [x] **世界构建 AI 生成**：`WorldBuilding` 页新增「AI 生成」按钮，调用 `generateWorldBuildingOptions` 一键生成世界观。
- [x] **角色 AI 扩展**：`Characters` 页新增「AI 扩展」按钮，批量生成并创建角色。
- [x] **叙事分析图表**：`NarrativeAnalysis` 页新增 SVG 折线/面积图展示追读力趋势。
- [x] **策略选择移入 Quick Phase**：`genesis.rs` 中 `StrategySelectionStep` 前移至 `quick_phase_steps()`，`quick_phase_steps` 变为 3 步，`background_steps` 变为 5 步；同步更新步骤编号、进度百分比与测试契约。
- [x] **元文档同步**：`README.md`、`AGENTS.md`、`ARCHITECTURE.md`、`TESTING.md`、`CHANGELOG.md`、`PROJECT_STATUS.md` 版本与内容同步。

### 📝 v0.26.27 Phase 3 — L4 诊断互链、文档与依赖解耦 ✅ (2026-07-07)

- [x] **TracingPanel ↔ GenesisPanel 互链**：Genesis 运行记录可跳转对应生成链路；链路详情可跳转对应 Genesis 运行。
- [x] **Logs 深链**：失败 Genesis 运行一键跳转日志页并预填 `session_id`。
- [x] **UsageStats 按 operation 分组**：全部 / bootstrap / smart_execute / 其他 四标签页。
- [x] **Foreshadowing UX 改进**：`setup_scene_id` 改为场景下拉选择；Ledger 字段在可折叠高级区编辑。
- [x] **前端循环依赖解耦**：`components ↔ stores ↔ hooks ↔ frontstage` 分层清晰化，新增 `types/editor.ts`、`stores/contracts/*`；`appStore.ts` 不再从 `components/EditorSettings.tsx` import；`hooks/contracts/*` 仍待补齐。
- [x] **Tauri 循环依赖解耦**：`creative_engine ↔ llm` 已无互相 import；`model_gateway ↔ router` 仍存少量直接 import，后续继续向 `ports/` / `domain/` 迁移共享 trait。
- [x] **用户文档更新**：`docs/USER_GUIDE.md` 补全 L4 诊断页说明，修正过度承诺，与 v0.26.27 实现一致。
- [x] **元文档同步**：`AGENTS.md`、`ROADMAP.md`、`TESTING.md`、`ARCHITECTURE.md`、`README.md` 版本与内容同步。

### 📝 v0.26.26 Phase 2 — L2 资产补齐与领域层止血 ✅ (2026-07-07)

- [x] **角色页编辑 + 关系 CRUD**：`Characters.tsx` 支持编辑 Genesis 产出角色；新增关系增删改 UI。
- [x] **L2 创世溯源徽章**：Genesis 产出的资产（角色、场景、世界观等）显示「创世」来源标识，手动创建不显示。
- [x] **Story System 合同播种状态卡**：展示 MASTER_SETTING + CHAPTER_1 合同播种状态；失败运行显示警告摘要。
- [x] **Scenes 续写跳转幕前**：`ExecutionPanel` 主行动打开幕前写作界面。
- [x] **拆分 StorySystem.tsx**：标签页拆分为独立组件；原文件 < 200 行，只做 tab 路由。
- [x] **注入 repository traits 到 creative_engine**：`creative_engine/context_builder.rs` 通过 `db/traits.rs` 抽象依赖，领域代码不再直接 `use crate::db::repositories::*`。
- [x] **拆分 db/repositories.rs**：新建 `db/repositories/*.rs`，每个 repo 独立文件，原文件仅做 re-export。

### 📝 v0.26.25 Phase 1 — 可观测性与测试基线 ✅ (2026-07-07)

- [x] **重构 GenesisPanel 步骤模型**：步骤与后端 Quick（3 步）+ Background（5 步）对齐；展示 `steps_json.errors`；支持跳转到 story / 幕前。
- [x] **统一 L1 创作入口 UX**：`Dashboard.tsx`、`Stories.tsx` 与新增 `CreationPathGuide.tsx` 共同引导用户区分三条创作路径。
- [x] **修复 Stories Wizard 重复建故事**：已有故事走 update 路径，避免重复创建。
- [x] **仪表盘统计卡修正**：标签与口径一致；点击卡片可跳转对应页面。
- [x] **高频后端模块首批特征测试**：为 `model_gateway/executor.rs`、`db/repositories.rs`、`memory/ingest.rs` 各补 happy path + 错误路径测试。

### 📝 v0.26.19 Genesis 流程审计与 Phase 2 优化 ✅ (2026-07-06)

**Phase 1 — P0 关键正确性修复**
- [x] `handleSmartGeneration` Gap B 对齐：空 `finalContent` 不锁 `delivered`（与 `handleRequestGeneration` 一致）
- [x] 角色生成世界观上下文修复：`character_future` 不再读取空 `bundle.world_building`，改为 await `world_future` 后用真实 `world_concept` 构造提示词
- [x] `genesis_runs` 表接入：记录创世运行状态机（pending → quick_done → completed/failed）+ story_id + 错误累计
- [x] 新增 `GenesisRunRepository::set_story_id_and_status` / `update_steps_json`

**Phase 2 — P1 架构对齐**
- [x] 后台错误可观测性：`GenesisContext.errors` 共享 `Arc<Mutex<Vec<GenesisStepError>>>`，收集 world update / character relations / scene update / KG relations / contract seeding 的非致命错误，写入 `genesis_runs.steps_json`，发射 `genesis-warnings` 事件供前端 toast
- [x] mutex 中毒锁加固：`PIPELINE_CANCEL_FLAGS` 与 `GatewayExecutor::registry` 改用 `unwrap_or_else(|e| e.into_inner())` 恢复中毒锁，新增 `lock_cancel_flags_recovers_from_poison` 测试
- [x] 文档/注释对齐：`genesis.rs` ChapterSwitch 注释、`window/mod.rs` `auto_accept` 文档、`USER_GUIDE.md` 创世章节更新为 auto-accept 真实路径
- [x] 策略移入 quick_phase 暂缓，记为本节已知债务

**Phase 3 — 测试加固**
- [x] Rust Genesis 契约测试：`compute_trim_ratio`/`should_retry_self_repetition`/`select_first_chapter_content`/`build_first_chapter_chapter_switch` 纯函数边界 + payload 契约；`background_steps` 6 步固定顺序
- [x] 前端 Gap B/C 专用测试 + 状态机端点契约（idle → delivered 可观测效果）
- [x] 跨层共享 trim golden fixture：`tests/fixtures/trim_golden.json`，Rust + TS 双跑锁定 `trim_self_repetition`/`trimSelfRepetition` 跨层一致性
- [x] 降低测试 brittleness：新 Gap C 测试用 `waitFor` 轮询替代固定 `setTimeout`

**Phase 4 — 代码整洁**
- [x] 重命名 `*_future` → `*_gen`（澄清顺序 await，非 tokio::join! 并行）+ 更新 `ParallelWorldOutlineCharacterStep` 注释（标注 world/outline 可并行化延迟债务）
- [x] 去重 `AppConfig::load`（`FirstChapterGenerationStep` 内连续两次合并为单次）
- [x] `appendAiContent` skip 路径不 `markAccepted`（移入实际追加成功的 else 分支）
- [x] `selectChapter` Gap C 重复入站也跳过 setContent（移除 `!isTextAlreadyInEditor` 条件）
- [x] 评估合并 `isGenesisSettingUpRef` → `genesisDeliveryRef`：不合并（覆盖窗口不同，前者覆盖续写 story_created bootstrap，后者仅创世 generating 态）

### 📝 v0.26.18 Genesis 第一章重复竞态加固 ✅ (2026-07-06)

- [x] Gap A：ChapterSwitch auto_accept=true 但 content 为空时 skipContent=true，不标记 delivered
- [x] Gap B：isFirstChapterReady 路径仅在已 append 或编辑器已有内容时标记 delivered
- [x] Gap C：selectChapter 咽喉点新增 delivered + 编辑器已有内容守卫
- [x] 新增 Gap A 回归测试

### 📝 v0.26.17 Issue #4 启动加固：打包 SQL 迁移 ✅ (2026-07-06)

- [x] `tauri.conf.json` 打包 `src/db/migrations/` 到 `$RESOURCE/db/migrations/`
- [x] `setup` 从 Resource 解析 bundled migrations 并传入 `init_db`
- [x] `init_db` 启动前 `create_dir_all`；失败日志含 DB 路径
- [x] 新增 `init_db_succeeds_on_fresh_directory` 回归测试

### 📝 v0.26.16 Genesis 第一章重复根治 + Issue #4 启动稳定性修复 ✅ (2026-07-06)

- [x] 生成侧验证闸门：`genesis.rs` 检测 LLM 自重复比例，≥8% 时 anti-repeat 重试
- [x] Prompt 模板新增「结构纪律」段，禁止首尾回环与整章重复
- [x] 前端单写者状态机：`idle → generating → delivered` 三态替换布尔守卫
- [x] `generating` 态阻塞 `onChapterUpdated` 与 `loadStories` 自动选择
- [x] `delivered` 态阻塞 `setGeneratedText` 幽灵文本恢复
- [x] `textCleanup` 提升为 `src-frontend/src/utils` 共享工具
- [x] Rust `trim_self_repetition` 对齐前端 KMP 最长 border 检测
- [x] Issue #4：`GatewayExecutor::new` 显式接收 `pool`，`setup` 仅在 pool 可用时初始化网关
- [x] 新增不可写应用目录回归测试
- [x] 修复 CI `cargo +nightly fmt -- --check` 与 `npm run format:check` 失败

## ✅ v0.23.x 已实施完成

### 📝 v0.23.74 场景优先架构迁移——Scene 成为唯一叙事真相源 ✅ (2026-06-28)

- [x] Phase 1: 消灭内容双写 — `scenes.content` 为唯一真相源，`chapters.content` 不再直接写入
- [x] Phase 2: 前端编辑器切到 Scene — store `sceneId` 主键，`update_scene` 自动保存
- [x] Phase 3: Commit 触发点迁移 — `SceneCommitDebouncer` 接替 `ChapterCommitDebouncer`
- [x] Phase 4: 创世提示词场景化 — `narrative_first_scene_generate`（14 场景变量），`SceneOutline` 扩展
- [x] 幕前纯正文 — 移除 `SceneDividerNode`，章内容无缝聚合
- [x] `SceneUpdated` 事件新增 `content_changed` 字段

### 📝 v0.23.66 模型角色分配 × 后台并发根治 ✅ (2026-06-28)

- [x] 模型角色分配：创作/工具/后台三层默认模型 + 网关按角色智能调度 + 前端「模型角色分配」卡片
- [x] 后台并发过载根治：`ParallelWorldOutlineCharacterStep` `tokio::join!` 3 路 → 串行 + `BACKGROUND_LLM_SEMAPHORE` 全覆盖

### 📝 v0.23.63 系统提示词可配置 + 第一章注册表化 + 框架级智能路由 ✅ (2026-06-27)

- [x] Gap 1: 第一章正文指令从硬编码 `format!()` 迁移到 PromptRegistry `narrative_first_chapter_generate`（15 个模板变量）
- [x] Gap 2: `LlmProfile.system_prompt_override` → `GenerateRequest.system_prompt` → OpenAI/Anthropic adapter 去硬编码英文
- [x] Gap 3: 新增 `FrameworkSelections` + `build_prompt_framework_catalog()`，Call 1 最快模型自主选择方法论/质量门/注入器
- [x] 前端 ModelModal 新增「系统提示词覆盖」多行文本框

### 📝 v0.23.60 网关探测异步化 + 调度退避 + 并发限流 ✅ (2026-06-27)

- [x] 后台 keepalive 每 10s 刷新缓存 → `is_health_fresh()` 跳过内联 5s 探测，0ms 延迟
- [x] 死模型指数退避 30→60→120→…→3600s
- [x] `BACKGROUND_LLM_SEMAPHORE(1)` 后台 LLM 串行化
- [x] `execute_trishot` → `orchestrator.generate` → genesis DB 保存全线 `log::warn!` 诊断

### 📝 v0.23.59 全面修复并强化模型网关调度 ✅ (2026-06-27)

- [x] `generate_for_request_with_context_and_pipeline` 路由到网关（单点覆盖概念生成 + 5 后台 pipeline）
- [x] `generate_with_fastest` 加 5s 探测 + 回退网关候选链
- [x] 活跃模型连续失败 ≥2 次降级，3 个强制置顶点跳过
- [x] TimeSliced 写作策略从 AppConfig 读取用户配置

### 📝 v0.23.49 推理模型思考链导致 JSON 提取出空对象修复 ✅ (2026-06-26)

- [x] 新增 `strip_reasoning_blocks` 剥离 `önh...` / `<thinking>...</thinking>` 思考链块
- [x] `extract_first_json_object` 跳过空对象 `{}` 继续向后扫描
- [x] 根因：推理模型思考链里的花括号会被 `find('{')` 误当成 JSON 对象，提取出空 `{}` → serde "missing field 'title'"

### 📝 v0.23.48 JSON 提取用括号匹配修复 trailing characters 解析失败 ✅ (2026-06-25)

- [x] 新增 `extract_first_json_object` 用括号匹配精确提取第一个完整 JSON 对象
- [x] 根因：`rfind('}')` 在 JSON 后附带含 `}` 文本时会误提取过多内容

### 📝 v0.23.47 调用模型前实时连接探测 + JSON 尾部多余文本容错 ✅ (2026-06-25)

- [x] 候选模型在实际 LLM 调用前先执行 5s 超时实时探测，探测失败标记 Unhealthy 跳到下一候选
- [x] 三处 WorkflowLogger 日志点：`pre_call_probe.ok` / `pre_call_probe.fail` / `pre_call_probe.timeout`

### 📝 v0.23.46 AI 状态提示使用模型名称 ✅ (2026-06-25)

- [x] `generation-status` 和 `llm-generating-progress` 心跳事件状态文案追加模型名称

### 📝 v0.23.45 IngestPipeline LLM 调用静默化，根治正文后活动卡死与页面崩溃 ✅ (2026-06-25)

- [x] 将 IngestPipeline 的三个 `context_label`（`"记忆-内容分析"`、`"记忆-生成知识"`、`"记忆-叙事事件提取"`）加入 `is_silent_background` 静默列表
- [x] 根因：创世正文返回后 IngestPipeline 并发发起多个 LLM 调用未静默，进度事件覆盖前端主活动导致卡死，本地模型并发崩溃导致页面空白

### 📝 v0.23.44 AI 状态提示使用模型名称 ✅ (2026-06-25)

- [x] `generation-status` 和 `llm-generating-progress` 心跳事件状态文案追加模型名称

### 📝 v0.23.43 前端诊断日志 + log_frontend_event 命令 ✅ (2026-06-25)

- [x] 新增 `log_frontend_event` Tauri 命令，前端可写入 WorkflowLogger

### 📝 v0.23.42 根治创世卡在"最终输出"：BGP-4 自死锁修复 ✅ (2026-06-25)

- [x] BGP-4 从 `spawn_blocking().await` 改为 `tokio::spawn`（fire-and-forget）
- [x] 根因：BGP-4 同步等待 DB 查询与 BGP-1/BGP-3 竞争 `std::sync::Mutex` 自死锁

### 📝 v0.23.40 参照现有诊断机制添加 WorkflowLogger 日志点 ✅ (2026-06-25)

- [x] Bug A 日志点：`genesis.first_chapter.generated`、`genesis.chapter_switch.sent`、`genesis.final_content`
- [x] Bug B 日志点：`smart_execute.start`、`trishot.call3.done`、`trishot.bgp4.start`/`bgp4.done`
- [x] 前端 `[DEBUG-dup]` / `[DEBUG-act]` console.warn 诊断日志

### 📝 v0.23.37 Genesis 活动清理 + 前端正文重复修复尝试 ✅ (2026-06-25)

- [x] Genesis 成功路径补发 `smart-execute-progress` completed/error 事件
- [x] `smart-execute-progress` 处理器把 timeout/error 映射为 failed

### 📝 v0.23.36 创世正文清洗 + 后台作业不阻塞输入 ✅ (2026-06-25)

- [x] TriShot Call 3 追加 `NOVEL_OUTPUT_DISCIPLINE` 输出纪律段（禁元评论/markdown/小节标题/幕结束批注）
- [x] 新增 `sanitize_novel_output` 后处理兜底（逐行去 markdown→截断尾部元评论→剥离前导过渡语→去整行小节标题/批注）
- [x] 7 个单元测试覆盖各场景（前导剥离/尾部截断/markdown清洗/幕结束/小节标题/纯净正文不误伤/空输入）
- [x] Genesis 后台阶段事件打 `metadata: {background: true}` 标记，前端跳过注册 running activity，输入框不再被禁用

### 🩹 v0.23.35 采摘 Step1 JSON 解析容错 ✅ (2026-06-23)

- [x] `memory/ingest.rs` 6 个反序列化结构体补 `#[serde(default)]`，修复 `missing field entity_type`

### 🏛️ v0.23.34 select_candidates Mutex 自死锁修复 ✅ (2026-06-23)

- [x] 全链路 15 个诊断标记精确定位自死锁位置
- [x] 根因：`health_registry.lock()` MutexGuard 不释放，`is_model_available` 再次 lock → std::sync::Mutex 不可重入 → 自死锁
- [x] 修复：health 锁移入嵌套块作用域，块结束时自动释放
- [x] Call 1 走 select_fastest_profile 不受影响，Call 3 走 select_candidates 此前必死锁
- [x] 验证：`cargo test --lib` **556 passed / 0 failed / 2 ignored**

### 🚑 v0.23.19 根治 600s 超时：record_llm_call DB 写入不再阻塞 tokio worker ✅ (2026-06-22)

- [x] 生产连接池 `init_db` 补 `.connection_timeout(5s)`，防止 `pool.get()` 无限阻塞
- [x] `record_llm_call` 改为 fire-and-forget `spawn_blocking`，DB 写入提交到阻塞线程池立即返回
- [x] 工作流日志新增 `llm.record_call.spawn` phase 标记提交点
- [x] 验证：`cargo test --lib` **556 passed / 0 failed / 2 ignored**

### 🔬 v0.23.18 行级诊断：execute_generation Ok 分支 12+ 标记 ✅ (2026-06-22)

- [x] `execute_generation` Ok 分支每步前后插入工作流日志标记（`record_call.start` → `try_state` → `db_write` → `db_done` → `emit_completed.start` → `generate.return_ok`）
- [x] 新增 5 个独立模块测试（心跳 abort、阻塞 emit、Mutex 死锁、pool 超时、record 非阻塞）

### 🛡️ v0.23.17 心跳阻塞 + 连接池超时双保险 ✅ (2026-06-22)

- [x] `heartbeat_handle.await` 用 `tokio::time::timeout(5s)` 包裹
- [x] 测试连接池补 `.connection_timeout(10s)`
- [x] `record_llm_call` 内部添加诊断标记

### 🔧 v0.23.16 Genesis 快速阶段卡死修复 + E2E 集成测试 ✅ (2026-06-22)

- [x] `story_repo.create()` 改用 `tokio::task::spawn_blocking` 异步化
- [x] 新增 `scripts/test_trishot_e2e.py` E2E 集成测试（73.2s 完成，1852 中文字）

### 🔧 v0.23.15 TriShot 管线 4 处缺陷修复 ✅ (2026-06-22)

- [x] P0: 预检失败时调 `AutoContractBuilder::auto_fill` 补齐角色后重试
- [x] P1: `novel_bootstrap_background_started` → `novel_bootstrap_first_chapter_ready`
- [x] P2: Call 1/2 预算守卫用 `total_start` 计算已耗时间；Call 3 超时 30-120s + 空内容检查

### 🏗️ v0.23.14 干净健康的模型池 + 两阶段 Genesis ✅ (2026-06-22)

- [x] 启动归零清空 `llm_calls` + 过滤 `HealthRegistry` 残留；删除/更新模型级联清理
- [x] Genesis 拆分为 `quick_phase_steps()`（概念+第一章 TriShot）+ `background_steps()`（世界观/大纲/角色）

### 🔒 v0.23.13 强制所有生成路径使用活跃模型 ✅ (2026-06-22)

- [x] `LlmService::select_profile_for_request` 无条件优先返回 `active_llm_profile`
- [x] `GatewayExecutor::select_candidates` 将健康活跃模型强制置顶为 primary
- [x] `GatewayExecutor::select_fastest_profile` 健康活跃模型无条件优先，不再受 TTFB 阈值限制
- [x] Genesis 故事概念、TriShot Call 1、普通路由生成全部走用户当前设置的活跃模型
- [x] 新增模型保存后即时刷新注册表并执行健康探测

### 🎯 TriShot 三击生成管线 ✅ (v0.23.0)

- [x] GenerationMode::TriShot 三击模式（与 Fast/TimeSliced/Full 并存）
- [x] prompt_synthesis 模块（manifest + synthesizer + refiner）
- [x] GatewayExecutor::select_fastest_profile + generate_with_fastest
- [x] PlanExecutor TriShot 快速路径（跳过计划生成 LLM）
- [x] PlanStep::long_running 跳过 90s 步超时
- [x] execute_trishot 完整管线（Call 1 → Call 2 → Call 3 + 预算守卫）
- [x] BGP-2 auto_rewrite_executor（HIGH 自动改写 / LOW 建议）
- [x] SyncEvent::ContentAutoRevised / RevisionSuggested
- [x] 前端「三击模式」配置选项
- [x] BGP-3 后台 IngestPipeline（补 smart_execute 路径缺口）
- [x] BGP-1/BGP-4 后台审计+洞察链式 spawn
- [x] silent_background 白名单扩展（4 个新标签）

### 🧩 v0.23.4 智能层闭环落地 ✅ (2026-06-21)

- [x] LLM JSON mode 原生支持（`ResponseFormat::JsonObject`）
- [x] OpenAI/Ollama 适配器结构化输出接线
- [x] Review/Refine Pipeline 解析 `refinement_notes`
- [x] `MemoryBudget::for_task_type` 强类型化预算参数
- [x] 拆书存储统一：`reference_characters` / `reference_scenes` 删除，汇入 `narrative_*` 表
- [x] 迁移 `V100__拆书存储统一_删除_reference_表.sql`

### 🎨 v0.23.5 CI 格式化修复 ✅ (2026-06-21)

- [x] Rust nightly `cargo fmt` 格式化差异清零
- [x] 前端 Prettier 格式化差异清零
- [x] GitHub Actions `rust-check` / `frontend-check` 通过

### 🐛 v0.23.6 修复 macOS 启动崩溃 ✅ (2026-06-22)

- [x] 修复 `state() called before manage() for Arc<dyn VectorStore>` 启动 panic
- [x] `LanceVectorStore` 创建与 `app.manage` 提前到依赖组件之前
- [x] 全平台 CI 构建通过，生成 `.dmg` / `.deb` / `.msi`

### 📋 v0.23.7 诊断信息增强 ✅ (2026-06-22)

- [x] 修复诊断卡片版本号硬编码为 `0.16.0`
- [x] 修复前端/后端超时文案硬编码 `200s` / `180s`
- [x] 诊断信息新增 AI 生成模式、当前模型 ID/名称/提供商/端点
- [x] 诊断信息新增最后调用模型与最后发给 LLM 的提示词全文
- [x] 后端 `LlmService` 发射 `llm-prompt-sent` 事件供前端诊断捕获

### 🚀 v0.23.8 AI 进度指示精细化 ✅ (2026-06-22)

- [x] `LlmGeneratingProgress` 新增 `model_id`、`provider`、`prompt_chars`、`prompt_tokens`、`response_tokens`
- [x] 进度文案具体化：连接模型、组合提示词、等待回应、模型回应 token 数、解析结果
- [x] 新增 `diagnostics::DiagnosticStore` 与 `get_last_llm_prompt` 命令
- [x] 解决大提示词事件丢失导致诊断“未捕获”的问题

### 📚 v0.23.9 运行时创作资产能力清单 ✅ (2026-06-22)

- [x] 应用启动时自动生成并刷新全部系统创作资产目录
- [x] `AssetCapabilityManifest` 注入 Tauri State
- [x] TriShot Call 1 prompt 注入【系统可用创作资产目录】
- [x] TriShot Call 3 透传 `selected_asset_ids` / `asset_tags` 给 ModelGateway
- [x] ModelGateway dispatcher 识别 methodology/beat_card/story_engine/pressure_relationship/style_dna/skill 等标签
- [x] 修复 TriShot `request_id` 错误赋值、Call 1 无预算守卫

### 🎯 v0.23.10 模型网关优先使用当前活跃模型 ✅ (2026-06-22)

- [x] `select_fastest_profile` 优先使用当前 `active profile`（健康且 TTFB 不比最快模型差太多）
- [x] `select_candidates` 保证活跃模型始终出现在候选链中

### 🛡️ v0.23.11 诊断提示词过滤探测/静默调用 ✅ (2026-06-22)

- [x] 静默/探测调用不再更新 `DiagnosticStore` 和 `llm-prompt-sent` 事件
- [x] 避免 `model_gateway_probe` 的 `Respond with exactly the word OK.` 覆盖诊断提示词

### 🐛📝 v0.23.12 活跃模型优先 + 智能创作流程日志 ✅ (2026-06-22)

- [x] `GatewayExecutor::generate` 强制把当前活跃模型放到候选链首位
- [x] `select_fastest_profile` 无算力档案时也优先使用活跃模型
- [x] 新增 `WorkflowLogger`，记录 TriShot/LLM/ModelGateway 各阶段到 `logs/creative_workflow.log`
- [x] 诊断卡片显示工作流日志路径与最近日志

## ✅ v0.22.x 已实施完成

### 🧩 「异星球末世生存」复合题材创作流程优化 ✅ (v0.22.4)

- [x] GenreResolver 题材解析服务
- [x] GenreProfile 中文别名扩展
- [x] StrategySelector / build_selected_strategy / story_concept_prompt 接入 GenreResolver
- [x] AssetNode tags 与资产同步标签注入
- [x] IntentionGraphPlanner 复合题材资产补充发现
- [x] GatewayRequest asset_tags / discovered_asset_ids 透传
- [x] TaskClassifier / GatewayExecutor 资产标签感知调度
- [x] WriteTimeBundle secondary_genre_profile_strategy 复合题材续写补强

### 🔐 钥匙串彻底移除 + 模型健康报告自动刷新 ✅ (v0.22.3)

- [x] 移除 keyring crate（全平台依赖）
- [x] 移除 secure_storage 模块
- [x] API Key 改为直接存 SQLite
- [x] 模型健康报告每 30 秒自动刷新
- [x] AppConfig.load() 热路径冗余调用消除
- [x] Phase A：TimeSliced 路径全资产注入（StyleDNA六维+方法论+体裁画像+写作策略）
- [x] Phase B：Inspector 全资产注入（体裁画像+角色状态+活跃冲突+四元组+方法论）
- [x] Phase C：意图感知调度接线（agent_type→intent 自动推导，activate classify_by_intention）
- [x] Phase D：算力档案消费闭环（CapabilityProfile TTFB/TPS 参与候选排序）
- [x] Phase E：资产→生成参数规则映射（asset_params.rs）
- [x] Phase F：GenreProfile 推荐资产字段（Migration 96 + 4 新列 + 种子数据 7 题材）

### 提示词全量可配置化 ✅

- [x] 79 个提示词全部纳入 PromptRegistry（21 个分类）
- [x] 前端 Monaco 编辑器 + 批量导入/导出
- [x] 40+ 个原硬编码提示词全部接入 registry
- [x] 15 个假接入 key 修复为真实 DB 覆盖

### SING 意图图集成 ✅

- [x] Migration 95：6 张意图图表
- [x] 意图合成流水线（LLM 增强 + 规则回退）
- [x] PPR 分层发现
- [x] 动态 ReAct 执行
- [x] IntentionGraphPlanner × PlanExecutor 集成
- [x] 前端诊断面板（IntentionGraphDiagnostics）

### v0.20.x 基础设施 ✅

- [x] Phase 1-5: SING 数据层/离线合成/分层发现/PlanGenerator重构/动态ReAct
- [x] Phase 6: 模型网关意图感知集成
- [x] Phase 7: 前端意图图诊断面板
- [x] P0 断环修复: 资产同步/意图分类/执行图持久化/LLM合成/PPR传播
- [x] 真实模型测试（Gemma4-e2b, 6/6）
- [x] Multi-Agent Sessions（6种助手类型）

### Phase 4: AI 智能生成 ✅

**状态**: 完整实现

- [x] NovelCreationAgent
- [x] NovelCreationWizard 组件
- [x] 卡片式选择 UI
- [x] 首个场景自动生成

### Phase 5: 工作室配置系统 ✅

**状态**: 完整实现

- [x] StudioConfig 模型
- [x] StudioManager（导入/导出）
- [x] ZIP 格式支持
- [x] 默认主题配置

### Phase 6: 场景版本系统 ✅ (v3.1.0)

**状态**: 完整实现

- [x] SceneVersionRepository（版本CRUD）
- [x] SceneVersionService（比较、恢复、统计）
- [x] VersionTimeline 组件（垂直时间线）
- [x] DiffViewer 组件（差异对比）
- [x] ConfidenceIndicator 组件（置信度可视化）
- [x] 版本链管理（supersession）

### Phase 7: 混合搜索系统 ✅ (v3.1.0)

**状态**: 完整实现

- [x] BM25 Search（CJK二元组分词）
- [x] Hybrid Search（RRF融合排序）
- [x] Entity Hybrid Search（名称+向量）
- [x] 可配置权重和参数

### Phase 8: 记忆保留系统 ✅ (v3.1.0)

**状态**: 完整实现

- [x] RetentionManager（遗忘曲线计算）
- [x] 五级优先级分类
- [x] 遗忘时间预测
- [x] 保留报告生成
- [x] 上下文窗口优化

### Phase 9: 幕前界面重构与本地模型 ✅ (v3.1.1)

**状态**: 完整实现

- [x] 精简侧边栏（仅保留"幕后"按钮）
- [x] OKLCH 颜色系统重构（去除 AI 感模板色）
- [x] LXGW WenKai 字体替换（去除 Crimson/Inter）
- [x] Blockquote 与微交互重设计（Waza 原则）
- [x] 顶部动态状态栏
- [x] 底部 LLM 对话栏（悬停显示、模型状态灯、去除模式切换图标）
- [x] 流式对话交互（Enter 发送 / Shift+Enter 换行）
- [x] 本地三模型配置（Gemma / Qwen3.5 / bge-m3）
- [x] Tauri Windows 构建与打包（MSI + NSIS）
- [x] GitHub Actions CI 图标修复（macOS / Ubuntu）

---

### Phase 10: 设计-实现对齐修复 ✅ (v5.6.0)

**状态**: 全部完成

- [x] Scene 删除外键清理（chapters.scene_id → NULL）
- [x] Wizard 同步事件（story_created + data_refresh）
- [x] Character relationships 真实查询（character_relationships 表 JOIN）
- [x] Collab 文档 OT 重建（operations apply 重建内容）
- [x] Workflow EdgeCondition 条件求值（8 种运算符）
- [x] Task 心跳超时指数退避重试
- [x] Outline/Foreshadowing/Payoff 修改后同步事件
- [x] Cache 对称失效（sceneUpdated↔chapters、chapterDeleted↔scenes）
- [x] Workflow 节点 300s 超时
- [x] INGEST_COOLDOWN 24h 过期清理
- [x] FrontstageApp 真实 feedback（移除 mock learnings）
- [x] WritingStyle 更新同步事件
- [x] Workflow 并发守卫与重试幂等性
- [x] Pending vector SQLite 持久化
- [x] Task 执行 300s 超时

### Phase 11: 提示词全面可配置化 ✅ (v0.19.0)

**状态**: 全部完成

- [x] 35+ 内置提示词注册表（`prompts/registry.rs`）
- [x] 15 个 `PromptCategory` 分类体系
- [x] 雪花法 10 步提示词注入注册表
- [x] 5 个内置技能提示词映射（`skill_id_to_prompt_id`）
- [x] Memory / Knowledge / MultiAgent 模块接入注册表
- [x] 前端 PromptsPanel 重写（分类 + 搜索 + 批量重置 + 默认值预览）
- [x] GeneralSettings 精简为「提示词注册表」链接卡片
- [x] `reset_all_prompt_overrides` 批量重置 IPC
- [x] 运行时覆盖生效（`resolve_prompt()` 优先查 DB）

---

## 📊 v0.19.0 项目状态

| 模块             | 完成度   | 说明                                                                                                    |
| ---------------- | -------- | ------------------------------------------------------------------------------------------------------- |
| 场景化叙事系统   | 100%     | Scene 模型、StoryTimeline、SceneEditor                                                                  |
| 增强记忆系统     | 100%     | Ingest/Query Pipeline、Knowledge Graph、LanceDB 语义搜索、Pending Vector SQLite 持久化                  |
| AI 智能生成      | 100%     | NovelCreationAgent、Bootstrap 两阶段、创建向导、真实自适应学习反馈                                      |
| 工作室配置       | 100%     | 导入/导出、主题系统                                                                                     |
| 混合搜索         | 100%     | BM25 + Vector RRF融合 + 语义嵌入                                                                        |
| 场景版本         | 100%     | 版本历史、对比、恢复                                                                                    |
| 记忆保留         | 100%     | 遗忘曲线、优先级管理                                                                                    |
| 幕前界面         | 100%     | 精简侧边栏、幽灵文本、`/` 菜单                                                                          |
| 幕前幕后自动关联 | 100%     | Chapter↔Scene 双向映射、state_sync、实时同步、Cache 对称失效完整、writingStyle/storySelected 缓存精确化 |
| 后台自动化       | 100%     | Workflow 持久化、能力进化反馈环、向量索引闭环（Chapter + Scene）、Workflow 幂等性                       |
| 本地模型配置     | 100%     | 三模型集成                                                                                              |
| 提示词可配置化   | 100%     | 35+ 提示词注册表、15 分类、前端完整管理面板、运行时覆盖生效                                             |
| Tauri 构建       | 100%     | MSI + NSIS 安装包                                                                                       |
| 设计-实现对齐    | 100%     | v5.6.4 Tauri IPC rename_all 修复                                                                        |
| **整体 v0.19.0** | **100%** | 核心功能全部完成                                                                                        |

---

## 🚀 编译状态

```bash
$ cd src-frontend && npm run build
    vite v6.4.2 building for production...
    ✓ 2156 modules transformed.
    dist/                     655.75 kB │ gzip: 216.60 kB
```

```bash
$ cd src-tauri && cargo tauri build
    Finished release profile [optimized] target(s) in 8m 04s
       Built application at: target/release/storymoss
    Finished 3 bundles at:
        target/release/bundle/dmg/StoryMoss_0.23.6_aarch64.dmg
        target/release/bundle/deb/storymoss_0.23.6_amd64.deb
        target/release/bundle/msi/StoryMoss_0.23.6_x64_en-US.msi
```

```bash
$ cd src-tauri && cargo test --lib
    running 538 tests
    test result: ok. 538 passed; 0 failed; 2 ignored
```

✅ **编译成功** | ✅ **测试全绿** | ✅ **打包成功**

---

## 🆕 v3.1.1 新增依赖

| 依赖                          | 版本    | 用途             |
| ----------------------------- | ------- | ---------------- |
| @tiptap/react                 | ^3.22.3 | 幕前富文本编辑器 |
| @tiptap/starter-kit           | ^3.22.3 | TipTap 基础扩展  |
| @tiptap/extension-placeholder | ^3.22.3 | 占位符扩展       |

---

## 📋 后续路线图

### v3.2.x 进行中

- [x] LLM 真实 SSE 流式输出
- [x] Anthropic 适配器
- [x] Ollama 适配器
- [x] 实体嵌入持久化修复

#### 向量存储增强

- [x] SQLite 向量存储持久化（已替代 JSON-memory fallback）
- [ ] LanceDB 持久化存储（ blocked：Arrow 依赖与当前工具链冲突）
- [x] 实体向量持久化（`kg_entities.embedding` BLOB 读写修复）
- [x] 实体向量自动更新（属性变更时重新生成嵌入）
- [x] 语义搜索优化
- [ ] 向量索引性能优化

#### 知识图谱可视化

- [x] 实体关系图谱可视化
- [x] 交互式图谱浏览（双击聚焦、搜索筛选、类型过滤）
- [x] 实体详情弹窗
- [x] 关系强度可视化

#### 记忆系统增强

- [x] 自动归档系统（一键归档 + 恢复 + 已归档浏览）
- [x] 创建向导自动 Ingest
- [x] 实体嵌入持久化
- [x] 知识蒸馏
- [x] 记忆压缩

#### 协作功能

- [x] 评论和批注系统
- [x] 修订模式
- [x] 变更追踪

### v3.3.0 (中期计划)

#### 云端同步

- [ ] 用户账户系统
- [ ] 云存储集成
- [ ] 多设备同步

#### 协作写作增强

- [ ] 实时协作场景编辑
- [ ] 评论和批注系统
- [ ] 修订模式

#### 插件市场

- [ ] Skills 分享平台
- [ ] 主题市场
- [ ] Agent 模板市场

#### 导出增强

- [ ] 自定义导出模板
- [ ] 批量导出
- [ ] 自动发布集成

### v4.0.0 (长期计划)

#### 技术架构升级

- [ ] WebAssembly 前端 (Leptos)
- [ ] 自研小模型部署
- [ ] 边缘计算支持

#### 多人实时协作

- [ ] OT 算法完整实现
- [ ] 实时光标同步
- [ ] 冲突解决机制

#### 移动端支持

- [ ] iOS 应用
- [ ] Android 应用
- [ ] 响应式 Web 版本

#### 发布平台集成

- [ ] 起点中文网集成
- [ ] 晋江文学城集成
- [ ] 自出版平台 (Amazon KDP)

---

## 📈 历史版本

### v0.23.13 (2026-06-22)

- [x] 强制 Genesis / TriShot / 普通路由生成统一使用用户设置的活跃模型
- [x] `select_profile_for_request`、`select_candidates`、`select_fastest_profile` 全部优先活跃模型
- [x] 新增模型保存后即时健康探测并刷新网关注册表

### v0.23.12 (2026-06-22)

- [x] 活跃模型强制优先，修复连接错误模型导致的长超时
- [x] 新增 WorkflowLogger 记录 TriShot/LLM/ModelGateway 详细执行步骤

### v0.23.11 (2026-06-22)

- [x] 诊断提示词过滤探测/静默调用，避免被 probe prompt 覆盖

### v0.23.10 (2026-06-22)

- [x] `select_fastest_profile` 优先使用当前活跃模型，避免连到旧模型
- [x] `select_candidates` 候选链兜底活跃模型

### v0.23.9 (2026-06-22)

- [x] 运行时创作资产能力清单：启动时刷新全部系统资产并注入 TriShot/ModelGateway
- [x] TriShot Call 1 可见全局资产，Call 3 透传选中资产给模型网关
- [x] 修复 TriShot request_id 错误与 Call 1 预算守卫

### v0.23.8 (2026-06-22)

- [x] AI 进度指示精细化：连接模型、组合提示词、等待回应、模型回应、解析结果
- [x] 新增 `DiagnosticStore` 与 `get_last_llm_prompt` 命令，提升提示词诊断可靠性

### v0.23.7 (2026-06-22)

- [x] 诊断卡片版本号改为从 `package.json` 动态读取
- [x] 超时文案去硬编码，读取用户实际设置
- [x] 诊断信息新增 AI 生成模式、当前模型、最后 LLM 提示词

### v0.23.6 (2026-06-22)

- [x] 修复 macOS 启动崩溃（VectorStore State 初始化顺序）
- [x] 全平台 CI 构建通过（`.dmg` / `.deb` / `.msi`）

### v0.23.5 (2026-06-21)

- [x] CI 格式化修复（Rust nightly fmt + 前端 Prettier）
- [x] `rust-check` / `frontend-check` 通过

### v0.23.4 (2026-06-21)

- [x] LLM JSON mode 原生支持（OpenAI/Ollama）
- [x] Review/Refine Pipeline 结构化输出
- [x] MemoryPack 预算参数强类型化
- [x] 拆书存储统一，删除 `reference_characters` / `reference_scenes`

### v0.23.3 (2026-06-21)

- [x] MigrationRunner 交错执行修复
- [x] V092 测试基线 48 个失败清零
- [x] `narrative_*` 表 `status` 列补齐

### v0.23.2 (2026-06-21)

- [x] `SyncEvent::ChapterCommitted`
- [x] 前端编辑器状态收敛到 `frontstageStore`

### v0.23.1 (2026-06-21)

- [x] 全局单例清零（14 个）
- [x] 模块循环依赖斩断

### v0.23.0 (2026-06-21)

- [x] TriShot 三击生成管线
- [x] prompt_synthesis 模块
- [x] BGP-2 智能改写
- [x] 前端「三击模式」配置

### v3.1.1 (2026-04-13)

- [x] 幕前界面重构（Waza 设计原则）
- [x] OKLCH 颜色系统 / LXGW WenKai 字体
- [x] 本地三模型配置
- [x] Tauri Windows 构建打包
- [x] GitHub Actions CI 跨平台修复

### v3.1.0 (2025-04-13)

- [x] 混合搜索
- [x] 场景版本管理
- [x] 记忆保留曲线

### v3.0.0 (2025-04-12)

- [x] 场景化叙事架构
- [x] 增强记忆系统
- [x] AI 智能生成
- [x] 工作室配置

### v2.0.x (已完成)

- [x] 双界面架构 (幕前/幕后)
- [x] 技能系统
- [x] MCP 支持
- [x] 状态管理
- [x] 模型路由
- [x] 进化算法
- [x] 导出功能 (PDF/EPUB)

### v1.x (已完成)

- [x] 基础架构
- [x] LLM 集成
- [x] 数据库设计
- [x] 前端界面

---

## 🎯 优先级说明

| 优先级 | 说明               |
| ------ | ------------------ |
| P0     | 核心功能，必须完成 |
| P1     | 重要功能，影响体验 |
| P2     | 增强功能，锦上添花 |
| P3     | 未来规划，长期目标 |

---

## 📚 相关文档

- [V3 架构计划](docs/plans/ARCHITECTURE_V3_PLAN.md) - V3 详细设计
- [CHANGELOG](CHANGELOG.md) - 版本变更记录
- [PROJECT_STATUS](PROJECT_STATUS.md) - 详细项目状态
