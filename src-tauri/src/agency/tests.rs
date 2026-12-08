use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

use super::*;
use crate::{
    agency::{
        budget::{AgencyBudget, DEFAULT_RUN_TOKEN_BUDGET},
        coordinator::*,
        persist::PersistMode,
        repository::AgencyRepository,
        tool_loop::LoopLlm,
        tools::ToolRegistry,
    },
    db::{create_test_pool, repositories::SceneRepository},
    error::AppError,
};

/// 长前提（> 100 字符），跳过 PROBLEM logline 生成（v0.30.22）。
/// 现有 genesis 测试的 MockLlm 队列按原始调用序设计，logline 额外
/// LLM 调用会消费首条响应导致队列错位。使用长前提确保 logline 不触发。
const LONG_PREMISE: &str = "在一个被双星辐射笼罩的废土世界，孤独的拾荒者偶然发现了传说中星海遗迹的\
    坐标碎片。为了拯救日渐衰败的家园，他必须穿越致命的辐射区、躲避掠夺者的追杀，在遗迹中找到\
    改变命运的力量。这是一个关于生存、勇气、牺牲和希望的科幻故事，讲述人性的光辉与黑暗。";

pub(crate) struct MockLlm {
    responses: Mutex<VecDeque<String>>,
    /// 已收调用记录（user_prompt 原文），供调用顺序断言。
    calls: Mutex<Vec<String>>,
    /// complete() 的 system prompt，供大纲方法论断言。
    systems: Mutex<Vec<String>>,
    /// complete_json 调用记录（F3 JSON mode 断言用；同时计入 calls）。
    json_calls: Mutex<Vec<String>>,
}

impl MockLlm {
    pub(crate) fn scripted(lines: Vec<&str>) -> Arc<Self> {
        Arc::new(Self {
            responses: Mutex::new(lines.into_iter().map(String::from).collect()),
            calls: Mutex::new(Vec::new()),
            systems: Mutex::new(Vec::new()),
            json_calls: Mutex::new(Vec::new()),
        })
    }

    fn next(&self, u: &str) -> Result<String, AppError> {
        self.calls.lock().unwrap().push(u.to_string());
        self.responses
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| AppError::validation_failed("mock exhausted", None::<String>))
    }
}

#[async_trait::async_trait]
impl LoopLlm for MockLlm {
    async fn complete(
        &self,
        s: &str,
        u: &str,
        _t: crate::router::TaskType,
        _m: i32,
    ) -> Result<String, AppError> {
        self.systems.lock().unwrap().push(s.to_string());
        self.next(u)
    }

    async fn complete_json(
        &self,
        _s: &str,
        u: &str,
        _t: crate::router::TaskType,
        _m: i32,
    ) -> Result<String, AppError> {
        self.json_calls.lock().unwrap().push(u.to_string());
        self.next(u)
    }
}

/// Gate v2 时代的高分正文：≥800 字、低重复（编号句互不相同，与
/// graders 高分用例同一形态）、结尾悬念钩子 + 爽点（震惊）+ 微兑现
/// （果然/约定）信号——code≈1.0；rule 侧追读力已对齐生产口径
/// （每命中 +0.1），rule≈0.45，旧格式 pass 裁决（model 回退 0.85）
/// 加权 ≈0.76 仍过 0.75 阈值。
fn pass_grade_content(prefix: &str) -> String {
    let mut s = String::from(prefix);
    for i in 1..=24 {
        s.push_str(&format!(
            "第{i}拍里，{i}号巷的守夜人把{i}封旧信交给林雪，沈夜在{i}步之外停住，雨点打在刀背上。"
        ));
    }
    s.push_str("她果然没有忘记约定，全场震惊。下一秒，门外传来脚步声——真相究竟是谁留下的？");
    s
}

/// 一次通过（verdict=pass）的完整脚本：concept → producer(tool,final) →
/// writer(tool,final) → editor(final)
fn pass_script() -> Arc<MockLlm> {
    let chapter = pass_grade_content("第一章正文：风沙中的拾荒者。");
    let write = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"拾荒者登场"}}}}"#,
        chapter
    );
    MockLlm::scripted(vec![
        r#"{"title":"测试之书","genre":"科幻","logline":"拾荒者的星环之旅"}"#,
        r#"{"type":"tool","name":"board_write","args":{"zone":"asset","item_type":"world","key":"世界观","content":"双星废土","summary":"双星废土"}}"#,
        r#"{"type":"final","content":"资产就绪"}"#,
        write.as_str(),
        r#"{"type":"final","content":"第一章完成"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[\"可加强嗅觉描写\"],\"comments\":\"合格的首章\"}"}"#,
    ])
}

#[tokio::test]
async fn test_genesis_end_to_end_pass() {
    let pool = create_test_pool().unwrap();
    let coordinator = AgencyCoordinator::for_test(pool.clone(), pass_script());
    let result = coordinator.run_genesis("r1", LONG_PREMISE).await.unwrap();
    assert!(!result.revised);
    // v0.30.35：editor 质检后台化，genesis 返回 pending 裁决（后台填充）
    assert_eq!(result.verdict.verdict, "pending");
    // run 状态 completed
    let repo = AgencyRepository::new(pool.clone());
    let run = repo.get_run("r1").unwrap().unwrap();
    assert_eq!(run.status, "completed");
    assert_eq!(run.story_id.as_deref(), Some(result.story_id.as_str()));
    // 黑板资产区与草稿区有内容（v0.30.35：editor 质检后台化，审查区前台为空）
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let snap = board.snapshot("r1").unwrap();
    assert_eq!(snap.assets.len(), 1);
    assert_eq!(snap.drafts.len(), 1);
    assert!(
        snap.reviews.is_empty(),
        "genesis 前台不再写审查区（editor 后台质检）: {:?}",
        snap.reviews
    );
    // Scene 已装配，正文来自草稿
    let scene = SceneRepository::new(pool.clone())
        .get_by_id(&result.scene_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        scene.content.as_deref(),
        Some(pass_grade_content("第一章正文：风沙中的拾荒者。").as_str())
    );
    assert!(result.chapter_chars > 0);
}

// v0.30.35：test_genesis_revision_path 已移除--editor 质检后台化后 genesis
// 前台不再做修订（修订需主创 LLM 且可能再顶满超时，由用户据 toast 手动
// 重试）。修订路径仍在续写 handle_gate 中保留并经其测试覆盖。

#[tokio::test]
async fn test_genesis_aborts_when_producer_fails() {
    let pool = create_test_pool().unwrap();
    let llm = MockLlm::scripted(vec![
        r#"{"title":"测试之书","genre":"科幻","logline":"x"}"#,
        "不是 JSON",
        "还不是",
        "依然不是", // producer 连续解析失败 → aborted
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let err = coordinator
        .run_genesis("r3", LONG_PREMISE)
        .await
        .unwrap_err();
    assert!(
        err.to_string().contains("管理")
            || err.to_string().contains("producer")
            || err.to_string().contains("熔断")
    );
    let repo = AgencyRepository::new(pool.clone());
    let run = repo.get_run("r3").unwrap().unwrap();
    assert_eq!(run.status, "failed");
}

/// 熔断错误消息必须带主因：连续 3 次解析失败 → "连续解析失败"。
#[tokio::test]
async fn test_circuit_break_message_includes_parse_failure_reason() {
    let pool = create_test_pool().unwrap();
    let llm = MockLlm::scripted(vec![
        r#"{"title":"测试之书","genre":"科幻","logline":"x"}"#,
        "不是 JSON",
        "还不是",
        "依然不是", // producer 连续解析失败 → aborted
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let err = coordinator
        .run_genesis("r-cb", LONG_PREMISE)
        .await
        .unwrap_err();
    assert!(
        err.to_string().contains("连续解析失败"),
        "熔断消息应含主因: {}",
        err
    );
    assert!(err.to_string().contains("被熔断"), "保留熔断措辞: {}", err);
}

/// v0.73.3: producer 反复调用工具不出 final、耗尽 max_turns（16）不再判死
/// 创世——已写入的资产 salvage 落库，首章继续产出（后台补齐在测试环境
/// no-op）。此前这里要求整轮创世返回「达到最大轮数」错误。
#[tokio::test]
async fn test_genesis_salvages_producer_assets_on_max_turns() {
    let pool = create_test_pool().unwrap();
    let tool_call = r#"{"type":"tool","name":"board_write","args":{"zone":"asset","item_type":"world","key":"世界观","content":"双星","summary":"双星"}}"#;
    let chapter = pass_grade_content("第一章正文：风沙中的拾荒者。");
    let write = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"拾荒者登场"}}}}"#,
        chapter
    );
    let mut lines = vec![r#"{"title":"测试之书","genre":"科幻","logline":"x"}"#];
    lines.extend(std::iter::repeat(tool_call).take(16));
    // 16 条资产 >3 → writer 前先跑一次检索规划（消耗一条响应）
    lines.push(r#"{"keys":["世界观"]}"#);
    lines.push(write.as_str());
    lines.push(r#"{"type":"final","content":"第一章完成"}"#);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), MockLlm::scripted(lines));
    let result = coordinator.run_genesis("r-mt", LONG_PREMISE).await.unwrap();
    let repo = AgencyRepository::new(pool.clone());
    assert_eq!(repo.get_run("r-mt").unwrap().unwrap().status, "completed");
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let snap = board.snapshot("r-mt").unwrap();
    assert!(
        snap.assets.iter().any(|i| i.item_type == "world"),
        "producer 熔断前写入的资产应被 salvage: {:?}",
        snap.assets
    );
    assert_eq!(snap.drafts.len(), 1);
    assert!(result.chapter_chars > 0);
}

/// v0.73.3: producer 连续解析失败且黑板无资产 → 单调用回退（直接输出
/// JSON）产出最小资产包，创世继续而非报「创作引擎遇到致命错误」。
#[tokio::test]
async fn test_genesis_recovers_with_producer_direct_fallback() {
    let pool = create_test_pool().unwrap();
    let chapter = pass_grade_content("第一章正文：风沙中的拾荒者。");
    let write = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"拾荒者登场"}}}}"#,
        chapter
    );
    let fallback_pack = r#"{"world":"双星废土，辐射带隔绝了旧城与绿洲。","characters":[{"name":"林雪","background":"拾荒者","personality":"克制","goals":"找到星海遗迹","emotional_core":"守护","emotional_trigger":"旧信","emotional_wound":"家园衰败","emotional_need":"被理解"},{"name":"沈夜","background":"守夜人","personality":"冷硬","goals":"阻止掠夺者","emotional_core":"赎罪","emotional_trigger":"刀背上的雨","emotional_wound":"旧战友之死","emotional_need":"被信任"}],"relationships":[{"source":"林雪","target":"沈夜","relationship_type":"旧识","emotional_bond":"依赖","emotional_intensity":0.7,"reverse_emotional_bond":"保护","reverse_emotional_intensity":0.8,"description":"彼此唯一可信的人"}],"outline":"第一卷：拾荒者循坐标穿越辐射区，在遗迹前与守夜人汇合。","foreshadowing":["星图碎片","守夜人旧刀"]}"#;
    let coordinator = AgencyCoordinator::for_test(
        pool.clone(),
        MockLlm::scripted(vec![
            r#"{"title":"测试之书","genre":"科幻","logline":"x"}"#,
            "不是 JSON",
            "还不是",
            "依然不是", // producer 连续解析失败 → aborted
            fallback_pack,
            // 回退资产 >3 条 → writer 前先跑一次检索规划（消耗一条响应）
            r#"{"keys":["世界观","林雪","沈夜"]}"#,
            write.as_str(),
            r#"{"type":"final","content":"第一章完成"}"#,
        ]),
    );
    let result = coordinator.run_genesis("r-fb", LONG_PREMISE).await.unwrap();
    let repo = AgencyRepository::new(pool.clone());
    assert_eq!(repo.get_run("r-fb").unwrap().unwrap().status, "completed");
    let conn = pool.get().unwrap();
    let chars: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM characters WHERE story_id = ?1",
            rusqlite::params![result.story_id],
            |r| r.get(0),
        )
        .unwrap();
    assert!(chars >= 2, "单调用回退应落库至少 2 张角色卡: {}", chars);
}

// v0.30.35：test_genesis_aborts_when_editor_aborted 已移除--editor 质检后台
// 化后不再阻塞 genesis（后台 spawn_editor_qc 在测试环境 no-op，editor 熔断
// 经 salvage_failed_gate 降级放行保产出，不再使 run failed）。

/// concept 响应后立即置取消 flag 的 mock（模拟用户在概念完成后取消）。
struct CancelAfterConceptLlm {
    inner: Arc<MockLlm>,
    run_id: String,
    fired: AtomicBool,
}

#[async_trait::async_trait]
impl LoopLlm for CancelAfterConceptLlm {
    async fn complete(
        &self,
        s: &str,
        u: &str,
        t: crate::router::TaskType,
        m: i32,
    ) -> Result<String, AppError> {
        let out = self.inner.complete(s, u, t, m).await?;
        if !self.fired.swap(true, Ordering::SeqCst) {
            assert!(cancel_agency_run(&self.run_id), "取消 flag 应已注册");
        }
        Ok(out)
    }
}

#[tokio::test]
async fn test_genesis_cancel_not_overwritten_by_completed() {
    let pool = create_test_pool().unwrap();
    let llm = Arc::new(CancelAfterConceptLlm {
        inner: pass_script(),
        run_id: "r5".to_string(),
        fired: AtomicBool::new(false),
    });
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let err = coordinator
        .run_genesis("r5", LONG_PREMISE)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("取消"), "应返回取消错误: {}", err);
    let repo = AgencyRepository::new(pool.clone());
    let run = repo.get_run("r5").unwrap().unwrap();
    assert_eq!(run.status, "cancelled");
    // 终态守护：cancelled 不得被 completed 覆盖
    repo.finish_run("r5", "completed", Some("{}"), None)
        .unwrap();
    let run = repo.get_run("r5").unwrap().unwrap();
    assert_eq!(run.status, "cancelled");
}

/// 快速路径脚本：concept pack（含 2 张角色卡）→ 深度资产 → 首章正文 →
/// 编辑裁决 pass。返回 (mock, 首章正文)。
fn fastpath_script() -> (Arc<MockLlm>, String) {
    let chapter = pass_grade_content("第一章正文：风沙中的拾荒者。");
    let llm = MockLlm::scripted(vec![
        r#"{"title":"测试之书","genre":"科幻","logline":"拾荒者的星环之旅","characters":[{"name":"阿岩","background":"星环拾荒者","personality":"坚韧","goals":"寻找失散的妹妹"},{"name":"薇拉","background":"空间站医师","personality":"冷静","goals":"守住疫苗配方"}]}"#,
        r#"{"world":"双星废土，星环环绕，资源配给制","outline":"第一卷：拾荒者卷入星环阴谋","foreshadowing":["妹妹的项链（第三卷回收）"]}"#,
        chapter.as_str(),
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"合格的首章\"}"}"#,
    ]);
    (llm, chapter)
}

#[tokio::test]
async fn test_fastpath_multi_model() {
    let pool = create_test_pool().unwrap();
    let (llm, chapter) = fastpath_script();
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm).with_model_count(2);
    let result = coordinator
        .run_genesis("rf-multi", LONG_PREMISE)
        .await
        .unwrap();
    assert!(!result.revised);
    // v0.30.35：editor 质检后台化，genesis 返回 pending 裁决
    assert_eq!(result.verdict.verdict, "pending");
    assert!(result.chapter_chars >= 200);
    let repo = AgencyRepository::new(pool.clone());
    assert_eq!(
        repo.get_run("rf-multi").unwrap().unwrap().status,
        "completed"
    );
    // Scene 已装配，正文即首章单调用产出
    let scene = SceneRepository::new(pool.clone())
        .get_by_id(&result.scene_id)
        .unwrap()
        .unwrap();
    assert_eq!(scene.content.as_deref(), Some(chapter.as_str()));
    // 黑板资产区含 character + world + outline（v0.30.29 起串行
    // producer-first：producer 先写资产，writer 后写首章，不断言条目顺序）
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let snap = board.snapshot("rf-multi").unwrap();
    let types: Vec<&str> = snap.assets.iter().map(|i| i.item_type.as_str()).collect();
    assert!(
        types.contains(&"character"),
        "资产区应含角色卡: {:?}",
        types
    );
    assert!(types.contains(&"world"), "资产区应含世界观: {:?}", types);
    assert!(types.contains(&"outline"), "资产区应含大纲: {:?}", types);
    assert_eq!(snap.drafts.len(), 1);
}

#[tokio::test]
async fn test_fastpath_single_model_producer_first() {
    let pool = create_test_pool().unwrap();
    let (llm, chapter) = fastpath_script();
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm.clone()).with_model_count(1);
    let result = coordinator
        .run_genesis("rf-single", LONG_PREMISE)
        .await
        .unwrap();
    let repo = AgencyRepository::new(pool.clone());
    assert_eq!(
        repo.get_run("rf-single").unwrap().unwrap().status,
        "completed"
    );
    let scene = SceneRepository::new(pool.clone())
        .get_by_id(&result.scene_id)
        .unwrap()
        .unwrap();
    assert_eq!(scene.content.as_deref(), Some(chapter.as_str()));
    // 单模型调用顺序严格为 concept → producer（深度资产）→ writer → editor：
    // 队列按此序提供（顺序错则内容错配必然失败），此处再显式校验各次
    // 调用的提示词标记（run 完成后 finalize 可能追加摘要调用，故只校验
    // 前 3 次）。
    let calls = llm.calls.lock().unwrap();
    assert!(calls.len() >= 3, "至少 3 次 LLM 调用: {:?}", *calls);
    assert!(calls[0].contains("characters"), "第 1 次应为概念调用");
    assert!(
        calls[1].contains("foreshadowing"),
        "第 2 次应为深度资产（producer 先）"
    );
    assert!(calls[2].contains("写作要求"), "第 3 次应为首章写作");
}

#[tokio::test]
async fn test_fastpath_fallback_to_legacy() {
    let pool = create_test_pool().unwrap();
    let chapter = pass_grade_content("第一章正文：风沙中的拾荒者。");
    let write = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"拾荒者登场"}}}}"#,
        chapter
    );
    // concept 返回非 JSON → 回退 legacy：producer(tool,final) →
    // writer(tool,final) → editor(final pass)。概念调用不重复。
    let llm = MockLlm::scripted(vec![
        "不是 JSON",
        r#"{"type":"tool","name":"board_write","args":{"zone":"asset","item_type":"world","key":"世界观","content":"双星废土","summary":"双星废土"}}"#,
        r#"{"type":"final","content":"资产就绪"}"#,
        write.as_str(),
        r#"{"type":"final","content":"第一章完成"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"合格\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm).with_model_count(2);
    let result = coordinator
        .run_genesis("rf-fallback", LONG_PREMISE)
        .await
        .unwrap();
    let repo = AgencyRepository::new(pool.clone());
    assert_eq!(
        repo.get_run("rf-fallback").unwrap().unwrap().status,
        "completed"
    );
    let scene = SceneRepository::new(pool.clone())
        .get_by_id(&result.scene_id)
        .unwrap()
        .unwrap();
    assert_eq!(scene.content.as_deref(), Some(chapter.as_str()));
    assert!(result.chapter_chars >= 200);
}

/// v0.30.19: editor tool_loop 熔断（本地模型不遵从 JSON action）后，
/// 散文回退单次直接请求裁决 JSON 成功。v0.30.35：genesis 前台不再跑
/// editor 质检（后台 spawn_editor_qc），此用例改为直接调 evaluate_gate
/// 覆盖 editor_verdict_prose_fallback 路径（该函数仍被后台质检调用）。
#[tokio::test]
async fn test_editor_verdict_prose_fallback() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "散文回退书".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    let repo = AgencyRepository::new(pool.clone());
    repo.create_run(&AgencyRun::new("rg-fb", "续写")).unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let draft = board
        .write(
            "rg-fb",
            &story.id,
            AgentRole::LeadWriter,
            BoardZone::Draft,
            "chapter",
            "第一章",
            &pass_grade_content("第一章正文：风沙中的拾荒者。"),
            "首章草稿",
        )
        .unwrap();
    // editor tool_loop: 连续 3 次散文（非 JSON action）-> ParseFailures 熔断
    // -> salvage parse 无果 -> 散文回退（单次 complete）：直接产出裁决 JSON
    let llm: Arc<dyn LoopLlm> = MockLlm::scripted(vec![
        "这不是JSON工具动作，只是审查意见散文。",
        "依然不是JSON action，本地模型不遵从。",
        "第三次散文，触发连续解析失败熔断。",
        r#"{"verdict":"pass","score":4.5,"blocking_issues":[],"suggestions":["可加强嗅觉描写"],"comments":"合格的首章"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let registry = Arc::new(ToolRegistry::agency_default());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let outcome = coordinator
        .evaluate_gate(
            &budget, &board, &registry, "rg-fb", &story.id, "续写", &draft, 1, None, None,
        )
        .await
        .unwrap();
    match outcome {
        GateOutcome::Passed { verdict } => {
            assert_eq!(
                verdict.verdict, "pass",
                "editor 熔断后散文回退应产出 pass 裁决"
            );
        }
        other => panic!("散文回退应产出 pass 裁决，实际: {:?}", other),
    }
}

/// v0.99.7：批量质检直连 JSON 快路径——不经过 tool_loop，单次
/// complete_json 即可产出裁决。
#[tokio::test]
async fn test_editor_direct_json_verdict_without_tool_loop() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "直连裁决书".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let draft = board
        .write(
            "rv-direct",
            &story.id,
            AgentRole::LeadWriter,
            BoardZone::Draft,
            "chapter",
            "第一章",
            &pass_grade_content("第一章正文：风沙中的拾荒者。"),
            "首章草稿",
        )
        .unwrap();
    let llm: Arc<dyn LoopLlm> = MockLlm::scripted(vec![
        r#"{"verdict":"pass","score":4.5,"blocking_issues":[],"suggestions":[],"comments":"合格的首章","dimension_scores":{"style":8,"plot":7,"voice":8,"pacing":7,"hooks":8}}"#,
    ]);
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let verdict = super::coordinator::editor_verdict_direct_json(
        &llm, &budget, &pool, &draft, "续写", "", None,
    )
    .await
    .expect("直连 JSON 应返回裁决");
    assert_eq!(verdict.verdict, "pass");
    assert_eq!(verdict.score, Some(4.5));
    assert!(verdict.dimension_scores.is_some());
}

/// v0.99.7：编辑审计完全失败（GateOutcome::Failed）也必须落
/// editor_gate_records；旧实现提前 return，真机 10 章训练只有 1 行门禁记录。
#[tokio::test]
async fn test_failed_gate_persists_editor_gate_record() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "失败门禁书".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    let repo = AgencyRepository::new(pool.clone());
    repo.create_run(&AgencyRun::new("rg-failed", "续写"))
        .unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let draft = board
        .write(
            "rg-failed",
            &story.id,
            AgentRole::LeadWriter,
            BoardZone::Draft,
            "chapter",
            "第1章",
            &pass_grade_content("第一章正文：风沙中的拾荒者。"),
            "首章草稿",
        )
        .unwrap();
    // tool_loop 三次散文熔断 -> 散文回退拿到空串 -> Failed。
    let llm: Arc<dyn LoopLlm> = MockLlm::scripted(vec![
        "这不是JSON工具动作。",
        "依然不是JSON action。",
        "第三次散文，触发熔断。",
        "",
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let registry = Arc::new(ToolRegistry::agency_default());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let outcome = coordinator
        .evaluate_gate(
            &budget,
            &board,
            &registry,
            "rg-failed",
            &story.id,
            "续写",
            &draft,
            1,
            None,
            None,
        )
        .await
        .unwrap();
    assert!(matches!(outcome, GateOutcome::Failed { .. }));
    let conn = pool.get().unwrap();
    let (kind, verdict): (String, Option<String>) = conn
        .query_row(
            "SELECT outcome, verdict FROM editor_gate_records \
             WHERE run_id = 'rg-failed' AND chapter_number = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("失败门禁必须落 editor_gate_records");
    assert_eq!(kind, "failed");
    assert!(verdict.is_none());
}

/// Fix A：本地模型对 depth assets 返回散文而非 JSON 时，快速路径应兜底
/// salvage 散文为 world 资产，而非失败回退 legacy（legacy writer tool_loop
/// 要求 JSON action，对散文模型几乎必然熔断）。单模型序：concept ->
/// depth -> writer -> editor。
#[tokio::test]
async fn test_depth_assets_prose_salvaged() {
    let pool = create_test_pool().unwrap();
    let chapter = pass_grade_content("第一章正文：风沙中的拾荒者。");
    // depth assets 返回散文（无 JSON 花括号）-> parse_lenient 失败 -> 兜底
    let depth_prose = "双星废土，星环环绕，地表资源枯竭。人类聚居于轨道空间站，\
                       拾荒者穿梭废墟搜寻旧时代遗物。星环之上疫苗配方的争夺暗流涌动，\
                       失散妹妹的项链是唯一的线索。";
    let llm = MockLlm::scripted(vec![
        r#"{"title":"测试之书","genre":"科幻","logline":"拾荒者的星环之旅","characters":[{"name":"阿岩","background":"星环拾荒者","personality":"坚韧","goals":"寻找失散的妹妹"},{"name":"薇拉","background":"空间站医师","personality":"冷静","goals":"守住疫苗配方"}]}"#,
        depth_prose,
        chapter.as_str(),
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"合格的首章\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm).with_model_count(1);
    let result = coordinator
        .run_genesis("rf-prose-assets", LONG_PREMISE)
        .await
        .unwrap();
    let repo = AgencyRepository::new(pool.clone());
    assert_eq!(
        repo.get_run("rf-prose-assets").unwrap().unwrap().status,
        "completed",
        "散文 depth assets 应兜底成功，不回退 legacy"
    );
    let scene = SceneRepository::new(pool.clone())
        .get_by_id(&result.scene_id)
        .unwrap()
        .unwrap();
    assert_eq!(scene.content.as_deref(), Some(chapter.as_str()));
    // 散文应落为 world 资产（兜底 salvage）
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let snap = board.snapshot("rf-prose-assets").unwrap();
    let world = snap.assets.iter().find(|a| a.item_type == "world");
    assert!(
        world.is_some(),
        "资产区应含 world: {:?}",
        snap.assets.iter().map(|a| &a.item_type).collect::<Vec<_>>()
    );
    assert!(
        world.unwrap().content.contains("双星废土"),
        "world 资产应含散文内容"
    );
}

/// Fix C：legacy writer tool_loop 连续解析失败（本地模型写散文而非
/// JSON action）时，回退自由体散文单调用，避免整 run 失败。concept
/// 返回非 JSON -> legacy；producer(tool,final)；writer 散文 x3 -> 熔断
/// -> 散文回退；editor(final pass)。
#[tokio::test]
async fn test_legacy_writer_prose_fallback() {
    let pool = create_test_pool().unwrap();
    let chapter = pass_grade_content("第一章正文：风沙中的拾荒者。");
    let llm = MockLlm::scripted(vec![
        "不是 JSON", // concept -> Err -> legacy
        r#"{"type":"tool","name":"board_write","args":{"zone":"asset","item_type":"world","key":"世界观","content":"双星废土","summary":"双星废土"}}"#, /* producer tool */
        r#"{"type":"final","content":"资产就绪"}"#, // producer final
        "风沙漫天，拾荒者阿岩在废墟中穿行。这不是 JSON。", // writer prose #1 (parse fail)
        "他紧了紧面罩，目光扫过残骸。仍不是 JSON。", // writer prose #2 (parse fail)
        "远处传来机械的轰鸣。第三次散文输出。",     // writer prose #3 (parse fail -> 熔断)
        chapter.as_str(),                           // writer_prose_fallback 自由体散文
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"合格\"}"}"#, /* editor final pass */
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm).with_model_count(2);
    let result = coordinator
        .run_genesis("rf-prose-fallback", LONG_PREMISE)
        .await
        .unwrap();
    let repo = AgencyRepository::new(pool.clone());
    assert_eq!(
        repo.get_run("rf-prose-fallback").unwrap().unwrap().status,
        "completed",
        "writer 散文熔断后应回退自由体散文，run 不应失败"
    );
    let scene = SceneRepository::new(pool.clone())
        .get_by_id(&result.scene_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        scene.content.as_deref(),
        Some(chapter.as_str()),
        "scene 内容应为散文回退产出的正文"
    );
    assert!(result.chapter_chars >= 200);
}

/// v0.30.4: asset_retrieval_plan 资产 ≤3 条时走短路，返回全部 key，
/// 不调用 LLM（省一次调用）。
#[tokio::test]
async fn test_asset_retrieval_plan_short_circuit_le3() {
    let pool = create_test_pool().unwrap();
    let llm = MockLlm::scripted(vec![]); // 不应被调用
    let coordinator = AgencyCoordinator::for_test(pool, llm.clone());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let catalog = vec![
        ("世界观".to_string(), "双星废土".to_string()),
        ("阿岩".to_string(), "拾荒者".to_string()),
        ("大纲".to_string(), "第一卷".to_string()),
    ];
    let keys = coordinator
        .asset_retrieval_plan("r-sc", "s1", "前提", &budget, &catalog)
        .await
        .unwrap();
    assert_eq!(keys, vec!["世界观", "阿岩", "大纲"]);
    // 未消耗任何 LLM 响应
    assert!(
        llm.calls.lock().unwrap().is_empty(),
        "≤3 条应短路，不调 LLM"
    );
}

/// v0.30.4: asset_retrieval_plan 正常 JSON 路径--返回选中的 key。
#[tokio::test]
async fn test_asset_retrieval_plan_json_path() {
    let pool = create_test_pool().unwrap();
    let llm = MockLlm::scripted(vec![r#"{"keys":["世界观","阿岩"]}"#]);
    let coordinator = AgencyCoordinator::for_test(pool, llm);
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let catalog: Vec<(String, String)> = (1..=5)
        .map(|i| (format!("资产{}", i), format!("摘要{}", i)))
        .collect();
    let keys = coordinator
        .asset_retrieval_plan("r-json", "s1", "前提", &budget, &catalog)
        .await
        .unwrap();
    assert_eq!(keys, vec!["世界观", "阿岩"]);
}

/// v0.30.4: asset_retrieval_plan 散文兜底--模型返回非 JSON 时返回全部 key。
#[tokio::test]
async fn test_asset_retrieval_plan_prose_fallback() {
    let pool = create_test_pool().unwrap();
    let llm = MockLlm::scripted(vec!["我觉得应该选世界观和主角，因为..."]);
    let coordinator = AgencyCoordinator::for_test(pool, llm);
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let catalog: Vec<(String, String)> = (1..=5)
        .map(|i| (format!("资产{}", i), format!("摘要{}", i)))
        .collect();
    let keys = coordinator
        .asset_retrieval_plan("r-prose", "s1", "前提", &budget, &catalog)
        .await
        .unwrap();
    assert_eq!(keys.len(), 5, "散文兜底应返回全部 key");
}

/// v0.30.4: asset_retrieval_plan 别名兼容--本地模型用 "selected" 键名。
#[tokio::test]
async fn test_asset_retrieval_plan_alias_compat() {
    let pool = create_test_pool().unwrap();
    let llm = MockLlm::scripted(vec![r#"{"selected":["资产1","资产3"]}"#]);
    let coordinator = AgencyCoordinator::for_test(pool, llm);
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let catalog: Vec<(String, String)> = (1..=5)
        .map(|i| (format!("资产{}", i), format!("摘要{}", i)))
        .collect();
    let keys = coordinator
        .asset_retrieval_plan("r-alias", "s1", "前提", &budget, &catalog)
        .await
        .unwrap();
    assert_eq!(keys, vec!["资产1", "资产3"]);
}

/// v0.30.4: build_writer_assets_context 资产区为空 -> 返回空串（writer
/// 走原 tool_loop 路径）。
#[tokio::test]
async fn test_build_writer_assets_context_empty() {
    let pool = create_test_pool().unwrap();
    AgencyRepository::new(pool.clone())
        .create_run(&AgencyRun::new("r-empty", "前提"))
        .unwrap();
    let llm = MockLlm::scripted(vec![]);
    let coordinator = AgencyCoordinator::for_test(pool, llm);
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let ctx = coordinator
        .build_writer_assets_context("r-empty", "s1", "前提", &budget)
        .await;
    assert!(ctx.is_empty(), "空资产区应返回空串");
}

/// v0.30.4: build_writer_assets_context ≤3 条短路全量注入，按检索规划
/// 过滤拼接。
#[tokio::test]
async fn test_build_writer_assets_context_filters_by_plan() {
    let pool = create_test_pool().unwrap();
    AgencyRepository::new(pool.clone())
        .create_run(&AgencyRun::new("r-filt", "前提"))
        .unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    // 写入 5 条资产（>3 触发检索规划）
    for i in 1..=5 {
        board
            .write(
                "r-filt",
                "s1",
                AgentRole::Producer,
                BoardZone::Asset,
                "character",
                &format!("资产{}", i),
                &format!("内容{}", i),
                &format!("摘要{}", i),
            )
            .unwrap();
    }
    // 检索规划只选资产1 和资产3
    let llm = MockLlm::scripted(vec![r#"{"keys":["资产1","资产3"]}"#]);
    let coordinator = AgencyCoordinator::for_test(pool, llm);
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let ctx = coordinator
        .build_writer_assets_context("r-filt", "s1", "前提", &budget)
        .await;
    assert!(ctx.contains("资产1"), "应含选中的资产1: {}", ctx);
    assert!(ctx.contains("资产3"), "应含选中的资产3: {}", ctx);
    assert!(!ctx.contains("资产2"), "不应含未选中的资产2: {}", ctx);
    assert!(!ctx.contains("资产5"), "不应含未选中的资产5: {}", ctx);
}

/// v0.30.4: build_writer_assets_context 截断--资产总长超 8000 字符时
/// 截断并提示"更多资产已省略"。
#[tokio::test]
async fn test_build_writer_assets_context_truncates() {
    let pool = create_test_pool().unwrap();
    AgencyRepository::new(pool.clone())
        .create_run(&AgencyRun::new("r-trunc", "前提"))
        .unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    // 4 条资产，每条 3000 字符（>3 触发检索规划），总长 12000 > 8000
    let long_content: String = "长".repeat(3000);
    for i in 1..=4 {
        board
            .write(
                "r-trunc",
                "s1",
                AgentRole::Producer,
                BoardZone::Asset,
                "character",
                &format!("资产{}", i),
                &long_content,
                &format!("摘要{}", i),
            )
            .unwrap();
    }
    // 检索规划全选（兜底全量也行，这里显式全选触发截断）
    let llm = MockLlm::scripted(vec![r#"{"keys":["资产1","资产2","资产3","资产4"]}"#]);
    let coordinator = AgencyCoordinator::for_test(pool, llm);
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let ctx = coordinator
        .build_writer_assets_context("r-trunc", "s1", "前提", &budget)
        .await;
    assert!(
        ctx.contains("更多资产已省略"),
        "超 8000 字符应截断并提示: ctx 长度 {}",
        ctx.chars().count()
    );
    assert!(
        ctx.chars().count() <= 8100,
        "截断后 ctx 不应远超 8000: {}",
        ctx.chars().count()
    );
}

/// v0.30.4: circuit_break_reason 识别 deadline 熔断主因。deadline 熔断
/// 时返回"剩余时间不足"，coordinator writer 路径据此快速失败而非回退
/// legacy writer_prose_fallback（后者单调用也会顶满超时无产出）。
#[test]
fn test_circuit_break_reason_identifies_deadline() {
    use crate::agency::tool_loop::{LoopAbortReason, LoopResult};
    // deadline 熔断
    let deadline_result = LoopResult {
        output: "（剩余时间不足，已熔断保产出）".to_string(),
        turns: vec![],
        aborted: true,
        abort_reason: Some(LoopAbortReason::Deadline),
    };
    assert_eq!(circuit_break_reason(&deadline_result), "剩余时间不足");
    // 连续解析失败
    let parse_result = LoopResult {
        output: "（代理连续输出非法格式，已熔断）".to_string(),
        turns: vec![],
        aborted: true,
        abort_reason: Some(LoopAbortReason::ParseFailures),
    };
    assert_eq!(circuit_break_reason(&parse_result), "连续解析失败");
    // 达到最大轮数
    let max_result = LoopResult {
        output: "（达到最大轮数，已熔断）".to_string(),
        turns: vec![],
        aborted: true,
        abort_reason: Some(LoopAbortReason::MaxTurns),
    };
    assert_eq!(circuit_break_reason(&max_result), "达到最大轮数");
    // 兜底：None + 末三轮解析失败 -> "连续解析失败"（向后兼容）
    let mut turns = vec![];
    for _ in 0..3 {
        turns.push(crate::agency::tool_loop::LoopTurn {
            raw_response: String::new(),
            action: None,
            observation: None,
        });
    }
    let legacy_result = LoopResult {
        output: String::new(),
        turns,
        aborted: true,
        abort_reason: None,
    };
    assert_eq!(
        circuit_break_reason(&legacy_result),
        "连续解析失败",
        "None 兜底应走末三轮启发式"
    );
}

/// v0.30.4: circuit_break_message 对 deadline 主因给出可读排查指引。
#[test]
fn test_circuit_break_message_deadline_detail() {
    let msg = circuit_break_message("主创 Agent", "首章未完成", "剩余时间不足");
    assert!(msg.contains("剩余时间不足"));
    assert!(msg.contains("被熔断"));
    assert!(
        msg.contains("调高超时上限"),
        "deadline 消息应含调高超时的指引: {}",
        msg
    );
}

/// 结构化单调用（concept pack / depth assets）必须走 complete_json
/// （JSON mode），散文首章不走。单模型模式调用序确定：concept ->
/// depth assets -> writer（散文） -> editor。
#[tokio::test]
async fn test_fastpath_structured_calls_use_json_mode() {
    let pool = create_test_pool().unwrap();
    let (llm, _chapter) = fastpath_script();
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm.clone()).with_model_count(1);
    coordinator
        .run_genesis("rf-json", LONG_PREMISE)
        .await
        .unwrap();
    let json_calls = llm.json_calls.lock().unwrap();
    assert_eq!(
        json_calls.len(),
        2,
        "concept + depth assets 两次 JSON 调用: {:?}",
        *json_calls
    );
    assert!(
        json_calls[0].contains("characters"),
        "第 1 次 JSON 调用应为概念包"
    );
    assert!(
        json_calls[1].contains("foreshadowing"),
        "第 2 次 JSON 调用应为深度资产"
    );
}

#[test]
fn test_depth_assets_lenient_keys_and_foreshadowing() {
    // world 别名 + 伏笔对象形态均可解析并归一为字符串
    let raw = r#"{"world_view":"双星废土","outline":"第一卷大纲","foreshadowing":["妹妹的项链",{"description":"身世之谜"},{"text":"星环秘密"}]}"#;
    let assets: DepthAssets = parse_lenient(raw).unwrap();
    assert_eq!(assets.world, "双星废土");
    let normalized: Vec<String> = assets
        .foreshadowing
        .iter()
        .map(normalize_foreshadowing)
        .collect();
    assert_eq!(normalized, vec!["妹妹的项链", "身世之谜", "星环秘密"]);
    let raw2 = r#"{"worldview":"x"}"#;
    let a2: DepthAssets = parse_lenient(raw2).unwrap();
    assert_eq!(a2.world, "x");
    let raw3 = r#"{"world_setting":"y"}"#;
    let a3: DepthAssets = parse_lenient(raw3).unwrap();
    assert_eq!(a3.world, "y");
}

#[test]
fn test_seed_character_field_aliases() {
    let raw = r#"{"title":"测试","characters":[{"character_name":"阿苔","backstory":"拾荒者","character":"坚韧","motivation":"找到妹妹"}]}"#;
    let pack: ConceptPack = parse_lenient(raw).unwrap();
    let c = &pack.characters[0];
    assert_eq!(c.name, "阿苔");
    assert_eq!(c.background, "拾荒者");
    assert_eq!(c.personality, "坚韧");
    assert_eq!(c.goals, "找到妹妹");
}

/// 第 N 次 LLM 调用后触发取消的 mock（fastpath 取消窗口测试用）。
struct CancelOnCallLlm {
    inner: Arc<MockLlm>,
    run_id: String,
    fire_on: usize,
    count: std::sync::atomic::AtomicUsize,
}

#[async_trait::async_trait]
impl LoopLlm for CancelOnCallLlm {
    async fn complete(
        &self,
        s: &str,
        u: &str,
        t: crate::router::TaskType,
        m: i32,
    ) -> Result<String, AppError> {
        let out = self.inner.complete(s, u, t, m).await?;
        if self.count.fetch_add(1, Ordering::SeqCst) + 1 >= self.fire_on {
            assert!(cancel_agency_run(&self.run_id), "取消 flag 应已注册");
        }
        Ok(out)
    }
}

/// 取消信号不得被路由进 legacy 回退：fastpath Phase B 窗口取消 → 直接
/// 传播（无 fallback warn、无 legacy 接手），run 终态 cancelled。
#[tokio::test]
async fn test_fastpath_cancel_not_routed_to_legacy() {
    let pool = create_test_pool().unwrap();
    let chapter = pass_grade_content("第一章正文：风沙中的拾荒者。");
    let inner = MockLlm::scripted(vec![
        r#"{"title":"测试之书","genre":"科幻","logline":"拾荒者的星环之旅","characters":[{"name":"阿岩","background":"星环拾荒者","personality":"坚韧","goals":"寻找失散的妹妹"}]}"#,
        r#"{"world":"双星废土","outline":"第一卷：拾荒者卷入星环阴谋","foreshadowing":["妹妹的项链"]}"#,
        chapter.as_str(),
        // legacy 若接手会消费此条（不应发生）
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"合格\"}"}"#,
    ]);
    // writer 调用（第 3 次：concept -> depth -> writer）后即触发取消
    // （Phase B 窗口：producer 先、writer 后，串行编排下 writer 是第 3 次调用）
    let llm = Arc::new(CancelOnCallLlm {
        inner: inner.clone(),
        run_id: "rf-cancel".to_string(),
        fire_on: 3,
        count: std::sync::atomic::AtomicUsize::new(0),
    });
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm).with_model_count(2);
    let err = coordinator
        .run_genesis("rf-cancel", LONG_PREMISE)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("取消"), "应返回取消错误: {}", err);
    let repo = AgencyRepository::new(pool.clone());
    assert_eq!(
        repo.get_run("rf-cancel").unwrap().unwrap().status,
        "cancelled"
    );
    // legacy 未接手：无 legacy producer ToolLoop 调用（其任务提示词未出现）
    let calls = inner.calls.lock().unwrap();
    assert!(
        calls.iter().all(|c| !c.contains("请为本故事生产创世资产")),
        "legacy producer 不应被调用: {:?}",
        *calls
    );
    drop(calls);
    // 第 4 条脚本未被消费（无 assets 快照 → finalize 无 LLM 调用，计数确定）
    assert_eq!(inner.responses.lock().unwrap().len(), 1);
}

#[test]
fn test_parse_lenient_json() {
    let v: EditorVerdict =
        parse_lenient("前言{\"verdict\":\"revise\",\"blocking_issues\":[\"a\"]}后缀").unwrap();
    assert_eq!(v.verdict, "revise");
    assert!(parse_lenient::<EditorVerdict>("无 JSON").is_none());
}

#[test]
fn test_parse_lenient_strips_markdown_code_fence_with_trailing_brace() {
    // issue #14：JSON 被 ```json 代码块包裹，且代码块后有额外说明文本含 `}`。
    // 旧 parse_lenient 用 rfind('}') 会截到尾部杂散 `}`，from_str 失败 ->
    // None。 现 extract_and_sanitize_json
    // 做括号深度匹配，只取首个完整对象。
    let raw = "好的，以下是世界观：\n```json\n{\"verdict\":\"pass\",\"blocking_issues\":[]}\n```\n注意：以上为 JSON}。";
    let v: EditorVerdict = parse_lenient(raw).expect("应剥离围栏并提取首个完整 JSON 对象");
    assert_eq!(v.verdict, "pass");
    assert!(v.blocking_issues.is_empty());
}

#[test]
fn test_parse_lenient_repairs_unescaped_newline_in_string() {
    // issue #14：模型在 JSON 字符串值内直接换行（未转义 \n）。旧 parse_lenient
    // 的首尾花括号截取无法修复，serde_json::from_str 静默失败；现经
    // extract_and_sanitize_json 将字符串内裸换行修复为转义 \n。
    let raw = "```json\n{\"world\":\"双星废土\n文明\",\"outline\":\"大纲\"}\n```";
    let a: DepthAssets = parse_lenient(raw).expect("围栏 + 字符串内裸换行应被修复后解析");
    assert_eq!(a.world, "双星废土\n文明");
}

#[test]
fn test_verdict_with_rubric_scores() {
    let raw = r#"{"verdict":"pass","score":4.2,"dimension_scores":{"continuity":4.5,"style":4.0,"contract":4.0,"ai_tone":4.5,"hook":3.8},"blocking_issues":[],"suggestions":[],"comments":"好"}"#;
    let v: EditorVerdict = parse_lenient(raw).unwrap();
    assert_eq!(v.verdict, "pass");
    let report = ModelGraderReport::from_verdict(&v);
    assert!((report.model_score - 0.84).abs() < 0.001); // 4.2/5
    assert_eq!(report.dimension_scores.get("continuity"), Some(&4.5));
}

#[test]
fn test_verdict_legacy_format_fallback() {
    // 旧格式（无 score 字段）向后兼容
    let raw =
        r#"{"verdict":"revise","blocking_issues":["动机缺失"],"suggestions":[],"comments":"修"}"#;
    let v: EditorVerdict = parse_lenient(raw).unwrap();
    assert!(v.score.is_none());
    let report = ModelGraderReport::from_verdict(&v);
    assert!((report.model_score - 0.4).abs() < 0.001);
    assert!(
        (ModelGraderReport::from_verdict(&EditorVerdict {
            verdict: "pass".into(),
            blocking_issues: vec![],
            suggestions: vec![],
            comments: String::new(),
            score: None,
            dimension_scores: None,
        })
        .model_score
            - 0.7)
            .abs()
            < 0.001
    ); // v0.30.30：scoreless pass 兜底从 0.85 降到 0.7
}

#[test]
fn test_evidence_issues_collected() {
    let raw = r#"{"verdict":"revise","score":2.0,"blocking_issues":[{"issue":"角色动机断裂","evidence":"「他突然放弃复仇」"}],"suggestions":[],"comments":"修"}"#;
    let v: EditorVerdict = parse_lenient(raw).unwrap();
    let report = ModelGraderReport::from_verdict(&v);
    assert!(report
        .evidence_issues
        .iter()
        .any(|i| i.contains("角色动机断裂")));
}

#[test]
fn editor_issue_parses_impact_and_fix() {
    let raw = r#"{"verdict":"revise","score":2.0,"blocking_issues":[{"issue":"说明性对白","evidence":"「让我告诉你十年前的秘密」","impact":"场面停在解说","fix":"改成试探与回避"}],"suggestions":[],"comments":"修"}"#;
    let v: EditorVerdict = parse_lenient(raw).unwrap();
    let (issue, evidence, impact, fix) = blocking_issue_parts(&v.blocking_issues[0]);
    assert_eq!(issue, "说明性对白");
    assert!(evidence.contains("十年前"));
    assert_eq!(impact, "场面停在解说");
    assert_eq!(fix, "改成试探与回避");
    let old = serde_json::json!({"issue":"角色动机断裂","evidence":"「他突然放弃复仇」"});
    let (i2, e2, p2, f2) = blocking_issue_parts(&old);
    assert_eq!(i2, "角色动机断裂");
    assert!(e2.contains("放弃复仇"));
    assert!(p2.is_empty());
    assert!(f2.is_empty());
}

#[test]
fn editor_verdict_accepts_object_suggestions() {
    // v0.99.9 真机回归（11-20 训练）：模型返回合法 JSON，但 suggestions 是
    // {"issue","evidence","impact"} 对象数组；旧 Vec<String> 令整份裁决解析
    // 失败 → 质量门 Failed → 质检降级放行。
    let raw = r#"{"verdict":"pass","blocking_issues":[],"suggestions":[{"issue":"AI 腔/过度描写","evidence":"指节泛白","impact":"情绪外化过度"},{"issue":"比喻偏密","evidence":"像烧过","impact":"读感发腻"}],"comments":"可用","score":4,"dimension_scores":{"style":7,"plot":6,"voice":7,"pacing":6,"hooks":8}}"#;
    let v: EditorVerdict = parse_lenient(raw).expect("对象数组 suggestions 应可解析");
    assert_eq!(v.verdict, "pass");
    assert_eq!(v.suggestions.len(), 2);
    assert!(v.suggestions[0].contains("AI 腔"));
    assert_eq!(v.score, Some(4.0));
    assert_eq!(
        v.dimension_scores.as_ref().unwrap().get("style"),
        Some(&7.0)
    );
}

#[test]
fn editor_verdict_tolerates_string_scores_and_null_dimensions() {
    // 推理/本地模型常见形态：score 写成字符串、维度里混 null 或字符串。
    // 解析器应保留可转数值、忽略无效项，而不是丢弃整份裁决。
    let raw = r#"{"verdict":"revise","blocking_issues":["动机缺失"],"suggestions":"补一段动机铺垫","comments":"修","score":"3","dimension_scores":{"style":"6.5","plot":7,"voice":null,"pacing":"n/a"}}"#;
    let v: EditorVerdict = parse_lenient(raw).expect("字符串分值与 null 维度应可解析");
    assert_eq!(v.verdict, "revise");
    assert_eq!(v.score, Some(3.0));
    assert_eq!(v.suggestions, vec!["补一段动机铺垫".to_string()]);
    let dims = v.dimension_scores.expect("有效维度应保留");
    assert_eq!(dims.get("style"), Some(&6.5));
    assert_eq!(dims.get("plot"), Some(&7.0));
    assert!(!dims.contains_key("voice"));
    assert!(!dims.contains_key("pacing"));
}

#[test]
fn test_request_registry_lifecycle() {
    let run = "run-registry-test";
    register_request(run, "req-1");
    register_request(run, "req-2");
    register_request("other-run", "req-x");
    // 收集并清空目标 run 的全部 request_id
    let drained = drain_requests(run);
    assert_eq!(drained.len(), 2);
    assert!(drained.contains(&"req-1".to_string()));
    assert!(drained.contains(&"req-2".to_string()));
    // 已清空，再取为空
    assert!(drain_requests(run).is_empty());
    // 其他 run 不受影响
    assert_eq!(drain_requests("other-run"), vec!["req-x".to_string()]);
}

#[test]
fn test_unregister_request() {
    register_request("run-u", "req-a");
    unregister_request("run-u", "req-a");
    assert!(drain_requests("run-u").is_empty());
}

#[test]
fn test_validate_premise() {
    assert!(validate_premise("一个关于星海拾荒者的故事").is_ok());
    assert!(validate_premise("").is_err());
    assert!(validate_premise("   ").is_err());
    let too_long = "长".repeat(2001);
    assert!(validate_premise(&too_long).is_err());
    let at_limit = "长".repeat(2000);
    assert!(validate_premise(&at_limit).is_ok());
}

// v0.30.35：test_gate_fails_after_verdict_parse_retry 已移除--genesis 前台
// 不再跑 editor 质检（后台 spawn_editor_qc 在测试环境 no-op），editor 解析
// 失败不再使 genesis run failed。editor 失败/熔断路径仍由续写 handle_gate 与
// 直接 evaluate_gate 测试覆盖。

/// 修订指令（纯函数）须携带 item_id 与 expected_version，供 board_revise
/// 原地修订。
#[test]
fn test_build_revision_task_contains_item_ref() {
    let draft = BoardItem::new(
        "r",
        "s",
        BoardZone::Draft,
        "chapter",
        "第一章",
        "初稿。",
        "初稿",
        AgentRole::LeadWriter,
        "active",
    );
    let task = AgencyCoordinator::build_revision_task(&draft, &["动机缺失".to_string()]);
    assert!(task.contains("board_revise"));
    assert!(task.contains(&format!("item_id={}", draft.id)));
    assert!(task.contains("expected_version=1"));
    assert!(task.contains("动机缺失"));
}

#[test]
fn test_build_revision_task_with_emotion_keeps_arc() {
    let draft = BoardItem::new(
        "r",
        "s",
        BoardZone::Draft,
        "chapter",
        "第一章",
        "初稿。",
        "初稿",
        AgentRole::LeadWriter,
        "active",
    );
    let from = crate::emotion_circuit::EmotionVector::from_pairs(&[("shame", 0.6)]);
    let to = crate::emotion_circuit::EmotionVector::from_pairs(&[("anger", 0.6)]);
    let beat = crate::emotion_circuit::EmotionBeat {
        from: from.clone(),
        to: to.clone(),
        trigger_event: "阿岩当众替林雪承认".into(),
        cost: "她推开他".into(),
        source_name: "林雪".into(),
        target_name: "阿岩".into(),
        ..Default::default()
    };
    let plan = crate::emotion_circuit::ChapterEmotionPlan {
        chapter_number: 1,
        contract: None,
        beats: vec![beat],
        tension: None,
        debt: None,
        plot_nodes: vec![],
        chapter_from: from,
        chapter_to: to,
    };
    let task = AgencyCoordinator::build_revision_task_with_emotion(
        &draft,
        &["动机缺失".to_string()],
        Some(&plan),
    );
    assert!(task.contains("动机缺失"));
    assert!(task.contains("本章情感弧"));
    assert!(task.contains("阿岩当众替林雪承认"));
}

#[tokio::test]
async fn test_continue_chapter_end_to_end() {
    let pool = create_test_pool().unwrap();
    // 预置故事 + 一个角色 + 第一章场景
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "续写书".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        ).unwrap();
        // v0.30.21: 预置世界观与故事大纲
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        ).unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        ).unwrap();
    }
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("第一章正文。".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

    let chapter2 = pass_grade_content("第二章正文：星舰苏醒。");
    let llm = MockLlm::scripted(vec![
        // generate_chapter_outline（Producer 单调用）
        "本章核心冲突：阿苔发现星环秘密。转折：盟友背叛。推进：前往禁区探索真相。场景：对话与追逐交替。",
        // write_beat_once 单次 complete：直接散文正文
        chapter2.as_str(),
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let result = coordinator
        .run_continue(
            "rc-1",
            &story.id,
            PersistMode::NextChapter { chapter_number: 2 },
            "",
            None,
        )
        .await
        .unwrap();
    assert_eq!(result.chapter_number, 2);
    // Task 3 契约：NextChapter 装配后立刻返回，编辑质检后台化，
    // 前台裁决恒为 pending（不再同步等 evaluate_gate）
    assert_eq!(result.verdict.verdict, "pending");
    assert!(!result.revised, "单次 complete 路径不跑修订轮");
    let scene = crate::db::repositories::SceneRepository::new(pool.clone())
        .get_by_id(&result.scene_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        scene.content.as_deref().map(str::trim_end),
        Some(chapter2.trim_end())
    );
    let run = AgencyRepository::new(pool.clone())
        .get_run("rc-1")
        .unwrap()
        .unwrap();
    assert_eq!(run.status, "completed");
}

#[tokio::test]
async fn test_run_continue_append_keeps_scene_and_releases_run() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "同章追加".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("<p>第一章旧文。</p>".into()),
                ..Default::default()
            },
        )
        .unwrap();

    let beat1 = pass_grade_content("第一拍增量：雨巷对峙。");
    let beat2 = pass_grade_content("第二拍增量：林雪归来。");
    // v0.64.9：本章此前没有章纲 → 第一拍顺带生成章纲（一次 Analysis 调用），
    // 落库为「章纲前缀」后第二拍不再生成。
    let chapter_plan = "本章大纲：阿苔在雨巷逼问断灯绳的下落，林雪归来揭开星环坐标；\
                        中段让阿苔付出代价交出一枚铜钱，结尾以陆离退走、星环方向确认收束本章。";
    let mock = MockLlm::scripted(vec![chapter_plan, beat1.as_str(), beat2.as_str()]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock.clone());
    let r1 = coordinator
        .run_continue(
            "ap-1",
            &story.id,
            PersistMode::Append {
                scene_id: ch1.id.clone(),
            },
            "续写",
            Some("<p>第一章旧文。</p>"),
        )
        .await
        .unwrap();
    assert_eq!(r1.scene_id, ch1.id);
    assert!(r1.increment.chars().count() >= 200);
    // Task 3 契约：Append 装配后立刻返回，编辑质检后台 spawn，
    // 前台裁决恒为 pending
    assert_eq!(r1.verdict.verdict, "pending");
    let scenes = scene_repo.get_by_story(&story.id).unwrap();
    assert_eq!(scenes.len(), 1, "Append 不得新建 scenes 行");
    let run1 = AgencyRepository::new(pool.clone())
        .get_run("ap-1")
        .unwrap()
        .unwrap();
    assert_eq!(run1.status, "completed", "装配后必须立即释放 active run");
    let assets = crate::agency::board::BlackboardService::new(pool.clone())
        .list_zone("ap-1", crate::agency::models::BoardZone::Asset)
        .unwrap();
    assert!(
        !assets.is_empty(),
        "Append 落库后当前 run 资产栏应有节拍投影: {assets:?}"
    );
    assert_eq!(
        mock.calls.lock().unwrap().len(),
        2,
        "第一拍 = 章纲（v0.64.9 新章补方向）+ 本拍正文；不得再抽 mock 做收尾摘要"
    );
    // 章纲必须落库为前缀（卡块保留），否则下一拍又会重新生成
    let saved_outline = scene_repo
        .get_by_id(&ch1.id)
        .unwrap()
        .unwrap()
        .outline_content
        .unwrap_or_default();
    assert!(
        saved_outline.contains("本章大纲：阿苔在雨巷"),
        "{saved_outline}"
    );
    assert!(
        saved_outline.contains(crate::agency::beat_card::CURRENT_SCENE_OUTLINE_MARK),
        "{saved_outline}"
    );

    let r2 = coordinator
        .run_continue(
            "ap-2",
            &story.id,
            PersistMode::Append {
                scene_id: ch1.id.clone(),
            },
            "再续",
            Some(scenes[0].content.as_deref().unwrap_or("")),
        )
        .await
        .unwrap();
    assert_eq!(r2.scene_id, ch1.id);
    let scenes2 = scene_repo.get_by_story(&story.id).unwrap();
    assert_eq!(scenes2.len(), 1);
    let run2 = AgencyRepository::new(pool.clone())
        .get_run("ap-2")
        .unwrap()
        .unwrap();
    assert_eq!(run2.status, "completed");
    assert_eq!(
        mock.calls.lock().unwrap().len(),
        3,
        "第二拍只花一次主创调用（章纲已在库，不再重生成）"
    );
}

/// P1-3（v0.70.0）：章纲 prompt 携带本卷计划与卷内进度（无卷纲时不出现）。
#[tokio::test]
async fn test_chapter_outline_prompt_carries_volume_goal() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "卷纲".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    // 存一份覆盖第 1–60 章的卷纲。
    let mut plan = crate::story_system::volume_plan::VolumePlan {
        schema_version: "story-system/v1".into(),
        contract_type: "VOLUME".into(),
        generator_version: String::new(),
        volume_number: 1,
        start_chapter: 1,
        end_chapter: 60,
        goal: "站稳柳林集".into(),
        climax: "渡口易主".into(),
        foreshadowing_due: vec!["断灯绳的来历".into()],
        new_thread_budget: 2,
        scale_estimate: "约 60 章".into(),
    };
    plan.normalize();
    crate::story_system::volume_plan::save_volume_plan(&pool, &story.id, &plan).unwrap();
    // 合同树可见（验收：写入 VOLUME → get_contract_tree 可见）。
    let tree = crate::story_system::contract_service::StorySystemEngine::new(pool.clone())
        .get_contract_tree(&story.id)
        .unwrap();
    assert_eq!(tree.volumes.len(), 1, "VOLUME 合同应出现在合同树里");

    let outline_text = "本章大纲：阿苔在渡口拿到玉佩，却失去留在渡口的资格；\
                        曹元佩的手下当众搜船，她必须交出一样贴身之物换取苏会山退走，\
                        本章以她独自走进风雪、断灯绳在渡口旗杆上晃着收束。";
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));

    // 第 30 章（卷内）→ prompt 带本卷计划与进度。
    let mock = MockLlm::scripted(vec![outline_text]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock.clone());
    let out = coordinator
        .generate_chapter_outline(
            "r-vol-1",
            &story.id,
            "续写《卷纲》第30章",
            &budget,
            30,
            "【故事大纲】",
            "",
            None,
            "",
            None,
            &[],
            "",
        )
        .await;
    assert!(out.contains("渡口"), "章纲应正常产出: {out}");
    let prompt = mock.calls.lock().unwrap()[0].clone();
    assert!(
        prompt.contains("【本卷计划（第 1 卷：第 1–60 章）】"),
        "应注入卷块"
    );
    assert!(prompt.contains("卷目标：站稳柳林集"));
    assert!(prompt.contains("卷末高潮：渡口易主"));
    assert!(prompt.contains("须在本卷兑现：断灯绳的来历"));
    assert!(prompt.contains("卷内进度：第 30 章 / 共 60 章"));

    // 第 61 章（卷外）→ 不注入（短篇/无卷纲行为不变）。
    let mock2 = MockLlm::scripted(vec![outline_text]);
    let coordinator2 = AgencyCoordinator::for_test(pool.clone(), mock2.clone());
    let _ = coordinator2
        .generate_chapter_outline(
            "r-vol-2",
            &story.id,
            "续写《卷纲》第61章",
            &budget,
            61,
            "【故事大纲】",
            "",
            None,
            "",
            None,
            &[],
            "",
        )
        .await;
    let prompt2 = mock2.calls.lock().unwrap()[0].clone();
    assert!(!prompt2.contains("【本卷计划"), "卷外章节不得注入卷块");
}

/// P1-3（v0.70.0）：指南针规模接卷纲（有卷时显示「第 V 卷（第 A–B 章）」）。
#[test]
fn compass_scale_links_to_volume_plan() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "卷纲".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO scenes (id, story_id, sequence_number, title, content, source, is_auto_generated, created_at, updated_at)
             VALUES ('sc30', ?1, 30, '第30章', '<p>正文</p>', 'user_created', 0, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO scene_commits (id, story_id, scene_id, chapter_number, status, created_at)
             VALUES ('cm30', ?1, 'sc30', 30, 'accepted', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    // 无卷纲：原样。
    let before = crate::story_system::compass::build_compass(&pool, &story.id);
    assert_eq!(before.scale.as_deref(), Some("已提交 30 章 / 0 段摘要"));
    // 有卷纲：接到卷。
    let mut plan = crate::story_system::volume_plan::VolumePlan {
        schema_version: "story-system/v1".into(),
        contract_type: "VOLUME".into(),
        generator_version: String::new(),
        volume_number: 1,
        start_chapter: 1,
        end_chapter: 60,
        goal: "站稳柳林集".into(),
        climax: "渡口易主".into(),
        foreshadowing_due: vec![],
        new_thread_budget: 1,
        scale_estimate: String::new(),
    };
    plan.normalize();
    crate::story_system::volume_plan::save_volume_plan(&pool, &story.id, &plan).unwrap();
    let after = crate::story_system::compass::build_compass(&pool, &story.id);
    let scale = after.scale.unwrap_or_default();
    assert!(
        scale.contains("第 1 卷（第 1–60 章）"),
        "规模应接卷: {scale}"
    );
}

/// P1-5（v0.69.0）：每拍手法落库 + 作者裁决回灌（避开被反复放弃的手法）。
#[tokio::test]
async fn test_continue_logs_beat_technique_and_replays_author_verdict() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "手法回灌".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    let scene_repo = SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    let opening = "<p>阿苔在雪夜渡口停下。</p>";
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some(opening.into()),
                outline_content: Some("本章：阿苔追查断灯绳。".into()),
                ..Default::default()
            },
        )
        .unwrap();

    // 第一拍：无统计 → 基准轮换（进度 <800 → idx0「迟一拍揭示」）。
    let beat1 = pass_grade_content("第一拍：手法落库。");
    let mock1 = MockLlm::scripted(vec![beat1.as_str(), beat1.as_str()]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock1.clone());
    coordinator
        .run_continue(
            "tf-1",
            &story.id,
            PersistMode::Append {
                scene_id: ch1.id.clone(),
            },
            "续写",
            Some(opening),
        )
        .await
        .unwrap();
    {
        // 落库一行，且 prompt 用的就是落库的那条手法。
        let recent =
            crate::agency::technique_feedback::recent_technique_ids(&pool, &story.id, 3).unwrap();
        assert_eq!(recent.len(), 1, "每拍应落一行手法");
        let used_text = crate::story_system::human_voice::TECHNIQUE_POOL
            .iter()
            .find(|t| t.id == recent[0])
            .map(|t| t.text)
            .expect("落库的 technique_id 必须在池内");
        assert!(
            mock1.calls.lock().unwrap()[0].contains(used_text),
            "prompt 必须包含落库的那条手法"
        );
    }

    // 造作者裁决：把第二拍的**基准位手法**标记为 5 次放弃（插同手法拍行 +
    // 窗口内反馈 → 归因成立）。第二拍因此应避开它。
    let content1 = scene_repo
        .get_by_id(&ch1.id)
        .unwrap()
        .and_then(|s| s.content)
        .unwrap_or_default();
    let progress = content1.chars().count();
    let base_idx = crate::story_system::human_voice::base_technique_index(progress);
    let base_id = crate::story_system::human_voice::TECHNIQUE_POOL[base_idx].id;
    assert_ne!(
        base_id, "late-reveal",
        "测试假设：第二拍进度 {progress} 的基准手法与第一拍不同"
    );
    {
        let conn = pool.get().unwrap();
        let now = chrono::Local::now();
        // 5 拍同手法（40~36 分钟前），随后 5 条放弃反馈（35 分钟前起，落在
        // 最近一拍的 1 小时窗口内、且晚于这些拍）。
        for i in 0..5 {
            let at = (now - chrono::Duration::minutes(40 - i)).to_rfc3339();
            conn.execute(
                "INSERT INTO beat_technique_log \
                 (id, story_id, scene_id, chapter_number, beat_no, technique_id, created_at) \
                 VALUES (?1, ?2, ?3, 1, 1, ?4, ?5)",
                rusqlite::params![
                    uuid::Uuid::new_v4().to_string(),
                    story.id,
                    ch1.id,
                    base_id,
                    at
                ],
            )
            .unwrap();
        }
        for i in 0..5 {
            let at = (now - chrono::Duration::minutes(35 - i)).to_rfc3339();
            conn.execute(
                "INSERT INTO user_feedback_log \
                 (id, story_id, scene_id, chapter_id, feedback_type, agent_type, original_ai_text, \
                  final_text, metadata, created_at) \
                 VALUES (?1, ?2, NULL, NULL, 'reject', 'writer', '', '', NULL, ?3)",
                rusqlite::params![uuid::Uuid::new_v4().to_string(), story.id, at],
            )
            .unwrap();
        }
    }

    // 第二拍：基准位已被证明不佳 → 避开（前移到下一条未证明不佳且近期未用）。
    let beat2 = pass_grade_content("第二拍：避开不佳手法。");
    let mock2 = MockLlm::scripted(vec![beat2.as_str(), beat2.as_str()]);
    let coordinator2 = AgencyCoordinator::for_test(pool.clone(), mock2.clone());
    coordinator2
        .run_continue(
            "tf-2",
            &story.id,
            PersistMode::Append {
                scene_id: ch1.id.clone(),
            },
            "续写",
            Some(&content1),
        )
        .await
        .unwrap();
    let recent =
        crate::agency::technique_feedback::recent_technique_ids(&pool, &story.id, 1).unwrap();
    let latest_id = recent.first().expect("第二拍应落库").clone();
    assert_ne!(latest_id, base_id, "被反复放弃的手法应被避开");
    let latest_text = crate::story_system::human_voice::TECHNIQUE_POOL
        .iter()
        .find(|t| t.id == latest_id)
        .map(|t| t.text)
        .unwrap();
    assert!(
        mock2.calls.lock().unwrap()[0].contains(latest_text),
        "第二拍 prompt 必须包含新选中的手法"
    );

    // 统计可见：被放弃的手法 5 次放弃、0 接受，质量分为负。
    let stats = crate::agency::technique_feedback::technique_stats(&pool, &story.id).unwrap();
    let bad = stats.iter().find(|s| s.technique_id == base_id).unwrap();
    assert_eq!(bad.rejects, 5);
    assert_eq!(bad.accepts, 0);
    assert!(bad.quality() < 0.0);
}

/// P0-1（v0.66.0）：续写检索门——召回第 2 章远距离细节注入 writer prompt；
/// 当前章（第 3 章）记录必须排除；无向量库时整块缺席（生产降级路径）。
#[tokio::test]
async fn test_continue_injects_retrieval_block_and_degrades_without_store() {
    crate::embeddings::embedding::init_embedding_model().ok();
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "检索门".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c2', ?1, '苏会山', '行商', '谨慎', '保住玉佩', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        // 已有关系行 → ensure_seed_relationships 短路（否则会多花一次 Producer
        // 调用）。
        conn.execute(
            "INSERT INTO character_relationships (id, story_id, source_character_id, target_character_id, relationship_type, description, created_at)
             VALUES ('r1', ?1, 'c1', 'c2', '盟友', '旧识', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    let scene_repo = SceneRepository::new(pool.clone());
    // 第 1 章带章纲：bundle 固定按第 1 章加载 → chapter_plan_missing=false，
    // 不触发章纲生成，mock 队列只花在正文上。
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                outline_content: Some("本章：阿苔捡到断灯绳。".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let ch3 = scene_repo.create(&story.id, 3, Some("第三章")).unwrap();
    let opening = "<p>阿苔在雪夜渡口见到苏会山。</p>";
    scene_repo
        .update(
            &ch3.id,
            &crate::db::repositories::SceneUpdate {
                content: Some(opening.into()),
                outline_content: Some("本章：苏会山归还玉佩。".into()),
                ..Default::default()
            },
        )
        .unwrap();

    // 向量库：第 2 章（应召回）与第 3 章（当前章，应排除）。
    let store: Arc<dyn crate::ports::VectorStore> =
        Arc::new(crate::ports::testing::FakeVectorStore::new());
    let distant = "第2章: 雪夜渡口，苏会山把祖传玉佩交给阿苔，嘱她勿示于人。";
    store
        .upsert(crate::vector::VectorRecord {
            id: "s_ch2".into(),
            story_id: story.id.clone(),
            chapter_id: "c2".into(),
            chapter_number: 2,
            text: distant.into(),
            record_type: "chapter_summary".into(),
            metadata: None,
            embedding: crate::embeddings::embedding::embed_text(distant).unwrap(),
        })
        .await
        .unwrap();
    let current = "第3章: 当前章正文不应被检索到。";
    store
        .upsert(crate::vector::VectorRecord {
            id: "s_ch3".into(),
            story_id: story.id.clone(),
            chapter_id: "c3".into(),
            chapter_number: 3,
            text: current.into(),
            record_type: "chapter_summary".into(),
            metadata: None,
            embedding: crate::embeddings::embedding::embed_text(current).unwrap(),
        })
        .await
        .unwrap();

    // 两次响应：正文 + 探针缺口重试（重试 best-effort，用同一文本即稳定）。
    let beat = pass_grade_content("第三拍：玉佩归还。");
    let mock = MockLlm::scripted(vec![beat.as_str(), beat.as_str()]);
    let coordinator = AgencyCoordinator::for_test_with_store(pool.clone(), mock.clone(), store);
    coordinator
        .run_continue(
            "ap-r1",
            &story.id,
            PersistMode::Append {
                scene_id: ch3.id.clone(),
            },
            "让苏会山把玉佩还给阿苔",
            Some(opening),
        )
        .await
        .unwrap();
    {
        let calls = mock.calls.lock().unwrap();
        let prompt = calls.first().expect("应有一次正文生成");
        assert!(
            prompt.contains(crate::agency::retrieval::RETRIEVAL_BLOCK_HEADER),
            "检索块应注入 writer prompt"
        );
        assert!(prompt.contains("玉佩交给阿苔"), "应召回到第 2 章远距离细节");
        assert!(
            !prompt.contains("当前章正文不应被检索到"),
            "当前章记录必须排除"
        );
    }

    // 降级：无向量库（生产缺 State / 测试无注入）时整块缺席。
    let beat2 = pass_grade_content("第四拍：无检索。");
    let mock2 = MockLlm::scripted(vec![beat2.as_str(), beat2.as_str()]);
    let coordinator2 = AgencyCoordinator::for_test(pool.clone(), mock2.clone());
    coordinator2
        .run_continue(
            "ap-r2",
            &story.id,
            PersistMode::Append {
                scene_id: ch3.id.clone(),
            },
            "继续",
            Some("<p>阿苔在雪夜渡口见到苏会山。</p><p>（续）</p>"),
        )
        .await
        .unwrap();
    let calls2 = mock2.calls.lock().unwrap();
    let prompt2 = calls2.first().expect("应有一次正文生成");
    assert!(
        !prompt2.contains(crate::agency::retrieval::RETRIEVAL_BLOCK_HEADER),
        "无向量库时不得注入检索块"
    );
}

#[test]
fn pass_grade_content_survives_sanitize_and_self_repeat_gate() {
    let text = pass_grade_content("前缀。");
    let sanitized = crate::agents::orchestrator::sanitize_novel_output(&text);
    assert!(
        sanitized.chars().count() >= 200,
        "sanitize 后仍须 ≥200，否则 write_beat_once 会误走散文回退抽干 mock"
    );
    let trimmed = crate::utils::text::TextUtils::trim_self_repetition(&sanitized);
    let ratio = crate::agents::trim_utils::compute_trim_ratio(
        sanitized.chars().count(),
        trimmed.chars().count(),
    );
    assert!(
        !crate::agents::trim_utils::should_retry_self_repetition(ratio, sanitized.chars().count()),
        "合格稿 helper 不得误触发 8% 重试"
    );
}

#[tokio::test]
async fn test_write_beat_retries_once_on_self_repetition() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "自重复重试".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("<p>旧文。</p>".into()),
                ..Default::default()
            },
        )
        .unwrap();

    let repeated = "林雪站在雨巷里把刀横在沈夜喉前，雨水灌进领口。".repeat(15);
    let unique = pass_grade_content("重试后干净增量：");
    let trimmed = crate::utils::text::TextUtils::trim_self_repetition(&repeated);
    let ratio = crate::agents::trim_utils::compute_trim_ratio(
        repeated.chars().count(),
        trimmed.chars().count(),
    );
    assert!(crate::agents::trim_utils::should_retry_self_repetition(
        ratio,
        repeated.chars().count()
    ));

    let mock = MockLlm::scripted(vec![repeated.as_str(), unique.as_str()]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock.clone());
    let result = coordinator
        .run_continue(
            "retry-1",
            &story.id,
            PersistMode::Append {
                scene_id: ch1.id.clone(),
            },
            "续写",
            Some("<p>旧文。</p>"),
        )
        .await
        .unwrap();
    assert_eq!(
        mock.calls.lock().unwrap().len(),
        2,
        "8% 闸门必须再 complete 一次"
    );
    assert!(
        result.increment.contains("重试后干净增量"),
        "应采用更干净的重试稿"
    );
    assert_eq!(scene_repo.get_by_story(&story.id).unwrap().len(), 1);
}

/// v0.30.20: 续写 writer 连续解析失败 -> 散文回退保产出（与 genesis
/// test_legacy_writer_prose_fallback 对称，但走 run_continue 路径）。
#[tokio::test]
async fn test_continue_writer_prose_fallback() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "续写散文回退".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        // v0.30.21: 预置世界观与故事大纲
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("第一章正文。".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

    let chapter2 = pass_grade_content("第二章正文：星舰苏醒。");
    let llm = MockLlm::scripted(vec![
        // generate_chapter_outline（Producer 单调用）
        "本章核心冲突：阿苔发现星环秘密。转折：盟友背叛。推进：前往禁区探索真相。场景：对话与追逐交替。",
        "短",              // write_beat_once 过短
        chapter2.as_str(), // 续写回退（同组装，非创世 prose）
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let result = coordinator
        .run_continue(
            "rc-prose",
            &story.id,
            PersistMode::NextChapter { chapter_number: 2 },
            "",
            None,
        )
        .await
        .unwrap();
    assert_eq!(result.chapter_number, 2);
    let scene = crate::db::repositories::SceneRepository::new(pool.clone())
        .get_by_id(&result.scene_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        scene.content.as_deref().map(str::trim_end),
        Some(chapter2.trim_end()),
        "scene content should be prose fallback output"
    );
    let run = AgencyRepository::new(pool.clone())
        .get_run("rc-prose")
        .unwrap()
        .unwrap();
    assert_eq!(run.status, "completed");
}

/// v0.73.8: 创作档连续空正文时，自动换后台档/工具档兜底产出正文，
/// 不再以「write_beat_once 过短（0 字符）」判死整轮续写。
#[tokio::test]
async fn test_continue_writer_falls_back_to_background_role_on_empty() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "续写跨档兜底".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("第一章正文。".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

    let chapter2 = pass_grade_content("后台档兜底正文：");
    let llm = MockLlm::scripted(vec![
        // generate_chapter_outline
        "本章核心冲突：阿苔发现星环秘密。转折：盟友背叛。推进：前往禁区探索真相。场景：对话与追逐交替。",
        "短", // 主创 first
        "短", // 主创同模型 short retry
        chapter2.as_str(), // 后台档（EditorAuditor）兜底
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let result = coordinator
        .run_continue(
            "rc-cross-role",
            &story.id,
            PersistMode::NextChapter { chapter_number: 2 },
            "",
            None,
        )
        .await
        .unwrap();
    assert_eq!(result.chapter_number, 2);
    let scene = crate::db::repositories::SceneRepository::new(pool.clone())
        .get_by_id(&result.scene_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        scene.content.as_deref().map(str::trim_end),
        Some(chapter2.trim_end()),
        "应采用后台档兜底的正文"
    );
    let run = AgencyRepository::new(pool.clone())
        .get_run("rc-cross-role")
        .unwrap()
        .unwrap();
    assert_eq!(run.status, "completed");
}

/// 散文回退仍过短时，不得再进入 `write_chapter` tool_loop。
/// 诊断：complete() 空 CoT → 散文过短 → tool_loop 重烧同一膨胀 prompt，
/// 直到前端 600s 看门狗取消。
#[tokio::test]
async fn test_continue_prose_fallback_failure_does_not_enter_tool_loop() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "续写不再进 tool_loop".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("第一章正文。".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

    let llm = MockLlm::scripted(vec!["本章核心冲突：阿苔发现星环秘密。", "短", "也短"]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm.clone());
    let err = coordinator
        .run_continue(
            "rc-no-loop",
            &story.id,
            PersistMode::NextChapter { chapter_number: 2 },
            "",
            None,
        )
        .await
        .unwrap_err();
    assert!(
        err.to_string().contains("过短"),
        "应返回散文回退过短，实际: {err}"
    );
    assert_eq!(
        llm.calls.lock().unwrap().len(),
        5,
        "大纲 + complete + 续写回退 + 后台/工具档各一次兜底；不得再进 write_chapter（会再调大纲/tool_loop）"
    );
    assert_eq!(
        AgencyRepository::new(pool)
            .get_run("rc-no-loop")
            .unwrap()
            .unwrap()
            .status,
        "failed"
    );
}

/// v0.30.20: build_continue_writer_context reads characters/world/scenes
/// from DB, pre-injecting into writer task (eliminates board_read polling).
#[tokio::test]
async fn test_build_continue_writer_context() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "上下文测试".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        // v0.30.21: 预置世界观与故事大纲
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        // v0.30.22: 预置 logline（PROBLEM 框架生成的核心方向）
        conn.execute(
            "UPDATE stories SET logline = ?1 WHERE id = ?2",
            rusqlite::params![
                "当一个废土拾荒者发现星环坐标后，必须穿越辐射区，否则家园将毁灭。",
                story.id
            ],
        )
        .unwrap();
        // v0.30.29: 预置 MASTER_SETTING 合同（续写红线注入测试）
        conn.execute(
            "INSERT INTO story_contracts (id, story_id, contract_type, contract_json, version, created_at, updated_at)
             VALUES ('ct1', ?1, 'MASTER_SETTING', ?2, 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![
                story.id,
                r#"{"world_rules":"禁止时间旅行；魔法须付出等价代价"}"#
            ],
        )
        .unwrap();
    }
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("第一章正文内容。".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

    let coordinator = AgencyCoordinator::for_test(pool, MockLlm::scripted(vec![]));
    let ctx = coordinator.build_continue_writer_context(&story.id).await;
    assert!(
        ctx.contains("阿苔"),
        "context should contain character name"
    );
    assert!(
        ctx.contains("第一章正文内容"),
        "context should contain scene content"
    );
    // v0.30.21: 故事大纲注入
    assert!(
        ctx.contains("【故事大纲"),
        "context should contain story outline section"
    );
    assert!(
        ctx.contains("寻找星环"),
        "context should contain story outline content"
    );
    // v0.30.22: logline 注入
    assert!(
        ctx.contains("【故事Logline】"),
        "context should contain logline section"
    );
    assert!(
        ctx.contains("废土拾荒者"),
        "context should contain logline content"
    );
    // v0.30.29: MASTER_SETTING 红线应注入到 ctx 头部（最前最突出，对齐 C 链路
    // WriteTimeBundle.to_prompt 不变量；agency 续写此前完全绕过红线）
    assert!(
        ctx.contains("【⚠️ 世界观红线"),
        "context should contain MASTER_SETTING redline header"
    );
    assert!(
        ctx.contains("禁止时间旅行"),
        "context should contain world_rules redline content"
    );
    let redline_pos = ctx.find("世界观红线").unwrap();
    let char_pos = ctx.find("阿苔").unwrap();
    assert!(
        redline_pos < char_pos,
        "redline must precede character section (got redline@{} vs char@{})",
        redline_pos,
        char_pos
    );
}

/// v0.30.22: 简单前提（< 100 字符）触发 PROBLEM logline 生成。
/// MockLlm 队列首位为 logline 响应，后续为 fastpath 脚本。
/// 验证：首次 LLM 调用是 logline 生成（含 PROBLEM），且 logline 持久化到
/// DB。
#[tokio::test]
async fn test_generate_logline_from_simple_premise() {
    let pool = create_test_pool().unwrap();
    let logline =
        "当一个废土拾荒者发现星海遗迹的坐标后，必须穿越辐射区抵达遗迹，否则遗迹的秘密将永远埋没。";
    let chapter = pass_grade_content("第一章正文：风沙中的拾荒者。");
    let llm = MockLlm::scripted(vec![
        logline,
        r#"{"title":"测试之书","genre":"科幻","logline":"拾荒者的星环之旅","characters":[{"name":"阿岩","background":"星环拾荒者","personality":"坚韧","goals":"寻找失散的妹妹"},{"name":"薇拉","background":"空间站医师","personality":"冷静","goals":"守住疫苗配方"}]}"#,
        r#"{"world":"双星废土","outline":"第一卷：拾荒者卷入星环阴谋","foreshadowing":["妹妹的项链（第三卷回收）"]}"#,
        chapter.as_str(),
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"合格的首章\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm.clone()).with_model_count(1);
    let result = coordinator
        .run_genesis("rf-logline", "写一部科幻小说")
        .await
        .unwrap();
    // 首次调用应为 logline 生成（user prompt 含 PROBLEM）
    let calls = llm.calls.lock().unwrap();
    assert!(
        calls[0].contains("PROBLEM") || calls[0].contains("logline"),
        "首次调用应为 logline 生成: {}",
        &calls[0][..calls[0].len().min(80)]
    );
    // 第二次调用为 concept pack（含 characters）
    assert!(
        calls[1].contains("characters"),
        "第二次调用应为概念包: {}",
        &calls[1][..calls[1].len().min(80)]
    );
    drop(calls);
    // logline 持久化到 stories.logline
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .get_by_id(&result.story_id)
        .unwrap()
        .unwrap();
    assert_eq!(
        story.logline.as_deref(),
        Some(logline),
        "logline 应持久化到 stories.logline"
    );
}

/// v0.30.22: 长前提（≥ 100 字符）跳过 PROBLEM logline 生成。
/// MockLlm 队列与 fastpath_script 一致（无 logline 响应）。
/// 验证：首次 LLM 调用是 concept pack（非 logline），且 stories.logline 为
/// None。
#[tokio::test]
async fn test_generate_logline_skipped_for_long_premise() {
    let pool = create_test_pool().unwrap();
    let (llm, _chapter) = fastpath_script();
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm.clone()).with_model_count(1);
    let result = coordinator
        .run_genesis("rf-no-logline", LONG_PREMISE)
        .await
        .unwrap();
    // 首次调用应为 concept pack（含 characters），非 logline
    let calls = llm.calls.lock().unwrap();
    assert!(
        calls[0].contains("characters"),
        "长前提首次调用应为概念包: {}",
        &calls[0][..calls[0].len().min(80)]
    );
    assert!(!calls[0].contains("PROBLEM"), "长前提不应触发 logline 生成");
    drop(calls);
    // logline 不应生成
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .get_by_id(&result.story_id)
        .unwrap()
        .unwrap();
    assert!(
        story.logline.is_none(),
        "长前提不应生成 logline: {:?}",
        story.logline
    );
}

/// v0.30.22: genesis 完成后 PROBLEM logline 持久化到 stories.logline。
/// 与 test_generate_logline_from_simple_premise 互补：该测试聚焦
/// DB 持久化正确性（update_logline 在 genesis 成功后执行）。
#[tokio::test]
async fn test_logline_stored_after_genesis() {
    let pool = create_test_pool().unwrap();
    let logline =
        "当一名星际考古学家发现远古文明的警告信号后，必须在七十二小时内解码，否则地球将被吞噬。";
    let chapter = pass_grade_content("第一章正文：风沙中的拾荒者。");
    let llm = MockLlm::scripted(vec![
        logline,
        r#"{"title":"解码者","genre":"科幻","logline":"考古学家的七十二小时","characters":[{"name":"林深","background":"星际考古学家","personality":"执着","goals":"解码警告信号"}]}"#,
        r#"{"world":"星际联邦时代，远古文明遗迹遍布","outline":"第一卷：信号解码","foreshadowing":["远古文明的最后一行文字"]}"#,
        chapter.as_str(),
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"合格\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm).with_model_count(1);
    let result = coordinator
        .run_genesis("rf-logline-store", "写一部科幻小说")
        .await
        .unwrap();
    // v0.30.35：editor 质检后台化，genesis 返回 pending 裁决
    assert_eq!(result.verdict.verdict, "pending");
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .get_by_id(&result.story_id)
        .unwrap()
        .unwrap();
    assert!(story.logline.is_some(), "genesis 完成后 logline 应已持久化");
    assert!(
        story
            .logline
            .as_deref()
            .is_some_and(|l| l.contains("考古学家")),
        "logline 内容应包含考古学家: {:?}",
        story.logline
    );
}

#[tokio::test]
async fn test_continue_fails_without_assets_and_producer_aborts() {
    // v0.49: 管理熔断不再以「资产补齐未完成」挡住续写；
    // 空书仍可能在写作阶段失败。
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "无资产书".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    let llm = MockLlm::scripted(vec!["不是 JSON", "还不是", "依然不是"]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let repo = AgencyRepository::new(pool.clone());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    coordinator
        .ensure_assets(&budget, &repo, "rc-2-assets", &story.id, "续写")
        .await
        .expect("管理熔断不得让 ensure_assets 失败");
}

/// T3 遗留修复：build_review_context 填充 previous_chapters 后，
/// 规则复检（ContinuityAgent 重复开头检查 → High）必须能拦截 editor
/// 放行的草稿。Gate v2 下为双通道：spec 5.5 High+ 硬拦截（本案主命
/// 中——subagent_issues 非空即 RevisionRequired）+ 规则 6 低加权分
/// 兜底（本用例正文极短，weighted 同样低于阈值）。
#[tokio::test]
async fn test_gate_rule_recheck_blocks_repeated_opening() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "复检书".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    // 预置第一章场景，后续草稿开头与其高度重复
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some(
                    "风沙掠过双星废土的清晨，阿苔在残骸中醒来，耳边是磁力风暴的低鸣。".to_string(),
                ),
                ..Default::default()
            },
        )
        .unwrap();

    let repo = AgencyRepository::new(pool.clone());
    repo.create_run(&AgencyRun::new("rg-1", "续写")).unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let draft = board
        .write(
            "rg-1",
            &story.id,
            AgentRole::LeadWriter,
            BoardZone::Draft,
            "chapter",
            "第二章",
            "风沙掠过双星废土的清晨，阿苔在残骸中醒来，这一次她抬头看到了星环。",
            "第二章草稿",
        )
        .unwrap();

    // editor 放行（pass）；门应被规则复检拦下 → RevisionRequired
    let llm: Arc<dyn LoopLlm> = MockLlm::scripted(vec![
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"好\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let registry = Arc::new(ToolRegistry::agency_default());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let outcome = coordinator
        .evaluate_gate(
            &budget, &board, &registry, "rg-1", &story.id, "续写", &draft, 1, None, None,
        )
        .await
        .unwrap();
    match outcome {
        GateOutcome::RevisionRequired { issues, .. } => {
            assert!(
                issues.iter().any(|i| i.contains("重复")),
                "规则复检应报告重复开头问题: {:?}",
                issues
            );
        }
        other => panic!("规则复检应拦截重复开头的草稿，实际: {:?}", other),
    }
}

/// 按系统提示词路由的 mock：区分 主创/编辑/管理
/// 三队列，且记录调用时间窗用于并发断言。
struct RoutingMock {
    writer: Mutex<VecDeque<String>>,
    editor: Mutex<VecDeque<String>>,
    producer: Mutex<VecDeque<String>>,
    intervals: Mutex<Vec<(String, std::time::Instant, std::time::Instant)>>,
    writer_prompts: Mutex<Vec<String>>,
    delay_ms: u64,
}

impl RoutingMock {
    fn new(delay_ms: u64) -> Arc<Self> {
        Arc::new(Self {
            writer: Mutex::new(VecDeque::new()),
            editor: Mutex::new(VecDeque::new()),
            producer: Mutex::new(VecDeque::new()),
            intervals: Mutex::new(Vec::new()),
            writer_prompts: Mutex::new(Vec::new()),
            delay_ms,
        })
    }
    fn push(&self, role: &str, lines: Vec<&str>) {
        let q = match role {
            "writer" => &self.writer,
            "editor" => &self.editor,
            _ => &self.producer,
        };
        q.lock()
            .unwrap()
            .extend(lines.into_iter().map(String::from));
    }
}

#[async_trait::async_trait]
impl LoopLlm for RoutingMock {
    async fn complete(
        &self,
        system: &str,
        u: &str,
        _t: crate::router::TaskType,
        _m: i32,
    ) -> Result<String, AppError> {
        // 按角色标记路由（真实种子提示词与内置回退提示词均以 你是「角色」开头；
        // 不能裸判 "编辑"——writer 提示词中也含「编辑审计」字样）
        let role = if system.contains("你是「编辑审计」") {
            "editor"
        } else if system.contains("你是「主创」") {
            "writer"
        } else {
            "producer"
        };
        if role == "writer" {
            self.writer_prompts.lock().unwrap().push(u.to_string());
        }
        let start = std::time::Instant::now();
        tokio::time::sleep(std::time::Duration::from_millis(self.delay_ms)).await;
        let out = {
            let q = match role {
                "editor" => &self.editor,
                "writer" => &self.writer,
                _ => &self.producer,
            };
            q.lock().unwrap().pop_front().ok_or_else(|| {
                AppError::validation_failed(format!("mock[{}] exhausted", role), None::<String>)
            })?
        };
        self.intervals
            .lock()
            .unwrap()
            .push((role.to_string(), start, std::time::Instant::now()));
        Ok(out)
    }
}

fn seed_story_with_assets(pool: &crate::db::DbPool) -> String {
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "并行书".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    let conn = pool.get().unwrap();
    conn.execute(
        "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
         VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
        rusqlite::params![story.id],
    ).unwrap();
    // v0.30.21: 预置世界观与故事大纲（避免 ensure_assets 触发 LLM 生成，
    // 消耗 mock 队列响应）
    conn.execute(
        "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
         VALUES ('w1', ?1, '双星文明：资源匮乏的拾荒世界', '[]', '星环崩塌后残存文明争夺资源', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
        rusqlite::params![story.id],
    ).unwrap();
    conn.execute(
        "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
         VALUES ('o1', ?1, '核心冲突：阿苔寻找星环秘密。三幕结构：起因-发展-高潮。转折点：盟友背叛。推进方向：前往禁区。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
        rusqlite::params![story.id],
    ).unwrap();
    story.id
}

/// v0.98.7：批量 gate(n-1) 与 writer(n) 并发时，上一章尚未装配进 scenes。
/// writer 必须使用在途上一章（PriorChapterContext），而不是 DB 里的 n-2。
#[tokio::test]
async fn test_write_chapter_prefers_inflight_prior_over_db_n2() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO scenes (id, story_id, sequence_number, title, content, created_at, updated_at) \
             VALUES ('s1', ?1, 1, '第1章', '第1章：DB 旧场景（不应作为第5章的前文）', '2026-01-01', '2026-01-01')",
            rusqlite::params![story_id],
        )
        .unwrap();
    }
    let mock = RoutingMock::new(0);
    mock.push("writer", vec![
        r#"{"type":"tool","name":"board_write","args":{"zone":"draft","item_type":"chapter","key":"第5章","content":"第5章正文：继续在药车旁。","summary":"第5章"}}"#,
        r#"{"type":"final","content":"完成"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock.clone());
    let mut run = AgencyRun::new("rw-prior", "续写");
    run.story_id = Some(story_id.clone());
    AgencyRepository::new(pool.clone())
        .create_run(&run)
        .unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let registry = Arc::new(ToolRegistry::agency_default());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let prior = crate::agency::coordinator::PriorChapterContext {
        chapter_number: 4,
        prose: "第4章末尾：我按住药车，护士转身，何小满还在走廊尽头。".into(),
        outline: "第4章大纲：药车对峙".into(),
    };
    let artifacts = coordinator
        .write_chapter(
            &budget,
            &board,
            &registry,
            "rw-prior",
            &story_id,
            "续写",
            5,
            None,
            Some(&prior),
            &[],
            "",
        )
        .await
        .expect("在途上一章应让 writer 正常产稿");
    assert_eq!(artifacts.draft.key, "第5章");
    let prompts = mock.writer_prompts.lock().unwrap();
    assert!(
        prompts.iter().any(|p| p.contains("按住药车")),
        "writer prompt 必须包含在途第4章结尾"
    );
    assert!(
        !prompts.iter().any(|p| p.contains("DB 旧场景")),
        "writer prompt 不得回退到 DB 的 n-2 章正文"
    );
}

/// v0.99.40：主创「正常结束」但没写黑板时必须走散文直出兜底，而不是
/// 整章失败。真机 2026-12-08 第 388 章：board_read 轮询 + 工具结果回显
/// 导致一轮解析失败后，模型只 final「已读资料」不写稿，错误
/// 「草稿区缺少第388章」把 10 章训练批在第 5 章整体中断。
#[tokio::test]
async fn test_write_chapter_no_draft_normal_end_falls_back_to_prose() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    // 跳过章纲 LLM 调用（无故事大纲时 generate_chapter_outline 短路）
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "DELETE FROM story_outlines WHERE story_id = ?1",
            rusqlite::params![&story_id],
        )
        .unwrap();
    }
    let prose = format!(
        "他把药车推回廊下，何小满还站在走廊尽头。{}",
        "灯影在墙上晃了一下，谁也没有先开口。".repeat(12)
    );
    let mock = MockLlm::scripted(vec![
        r#"{"type":"final","content":"我已读完资料，开始写作。"}"#,
        prose.as_str(),
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock.clone());
    let mut run = AgencyRun::new("rw-nodraft", "续写");
    run.story_id = Some(story_id.clone());
    AgencyRepository::new(pool.clone())
        .create_run(&run)
        .unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let registry = Arc::new(ToolRegistry::agency_default());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let artifacts = coordinator
        .write_chapter(
            &budget,
            &board,
            &registry,
            "rw-nodraft",
            &story_id,
            "续写",
            5,
            None,
            None,
            &[],
            "",
        )
        .await
        .expect("正常结束无稿应走散文兜底，不应整章失败");
    assert_eq!(artifacts.draft.key, "第5章");
    assert_eq!(artifacts.draft.content.trim(), prose.trim());
    assert!(artifacts.draft.content.chars().count() >= 200);
}

#[tokio::test]
async fn test_batch_parallel_two_chapters() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    // v0.30.21: 删除故事大纲以跳过 generate_chapter_outline（避免 Producer
    // LLM 调用的 60ms delay 破坏 gate(1) ∥ writer(2) 并行时序）
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "DELETE FROM story_outlines WHERE story_id = ?1",
            rusqlite::params![&story_id],
        )
        .unwrap();
    }
    let mock = RoutingMock::new(60);
    let write1 = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"一"}}}}"#,
        pass_grade_content("第一章正文。")
    );
    let write2 = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第2章","content":"{}","summary":"二"}}}}"#,
        pass_grade_content("第二章正文。")
    );
    mock.push(
        "writer",
        vec![
            write1.as_str(),
            r#"{"type":"final","content":"第一章完成"}"#,
            write2.as_str(),
            r#"{"type":"final","content":"第二章完成"}"#,
        ],
    );
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"好1\"}"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"好2\"}"}"#,
    ]);
    let progress_events: Arc<Mutex<Vec<(i32, usize, usize, usize)>>> =
        Arc::new(Mutex::new(Vec::new()));
    let events_c = progress_events.clone();
    let sink: Arc<dyn Fn(i32, usize, usize, usize) + Send + Sync> =
        Arc::new(move |chapter, done, total, chars| {
            events_c.lock().unwrap().push((chapter, done, total, chars));
        });
    let coordinator =
        AgencyCoordinator::for_test(pool.clone(), mock.clone()).with_batch_progress(sink);
    let result = coordinator
        .run_continue_batch("rb-1", &story_id, 1, 2)
        .await
        .unwrap();
    assert_eq!(result.chapters.len(), 2);
    let recorded = progress_events.lock().unwrap().clone();
    assert_eq!(recorded.len(), 2, "两章都应回调进度");
    assert_eq!(recorded[0].1, 1, "第一章 done=1");
    assert_eq!(recorded[1].1, 2, "第二章 done=2");
    assert!(recorded.iter().all(|(_, _, total, _)| *total == 2));
    // 两章场景均落库
    let scenes = crate::db::repositories::SceneRepository::new(pool.clone())
        .get_by_story(&story_id)
        .unwrap();
    assert_eq!(scenes.len(), 2);
    // 并发证据：gate1(editor) 与 writer2 的时间窗存在交叠
    let intervals = mock.intervals.lock().unwrap();
    let editor_first = intervals.iter().find(|(r, _, _)| r == "editor").unwrap();
    let writer_windows: Vec<_> = intervals.iter().filter(|(r, _, _)| r == "writer").collect();
    let overlapped = writer_windows
        .iter()
        .any(|(_, s, e)| *s < editor_first.2 && editor_first.1 < *e);
    assert!(overlapped, "gate(1) 应与 writer(2) 并发: {:?}", *intervals);
    let run = AgencyRepository::new(pool.clone())
        .get_run("rb-1")
        .unwrap()
        .unwrap();
    assert_eq!(run.status, "completed");
}

#[tokio::test]
async fn test_batch_injects_emotion_plan_and_persists_acts() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    crate::emotion_circuit::EmotionCircuitRepository::new(pool.clone())
        .upsert_contract(&crate::emotion_circuit::EmotionContract {
            story_id: story_id.clone(),
            core_question: "能否在失去中保住自己".into(),
            reader_promise: "看一个人如何在背叛后继续走".into(),
            peak_budget: 2,
            version: 1,
            ..Default::default()
        })
        .unwrap();
    let mock = RoutingMock::new(0);
    mock.push(
        "producer",
        vec![
            "戏剧目标：阿苔追查星环。\n关键事件：\n1. 阿苔在禁区发现星环线索\n2. 盟友在关键时刻背叛她\n3. 阿苔与盟友决裂并独自深入\n出场角色：阿苔\n场景设定：禁区\n与故事大纲的衔接：承接上一节点",
        ],
    );
    let write = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"一"}}}}"#,
        pass_grade_content("阿苔在禁区发现星环线索。盟友背叛，她推开他。")
    );
    mock.push(
        "writer",
        vec![write.as_str(), r#"{"type":"final","content":"第一章完成"}"#],
    );
    mock.push(
        "editor",
        vec![
            r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"好\"}"}"#,
        ],
    );
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock.clone());
    let result = coordinator
        .run_continue_batch("rb-emo", &story_id, 1, 1)
        .await
        .unwrap();
    assert_eq!(result.chapters.len(), 1);
    let prompts = mock.writer_prompts.lock().unwrap();
    eprintln!(
        "prompts count={} contains_prior={} contains_db={}",
        prompts.len(),
        prompts.iter().any(|p| p.contains("按住药车")),
        prompts.iter().any(|p| p.contains("DB 旧场景"))
    );
    for p in prompts.iter() {
        eprintln!(
            "has_prior={} has_db={} len={}",
            p.contains("按住药车"),
            p.contains("DB 旧场景"),
            p.chars().count()
        );
    }
    assert!(
        prompts.iter().any(|p| p.contains("本章情感回路")),
        "批量 writer task 应注入情感块: {:?}",
        *prompts
    );
    let scene_id = result.chapters[0].scene_id.clone();
    let beats = crate::emotion_circuit::EmotionCircuitRepository::new(pool.clone())
        .list_scene_beats(&story_id, &scene_id)
        .unwrap();
    assert!(!beats.is_empty(), "批量章应落库情感幕");
    assert!(beats.len() <= 3, "批量章最多 3 幕: {}", beats.len());
}

#[test]
fn test_pinned_corpus_is_injected_into_writer_prompt() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let corpus = crate::corpus::repository::CorpusRepository::new(pool.clone());
    let id = corpus
        .create(
            &story_id,
            "article",
            "潮汐禁令",
            "潮汐禁令规定每月朔日不得出海，违者船毁人亡。",
            "潮汐禁令：朔日禁海",
            None,
            None,
            vec![],
        )
        .unwrap();
    corpus
        .update(
            &id,
            &crate::corpus::models::CorpusUpdate {
                pinned: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
    let (prompt, _) =
        crate::agency::coordinator::assemble_continue_user_prompt(&pool, &story_id, "续写", "", "")
            .unwrap();
    assert!(prompt.contains("固定语料"), "prompt={prompt}");
    assert!(prompt.contains("潮汐禁令"), "prompt={prompt}");
}

#[tokio::test]
async fn test_batch_revision_sends_bus_proposal() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let mock = RoutingMock::new(0);
    // v0.99.12：修订轮必须写回与首稿不同的新稿；mock 无法预知
    // board_revise 的动态 item_id，改用同 key board_write。board_revise
    // 语义由 Task 2 与跨章用例覆盖，本用例只断言 bus 消息与放行。
    let revise_line = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"修订"}}}}"#,
        "修订稿：补足动机与承接。".repeat(40)
    );
    mock.push("writer", vec![
        r#"{"type":"tool","name":"board_write","args":{"zone":"draft","item_type":"chapter","key":"第1章","content":"初稿。","summary":"一"}}"#,
        r#"{"type":"final","content":"完成"}"#,
        revise_line.as_str(),
        r#"{"type":"final","content":"修订完成"}"#,
    ]);
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"revise\",\"blocking_issues\":[\"动机弱\"],\"suggestions\":[],\"comments\":\"修\"}"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"过\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock);
    let result = coordinator
        .run_continue_batch("rb-2", &story_id, 1, 1)
        .await
        .unwrap();
    assert_eq!(result.chapters.len(), 1);
    assert!(result.chapters[0].revised);
    // 总线：editor→writer 的 proposal 消息存在
    let bus = crate::agency::bus::MessageBus::new(pool.clone());
    let inbox = bus.inbox("rb-2", AgentRole::LeadWriter).unwrap();
    assert!(inbox
        .iter()
        .any(|m| m.msg_type == "proposal" && m.payload.contains("动机弱")));
}

/// 修订回归用 mock：writer 修订轮（任务含「修订「第1章」」指引）动态读 DB
/// 取草稿 item_id，回 board_revise 原地更新——覆盖 board_revise
/// 模型行为；并行循环中 此时第 2 章草稿已在 draft 区，验证修订取稿按 key
/// 匹配、不跨章串稿。
struct ReviseAwareMock {
    inner: Arc<RoutingMock>,
    pool: crate::db::DbPool,
    run_id: String,
    fired: AtomicBool,
}

#[async_trait::async_trait]
impl LoopLlm for ReviseAwareMock {
    async fn complete(
        &self,
        system: &str,
        u: &str,
        t: crate::router::TaskType,
        m: i32,
    ) -> Result<String, AppError> {
        // 只拦截一次：对话上下文累计会保留任务文本，后续轮次须走队列取 final
        if system.contains("你是「主创」")
            && u.contains("修订「第1章」")
            && !self.fired.swap(true, Ordering::SeqCst)
        {
            let conn = self
                .pool
                .get()
                .map_err(|e| AppError::from(format!("pool: {}", e)))?;
            let (id, version): (String, i32) = conn
                .query_row(
                    "SELECT id, version FROM agency_board_items
                 WHERE run_id = ?1 AND zone = 'draft' AND key = '第1章'
                 ORDER BY rowid DESC LIMIT 1",
                    rusqlite::params![self.run_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|e| AppError::from(format!("draft lookup: {}", e)))?;
            // v0.99.12：修订稿必须与首稿不同且 ≥300 字，否则不算完成。
            // 每段带序号，避免 cleanup_prose_for_revision 把重复段落去重。
            let revised: String = (0..24)
                .map(|i| format!("第一章修订稿第{i}段：阿苔的动机已补足，行动线清晰。"))
                .collect();
            return Ok(format!(
                r#"{{"type":"tool","name":"board_revise","args":{{"item_id":"{}","expected_version":{},"content":"{}","summary":"一修"}}}}"#,
                id, version, revised
            ));
        }
        self.inner.complete(system, u, t, m).await
    }
}

/// 回归：并行批量中第 1 章修订不得串第 2 章草稿
/// （board_revise 原地更新后 latest_draft 尾部是第 2 章——必须按 key
/// 取回）。
#[tokio::test]
async fn test_batch_revision_no_cross_chapter_mixup() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let mock = RoutingMock::new(0);
    let chapter2 = pass_grade_content("第二章正文：星舰苏醒。");
    let write2 = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第2章","content":"{}","summary":"二"}}}}"#,
        chapter2
    );
    mock.push("writer", vec![
        r#"{"type":"tool","name":"board_write","args":{"zone":"draft","item_type":"chapter","key":"第1章","content":"第一章初稿。","summary":"一"}}"#,
        r#"{"type":"final","content":"第一章完成"}"#,
        write2.as_str(),
        r#"{"type":"final","content":"第二章完成"}"#,
        // 修订轮第 2 步（board_revise 由 ReviseAwareMock 动态注入后的 final）
        r#"{"type":"final","content":"修订完成"}"#,
    ]);
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"revise\",\"blocking_issues\":[\"动机弱\"],\"suggestions\":[],\"comments\":\"修\"}"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"过1\"}"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"过2\"}"}"#,
    ]);
    let revise_mock = Arc::new(ReviseAwareMock {
        inner: mock,
        pool: pool.clone(),
        run_id: "rb-3".to_string(),
        fired: AtomicBool::new(false),
    });
    let coordinator = AgencyCoordinator::for_test(pool.clone(), revise_mock);
    let result = coordinator
        .run_continue_batch("rb-3", &story_id, 1, 2)
        .await
        .unwrap();
    assert_eq!(result.chapters.len(), 2);
    assert!(result.chapters[0].revised, "第 1 章应经历修订");
    assert!(!result.chapters[1].revised, "第 2 章应一次通过");
    let scenes = crate::db::repositories::SceneRepository::new(pool.clone())
        .get_by_story(&story_id)
        .unwrap();
    assert_eq!(scenes.len(), 2);
    let s1 = scenes.iter().find(|s| s.sequence_number == 1).unwrap();
    let s2 = scenes.iter().find(|s| s.sequence_number == 2).unwrap();
    let s1_content = s1.content.as_deref().unwrap_or_default();
    assert!(
        s1_content.starts_with("第一章修订稿第0段"),
        "第 1 章 Scene 应装配修订后正文，不得串第 2 章草稿: {s1_content}"
    );
    assert!(
        s1_content.chars().count() >= 300,
        "修订稿应为完整正文: {}",
        s1_content.chars().count()
    );
    assert_eq!(
        s2.content.as_deref().map(str::trim_end),
        Some(chapter2.trim_end())
    );
    assert_ne!(s1.content, s2.content, "两章正文不得相同");
}

#[test]
fn test_draft_chapter_number_parsing() {
    assert_eq!(AgencyCoordinator::draft_chapter_number("第11章"), Some(11));
    assert_eq!(
        AgencyCoordinator::draft_chapter_number("第11章修订"),
        Some(11)
    );
    assert_eq!(
        AgencyCoordinator::draft_chapter_number("第11章场景修订"),
        Some(11)
    );
    assert_eq!(
        AgencyCoordinator::draft_chapter_number("outline-第11章"),
        None,
        "大纲条目不是章节草稿"
    );
    assert_eq!(
        AgencyCoordinator::draft_chapter_number("第1章说明"),
        Some(1),
        "同章附加后缀仍视为本章"
    );
    assert_eq!(AgencyCoordinator::draft_chapter_number("第章"), None);
}

/// v0.99.0 回归：修订轮调用失败（熔断/错误）时，兜底取稿只能取**本章**
/// 草稿。旧实现按任意 key 取黑板最新稿——并行循环里那正好是第 2 章，
/// 结果第 1 章 Scene 被写成第 2 章正文，整批章号错位、相邻章正文相同
/// （真机 1118 训练 13/14、16/17、19/20 字节一致）。
struct FailingRevisionMock {
    inner: Arc<RoutingMock>,
    fired: AtomicBool,
}

#[async_trait::async_trait]
impl LoopLlm for FailingRevisionMock {
    async fn complete(
        &self,
        system: &str,
        u: &str,
        t: crate::router::TaskType,
        m: i32,
    ) -> Result<String, AppError> {
        // 只失败第 1 章修订轮；后续章节 gate 走 inner 队列。
        if system.contains("你是「主创」")
            && u.contains("修订「第1章」")
            && !self.fired.swap(true, Ordering::SeqCst)
        {
            return Err(AppError::from("模拟修订主创调用失败"));
        }
        self.inner.complete(system, u, t, m).await
    }
}

#[tokio::test]
async fn test_batch_failed_revision_keeps_chapter_draft_not_next_chapter() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    // 跳过章纲规划（Producer LLM），保持 gate(1) ∥ writer(2) 的时序。
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "DELETE FROM story_outlines WHERE story_id = ?1",
            rusqlite::params![&story_id],
        )
        .unwrap();
    }
    let chapter1 = pass_grade_content("第一章正文：药车旁的发现。");
    let chapter2 = pass_grade_content("第二章正文：坟场里的约定。");
    let write1 = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"一"}}}}"#,
        chapter1
    );
    let write2 = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第2章","content":"{}","summary":"二"}}}}"#,
        chapter2
    );
    let mock = RoutingMock::new(0);
    mock.push(
        "writer",
        vec![
            write1.as_str(),
            r#"{"type":"final","content":"第一章完成"}"#,
            write2.as_str(),
            r#"{"type":"final","content":"第二章完成"}"#,
        ],
    );
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"revise\",\"blocking_issues\":[\"动机弱\"],\"suggestions\":[],\"comments\":\"修\"}"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"过\"}"}"#,
    ]);
    let failing = Arc::new(FailingRevisionMock {
        inner: mock,
        fired: AtomicBool::new(false),
    });
    let coordinator = AgencyCoordinator::for_test(pool.clone(), failing);
    let result = coordinator
        .run_continue_batch("rb-fail-revision", &story_id, 1, 2)
        .await
        .unwrap();
    assert_eq!(result.chapters.len(), 2);
    assert!(!result.chapters[0].revised, "修订失败不应标记已修订");
    let scenes = crate::db::repositories::SceneRepository::new(pool.clone())
        .get_by_story(&story_id)
        .unwrap();
    let s1 = scenes.iter().find(|s| s.sequence_number == 1).unwrap();
    let s2 = scenes.iter().find(|s| s.sequence_number == 2).unwrap();
    assert!(
        s1.content.as_deref().unwrap_or("").contains("药车旁的发现"),
        "第 1 章必须保留本章草稿，实际: {:?}",
        s1.content
            .as_deref()
            .map(|c| c.chars().take(40).collect::<String>())
    );
    assert!(
        s2.content.as_deref().unwrap_or("").contains("坟场里的约定"),
        "第 2 章必须是本章草稿"
    );
    assert_ne!(s1.content, s2.content, "两章正文不得相同");
}

#[test]
fn test_build_bootstrap_result_contract() {
    let result = AgencyGenesisResult {
        run_id: "r1".into(),
        story_id: "story-9".into(),
        scene_id: "scene-3".into(),
        revised: false,
        verdict: EditorVerdict {
            verdict: "pass".into(),
            blocking_issues: vec![],
            suggestions: vec![],
            comments: "好".into(),
            score: None,
            dimension_scores: None,
        },
        chapter_chars: 2000,
    };
    let out =
        AgencyCoordinator::build_bootstrap_result(&result, "完整第一章正文……".to_string(), "r1");
    assert!(out.success);
    assert_eq!(out.steps_completed, 1);
    assert_eq!(out.final_content.as_deref(), Some("完整第一章正文……"));
    assert_eq!(
        out.messages,
        vec![
            "story_created:story-9".to_string(),
            "session_id:r1".to_string(),
            "novel_bootstrap_first_chapter_ready".to_string(),
        ]
    );
}

#[tokio::test]
async fn test_resume_run_restores_board_and_wraps_history() {
    let pool = create_test_pool().unwrap();
    // 旧 run：completed，带资产与摘要
    let repo = AgencyRepository::new(pool.clone());
    repo.create_run(&AgencyRun::new("old-run", "前提")).unwrap();
    repo.set_run_story("old-run", "s1").unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    board
        .write(
            "old-run",
            "s1",
            AgentRole::Producer,
            BoardZone::Asset,
            "world",
            "世界观",
            "双星",
            "双星",
        )
        .unwrap();
    repo.finish_run("old-run", "completed", None, None).unwrap();
    let svc = crate::agency::session::SessionService::new(pool.clone());
    let session = svc.snapshot("old-run", "final", "final").unwrap();
    repo.write_session_summary(&session.id, "上次写到第二章，阿苔刚登上星舰")
        .unwrap();
    // 故事与第一章场景（resume 后从第二章继续）
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO stories (id, title, description, genre, created_at, updated_at)
             VALUES ('s1', '测试书', '前提', '科幻', '2026-01-01', '2026-01-01')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', 's1', '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            [],
        )
        .unwrap();
        // v0.30.21: 预置世界观与故事大纲
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', 's1', '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', 's1', '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            [],
        )
        .unwrap();
    }
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create("s1", 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("第一章正文。".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

    // resume（mock：writer 写第 2 章 + editor pass）
    let write2 = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第2章","content":"{}","summary":"二"}}}}"#,
        pass_grade_content("第二章：星舰苏醒。")
    );
    let llm = MockLlm::scripted(vec![
        // v0.30.21: generate_chapter_outline（Producer 单调用）
        "本章核心冲突：阿苔发现星环秘密。转折：盟友背叛。推进：前往禁区探索真相。场景：对话与追逐交替。",
        write2.as_str(),
        r#"{"type":"final","content":"完成"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"好\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let outcome = coordinator.resume_run("old-run").await.unwrap();
    assert_eq!(outcome.resumed_from, "old-run");
    // 黑板已复制到新 run
    let new_board = crate::agency::board::BlackboardService::new(pool.clone());
    let snap = new_board.snapshot(&outcome.new_run_id).unwrap();
    assert!(snap.assets.iter().any(|i| i.key == "世界观"));
    // 恢复简报带 stale-replay 包装（schedule 区）
    let brief = snap
        .schedules
        .iter()
        .find(|i| i.key == "恢复简报")
        .expect("应有恢复简报");
    assert!(brief.content.contains("HISTORICAL REFERENCE ONLY"));
    assert!(brief.content.contains("阿苔刚登上星舰"));
    // 简报 summary 带旧 run id
    assert!(brief.summary.contains("old-run"));
    // 续写完成（mock 驱动 batch 一章）→ 新场景产生
    let scenes = crate::db::repositories::SceneRepository::new(pool.clone())
        .get_by_story("s1")
        .unwrap();
    assert_eq!(scenes.len(), 2);
}

/// resume_prepare 只做校验/护栏/复制/简报：不启动 batch，新 run 保持
/// pending。
#[tokio::test]
async fn test_resume_prepare_does_not_start_batch() {
    let pool = create_test_pool().unwrap();
    // 与 test_resume_run_restores_board_and_wraps_history 相同的种子
    //（旧 run completed + 资产 + 摘要 + 第一章场景 + 角色）
    let repo = AgencyRepository::new(pool.clone());
    repo.create_run(&AgencyRun::new("old-run", "前提")).unwrap();
    repo.set_run_story("old-run", "s1").unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    board
        .write(
            "old-run",
            "s1",
            AgentRole::Producer,
            BoardZone::Asset,
            "world",
            "世界观",
            "双星",
            "双星",
        )
        .unwrap();
    repo.finish_run("old-run", "completed", None, None).unwrap();
    let svc = crate::agency::session::SessionService::new(pool.clone());
    let session = svc.snapshot("old-run", "final", "final").unwrap();
    repo.write_session_summary(&session.id, "上次写到第二章，阿苔刚登上星舰")
        .unwrap();
    // 故事与第一章场景（resume 后从第二章继续）
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO stories (id, title, description, genre, created_at, updated_at)
             VALUES ('s1', '测试书', '前提', '科幻', '2026-01-01', '2026-01-01')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', 's1', '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            [],
        )
        .unwrap();
        // v0.30.21: 预置世界观与故事大纲
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', 's1', '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', 's1', '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            [],
        )
        .unwrap();
    }
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create("s1", 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("第一章正文。".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

    let coordinator = AgencyCoordinator::for_test(pool.clone(), MockLlm::scripted(vec![]));
    let outcome = coordinator.resume_prepare("old-run").await.unwrap();
    assert_eq!(outcome.resumed_from, "old-run");
    // prepare 不启动 batch：mock 无脚本也不会被调用；黑板已复制、简报已写
    let snap = crate::agency::board::BlackboardService::new(pool.clone())
        .snapshot(&outcome.new_run_id)
        .unwrap();
    assert!(snap.assets.iter().any(|i| i.key == "世界观"));
    assert!(snap.schedules.iter().any(|i| i.key == "恢复简报"));
    // 新 run 存在且未被 finalize（status 仍为 pending——batch 未跑）
    let run = AgencyRepository::new(pool.clone())
        .get_run(&outcome.new_run_id)
        .unwrap()
        .unwrap();
    assert_eq!(run.status, "pending");
}

#[tokio::test]
async fn test_resume_rejects_running_run() {
    let pool = create_test_pool().unwrap();
    let repo = AgencyRepository::new(pool.clone());
    repo.create_run(&AgencyRun::new("running-run", "前提"))
        .unwrap();
    repo.update_run_phase("running-run", "running", "assets")
        .unwrap();
    let coordinator = AgencyCoordinator::for_test(pool.clone(), MockLlm::scripted(vec![]));
    let err = coordinator.resume_run("running-run").await.unwrap_err();
    assert!(err.to_string().contains("进行中") || err.to_string().contains("running"));
}

#[test]
fn test_request_guard_unregisters_on_drop() {
    let run = "run-guard-test";
    // guard 存活期间 request_id 在注册表内（drain 取走 req-g1，证明 new
    // 已注册）
    {
        let _guard = RequestGuard::new(run, "req-g1");
        assert_eq!(drain_requests(run), vec!["req-g1".to_string()]);
    }
    // guard drop 后注册表已清理（上面 drain 提前取走会破坏语义——用另一 id
    // 验证）
    register_request(run, "req-g2");
    {
        let _guard = RequestGuard::new(run, "req-g3");
    }
    let drained = drain_requests(run);
    assert_eq!(drained, vec!["req-g2".to_string()]); // req-g3 已被 guard
                                                     // 摘除
}

/// map_active_run_conflict：命中 agency_runs 唯一约束（两种 SQLite 报错
/// 形态）映射为 VALIDATION_FAILED；其他错误（含他表 UNIQUE 冲突）原样透传。
#[test]
fn test_map_active_run_conflict_only_matches_agency_runs() {
    // 形态一：V149 分 lane 唯一索引
    let err = map_active_run_conflict(AppError::from(
        "UNIQUE constraint failed: index 'idx_agency_runs_one_active_per_lane'",
    ));
    assert_eq!(err.code(), "VALIDATION_FAILED");
    assert!(err.to_string().contains("进行中"));
    let json = serde_json::to_value(&err).expect("serialize");
    assert_eq!(json["data"]["field"], "active_run");
    // 旧 V109 索引名仍兼容
    let err = map_active_run_conflict(AppError::from(
        "UNIQUE constraint failed: index 'idx_agency_runs_one_active_per_story'",
    ));
    assert_eq!(err.code(), "VALIDATION_FAILED");
    // 形态二：列约束
    let err = map_active_run_conflict(AppError::from(
        "UNIQUE constraint failed: agency_runs.story_id",
    ));
    assert_eq!(err.code(), "VALIDATION_FAILED");
    // 他表 UNIQUE 冲突不误吞
    let err = map_active_run_conflict(AppError::from("UNIQUE constraint failed: scenes.id"));
    assert_eq!(err.code(), "INTERNAL_ERROR");
    assert!(err.to_string().contains("scenes.id"));
    // 普通错误原样透传
    let err = map_active_run_conflict(AppError::from("database is locked"));
    assert_eq!(err.code(), "INTERNAL_ERROR");
    assert!(err.to_string().contains("database is locked"));
}

/// write_chapter 按约定 key 取稿：模型写错 key（「序章」≠「第1章」）必须
/// 大声失败，错误文案含约定 key。
#[tokio::test]
async fn test_write_chapter_wrong_key_fails_loudly() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let mock = RoutingMock::new(0);
    mock.push("writer", vec![
        // 模型违规：用错 key
        r#"{"type":"tool","name":"board_write","args":{"zone":"draft","item_type":"chapter","key":"序章","content":"写错了章号。","summary":"错"}}"#,
        r#"{"type":"final","content":"完成"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock);
    let mut run = AgencyRun::new("rw-1", "续写");
    run.story_id = Some(story_id.clone());
    AgencyRepository::new(pool.clone())
        .create_run(&run)
        .unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let registry = Arc::new(ToolRegistry::agency_default());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    // 单章续写不再回落到 write_chapter；本契约直接打 tool_loop 路径。
    let err = coordinator
        .write_chapter(
            &budget,
            &board,
            &registry,
            "rw-1",
            &story_id,
            "续写",
            1,
            None,
            None,
            &[],
            "",
        )
        .await
        .unwrap_err();
    assert!(
        err.to_string().contains("第1章") || err.to_string().contains("缺少"),
        "错误应含约定 key: {}",
        err
    );
}

/// 门判定落审查区的 key 带轮次后缀：首轮 gate-{key}-r1，修订后复审 -r2。
#[tokio::test]
async fn test_gate_record_keys_have_round_suffix() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let mock = RoutingMock::new(0);
    // v0.99.12：修订轮必须真的写入「与首稿不同」的新稿，才算修订完成。
    let revise_line = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"修订"}}}}"#,
        "修订稿正文：补足主角动机与承接。".repeat(30)
    );
    mock.push("writer", vec![
        r#"{"type":"tool","name":"board_write","args":{"zone":"draft","item_type":"chapter","key":"第1章","content":"初稿。","summary":"一"}}"#,
        r#"{"type":"final","content":"完成"}"#,
        revise_line.as_str(),
        r#"{"type":"final","content":"修订完成"}"#,
    ]);
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"revise\",\"blocking_issues\":[\"动机弱\"],\"suggestions\":[],\"comments\":\"修\"}"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"过\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock);
    let batch = coordinator
        .run_continue_batch("rg-2", &story_id, 1, 1)
        .await
        .unwrap();
    let result = &batch.chapters[0];
    assert!(result.revised);
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let snap = board.snapshot("rg-2").unwrap();
    let keys: Vec<&str> = snap
        .reviews
        .iter()
        .filter(|i| i.item_type == "gate")
        .map(|i| i.key.as_str())
        .collect();
    assert_eq!(keys, vec!["gate-第1章-r1", "gate-第1章-r2"]);
}

/// v0.80.5：导演派发指令必须进入批量 writer prompt，且仍走 GateRunner
/// 与装配，不得用黑板草稿直接写库。
#[tokio::test]
async fn test_director_directive_injected_and_gate_assembles() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let mock = RoutingMock::new(0);
    let write_line = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"一"}}}}"#,
        pass_grade_content("第一章正文：阿苔穿过星环。")
    );
    mock.push(
        "writer",
        vec![write_line.as_str(), r#"{"type":"final","content":"完成"}"#],
    );
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"过\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock.clone());
    let directive = "强化血浆、暴力美学与戏剧冲突；本章只设一个主对抗关系。";
    let batch = coordinator
        .run_continue_batch_with_instruction("rb-directive", &story_id, 1, 1, directive)
        .await
        .unwrap();
    assert_eq!(batch.chapters.len(), 1, "应产出一章");
    assert_eq!(batch.chapters[0].chapter_number, 1);
    let prompts = mock.writer_prompts.lock().unwrap();
    eprintln!(
        "prompts count={} contains_prior={} contains_db={}",
        prompts.len(),
        prompts.iter().any(|p| p.contains("按住药车")),
        prompts.iter().any(|p| p.contains("DB 旧场景"))
    );
    for p in prompts.iter() {
        eprintln!(
            "has_prior={} has_db={} len={}",
            p.contains("按住药车"),
            p.contains("DB 旧场景"),
            p.chars().count()
        );
    }
    assert!(
        prompts
            .iter()
            .any(|p| p.contains("导演派发指令") && p.contains("强化血浆")),
        "writer prompt 应含导演指令: {:?}",
        prompts
    );
    let scenes = crate::db::repositories::SceneRepository::new(pool.clone())
        .get_by_story(&story_id)
        .unwrap();
    assert_eq!(scenes.len(), 1, "应装配为故事 scene");
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let reviews = board.list_zone("rb-directive", BoardZone::Review).unwrap();
    assert!(
        reviews.iter().any(|i| i.item_type == "gate"),
        "质量门必须实际执行，审查区应有 gate 条目"
    );
}

/// v0.80.5：导演派发 LeadWriter 的任务必须由调度器原子分配章号，并走
/// gate + 装配；任务最终报 completed，而不是只写黑板草稿。
#[tokio::test]
async fn test_directed_lead_writer_dispatch_allocates_chapter_and_gates() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    // 预置第三章，验证调度器用原子分配器给下一章（第4章），而不是猜 MAX+1
    // 或直接覆盖已有章。
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let existing = scene_repo.create(&story_id, 3, Some("第三章")).unwrap();
    scene_repo
        .update(
            &existing.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("已有的第三章正文。".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
    let mock = RoutingMock::new(0);
    let write_line = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第4章","content":"{}","summary":"一"}}}}"#,
        pass_grade_content("第四章正文：阿苔穿过星环。")
    );
    mock.push(
        "writer",
        vec![write_line.as_str(), r#"{"type":"final","content":"完成"}"#],
    );
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"过\"}"}"#,
    ]);
    let coordinator = Arc::new(AgencyCoordinator::for_test(pool.clone(), mock.clone()));
    let scheduler = crate::agency::scheduler::TaskScheduler::new(pool.clone(), coordinator, None);
    let meta = serde_json::json!({
        "chat_session_id": "s1",
        "chat_message_id": "m1",
        "premise": "前提",
        "directed_chapter": true,
    })
    .to_string();
    let task_id = scheduler
        .dispatch_sub_agent(
            &story_id,
            "chat:s1",
            crate::agency::models::AgentRole::LeadWriter,
            "前提",
            "强化血浆与戏剧冲突，续写下一章",
            None,
            None,
            meta,
        )
        .await
        .unwrap();
    let mut task = None;
    for _ in 0..60 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        task = crate::agency::task_repository::TaskRepository::new(pool.clone())
            .get_task(&task_id)
            .unwrap();
        if task
            .as_ref()
            .map(|t| matches!(t.status.as_str(), "completed" | "failed" | "cancelled"))
            .unwrap_or(false)
        {
            break;
        }
    }
    let task = task.expect("任务应落库");
    assert_eq!(
        task.status, "completed",
        "导演派发的 LeadWriter 应完成续写并装配: {:?}",
        task.error
    );
    let scenes = crate::db::repositories::SceneRepository::new(pool.clone())
        .get_by_story(&story_id)
        .unwrap();
    assert_eq!(scenes.len(), 2, "原有第三章 + 新装配的一章");
    let new_scene = scenes
        .iter()
        .find(|s| s.sequence_number == 4)
        .expect("应装配为第4章 scene");
    assert!(
        new_scene
            .content
            .as_deref()
            .unwrap_or("")
            .contains("阿苔穿过星环"),
        "新章正文应来自质量门通过后的装配"
    );
    let existing_scene = scenes
        .iter()
        .find(|s| s.sequence_number == 3)
        .expect("既有第三章不得被覆盖");
    assert_eq!(
        existing_scene.content.as_deref(),
        Some("已有的第三章正文。"),
        "章号分配不得覆盖既有章"
    );
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let reviews = board.list_zone(&task_id, BoardZone::Review).unwrap();
    assert!(
        reviews.iter().any(|i| i.item_type == "gate"),
        "质量门必须执行，审查区应有 gate 条目"
    );
    assert!(
        mock.writer_prompts
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.contains("强化血浆")),
        "writer prompt 应含导演指令"
    );
}

/// v0.80.6：target_chapter 表示修订既有章——不分配新章号、不创建新 scene，
/// 但仍过 GateRunner 后更新原 scene。
#[tokio::test]
async fn test_director_target_chapter_revises_existing_scene_with_gate() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let existing = scene_repo.create(&story_id, 1, Some("第一章")).unwrap();
    let original = pass_grade_content("第一章旧稿：阿苔尚未穿过星环。");
    scene_repo
        .update(
            &existing.id,
            &crate::db::repositories::SceneUpdate {
                content: Some(original.clone()),
                ..Default::default()
            },
        )
        .unwrap();

    let mock = RoutingMock::new(0);
    let revised = pass_grade_content("第一章修订稿：阿苔穿过星环，冲突升级。");
    let revise_line = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章修订","content":"{}","summary":"修订"}}}}"#,
        revised
    );
    mock.push(
        "writer",
        vec![
            revise_line.as_str(),
            r#"{"type":"final","content":"修订完成"}"#,
        ],
    );
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"过\"}"}"#,
    ]);
    let coordinator = Arc::new(AgencyCoordinator::for_test(pool.clone(), mock.clone()));
    let scheduler = crate::agency::scheduler::TaskScheduler::new(pool.clone(), coordinator, None);
    let meta = serde_json::json!({
        "chat_session_id": "s1",
        "chat_message_id": "m1",
        "premise": "前提",
        "directed_chapter": true,
        "target_chapter": 1,
    })
    .to_string();
    let task_id = scheduler
        .dispatch_sub_agent(
            &story_id,
            "chat:s1",
            crate::agency::models::AgentRole::LeadWriter,
            "前提",
            "加强冲突与情感冲击，修订第1章",
            None,
            None,
            meta,
        )
        .await
        .unwrap();
    let mut task = None;
    for _ in 0..60 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        task = crate::agency::task_repository::TaskRepository::new(pool.clone())
            .get_task(&task_id)
            .unwrap();
        if task
            .as_ref()
            .map(|t| matches!(t.status.as_str(), "completed" | "failed" | "cancelled"))
            .unwrap_or(false)
        {
            break;
        }
    }
    let task = task.expect("任务应落库");
    assert_eq!(
        task.status, "completed",
        "target_chapter 修订应完成并装配: {:?}",
        task.error
    );
    let scenes = scene_repo.get_by_story(&story_id).unwrap();
    assert_eq!(scenes.len(), 1, "修订不得创建新章");
    assert_eq!(scenes[0].sequence_number, 1);
    assert_eq!(scenes[0].id, existing.id, "必须更新原 scene");
    assert_ne!(
        scenes[0].content.as_deref().unwrap_or(""),
        original,
        "原正文应被 gate 通过的修订稿更新"
    );
    assert!(
        scenes[0]
            .content
            .as_deref()
            .unwrap_or("")
            .contains("阿苔穿过星环"),
        "更新后正文应来自修订稿"
    );
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let reviews = board.list_zone(&task_id, BoardZone::Review).unwrap();
    assert!(
        reviews.iter().any(|i| i.item_type == "gate"),
        "修订也必须执行质量门"
    );
    assert!(
        mock.writer_prompts
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.contains("加强冲突与情感冲击") && p.contains("本章现有正文")),
        "修订 writer prompt 应含导演指令与现有正文"
    );
}

/// v0.82.2：target_scene 表示修订指定场景——只更新该 scene，不新增场景/章节，
/// 且仍过 GateRunner。
#[tokio::test]
async fn test_director_target_scene_revises_specific_scene_with_gate() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let first = scene_repo.create(&story_id, 1, Some("第一场")).unwrap();
    let first_original = pass_grade_content("第一场旧稿：阿苔尚未穿过星环。");
    scene_repo
        .update(
            &first.id,
            &crate::db::repositories::SceneUpdate {
                content: Some(first_original.clone()),
                ..Default::default()
            },
        )
        .unwrap();
    let target = scene_repo.create(&story_id, 2, Some("第二场")).unwrap();
    let target_original = pass_grade_content("第二场旧稿：阿苔站在观测台前。");
    scene_repo
        .update(
            &target.id,
            &crate::db::repositories::SceneUpdate {
                content: Some(target_original.clone()),
                ..Default::default()
            },
        )
        .unwrap();

    let mock = RoutingMock::new(0);
    let revised = pass_grade_content("第二场修订稿：阿苔穿过星环，观测台崩裂。");
    let revise_line = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第2章场景修订","content":"{}","summary":"修订"}}}}"#,
        revised
    );
    mock.push(
        "writer",
        vec![
            revise_line.as_str(),
            r#"{"type":"final","content":"修订完成"}"#,
        ],
    );
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"过\"}"}"#,
    ]);
    let coordinator = Arc::new(AgencyCoordinator::for_test(pool.clone(), mock.clone()));
    let scheduler = crate::agency::scheduler::TaskScheduler::new(pool.clone(), coordinator, None);
    let meta = serde_json::json!({
        "chat_session_id": "s1",
        "chat_message_id": "m1",
        "premise": "前提",
        "directed_chapter": true,
        "target_scene": 2,
    })
    .to_string();
    let task_id = scheduler
        .dispatch_sub_agent(
            &story_id,
            "chat:s1",
            crate::agency::models::AgentRole::LeadWriter,
            "前提",
            "强化第二场的冲突与情感冲击",
            None,
            None,
            meta,
        )
        .await
        .unwrap();
    let mut task = None;
    for _ in 0..60 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        task = crate::agency::task_repository::TaskRepository::new(pool.clone())
            .get_task(&task_id)
            .unwrap();
        if task
            .as_ref()
            .map(|t| matches!(t.status.as_str(), "completed" | "failed" | "cancelled"))
            .unwrap_or(false)
        {
            break;
        }
    }
    let task = task.expect("任务应落库");
    assert_eq!(
        task.status, "completed",
        "target_scene 修订应完成并装配: {:?}",
        task.error
    );
    let scenes = scene_repo.get_by_story(&story_id).unwrap();
    assert_eq!(scenes.len(), 2, "场景修订不得新增场景/章节");
    let first_after = scenes
        .iter()
        .find(|s| s.sequence_number == 1)
        .expect("第一场仍然存在");
    assert_eq!(
        first_after.content.as_deref(),
        Some(first_original.as_str()),
        "非目标场景不得被修改"
    );
    let target_after = scenes
        .iter()
        .find(|s| s.sequence_number == 2)
        .expect("目标场景仍然存在");
    assert_eq!(target_after.id, target.id, "必须更新目标 scene");
    assert!(target_after
        .content
        .as_deref()
        .unwrap_or("")
        .contains("观测台崩裂"));
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let reviews = board.list_zone(&task_id, BoardZone::Review).unwrap();
    assert!(
        reviews.iter().any(|i| i.item_type == "gate"),
        "场景修订也必须执行质量门"
    );
    assert!(
        mock.writer_prompts
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.contains("强化第二场") && p.contains("指定场景")),
        "场景修订 writer prompt 应含导演指令与指定场景语义"
    );
}

/// v0.86.0：「续写到第 N 章」换算——越过/超上限给可操作原因。
#[test]
fn test_directed_batch_count_conversions() {
    use crate::agency::scheduler::directed_batch_count;
    // 正好写 1 章
    assert_eq!(directed_batch_count(49, 49).unwrap(), 1);
    // 正常区间（≤5 章）
    assert_eq!(directed_batch_count(49, 52).unwrap(), 4);
    // 上限边界：5 章可，6 章拒
    assert_eq!(directed_batch_count(49, 53).unwrap(), 5);
    let err = directed_batch_count(49, 54).unwrap_err();
    assert!(err.contains("分批"), "超上限应提示分批: {err}");
    // 真机场景：48 章续写到 60 需 12 章 → 单次拒绝，由导演串行分批
    let err = directed_batch_count(49, 60).unwrap_err();
    assert!(err.contains("需 12 章"), "应报告所需章数: {err}");
    // 目标章被越过
    let err = directed_batch_count(49, 48).unwrap_err();
    assert!(err.contains("越过"), "应提示目标章被越过: {err}");
}

/// v0.86.0：导演 target_end_chapter——从下一章连续续写到目标章（含）
/// 自动停止，逐章过 gate 并装配。
#[tokio::test]
async fn test_directed_target_end_chapter_writes_range_and_stops() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    // 预置第 3 章 → 下一章为 4，target_end=5 → 批量 2 章（4、5）
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let existing = scene_repo.create(&story_id, 3, Some("第三章")).unwrap();
    scene_repo
        .update(
            &existing.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("已有的第三章正文。".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

    let mock = RoutingMock::new(0);
    let write4 = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第4章","content":"{}","summary":"四"}}}}"#,
        pass_grade_content("第四章正文：阿苔穿过星环。")
    );
    let write5 = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第5章","content":"{}","summary":"五"}}}}"#,
        pass_grade_content("第五章正文：星环彼岸传来回声。")
    );
    mock.push(
        "writer",
        vec![write4.as_str(), r#"{"type":"final","content":"完成"}"#],
    );
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"过\"}"}"#,
    ]);
    mock.push(
        "writer",
        vec![write5.as_str(), r#"{"type":"final","content":"完成"}"#],
    );
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"过\"}"}"#,
    ]);
    let coordinator = Arc::new(AgencyCoordinator::for_test(pool.clone(), mock.clone()));
    let scheduler = crate::agency::scheduler::TaskScheduler::new(pool.clone(), coordinator, None);
    let meta = serde_json::json!({
        "chat_session_id": "s1",
        "chat_message_id": "m1",
        "premise": "前提",
        "directed_chapter": true,
        "target_end_chapter": 5,
    })
    .to_string();
    let task_id = scheduler
        .dispatch_sub_agent(
            &story_id,
            "chat:s1",
            crate::agency::models::AgentRole::LeadWriter,
            "前提",
            "续写到第5章，结束第一阶段",
            None,
            None,
            meta,
        )
        .await
        .unwrap();
    let mut task = None;
    for _ in 0..120 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        task = crate::agency::task_repository::TaskRepository::new(pool.clone())
            .get_task(&task_id)
            .unwrap();
        if task
            .as_ref()
            .map(|t| matches!(t.status.as_str(), "completed" | "failed" | "cancelled"))
            .unwrap_or(false)
        {
            break;
        }
    }
    let task = task.expect("任务应落库");
    assert_eq!(
        task.status, "completed",
        "写到目标章应完成并自动停止: {:?}",
        task.error
    );
    let summary = task.result_summary.as_deref().unwrap_or_default();
    assert!(
        summary.contains("第4-5章") && summary.contains("自动停止"),
        "任务摘要应报告批量区间与到章即停: {summary}"
    );
    let scenes = crate::db::repositories::SceneRepository::new(pool.clone())
        .get_by_story(&story_id)
        .unwrap();
    assert_eq!(scenes.len(), 3, "原有第三章 + 新装配的第4、5章");
    for seq in [4, 5] {
        let scene = scenes
            .iter()
            .find(|s| s.sequence_number == seq)
            .unwrap_or_else(|| panic!("应装配第{seq}章 scene"));
        assert!(
            !scene.content.as_deref().unwrap_or("").is_empty(),
            "第{seq}章应有装配正文"
        );
    }
    // 到第 5 章自动停：不得多写
    assert!(
        !scenes.iter().any(|s| s.sequence_number > 5),
        "到达目标章后不得继续写"
    );
}

/// v0.86.0：目标章被越过 / 超出单次上限时任务失败并给出可操作原因，
/// 不消耗 LLM 调用、不产生半截章节。
#[tokio::test]
async fn test_directed_target_end_chapter_rejects_overreach_and_excess() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    scene_repo.create(&story_id, 3, Some("第三章")).unwrap();

    let mock = RoutingMock::new(0);
    let coordinator = Arc::new(AgencyCoordinator::for_test(pool.clone(), mock.clone()));
    let scheduler = crate::agency::scheduler::TaskScheduler::new(pool.clone(), coordinator, None);
    for (end, expect) in [(3, "越过"), (30, "分批")] {
        let meta = serde_json::json!({
            "chat_session_id": "s1",
            "chat_message_id": "m1",
            "premise": "前提",
            "directed_chapter": true,
            "target_end_chapter": end,
        })
        .to_string();
        let task_id = scheduler
            .dispatch_sub_agent(
                &story_id,
                "chat:s1",
                crate::agency::models::AgentRole::LeadWriter,
                "前提",
                "续写",
                None,
                None,
                meta,
            )
            .await
            .unwrap();
        let mut task = None;
        for _ in 0..60 {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            task = crate::agency::task_repository::TaskRepository::new(pool.clone())
                .get_task(&task_id)
                .unwrap();
            if task
                .as_ref()
                .map(|t| matches!(t.status.as_str(), "completed" | "failed" | "cancelled"))
                .unwrap_or(false)
            {
                break;
            }
        }
        let task = task.expect("任务应落库");
        assert_eq!(task.status, "failed", "target_end={end} 应失败");
        let error = task.error.as_deref().unwrap_or_default();
        assert!(
            error.contains(expect),
            "target_end={end} 的错误应提示「{expect}」: {error}"
        );
    }
    // 未分配章号、未写任何新章
    let scenes = crate::db::repositories::SceneRepository::new(pool.clone())
        .get_by_story(&story_id)
        .unwrap();
    assert_eq!(scenes.len(), 1, "失败路径不得装配新章");
}

/// v0.86.0：导演执行器对 retry_task 的截断/短 ID 解析（真机「任务不存在:
/// 8c0629c1」根因）+ 单动作失败不再炸整回合。
#[tokio::test]
async fn test_director_executor_resolves_truncated_task_id_and_isolates_failures() {
    use crate::agency::{
        director::{DirectorActionSpec, DirectorExecutor},
        models::AgentRole,
    };

    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let old = crate::agency::models::AgencyAgentTask::new(
        "run-x",
        &story_id,
        AgentRole::Producer,
        "补齐缺失资产",
        None,
        r#"{"premise":"前提"}"#,
    );
    crate::agency::task_repository::TaskRepository::new(pool.clone())
        .create_task(&old)
        .unwrap();
    crate::agency::task_repository::TaskRepository::new(pool.clone())
        .set_status(&old.id, "failed")
        .unwrap();
    let prefix = old.id.chars().take(8).collect::<String>();

    let coordinator = Arc::new(AgencyCoordinator::for_test(
        pool.clone(),
        RoutingMock::new(0),
    ));
    let scheduler = crate::agency::scheduler::TaskScheduler::new(pool.clone(), coordinator, None);
    let session = crate::agency::chat_repository::ChatRepository::new(pool.clone())
        .create_session(&story_id, "导演修复会话", "director")
        .unwrap();
    let sid = session.id.as_str();

    // 1) 8 位短 ID 应解析为完整 ID 并成功派发
    let actions = vec![DirectorActionSpec {
        action_type: "retry_task".into(),
        target_id: Some(prefix.clone()),
        ..Default::default()
    }];
    let dispatched =
        DirectorExecutor::execute(&pool, &story_id, sid, "m1", "前提", &actions, &scheduler)
            .await
            .expect("短 ID 应可解析");
    assert_eq!(dispatched.len(), 1, "retry_task 应派发一个新任务");

    // 2) 完全未知的 ID：全部动作失败 → 回合失败，错误可操作
    let bad = vec![DirectorActionSpec {
        action_type: "retry_task".into(),
        target_id: Some("ffffffff".into()),
        ..Default::default()
    }];
    let err = DirectorExecutor::execute(&pool, &story_id, sid, "m2", "前提", &bad, &scheduler)
        .await
        .expect_err("未知 ID 应失败");
    assert!(
        err.to_string().contains("任务不存在"),
        "错误应可操作: {err}"
    );

    // 3) 部分失败：坏 retry + 好动作 → 不炸整回合，追加系统消息说明
    let mixed = vec![
        DirectorActionSpec {
            action_type: "retry_task".into(),
            target_id: Some("ffffffff".into()),
            ..Default::default()
        },
        DirectorActionSpec {
            action_type: "record_debt".into(),
            instruction: Some("登记质量债".into()),
            ..Default::default()
        },
    ];
    let dispatched =
        DirectorExecutor::execute(&pool, &story_id, sid, "m3", "前提", &mixed, &scheduler)
            .await
            .expect("部分失败不应炸整回合");
    assert!(dispatched.is_empty(), "record_debt 不派任务");
    let messages = crate::agency::chat_repository::ChatRepository::new(pool.clone())
        .list_messages(&session.id, 10)
        .unwrap();
    assert!(
        messages.iter().any(|m| m.role == "system"
            && m.content.contains("执行失败")
            && m.content.contains("任务不存在")),
        "应以系统消息追加失败明细: {:?}",
        messages
            .iter()
            .map(|m| (&m.role, &m.content))
            .collect::<Vec<_>>()
    );
}

/// v0.82.3：导演巡检快照必须带场景列表（序号/章/标题），供 target_scene 使用。
#[test]
fn test_crew_snapshot_includes_scene_numbers_for_director() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let scene_repo = SceneRepository::new(pool.clone());
    scene_repo.create(&story_id, 1, Some("第一场")).unwrap();
    scene_repo
        .create(&story_id, 5, Some("第五场·雨夜观测台"))
        .unwrap();

    let snapshot = crate::agency::crew::CrewInspector::inspect(&pool, &story_id).unwrap();
    assert_eq!(snapshot.scenes.len(), 2, "导演快照应列出场景");
    assert_eq!(snapshot.scenes[0].sequence_number, 1);
    let target = snapshot
        .scenes
        .iter()
        .find(|s| s.sequence_number == 5)
        .expect("第五场");
    assert_eq!(target.title, "第五场·雨夜观测台");
    assert!(target.word_count >= 0);
}

/// resume_run story 级护栏：旧 run 的 story 存在其他 pending/running run
/// 时拒绝恢复。
#[tokio::test]
async fn test_resume_rejects_when_story_has_active_run() {
    let pool = create_test_pool().unwrap();
    let repo = AgencyRepository::new(pool.clone());
    // 旧 run 已结束（failed）
    let mut old = AgencyRun::new("old-run", "前提");
    old.story_id = Some("s1".into());
    repo.create_run(&old).unwrap();
    repo.finish_run("old-run", "failed", None, None).unwrap();
    // 同 story 另一个进行中 run（pending 即命中护栏）
    let mut other = AgencyRun::new("other-run", "前提2");
    other.story_id = Some("s1".into());
    repo.create_run(&other).unwrap();
    let coordinator = AgencyCoordinator::for_test(pool.clone(), MockLlm::scripted(vec![]));
    let err = coordinator.resume_run("old-run").await.unwrap_err();
    assert!(
        err.to_string().contains("该故事已有进行中的创作任务"),
        "应命中 story 级护栏: {}",
        err
    );
}

#[tokio::test]
async fn test_gate_v2_low_weighted_triggers_revision() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    // editor 判 pass 但 score 极低（1.0/5 → model 0.2）→ weighted 必然 < 0.75 →
    // 修订
    let mock = RoutingMock::new(0);
    let write_line = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"一"}}}}"#,
        "正文".repeat(500) // word_count ≥800 避免 code 档字数扣分干扰断言
    );
    let revise_line = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"修订"}}}}"#,
        "修订正文：按低分项补足文笔与推进。".repeat(40)
    );
    mock.push(
        "writer",
        vec![
            write_line.as_str(),
            r#"{"type":"final","content":"完成"}"#,
            // 修订轮：必须写入与首稿不同的新稿（v0.99.12 修订完成判定）
            revise_line.as_str(),
            r#"{"type":"final","content":"已修订"}"#,
        ],
    );
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":1.0,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"勉强\"}"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"好\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock);
    let batch = coordinator
        .run_continue_batch("gv2-1", &story_id, 1, 1)
        .await
        .unwrap();
    let result = &batch.chapters[0];
    assert!(
        result.revised,
        "低 rubric 分应触发修订: {:?}",
        result.verdict
    );
    // gate 条目含 gate_score 字段
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let reviews = board.list_zone("gv2-1", BoardZone::Review).unwrap();
    let gate_item = reviews.iter().find(|i| i.item_type == "gate").unwrap();
    let content: serde_json::Value = serde_json::from_str(&gate_item.content).unwrap();
    assert!(content.get("gate_score").is_some());
    let weighted = content["gate_score"]["weighted"].as_f64().unwrap();
    assert!(weighted < 0.75, "首轮 weighted 应低于阈值: {}", weighted);
}

/// spec 5.5 回归：长、高追读力（code≈1.0、reading_power 高、editor 判
/// pass 且 score 4.5 → weighted > 0.75）但开头与上一章重复的章节，必须
/// 被规则复检 High+ 硬拦截（v1 语义保留），不得因加权达标而放行。
#[tokio::test]
async fn test_gate_v2_subagent_high_blocks_despite_high_weighted() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "硬拦截书".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    // 预置第一章场景；草稿开头与其前 20 字完全一致 → ContinuityAgent High
    let opening = "风沙掠过双星废土的清晨，阿苔在残骸中醒来";
    let scene_repo = crate::db::repositories::SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some(format!("{}，耳边是磁力风暴的低鸣。", opening)),
                ..Default::default()
            },
        )
        .unwrap();

    let repo = AgencyRepository::new(pool.clone());
    repo.create_run(&AgencyRun::new("rg-5", "续写")).unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    // 高分正文：编号句 + 悬念钩子/爽点/微兑现（code≈1.0、rule≈0.45——
    // 追读力已对齐生产口径：每命中 +0.1，cap 0.8/0.4）；
    // 但开头与第一章前 20 字重复
    let draft = board
        .write(
            "rg-5",
            &story.id,
            AgentRole::LeadWriter,
            BoardZone::Draft,
            "chapter",
            "第2章",
            &pass_grade_content(opening),
            "第二章草稿",
        )
        .unwrap();

    // editor 判 pass 且 score 4.5 → model 0.9 → weighted ≈ 0.79 > 0.75
    let llm: Arc<dyn LoopLlm> = MockLlm::scripted(vec![
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"好\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let registry = Arc::new(ToolRegistry::agency_default());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let outcome = coordinator
        .evaluate_gate(
            &budget, &board, &registry, "rg-5", &story.id, "续写", &draft, 1, None, None,
        )
        .await
        .unwrap();
    match outcome {
        GateOutcome::RevisionRequired { issues, .. } => {
            assert!(
                issues.iter().any(|i| i.contains("重复")),
                "High+ 硬拦截应报告重复开头问题: {:?}",
                issues
            );
        }
        other => panic!(
            "加权达标但存在 High+ 复检问题，应被 spec 5.5 硬拦截，实际: {:?}",
            other
        ),
    }
    // 落盘 gate 条目确认硬拦截记录（weighted > 0.75 但 outcome=revise）
    let reviews = board.list_zone("rg-5", BoardZone::Review).unwrap();
    let gate_item = reviews.iter().find(|i| i.item_type == "gate").unwrap();
    let record: serde_json::Value = serde_json::from_str(&gate_item.content).unwrap();
    assert_eq!(record["outcome"].as_str(), Some("revise"));
    assert!(
        record["gate_score"]["weighted"].as_f64().unwrap() > 0.75,
        "本用例 weighted 必须高于阈值（否则走的是规则 6 而非 5.5）: {}",
        record["gate_score"]["weighted"]
    );
}

/// P4 检查点钩子：genesis 落 concept/assets/run_final 检查点（按 brief
/// 钩子清单，genesis 首章不经 handle_gate，无 chapter 检查点，首章指标
/// 由 run_final 覆盖）；单章续写落 assets/chapter/run_final，chapter
/// 检查点带章号与本章 weighted。
#[tokio::test]
async fn test_checkpoints_written_at_milestones() {
    let pool = create_test_pool().unwrap();
    let coordinator = AgencyCoordinator::for_test(pool.clone(), pass_script());
    let result = coordinator.run_genesis("cp-g", LONG_PREMISE).await.unwrap();
    let repo = AgencyRepository::new(pool.clone());
    let list = repo.list_checkpoints(&result.story_id).unwrap();
    let milestones: Vec<&str> = list.iter().map(|c| c.milestone.as_str()).collect();
    assert_eq!(milestones, vec!["concept", "assets", "run_final"]);
    // run_final 指标：一章已装配；gate_scores 含首章 weighted（首章 key
    // 「第1章」为阿拉伯数字，chapter_from_gate_key 解析为 1）
    let m: serde_json::Value = serde_json::from_str(&list[2].metrics_json).unwrap();
    assert_eq!(m["chapters_done"].as_i64(), Some(1));
    assert!(m["words_total"].as_i64().unwrap() > 0);
    assert!(m["tokens_used"].as_u64().is_some());
    assert!(m["elapsed_s"].as_i64().is_some());
    // v0.30.35：editor 质检后台化，genesis 前台不再产出 gate_scores
    //（后台 spawn_editor_qc 在测试环境 no-op）。单章续写同模式。
    let gates = m["gate_scores"].as_array().unwrap();
    assert!(gates.is_empty(), "genesis 前台无 gate_scores: {:?}", gates);

    // 单章续写：assets → chapter → run_final（质检后台化，chapter 无
    // gate_scores）
    let story_id = seed_story_with_assets(&pool);
    let chapter1 = pass_grade_content("第1章正文。");
    let llm = MockLlm::scripted(vec![
        "本章核心冲突：阿苔发现星环秘密。转折：盟友背叛。推进：前往禁区探索真相。场景：对话与追逐交替。",
        chapter1.as_str(),
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    coordinator
        .run_continue(
            "cp-c",
            &story_id,
            PersistMode::NextChapter { chapter_number: 1 },
            "",
            None,
        )
        .await
        .unwrap();
    let list = repo.list_checkpoints(&story_id).unwrap();
    let milestones: Vec<&str> = list.iter().map(|c| c.milestone.as_str()).collect();
    assert_eq!(milestones, vec!["assets", "chapter", "run_final"]);
    let ch = &list[1];
    assert_eq!(ch.chapter_number, Some(1));
    let m: serde_json::Value = serde_json::from_str(&ch.metrics_json).unwrap();
    assert_eq!(m["chapters_done"].as_i64(), Some(1));
    let gates = m["gate_scores"].as_array().unwrap();
    assert!(
        gates.is_empty(),
        "续写质检后台化，chapter 检查点无 gate_scores: {:?}",
        gates
    );
}

/// 资产回流（Task 2）：handle_gate 装配落库后触发后台 spawn_asset_ingest；
/// 测试环境（app_handle=None）no-op——正文落库不受影响，KG/ingest_jobs 无写入。
#[tokio::test]
async fn test_spawn_asset_ingest_noop_in_test_env() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let write1 = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"一"}}}}"#,
        pass_grade_content("第1章正文。")
    );
    let llm = MockLlm::scripted(vec![
        // v0.30.21: generate_chapter_outline（Producer 单调用）
        "本章核心冲突：阿苔发现星环秘密。转折：盟友背叛。推进：前往禁区探索真相。场景：对话与追逐交替。",
        write1.as_str(),
        r#"{"type":"final","content":"完成"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"好\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let result = coordinator
        .run_continue(
            "ingest-noop",
            &story_id,
            PersistMode::NextChapter { chapter_number: 1 },
            "",
            None,
        )
        .await
        .unwrap();
    // 正文落库不受后台资产回流影响（ingest 是后台任务，不阻塞主流程）
    let scene = SceneRepository::new(pool.clone())
        .get_by_id(&result.scene_id)
        .unwrap()
        .unwrap();
    let content = scene.content.unwrap_or_default();
    assert!(
        content.contains("第1章正文"),
        "scenes.content 应与装配正文一致: {}",
        &content[..content.len().min(100)]
    );
    // 测试环境 no-op：KG 表与 ingest_jobs 均无写入
    let (kg_count, job_count): (i64, i64) = {
        let conn = pool.get().unwrap();
        let kg = conn
            .query_row(
                "SELECT COUNT(*) FROM kg_entities WHERE story_id = ?1",
                rusqlite::params![story_id],
                |r| r.get(0),
            )
            .unwrap();
        let jobs = conn
            .query_row(
                "SELECT COUNT(*) FROM ingest_jobs WHERE story_id = ?1",
                rusqlite::params![story_id],
                |r| r.get(0),
            )
            .unwrap();
        (kg, jobs)
    };
    assert_eq!(kg_count, 0, "测试环境资产回流应 no-op，kg_entities 无写入");
    assert_eq!(job_count, 0, "测试环境资产回流应 no-op，ingest_jobs 无写入");
}

/// v0.30.21: ensure_world_building 在世界观缺失时强制生成并落库。
#[tokio::test]
async fn test_ensure_world_building_generates_when_missing() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "世界观测试".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    // 预置角色（有角色但无世界观 -> ensure_world_building 被触发）
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    // MockLlm: ensure_world_building（Producer complete 调用）
    let world_text = "双星文明：资源匮乏的拾荒世界。星环崩塌后残存文明在废墟中争夺资源。\
                      权力结构：星环议会垄断技术残骸，拾荒者处于社会底层。\
                      冲突源：拾荒者与议会的资源争夺，星环重启的技术秘密。\
                      社会矛盾：技术垄断与生存权的对立，底层反抗暗流涌动。";
    let llm = MockLlm::scripted(vec![world_text]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    // 直接调用 ensure_assets（内含 ensure_world_building）
    let repo = AgencyRepository::new(pool.clone());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    coordinator
        .ensure_assets(&budget, &repo, "r-wb", &story.id, "前提")
        .await
        .unwrap();
    // 验证 world_buildings 表有行
    let count: i64 = {
        let conn = pool.get().unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM world_buildings WHERE story_id = ?1",
            rusqlite::params![story.id],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(count, 1, "world_buildings should have 1 row");
    // 验证 concept 和 history 已写入
    let wb = crate::db::repositories::WorldBuildingRepository::new(pool.clone())
        .get_by_story(&story.id)
        .unwrap()
        .unwrap();
    assert!(
        wb.concept.contains("双星文明"),
        "concept should contain generated text"
    );
    // v0.30.31: concept 现存全文（含历史背景），history 不再单独冗余存储
    // （build_continue_writer_context 注入 concept 全文已含历史，避免重复）。
    assert!(
        wb.concept.contains("星环崩塌"),
        "concept (full text) should contain history background"
    );
}

/// v0.30.21: ensure_story_outline 在故事大纲缺失时强制生成并落库。
#[tokio::test]
async fn test_ensure_methodology_default_writes_scene_structure_when_empty() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "方法论默认".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    AgencyCoordinator::persist_default_methodology_if_empty(&pool, &story.id).unwrap();
    let got = crate::db::repositories::StoryRepository::new(pool)
        .get_by_id(&story.id)
        .unwrap()
        .unwrap();
    assert_eq!(got.methodology_id.as_deref(), Some("scene_structure"));
    assert_eq!(got.methodology_step, Some(1));
}

#[tokio::test]
async fn test_ensure_methodology_default_does_not_override_hero_journey() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "已选英雄之旅".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: Some("hero_journey".into()),
            reference_book_id: None,
        })
        .unwrap();
    AgencyCoordinator::persist_default_methodology_if_empty(&pool, &story.id).unwrap();
    let got = crate::db::repositories::StoryRepository::new(pool)
        .get_by_id(&story.id)
        .unwrap()
        .unwrap();
    assert_eq!(got.methodology_id.as_deref(), Some("hero_journey"));
}

#[tokio::test]
async fn test_ensure_assets_with_prose_does_not_require_producer_loop() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "帝国的烟火".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    let scene = SceneRepository::new(pool.clone())
        .create(&story.id, 1, Some("第一章"))
        .unwrap();
    let mut prose = "知启纪元八百四十七年。大奉帝国西北边陲重镇，黑崎州城。\
第二代镇北王苏会山端坐大堂。"
        .to_string();
    while prose.chars().count() < 200 {
        prose.push_str("镇北王府大堂里红毡铺地，黑卫军肃立。");
    }
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "UPDATE scenes SET content = ?1 WHERE id = ?2",
            rusqlite::params![prose, scene.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o-grounded', ?1, '【转折点】苏会山在镇北王府大堂迎亲。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    let llm = MockLlm::scripted(vec![]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm.clone());
    let repo = AgencyRepository::new(pool);
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    coordinator
        .ensure_assets(
            &budget,
            &repo,
            "r-prose",
            &story.id,
            "续写《帝国的烟火》第1章",
        )
        .await
        .expect("有正文时不得为补资产去按书名发明");
    assert!(
        llm.calls.lock().unwrap().is_empty(),
        "有正文时不应调用管理 Agent tool_loop / 标题大纲: {:?}",
        llm.calls.lock().unwrap()
    );
}

#[tokio::test]
async fn test_spawn_producer_resume_noop_in_test_env() {
    let pool = create_test_pool().unwrap();
    let llm = MockLlm::scripted(vec!["should-not-run"]);
    let coordinator = AgencyCoordinator::for_test(pool, llm.clone());
    coordinator.spawn_producer_resume("r-resume", "story-x");
    tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    assert!(
        llm.calls.lock().unwrap().is_empty(),
        "测试环境后台补齐必须 no-op: {:?}",
        llm.calls.lock().unwrap()
    );
}

/// v0.30.21: ensure_story_outline 在故事大纲缺失时强制生成并落库。
#[tokio::test]
async fn test_ensure_story_outline_generates_when_missing() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "大纲测试".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    // 预置角色 + 世界观（有角色和世界观但无故事大纲 -> ensure_story_outline
    // 被触发）
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    // MockLlm: ensure_story_outline（Producer complete 调用）
    let outline_text = "核心冲突：阿苔寻找星环秘密，与星环议会的垄断形成对抗。\
                        三幕结构：起因-阿苔发现星环线索；发展-盟友背叛与禁区探索；高潮-星环重启与真相揭露。\
                        关键转折点：盟友背叛、星环重启、禁区发现。\
                        整体推进方向：从拾荒生存到揭开文明真相，最终改变权力格局。";
    let llm = MockLlm::scripted(vec![outline_text]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let repo = AgencyRepository::new(pool.clone());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    coordinator
        .ensure_assets(&budget, &repo, "r-so", &story.id, "前提")
        .await
        .unwrap();
    // 验证 story_outlines 表有行
    let outline = crate::db::repositories::StoryOutlineRepository::new(pool.clone())
        .get_by_story(&story.id)
        .unwrap();
    assert!(outline.is_some(), "story_outlines should have a row");
    assert!(
        outline.unwrap().content.contains("核心冲突"),
        "outline content should contain generated text"
    );
}

fn su_family_prose() -> String {
    let mut prose = "知启纪元八百四十七年。大奉帝国西北边陲重镇，黑崎州城。\
第二代镇北王苏会山端坐大堂。大少爷苏亦铁红装肃立。"
        .to_string();
    while prose.chars().count() < 200 {
        prose.push_str("镇北王府大堂里红毡铺地，黑卫军肃立。");
    }
    prose
}

/// 有正文时大纲从章节归纳，用场景结构而非 PROBLEM；脏的费迪南大纲被 UPDATE。
#[tokio::test]
async fn test_ensure_story_outline_from_prose_uses_digest_not_planning() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "帝国的烟火".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    let scene = SceneRepository::new(pool.clone())
        .create(&story.id, 1, Some("第一章"))
        .unwrap();
    let prose = su_family_prose();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "UPDATE scenes SET content = ?1 WHERE id = ?2",
            rusqlite::params![prose, scene.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c-fer', ?1, '费迪南三世', '', '', '', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o-dirty', ?1, '第一卷·灰烬低语。费迪南三世为撑烟火节加征火药税。艾拉偷入工坊。塞尔吉奥在火山口守夜。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    let grounded = "【核心冲突】镇北王府迎亲遇刺。苏会山在大堂护住苏亦铁。\
下一拍按场景结构写在场者的反应、困境与决定，不得换场换主角。\
已发生：黑崎州城、镇北王府大堂、苏会山端坐、红毡铺地、黑卫军肃立。\
本场尚未写完灾难后的反应，须留在王府大堂推进。";
    let llm = MockLlm::scripted(vec![grounded]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm.clone());
    let repo = AgencyRepository::new(pool.clone());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    coordinator
        .ensure_assets(
            &budget,
            &repo,
            "r-outline-prose",
            &story.id,
            "续写《帝国的烟火》第1章",
        )
        .await
        .unwrap();
    let systems = llm.systems.lock().unwrap().clone();
    let calls = llm.calls.lock().unwrap().clone();
    assert!(
        !systems.is_empty() && !calls.is_empty(),
        "有正文且大纲未接地时应归纳大纲"
    );
    assert!(
        systems[0].contains("故事大纲") && systems[0].contains("禁止"),
        "system 须为故事大纲归纳且禁止执行规划，实际: {}",
        systems[0]
    );
    assert!(
        !systems[0].contains("PROBLEM"),
        "有正文时不得用 PROBLEM 当大纲骨架: {}",
        systems[0]
    );
    assert!(
        calls[0].contains("苏会山"),
        "user 须含正文摘录: {}",
        calls[0]
    );
    assert!(
        calls[0].contains("已有章节摘要") && !calls[0].contains("规划下一拍"),
        "user 须从逐章摘要归纳而非规划下一拍: {}",
        calls[0]
    );
    let outline = crate::db::repositories::StoryOutlineRepository::new(pool.clone())
        .get_by_story(&story.id)
        .unwrap()
        .expect("应 UPDATE 为接地大纲");
    assert!(
        outline.content.contains("苏会山"),
        "接地大纲应落库，实际: {}",
        outline.content
    );
    assert!(!outline.content.contains("费迪南"));
}

/// 模型按书名发明费迪南时拒绝落库。
#[tokio::test]
async fn test_ensure_story_outline_rejects_ungrounded_llm_output() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "帝国的烟火".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    let scene = SceneRepository::new(pool.clone())
        .create(&story.id, 1, Some("第一章"))
        .unwrap();
    let prose = su_family_prose();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "UPDATE scenes SET content = ?1 WHERE id = ?2",
            rusqlite::params![prose, scene.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c-fer', ?1, '费迪南三世', '', '', '', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    let invented = "第一卷·灰烬低语。费迪南三世为撑烟火节加征火药税，\
艾拉潜入工坊盗火。塞尔吉奥在都城火山口守夜。三幕结构：征税、盗火、火山。\
关键转折点：烟火节、工坊、火山口。整体推进方向：帝国都城的权力斗争。";
    let llm = MockLlm::scripted(vec![invented]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm.clone());
    let repo = AgencyRepository::new(pool.clone());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    coordinator
        .ensure_assets(
            &budget,
            &repo,
            "r-outline-reject",
            &story.id,
            "续写《帝国的烟火》第1章",
        )
        .await
        .unwrap();
    assert!(
        !llm.calls.lock().unwrap().is_empty(),
        "有正文无大纲时应尝试归纳，再因未接地拒绝落库"
    );
    let outline = crate::db::repositories::StoryOutlineRepository::new(pool.clone())
        .get_by_story(&story.id)
        .unwrap();
    assert!(
        outline.is_none(),
        "未接地大纲不得落库: {:?}",
        outline.map(|o| o.content)
    );
}

/// v0.30.21: generate_chapter_outline 生成章节大纲并写入黑板。
#[tokio::test]
async fn test_generate_chapter_outline() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "章节大纲测试".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    // 预置角色 + 世界观 + 故事大纲
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    // MockLlm: generate_chapter_outline 的 Producer complete 调用
    let chapter_outline_text = "本章核心冲突：阿苔发现星环秘密。\
                                 转折点：盟友突然背叛。\
                                 推进内容：前往禁区探索真相。\
                                 场景设计：对话与追逐交替。";
    let llm = MockLlm::scripted(vec![chapter_outline_text]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    // 先构建 assets_ctx（含故事大纲）
    let assets_ctx = coordinator.build_continue_writer_context(&story.id).await;
    assert!(
        assets_ctx.contains("【故事大纲"),
        "assets_ctx should contain story outline"
    );
    // 生成章节大纲
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let outline = coordinator
        .generate_chapter_outline(
            "r-co",
            &story.id,
            "前提",
            &budget,
            1,
            &assets_ctx,
            "",
            None,
            "",
            None,
            &[],
            "",
        )
        .await;
    assert!(!outline.is_empty(), "chapter outline should be non-empty");
    assert!(
        outline.contains("核心冲突"),
        "chapter outline should contain conflict"
    );
    // 验证黑板 Draft 区有 outline-第1章 条目
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let drafts = board.list_zone("r-co", BoardZone::Draft).unwrap();
    assert!(
        drafts
            .iter()
            .any(|d| d.key == "outline-第1章" && !d.content.is_empty()),
        "blackboard Draft zone should have outline-第1章 entry"
    );
}

/// v0.30.21: generate_chapter_outline 无故事大纲时跳过（返回空串）。
#[tokio::test]
async fn test_generate_chapter_outline_skips_without_story_outline() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "无大纲跳过测试".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    // 预置角色 + 世界观，但不预置故事大纲
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    // MockLlm: 不应有调用（空队列）
    let llm = MockLlm::scripted(vec![]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let assets_ctx = coordinator.build_continue_writer_context(&story.id).await;
    assert!(
        !assets_ctx.contains("【故事大纲"),
        "assets_ctx should NOT contain story outline"
    );
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let outline = coordinator
        .generate_chapter_outline(
            "r-skip",
            &story.id,
            "前提",
            &budget,
            1,
            &assets_ctx,
            "",
            None,
            "",
            None,
            &[],
            "",
        )
        .await;
    assert!(
        outline.is_empty(),
        "chapter outline should be empty when no story outline exists"
    );
}

// ---- v0.30.30 D/E 结构性优化测试 ----

/// 构造一个 Draft 区 BoardItem 供纯函数测试用。
fn make_draft(content: &str) -> BoardItem {
    BoardItem {
        id: "d1".into(),
        run_id: "r".into(),
        story_id: "s".into(),
        zone: BoardZone::Draft,
        item_type: "chapter".into(),
        key: "第1章".into(),
        content: content.into(),
        summary: "summary".into(),
        version: 1,
        producer: AgentRole::LeadWriter,
        status: "active".into(),
        created_at: "2026-01-01".into(),
        updated_at: "2026-01-01".into(),
    }
}

/// E1：scoreless pass 兜底从 0.85 降到 0.7（低于 0.75 阈值）。
/// 配合 test_verdict_legacy_format_fallback 的 0.7 断言，此处验证有分路径
/// 不受影响（score=4.5 -> 0.9）。
#[test]
fn test_model_grader_scoreless_pass_below_threshold() {
    // scoreless pass -> 0.7（低于 0.75 阈值，须 code+rule 兜底）
    let scoreless = EditorVerdict {
        verdict: "pass".into(),
        blocking_issues: vec![],
        suggestions: vec![],
        comments: String::new(),
        score: None,
        dimension_scores: None,
    };
    let m = ModelGraderReport::from_verdict(&scoreless).model_score;
    assert!(
        (m - 0.7).abs() < 0.001,
        "scoreless pass 应为 0.7，实际 {}",
        m
    );
    assert!(m < 0.75, "scoreless pass 不应单凭 model 项过门");
    // 有分路径不受影响
    let scored = EditorVerdict {
        verdict: "pass".into(),
        blocking_issues: vec![],
        suggestions: vec![],
        comments: String::new(),
        score: Some(4.5),
        dimension_scores: None,
    };
    let m2 = ModelGraderReport::from_verdict(&scored).model_score;
    assert!((m2 - 0.9).abs() < 0.001, "score=4.5 -> 0.9，实际 {}", m2);
}

/// E2：质量门 Failed 降级放行。editor 完全失败时，substantive 草稿（≥600 字符）
/// 合成 pass 裁决保产出；过短草稿返回 None 维持 Err。
#[test]
fn test_salvage_failed_gate() {
    // substantive 草稿 -> 降级放行
    let long = make_draft(&"章节正文内容。".repeat(200)); // > 600 字符
    let v = AgencyCoordinator::salvage_failed_gate(&long, "编辑审计失败").expect("长稿应降级放行");
    assert_eq!(v.verdict, "pass");
    assert!(v.score.is_none(), "降级裁决不应有数值分");
    assert!(v.blocking_issues.is_empty());
    assert!(
        v.comments.contains("编辑审计失败"),
        "comments 应含降级原因: {}",
        v.comments
    );
    // 过短草稿 -> None（不救垃圾稿）
    let short = make_draft("只有几十字的草稿，远低于 600 字符阈值。");
    assert!(
        AgencyCoordinator::salvage_failed_gate(&short, "编辑审计失败").is_none(),
        "过短草稿不应降级放行"
    );
    // 临界值：恰好 600 字符应放行
    let boundary = make_draft(&"章".repeat(600));
    assert!(
        AgencyCoordinator::salvage_failed_gate(&boundary, "编辑审计失败").is_some(),
        "恰好 600 字符应降级放行"
    );
}

/// v0.30.35：EditorVerdict::pending() 构造的默认值--genesis 前台返回此裁决，
/// 后台质检完成后经 genesis-qc-result 事件反馈（前端不消费此字段）。
#[test]
fn test_editor_verdict_pending_defaults() {
    let v = EditorVerdict::pending();
    assert_eq!(v.verdict, "pending");
    assert!(v.blocking_issues.is_empty());
    assert!(v.suggestions.is_empty());
    assert!(v.score.is_none());
    assert!(v.dimension_scores.is_none());
    assert!(!v.comments.is_empty(), "pending 裁决应有说明文案");
}

/// v0.30.35：assemble_only 装配草稿 -> Scene 真源，不跑 editor 质检。
/// 用空 mock 证明装配阶段无 LLM 调用（editor 质检已后台化为 spawn_editor_qc，
/// 测试环境无 app_handle 时 no-op）。这是创世首章"立即显示"的核心不变量。
#[tokio::test]
async fn test_assemble_only_persists_scene_without_qc() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "装配书".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    let repo = AgencyRepository::new(pool.clone());
    repo.create_run(&AgencyRun::new("ra-1", "创世")).unwrap();
    // 空 mock：assemble_only 不应发起任何 LLM 调用（editor 质检后台化）
    let coordinator = AgencyCoordinator::for_test(pool.clone(), MockLlm::scripted(vec![]));
    let cancel = Arc::new(AtomicBool::new(false));
    let content = pass_grade_content("第一章正文：风沙中的拾荒者。");
    let draft = make_draft(&content);
    let (returned_draft, scene_id) = coordinator
        .assemble_only(&repo, "ra-1", &story.id, &cancel, draft)
        .await
        .unwrap();
    assert!(!scene_id.is_empty(), "应返回非空 scene_id");
    assert_eq!(returned_draft.content, content, "应原样返回草稿");
    // Scene 已落库，正文来自草稿（cleanup 对该低重复内容无改动）
    let scene = SceneRepository::new(pool.clone())
        .get_by_id(&scene_id)
        .unwrap()
        .unwrap();
    assert_eq!(scene.content.as_deref(), Some(content.as_str()));
}

/// D1：cleanup_prose_for_persist 对自重复内容执行清理（genesis 首章无既有
/// 场景，strip_existing_overlap 自动跳过，仅 trim_self_repetition +
/// trim_dangling_tail）。
#[tokio::test]
async fn test_cleanup_prose_for_persist_trims_self_repetition() {
    let pool = create_test_pool().unwrap();
    let coordinator = AgencyCoordinator::for_test(pool.clone(), MockLlm::scripted(vec![]));
    // 两段完全相同的段落 -> 段落级自重复检测裁掉后半段
    let para = "阿苔走进星环遗迹，辐射风暴在身后渐渐平息。她握紧那枚项链，妹妹的笑容浮现在眼前。";
    let raw = format!("{}\n\n{}", para, para);
    let cleaned = coordinator
        .cleanup_prose_for_persist(&raw, "story-no-existing-scenes")
        .await;
    assert!(
        cleaned.chars().count() < raw.chars().count(),
        "自重复段落应被清理（清理前 {} 字符，清理后 {} 字符）",
        raw.chars().count(),
        cleaned.chars().count()
    );
    assert!(
        cleaned.matches(para).count() == 1,
        "清理后应只保留一段（实际 {} 段）",
        cleaned.matches(para).count()
    );
}

/// E3：writer MaxTurns 熔断时从黑板取回已产出草稿，而非整章失败。
/// 续写 writer tool_loop 连续 board_write（无 final）-> 达到 max_turns 熔断；
/// 熔断前已 board_write 产出 substantive 草稿到黑板 -> E3 取回并装配成功。
#[tokio::test]
async fn test_continue_writer_maxturns_board_recovery() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "MaxTurns 测试".into(),
            description: Some("前提".into()),
            genre: Some("科幻".into()),
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    // 续写需要故事大纲 + 第一章正文
    // 预置角色 + 世界观 + 故事大纲，使 ensure_assets 不触发 Producer 资产补齐
    // / ensure_world_building 的额外 LLM 调用（否则会消费 mock 队列导致错位）。
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    let scene_repo = SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("第一章正文。".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

    let chapter2 = pass_grade_content("第二章正文：星舰苏醒。");
    let bw = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第2章","content":"{}","summary":"星舰苏醒"}}}}"#,
        chapter2
    );
    let editor_pass = r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"合格\"}"}"#;
    // generate_chapter_outline（1 调用，因 story_outline 存在触发）+ 10 次
    // board_write（writer tool_loop 跑满 max_turns=10 无 final -> MaxTurns
    // 熔断）
    // + editor（pass）。ensure_assets 因角色/世界/大纲齐备不消费任何 LLM 调用。
    let mut lines: Vec<String> =
        vec!["本章核心冲突：阿苔发现星环秘密。转折：盟友背叛。推进：前往禁区。".into()];
    for _ in 0..10 {
        lines.push(bw.clone());
    }
    lines.push(editor_pass.into());
    let llm = MockLlm::scripted(lines.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let result = coordinator
        .run_continue(
            "rc-maxturns",
            &story.id,
            PersistMode::NextChapter { chapter_number: 2 },
            "",
            None,
        )
        .await
        .expect("MaxTurns 熔断后应从黑板取回草稿，run 不应失败");
    assert_eq!(result.chapter_number, 2);
    let scene = SceneRepository::new(pool.clone())
        .get_by_id(&result.scene_id)
        .unwrap()
        .unwrap();
    assert!(
        scene
            .content
            .as_deref()
            .unwrap_or("")
            .contains("第二章正文"),
        "装配的 scene 应为黑板取回的第二章草稿"
    );
    let run = AgencyRepository::new(pool.clone())
        .get_run("rc-maxturns")
        .unwrap()
        .unwrap();
    assert_eq!(run.status, "completed", "MaxTurns 取回草稿后 run 应完成");
}

/// v0.80.4: 对话派发路径（DirectorExecutor → TaskScheduler →
/// run_role_task_reported）此前没有「熔断不丢稿」兜底。真机日志里
/// LeadWriter 10 轮 board_write 无 final 熔断，黑板已有 2097 字草稿，但
/// task 被标 cancelled、无 follow-up，导演反复重新派发。
#[tokio::test]
async fn test_reported_lead_writer_maxturns_salvages_draft() {
    let pool = create_test_pool().unwrap();
    let prose = "沈望舒补档案缺角，指腹压过折边。".repeat(20);
    assert!(prose.chars().count() >= 200);
    let board_write = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第2章","content":"{}","summary":"补缺角"}}}}"#,
        prose
    );
    // v0.99.12：writer 单章只允许 2 次草稿写入；先写一稿，随后用只读轮
    // 触发「连续 4 空轮提前结束」，验证仍能从黑板取回草稿（原测试用
    // 10 次 board_write 跑满 MaxTurns）。
    let read_only = r#"{"type":"tool","name":"story_info","args":{}}"#;
    let mut lines = vec![board_write];
    lines.extend((0..10).map(|_| read_only.to_string()));
    let llm = MockLlm::scripted(lines.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let reporter = crate::agency::reporter::TaskReporter::new(
        pool.clone(),
        "task-rep-1",
        "story-1",
        "chat:s1",
        crate::agency::models::AgentRole::LeadWriter,
        None,
    );
    let result = coordinator
        .run_role_task_reported(
            "chat:s1",
            "story-1",
            crate::agency::models::AgentRole::LeadWriter,
            "前提",
            "续写第二章",
            &reporter,
            None,
        )
        .await
        .expect("报告版角色任务不应因熔断返回 Err");
    assert!(!result.aborted, "熔断后应从黑板取回草稿并标记成功");
    assert!(result.turns.len() >= 4, "应跑满「连续空轮」上限后提前收束");
    assert!(
        result.output.contains("第2章") && result.output.contains("已从黑板草稿区取回"),
        "salvage 摘要应带草稿 key 与来源，实际: {}",
        result.output
    );
}

// ---- 阶段二（P1）：后端事件信号补齐——活动信号配对验证 ----
// 测试环境 app_handle=None 时 emit 静默，信号经 cfg(test) activity_log
// 记录（coordinator.recorded_activities()），借此断言角色/action/detail
// 配对与先后序。

/// 在信号日志中定位信号下标（缺失时 panic 并打印全量日志）。
fn signal_pos(log: &[String], sig: &str) -> usize {
    log.iter()
        .position(|s| s == sig)
        .unwrap_or_else(|| panic!("缺少活动信号 {}: {:?}", sig, log))
}

/// 断言一对 start/done 信号均存在且 start 先于 done。
fn assert_signal_pair(log: &[String], start: &str, done: &str) {
    let s = signal_pos(log, start);
    let d = signal_pos(log, done);
    assert!(s < d, "信号顺序错误：{} 应先于 {}: {:?}", start, done, log);
}

/// B-1/B-2/B-3/B-4：legacy 创世路径信号配对。
/// concept 返回非 JSON → 回退 legacy：概念 start/done 均为 Producer
/// （B-2 修角色标注 BUG），资产 start/done 配对（B-3 补 start），
/// 首章 start/done 配对（B-4 补 done），装配沿用 assemble_only 配对。
#[tokio::test]
async fn test_legacy_genesis_activity_signals_paired() {
    let pool = create_test_pool().unwrap();
    let chapter = pass_grade_content("第一章正文：风沙中的拾荒者。");
    let write = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"拾荒者登场"}}}}"#,
        chapter
    );
    // 脚本与 test_fastpath_fallback_to_legacy 同构：concept 非 JSON →
    // legacy producer(tool,final) → writer(tool,final) → editor(final)
    let llm = MockLlm::scripted(vec![
        "不是 JSON",
        r#"{"type":"tool","name":"board_write","args":{"zone":"asset","item_type":"world","key":"世界观","content":"双星废土","summary":"双星废土"}}"#,
        r#"{"type":"final","content":"资产就绪"}"#,
        write.as_str(),
        r#"{"type":"final","content":"第一章完成"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"合格\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm).with_model_count(2);
    coordinator
        .run_genesis("rf-sig-legacy", LONG_PREMISE)
        .await
        .unwrap();

    let log = coordinator.recorded_activities();
    assert_signal_pair(&log, "producer|start|概念", "producer|done|概念");
    assert_signal_pair(&log, "producer|start|资产", "producer|done|资产");
    assert_signal_pair(&log, "lead_writer|start|首章", "lead_writer|done|首章");
    assert_signal_pair(&log, "producer|start|装配", "producer|done|装配");
    assert!(
        !log.iter().any(|s| s == "lead_writer|done|概念"),
        "概念完成信号角色应为 Producer（B-2）: {:?}",
        log
    );
}

/// B-5：续写 ensure_assets 角色/历史资产均缺失时 producer 现场补齐，
/// 资产补齐 start/done 信号配对。
#[tokio::test]
async fn test_ensure_assets_backfill_activity_signals() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "资产补齐信号测试".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    // 不预置任何角色/世界观/大纲，也无历史黑板条目 → producer 现场补齐
    let repo = AgencyRepository::new(pool.clone());
    repo.create_run(&AgencyRun::new("r-ea-sig", "前提"))
        .unwrap();
    let llm = MockLlm::scripted(vec![
        // producer 资产补齐 tool_loop：写角色卡 → final
        r#"{"type":"tool","name":"board_write","args":{"zone":"asset","item_type":"character","key":"阿苔","content":"{\"name\":\"阿苔\",\"background\":\"拾荒者\",\"personality\":\"坚韧\",\"goals\":\"找到星环\"}","summary":"拾荒者阿苔"}}"#,
        r#"{"type":"final","content":"资产补齐完成"}"#,
        // ensure_world_building（Producer 单调用）
        "双星文明：资源匮乏的拾荒世界。星环崩塌后残存文明在废墟中争夺资源。",
        // ensure_story_outline（Producer 单调用）
        "核心冲突：阿苔寻找星环秘密。三幕：起因-发展-高潮。",
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    coordinator
        .ensure_assets(&budget, &repo, "r-ea-sig", &story.id, "前提")
        .await
        .unwrap();

    let log = coordinator.recorded_activities();
    assert_signal_pair(&log, "producer|start|资产补齐", "producer|done|资产补齐");
}

/// B-6：续写 handle_gate 装配信号配对（单章路径；批量循环共用同一
/// handle_gate，单点覆盖）。
#[tokio::test]
async fn test_handle_gate_assembly_activity_signals() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "装配信号测试".into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        ).unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        ).unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        ).unwrap();
    }
    let scene_repo = SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("第一章正文。".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

    let chapter2 = pass_grade_content("第二章正文：星舰苏醒。");
    let write2 = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第2章","content":"{}","summary":"星舰苏醒"}}}}"#,
        chapter2
    );
    let llm = MockLlm::scripted(vec![
        // generate_chapter_outline（Producer 单调用）
        "本章核心冲突：阿苔发现星环秘密。转折：盟友背叛。推进：前往禁区探索真相。",
        // writer: 写第 2 章 → final
        write2.as_str(),
        r#"{"type":"final","content":"第二章完成"}"#,
        // editor: pass
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"好\"}"}"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    coordinator
        .run_continue(
            "rc-sig-assembly",
            &story.id,
            PersistMode::NextChapter { chapter_number: 2 },
            "",
            None,
        )
        .await
        .unwrap();

    let log = coordinator.recorded_activities();
    assert_signal_pair(&log, "producer|start|装配", "producer|done|装配");
}

// ---- 阶段三（P2）C-1：续写「熔断不丢稿」流程级验证 ----
// handle_gate 两处 GateOutcome::Failed 分支经 salvage_failed_gate 降级：
// 草稿 ≥600 字符合成降级 EditorVerdict 放行装配落库；<600 保留 Err 丢稿。
// 流程搭建沿用 test_handle_gate_assembly_activity_signals / E3 的预置资产方式。

/// C-1 流程测试的公共故事脚手架：预置角色/世界观/大纲（ensure_assets 不消费
/// mock 队列）+ 第一章正文，返回 (pool, story_id)。
fn setup_c1_continue_story(title: &str) -> (crate::db::DbPool, String) {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: title.into(),
            description: Some("前提".into()),
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c1', ?1, '阿苔', '拾荒者', '坚韧', '找到星环', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        ).unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '双星文明', '[]', '星环崩塌', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        ).unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：寻找星环。三幕：起因-发展-高潮。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        ).unwrap();
    }
    let scene_repo = SceneRepository::new(pool.clone());
    let ch1 = scene_repo.create(&story.id, 1, Some("第一章")).unwrap();
    scene_repo
        .update(
            &ch1.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("第一章正文。".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
    (pool, story.id)
}

/// C-1 流程测试的公共 mock 脚本：outline + writer 写草稿 + editor 完全失败
/// （tool_loop 连续 3 次散文 ParseFailures 熔断 -> salvage 无果 -> 散文回退
/// 仍非裁决 JSON -> GateOutcome::Failed）。
fn editor_total_failure_script(chapter_content: &str) -> Arc<MockLlm> {
    let write = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第2章","content":"{}","summary":"星舰苏醒"}}}}"#,
        chapter_content
    );
    MockLlm::scripted(vec![
        // generate_chapter_outline（Producer 单调用）
        "本章核心冲突：阿苔发现星环秘密。转折：盟友背叛。推进：前往禁区。",
        // writer: 写第 2 章 → final
        write.as_str(),
        r#"{"type":"final","content":"第二章完成"}"#,
        // editor tool_loop: 连续 3 次散文（非 JSON action）-> ParseFailures 熔断
        "这不是JSON工具动作，只是审查意见散文。",
        "依然不是JSON action，本地模型不遵从。",
        "第三次散文，触发连续解析失败熔断。",
        // editor 散文回退：仍非裁决 JSON -> GateOutcome::Failed
        "散文回退也无法给出裁决 JSON，质检完全失败。",
    ])
}

/// C-1：质检完全失败 + 草稿 ≥600 字符 -> salvage_failed_gate 命中，降级
/// EditorVerdict 放行装配落库，run 不失败（熔断不丢稿）。
#[tokio::test]
async fn test_handle_gate_editor_failure_salvages_substantive_draft() {
    let (pool, story_id) = setup_c1_continue_story("C-1 降级放行测试");
    let chapter2 = pass_grade_content("第二章正文：星舰苏醒。");
    assert!(
        chapter2.chars().count() >= 600,
        "前置：草稿须达 substantive 阈值"
    );
    let coordinator =
        AgencyCoordinator::for_test(pool.clone(), editor_total_failure_script(&chapter2));
    let result = coordinator
        .run_continue(
            "rc-c1-salvage",
            &story_id,
            PersistMode::NextChapter { chapter_number: 2 },
            "",
            None,
        )
        .await
        .expect("editor 完全失败但草稿 substantive，应降级放行而非丢稿");
    assert_eq!(result.chapter_number, 2);
    let scene = SceneRepository::new(pool.clone())
        .get_by_id(&result.scene_id)
        .unwrap()
        .unwrap();
    assert!(
        scene
            .content
            .as_deref()
            .unwrap_or("")
            .contains("第二章正文"),
        "降级放行后第二章草稿应装配落库"
    );
    let run = AgencyRepository::new(pool.clone())
        .get_run("rc-c1-salvage")
        .unwrap()
        .unwrap();
    assert_eq!(run.status, "completed", "降级放行后 run 应完成");
}

/// C-1：质检完全失败 + 草稿 <600 字符 -> salvage_failed_gate 未命中，保留
/// Err 丢稿（真垃圾稿照丢）。
#[tokio::test]
async fn test_handle_gate_editor_failure_drops_short_draft() {
    let (pool, story_id) = setup_c1_continue_story("C-1 短稿丢稿测试");
    let short = "第二章正文：只有短短一句，远不足六百字符阈值。";
    assert!(short.chars().count() < 600, "前置：草稿须低于 salvage 阈值");
    let coordinator = AgencyCoordinator::for_test(pool.clone(), editor_total_failure_script(short));
    let err = coordinator
        .run_continue_batch("rc-c1-drop", &story_id, 2, 1)
        .await
        .expect_err("editor 完全失败且草稿过短，应丢稿报错");
    assert!(
        err.to_string().contains("质量门未通过"),
        "错误应为质量门未通过: {}",
        err
    );
    let conn = pool.get().unwrap();
    let cnt: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM chapters WHERE story_id = ?1 AND chapter_number = 2",
            rusqlite::params![story_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(cnt, 0, "短稿丢稿后不应有第二章落库");
}

#[test]
fn continue_short_retry_user_keeps_beat_card_not_genesis_premise() {
    let user = "【本章节拍任务】\n阵容：阿岩\n【续写硬锚点";
    let retry = continue_short_retry_user(user);
    assert!(retry.contains("【本章节拍任务】"));
    assert!(retry.contains("只输出小说正文"));
    assert!(!retry.contains("故事前提："));
}

#[test]
fn writer_retry_has_time_requires_ninety_seconds() {
    assert!(writer_retry_has_time(None));
    assert!(writer_retry_has_time(Some(90)));
    assert!(writer_retry_has_time(Some(600)));
    assert!(!writer_retry_has_time(Some(89)));
    assert!(!writer_retry_has_time(Some(40)));
    assert!(!writer_retry_has_time(Some(0)));
}

#[test]
fn need_character_relationships_when_two_chars_and_empty_table() {
    assert!(AgencyCoordinator::need_character_relationships(2, 0));
    assert!(AgencyCoordinator::need_character_relationships(5, 0));
    assert!(!AgencyCoordinator::need_character_relationships(1, 0));
    assert!(!AgencyCoordinator::need_character_relationships(2, 1));
    assert!(!AgencyCoordinator::need_character_relationships(0, 0));
}

#[tokio::test]
async fn ensure_assets_upserts_missing_relationships_for_two_characters() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "关系补齐".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c-a', ?1, '甲', '', '', '', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c-b', ?1, '乙', '', '', '', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO world_buildings (id, story_id, concept, rules, history, cultures, source, is_auto_generated, created_at, updated_at)
             VALUES ('w1', ?1, '世设', '[]', '', '[]', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO story_outlines (id, story_id, content, structure_json, act_count, total_scenes_estimate, created_at, updated_at)
             VALUES ('o1', ?1, '核心冲突：甲乙对峙。', NULL, 3, NULL, '2026-01-01', '2026-01-01')",
            rusqlite::params![story.id],
        )
        .unwrap();
    }
    let llm = MockLlm::scripted(vec![
        r#"[{"source":"甲","target":"乙","relationship_type":"宿敌","emotional_bond":"恨","emotional_intensity":0.9,"reverse_emotional_bond":"惧","reverse_emotional_intensity":0.7,"description":"面和心不和"}]"#,
    ]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), llm);
    let repo = AgencyRepository::new(pool.clone());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    coordinator
        .ensure_assets(&budget, &repo, "r-rel", &story.id, "续写")
        .await
        .unwrap();
    let rels = crate::db::repositories::CharacterRelationshipRepository::new(pool.clone())
        .get_by_story(&story.id)
        .unwrap();
    assert_eq!(rels.len(), 1, "须写入一条角色关系");
    assert_eq!(rels[0].relationship_type, "宿敌");
    assert_eq!(rels[0].emotional_bond.as_deref(), Some("恨"));
}

#[test]
fn eight_beat_append_quality_contract() {
    use crate::{
        agency::{beat_card::compile_beat_card, persist::persist_append_with_card},
        db::repositories::{
            CharacterRelationshipRepository, CharacterRepository, CreateCharacterRequest,
            CreateStoryRequest, StoryOutlineRepository, StoryRepository,
        },
    };

    let pool = create_test_pool().unwrap();
    let story = StoryRepository::new(pool.clone())
        .create(CreateStoryRequest {
            title: "八拍契约".into(),
            description: None,
            genre: Some("玄幻".into()),
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    let sid = story.id.clone();
    let char_repo = CharacterRepository::new(pool.clone());
    let a = char_repo
        .create(CreateCharacterRequest {
            story_id: sid.clone(),
            name: "阿岩".into(),
            background: None,
            personality: None,
            goals: None,
            appearance: None,
            gender: None,
            age: None,
            source: None,
            is_auto_generated: None,
            emotional_core: None,
            emotional_trigger: None,
            emotional_wound: None,
            emotional_need: None,
        })
        .unwrap();
    char_repo
        .create(CreateCharacterRequest {
            story_id: sid.clone(),
            name: "林雪".into(),
            background: None,
            personality: None,
            goals: None,
            appearance: None,
            gender: None,
            age: None,
            source: None,
            is_auto_generated: None,
            emotional_core: None,
            emotional_trigger: None,
            emotional_wound: None,
            emotional_need: None,
        })
        .unwrap();
    let b = char_repo
        .create(CreateCharacterRequest {
            story_id: sid.clone(),
            name: "顾长夜".into(),
            background: None,
            personality: None,
            goals: None,
            appearance: None,
            gender: None,
            age: None,
            source: None,
            is_auto_generated: None,
            emotional_core: None,
            emotional_trigger: None,
            emotional_wound: None,
            emotional_need: None,
        })
        .unwrap();
    CharacterRelationshipRepository::new(pool.clone())
        .create(
            &sid,
            &a.id,
            &b.id,
            "仇敌",
            None,
            None,
            Some("恨"),
            Some(0.9),
            Some("戒备"),
            Some(0.6),
        )
        .unwrap();
    StoryOutlineRepository::new(pool.clone())
        .create(&sid, "开篇灵堂托梦。钟楼破阵。龙脉重封。", None, 3, None)
        .unwrap();
    let scene_repo = SceneRepository::new(pool.clone());
    let mut conn = pool.get().unwrap();
    let tx = conn.transaction().unwrap();
    let scene = scene_repo
        .create_in_tx(&tx, &sid, 1, Some("第一章"))
        .unwrap();
    scene_repo
        .update_in_tx(
            &tx,
            &scene.id,
            &crate::db::repositories::SceneUpdate {
                content: Some("阿岩站在雨巷。".into()),
                setting_location: Some("雨巷".into()),
                characters_present: Some(vec!["阿岩".into(), "顾长夜".into()]),
                ..Default::default()
            },
        )
        .unwrap();
    let loc_catalog = scene_repo
        .create_in_tx(&tx, &sid, 2, Some("地点目录"))
        .unwrap();
    scene_repo
        .update_in_tx(
            &tx,
            &loc_catalog.id,
            &crate::db::repositories::SceneUpdate {
                setting_location: Some("钟楼".into()),
                ..Default::default()
            },
        )
        .unwrap();
    tx.commit().unwrap();
    let scene_id = scene.id;
    drop(conn);

    let pad = "续写增量正文。".repeat(30);
    let increments = [
        format!("阿岩独自在雨巷喝茶。{pad}"),
        format!("阿岩仍在雨巷里闲话。{pad}"),
        format!("阿岩对峙顾长夜，冲突加压，代价已经写在刀上。{pad}"),
        format!("阿岩问顾长夜一句，顾长夜没有答。{pad}"),
        format!("阿岩把话压回去，顾长夜看向巷口。{pad}"),
        format!("他们离开雨巷，潜入钟楼底层。阿岩握刀，顾长夜跟入。{pad}"),
        format!("林雪入场质问阿岩，顾长夜退到钟楼阴影里。{pad}"),
        format!("林雪逼视阿岩，阿岩没有退。{pad}"),
    ];
    let mut content = "阿岩站在雨巷。".to_string();
    for (i, inc) in increments.iter().enumerate() {
        let card = compile_beat_card(&pool, &sid, &content).unwrap();
        if i == 2 {
            let text = card.expansion_quota_text.clone().unwrap_or_default();
            let full = card.render_full();
            assert!(
                text.contains("冲突") || full.contains("本拍扩张任务"),
                "beat 3 must carry conflict quota full={full}"
            );
            assert!(!full.contains("ConflictEscalation"));
        }
        persist_append_with_card(&pool, &scene_id, &content, inc, &card).unwrap();
        content.push_str(inc);
    }
    let scenes = scene_repo.get_by_story(&sid).unwrap();
    assert_eq!(
        scenes.iter().filter(|s| s.sequence_number == 1).count(),
        1,
        "Append 不得新开章"
    );
    let ch1 = scenes.iter().find(|s| s.sequence_number == 1).unwrap();
    assert!(ch1.characters_present.iter().any(|n| n == "阿岩"));
    assert!(ch1.characters_present.iter().any(|n| n == "林雪"));
    assert!(!ch1.characters_present.iter().any(|n| n == "路人甲"));
    assert_eq!(ch1.setting_location.as_deref(), Some("钟楼"));
    let last = compile_beat_card(&pool, &sid, &content).unwrap();
    assert!(
        !last.next_outline_node.starts_with("开篇灵堂"),
        "rewound: {}",
        last.next_outline_node
    );
    let prompt = crate::agency::beat_card::render_writer_user_prompt(
        "【红线】",
        &last,
        "续写",
        &content,
        None,
        None,
    );
    assert!(!prompt.contains("最高优先级"));
}

#[test]
fn writing_strategy_override_reaches_continue_context() {
    let pool = create_test_pool().unwrap();
    let story = crate::db::repositories::StoryRepository::new(pool.clone())
        .create(crate::db::dto::CreateStoryRequest {
            title: "策略故事".into(),
            description: None,
            genre: None,
            style_dna_id: None,
            genre_profile_id: None,
            methodology_id: None,
            reference_book_id: None,
        })
        .unwrap();
    let custom = crate::config::settings::WritingStrategy {
        conflict_level: 90,
        ..Default::default()
    };
    let parts =
        load_continue_context_parts(&pool, &story.id, Some(custom)).expect("context 应可用");
    let rendered = parts
        .bundle
        .writing_strategy_constraints
        .expect("自定义策略应生成约束块");
    assert!(
        rendered.contains("极高"),
        "约束块应携带用户冲突强度设置: {rendered}"
    );
    // None 回退内置默认（不含自定义高冲突值）
    let default_parts =
        load_continue_context_parts(&pool, &story.id, None).expect("默认 continue context 应可用");
    let default_rendered = default_parts
        .bundle
        .writing_strategy_constraints
        .expect("默认策略约束块应存在");
    assert_ne!(rendered, default_rendered, "自定义策略必须改变约束块");
}

/// v0.99.1：writer/planner 的资产块必须同时包含：
/// 1) 《前情提要》全量（逐章事实/线索/白名单）；
/// 2) 前 10 章逐章梗概（不是最近 3 章正文尾）；
/// 3) 本批已续写账本（第 11 章）。
#[test]
fn render_parts_injects_full_backstory_and_all_prior_chapter_summaries() {
    use crate::agency::story_brief::{
        BriefChapter, BriefTerm, BriefThread, StoryBrief, StoryBriefRepository,
    };

    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    {
        let conn = pool.get().unwrap();
        for n in 1..=10 {
            conn.execute(
                "INSERT INTO scenes (id, story_id, sequence_number, title, content, outline_content, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, '2026-01-01', '2026-01-01')",
                rusqlite::params![
                    format!("s{n}"),
                    story_id,
                    n,
                    format!("第{n}章"),
                    format!("正文{n}"),
                    format!("本章梗概：第{n}章已发生事实"),
                ],
            )
            .unwrap();
        }
        let brief = StoryBrief {
            start_chapter: 134,
            end_chapter: 134,
            context_chapters: 1,
            protagonist: "周成".into(),
            narration_pov: Default::default(),
            arc_summary: "前文总脉络".into(),
            chapters: vec![BriefChapter {
                chapter: 134,
                summary: "第134章逐章事实".into(),
                ..Default::default()
            }],
            threads: vec![BriefThread {
                id: "t-main".into(),
                description: "主线未结事件".into(),
                status: "open".into(),
                next_expected: "承接结尾".into(),
            }],
            cast_states: vec![],
            canon_terms: vec![BriefTerm {
                term: "福摩萨夜总会".into(),
                kind: "地点".into(),
                note: "道场线索".into(),
            }],
            source: "test".into(),
            updated_at: String::new(),
        };
        StoryBriefRepository::new(pool.clone())
            .upsert(&story_id, &brief)
            .unwrap();
    }
    let parts = load_continue_context_parts(&pool, &story_id, None).expect("parts 应可用");
    let ledger = vec!["第11章：刚写完的一章｜章末：追到巷口。".to_string()];
    let out = render_parts(
        &parts,
        &[],
        "",
        "推进到下一节点",
        None,
        None,
        &[],
        &[],
        &ledger,
        false,
    );
    assert!(out.contains("【前情提要"), "缺前情提要: {out}");
    assert!(out.contains("第134章逐章事实"));
    assert!(out.contains("福摩萨夜总会"));
    for n in 1..=10 {
        assert!(
            out.contains(&format!("第{n}章：第{n}章已发生事实")),
            "缺第 {n} 章进度: {out}"
        );
    }
    assert!(out.contains("【本批已续写账本"), "缺批次账本: {out}");
    assert!(out.contains("第11章"));
}

/// v0.99.1：章纲规划必须看到《前情提要》与上一章结尾现场，而不是只靠
/// directive 前 3200 字（旧训练指令里 1400 字承接锚点常被截掉）。
#[tokio::test]
async fn planner_prompt_includes_story_brief_and_prior_tail() {
    use crate::agency::story_brief::{BriefChapter, BriefThread, StoryBrief};

    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let outline_text = format!(
        "【本章大纲】{}",
        "主角去渡口找线索，听船夫提起旧事。".repeat(10)
    );
    let mock = MockLlm::scripted(vec![outline_text.as_str()]);
    let coordinator = AgencyCoordinator::for_test(pool.clone(), mock.clone());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let brief = StoryBrief {
        start_chapter: 134,
        end_chapter: 134,
        context_chapters: 1,
        protagonist: "周成".into(),
        narration_pov: Default::default(),
        arc_summary: "前文总脉络".into(),
        chapters: vec![BriefChapter {
            chapter: 134,
            summary: "第134章已发生事实".into(),
            ..Default::default()
        }],
        threads: vec![BriefThread {
            id: "t-main".into(),
            description: "主线未结事件".into(),
            status: "open".into(),
            next_expected: "承接结尾".into(),
        }],
        cast_states: vec![],
        canon_terms: vec![],
        source: "test".into(),
        updated_at: String::new(),
    };
    let out = coordinator
        .generate_chapter_outline(
            "r-brief",
            &story_id,
            "续写第30章",
            &budget,
            30,
            "【故事大纲】",
            "",
            None,
            "上一章最后一句：我按住药车。",
            Some(&brief),
            &[],
            "",
        )
        .await;
    assert!(!out.is_empty(), "章纲应正常产出");
    let prompt = mock.calls.lock().unwrap()[0].clone();
    assert!(
        prompt.contains("【前情提要"),
        "planner 缺前情提要: {prompt}"
    );
    assert!(prompt.contains("第134章已发生事实"));
    assert!(
        prompt.contains("上一章最后一句：我按住药车。"),
        "planner 缺上一章结尾锚点: {prompt}"
    );
}

#[test]
fn revision_candidate_requires_changed_prose_not_tool_json() {
    // v0.99.12：真机 7/10 章「编审判修订但修订未完成」。修订候选必须与
    // 首稿不同、达到最短篇幅，且不能是 board_write 的工具参数回显。
    let base = "我按住药车，追问小护士。";
    assert!(!revision_candidate_usable(base, base));
    assert!(!revision_candidate_usable("太短了", base));
    let long_same = format!("{base}{}", "重复原稿。".repeat(200));
    assert!(revision_candidate_usable(&long_same, base));
    let json = format!(
        "{{\"action\":\"board_write\",\"content\":\"{}\"}}",
        "正文".repeat(400)
    );
    assert!(!revision_candidate_usable(&json, base));
}

#[test]
fn direct_revision_task_includes_full_draft_and_issues() {
    // 旧兜底只给 item_id/version，直出模式看不到正文必然失败；这里锁住
    // 「完整正文 + 逐条问题 + 禁止工具调用」三件套。
    let draft = format!("第11章开头。{}", "走廊尽头有人按住药车。".repeat(60));
    let issues = vec![
        "主角被称作张先生".to_string(),
        "跳过审问护士节点".to_string(),
    ];
    let task = build_direct_revision_task(&draft, &issues, None, None);
    assert!(task.contains("待修订正文"), "{task}");
    assert!(task.contains("走廊尽头有人按住药车"), "缺完整正文: {task}");
    assert!(task.contains("主角被称作张先生"), "{task}");
    assert!(task.contains("跳过审问护士节点"), "{task}");
    assert!(task.contains("不要工具调用"), "{task}");
    assert!(task.contains("直接输出完整修订后的正文全文"), "{task}");
}

#[test]
fn revision_reverts_only_when_first_pass_turns_revise() {
    // v0.99.12：真机第 11 章首稿 r1 pass/0.7269，直出修订后 r2 revise/
    // 0.6269；只应在 pass→revise 时回退首稿。pass→pass、revise→revise
    // 仍采用修订稿。
    let verdict = |kind: &str| crate::agency::coordinator::EditorVerdict {
        verdict: kind.to_string(),
        blocking_issues: vec![],
        suggestions: vec![],
        comments: String::new(),
        score: None,
        dimension_scores: None,
    };
    assert!(revision_worsened_verdict(
        &verdict("pass"),
        &verdict("revise")
    ));
    assert!(!revision_worsened_verdict(
        &verdict("pass"),
        &verdict("pass")
    ));
    assert!(!revision_worsened_verdict(
        &verdict("revise"),
        &verdict("revise")
    ));
    assert!(!revision_worsened_verdict(
        &verdict("revise"),
        &verdict("pass")
    ));
}

/// v0.99.23：生产续写复用训练能力——故事计划主线、原文语体样本、前情提要
/// 与写作红线必须进入 writer prompt，而不是只在训练沙盒生效。
#[tokio::test]
async fn test_production_capabilities_inject_plan_mainline_style_and_brief() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let scene_repo = SceneRepository::new(pool.clone());
    let scene = scene_repo.create(&story_id, 1, Some("第1章")).unwrap();
    scene_repo
        .update(
            &scene.id,
            &crate::db::repositories::SceneUpdate {
                content: Some(
                    "<p>第1章 星环废墟</p><p>阿苔蹲在星环废墟门口，叼着半根烟：“咋整？甭跟老子扯那些没用的。”</p><p>她看着远处的禁区，心里琢磨着这趟买卖到底值不值当，嘴上还得跟老曹扯两句闲篇。风从废墟缝里灌进来，墙根下的影子一点一点挪到脚边。</p>"
                        .into(),
                ),
                characters_present: Some(vec!["阿苔".into()]),
                setting_location: Some("星环废墟".into()),
                ..Default::default()
            },
        )
        .unwrap();
    // v0.99.24：训练报告沉淀规则必须进入生产 writer prompt。
    crate::agency::training_rules::TrainingRuleRepository::new(pool.clone())
        .upsert(&crate::agency::training_rules::TrainingRule {
            rule_key: "hooks.ending".into(),
            dimension: "hooks".into(),
            probe_kind: "hook_ending".into(),
            rule_text: "章末只留一个具体强钩，禁止预告腔与多源堆叠。".into(),
            source_report_id: "test-report".into(),
            score: Some(4.0),
            promotion_count: 1,
            active: true,
        })
        .unwrap();
    let mock = RoutingMock::new(0);
    mock.push(
        "writer",
        vec![
            r#"{"type":"tool","name":"board_write","args":{"zone":"draft","item_type":"chapter","key":"第5章","content":"第5章正文：阿苔走向禁区入口。","summary":"第5章"}}"#,
            r#"{"type":"final","content":"完成"}"#,
        ],
    );
    let coordinator =
        AgencyCoordinator::for_test(pool.clone(), mock.clone()).with_production_capabilities(true);
    let mut run = AgencyRun::new("rw-prod", "续写");
    run.story_id = Some(story_id.clone());
    AgencyRepository::new(pool.clone())
        .create_run(&run)
        .unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let registry = Arc::new(ToolRegistry::agency_default());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    coordinator
        .write_chapter(
            &budget,
            &board,
            &registry,
            "rw-prod",
            &story_id,
            "续写",
            5,
            None,
            None,
            &[],
            "",
        )
        .await
        .expect("生产复用路径应正常产稿");
    let prompts = mock.writer_prompts.lock().unwrap();
    assert!(
        prompts.iter().any(
            |p| p.contains("【本章故事主线任务（最高优先级；必须落地）】")
                && p.contains("前往禁区")
        ),
        "writer prompt 必须包含故事计划主线: {:?}",
        prompts
    );
    assert!(
        prompts.iter().any(|p| p.contains("故事基调与设定红线")),
        "writer prompt 必须复用训练写作红线"
    );
    assert!(
        prompts.iter().any(|p| p.contains("原文语体样本与基线")),
        "writer prompt 必须复用前文语体样本"
    );
    assert!(
        prompts.iter().any(|p| p.contains("前情提要")),
        "writer prompt 必须复用前情提要"
    );
    assert!(
        prompts
            .iter()
            .any(|p| p.contains("训练报告沉淀通用规则") && p.contains("章末只留一个具体强钩")),
        "writer prompt 必须注入训练报告沉淀规则: {:?}",
        prompts
    );
}

/// v0.99.23：生产 gate 复用训练主线硬核对。故事大纲下一节点要求邵卫江，
/// 正文未出现时即使 editor 判 pass 也必须 RevisionRequired。
#[tokio::test]
async fn test_production_gate_hard_blocks_missing_plan_mainline() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    {
        let conn = pool.get().unwrap();
        conn.execute(
            "UPDATE story_outlines SET content = ?1 WHERE story_id = ?2",
            rusqlite::params![
                "【核心冲突】阿苔寻找星环秘密\n【下一节点】前往禁区入口找邵卫江对质",
                story_id
            ],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, background, personality, goals, source, is_auto_generated, created_at, updated_at)
             VALUES ('c2', ?1, '邵卫江', '禁区管事', '强硬', '守住禁区', 'agency', 1, '2026-01-01', '2026-01-01')",
            rusqlite::params![story_id],
        )
        .unwrap();
    }
    crate::db::StoryContractRepository::new(pool.clone())
        .create(
            &story_id,
            "CHAPTER",
            r#"{"schema_version":"story-system/v1","contract_type":"CHAPTER","generator_version":"test","chapter_number":5,"chapter_directive":{"goal":"阿苔前往禁区入口找邵卫江对质","must_cover_nodes":["邵卫江"],"forbidden_zones":[],"time_anchor":null,"chapter_span":null}}"#,
        )
        .unwrap();
    let repo = AgencyRepository::new(pool.clone());
    repo.create_run(&AgencyRun::new("rg-prod-plan", "续写"))
        .unwrap();
    let board = crate::agency::board::BlackboardService::new(pool.clone());
    let draft = board
        .write(
            "rg-prod-plan",
            &story_id,
            AgentRole::LeadWriter,
            BoardZone::Draft,
            "chapter",
            "第5章",
            &pass_grade_content("第五章正文：阿苔站在禁区外，风把沙吹进领口。"),
            "第五章草稿",
        )
        .unwrap();
    let llm: Arc<dyn LoopLlm> = MockLlm::scripted(vec![
        "这不是JSON工具动作，只是审查意见散文。",
        "依然不是JSON action，本地模型不遵从。",
        "第三次散文，触发连续解析失败熔断。",
        r#"{"verdict":"pass","score":4.5,"blocking_issues":[],"suggestions":[],"comments":"合格"}"#,
    ]);
    let coordinator =
        AgencyCoordinator::for_test(pool.clone(), llm).with_production_capabilities(true);
    let registry = Arc::new(ToolRegistry::agency_default());
    let budget = Arc::new(AgencyBudget::new(DEFAULT_RUN_TOKEN_BUDGET));
    let outcome = coordinator
        .evaluate_gate(
            &budget,
            &board,
            &registry,
            "rg-prod-plan",
            &story_id,
            "续写",
            &draft,
            1,
            None,
            None,
        )
        .await
        .unwrap();
    match outcome {
        GateOutcome::RevisionRequired { issues, .. } => assert!(
            issues
                .iter()
                .any(|i| i.contains("未落地本章故事主线任务") || i.contains("邵卫江")),
            "缺失主线必须进入修订 issues: {issues:?}"
        ),
        other => panic!("生产主线缺失应强制修订，实际: {:?}", other),
    }
}

/// v0.99.23：批量生产主线只让本批首章使用故事大纲「下一节点」，后续章
/// 不得逐章重复同一节点（否则批量续写会原地踏步）。
#[tokio::test]
async fn test_production_batch_mainline_applies_next_node_only_to_first_chapter() {
    let pool = create_test_pool().unwrap();
    let story_id = seed_story_with_assets(&pool);
    let mock = RoutingMock::new(0);
    let write1 = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第1章","content":"{}","summary":"一"}}}}"#,
        pass_grade_content("第一章正文：阿苔走向禁区入口。")
    );
    let write2 = format!(
        r#"{{"type":"tool","name":"board_write","args":{{"zone":"draft","item_type":"chapter","key":"第2章","content":"{}","summary":"二"}}}}"#,
        pass_grade_content("第二章正文：阿苔在禁区外扎营。")
    );
    mock.push(
        "writer",
        vec![
            write1.as_str(),
            r#"{"type":"final","content":"第一章完成"}"#,
            write2.as_str(),
            r#"{"type":"final","content":"第二章完成"}"#,
        ],
    );
    mock.push("editor", vec![
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"好1\"}"}"#,
        r#"{"type":"final","content":"{\"verdict\":\"pass\",\"score\":4.5,\"blocking_issues\":[],\"suggestions\":[],\"comments\":\"好2\"}"}"#,
    ]);
    let coordinator =
        AgencyCoordinator::for_test(pool.clone(), mock.clone()).with_production_capabilities(true);
    coordinator
        .run_continue_batch("rb-prod-plan", &story_id, 1, 2)
        .await
        .unwrap();
    let prompts = mock.writer_prompts.lock().unwrap();
    let chapter1_prompts: Vec<&String> = prompts.iter().filter(|p| p.contains("第1章")).collect();
    let chapter2_prompts: Vec<&String> = prompts.iter().filter(|p| p.contains("第2章")).collect();
    assert!(
        chapter1_prompts
            .iter()
            .any(|p| p.contains("【本章故事主线任务（最高优先级；必须落地）】")),
        "首章必须收到故事计划主线: {:?}",
        chapter1_prompts
    );
    assert!(
        chapter2_prompts.iter().any(|p| p.contains("前往禁区")),
        "故事大纲仍可作为资产出现: {:?}",
        chapter2_prompts
    );
    assert!(
        !chapter2_prompts
            .iter()
            .any(|p| p.contains("【本章故事主线任务（最高优先级；必须落地）】")),
        "后续章不得重复套用同一个下一节点: {:?}",
        chapter2_prompts
    );
}

/// v0.99.23：创世路径也复用训练写作红线/主线/语体能力（不是只有批量续写）。
#[tokio::test]
async fn test_genesis_reuses_production_capability_context() {
    let pool = create_test_pool().unwrap();
    let mock = pass_script();
    let coordinator =
        AgencyCoordinator::for_test(pool.clone(), mock.clone()).with_production_capabilities(true);
    coordinator
        .run_genesis("rf-prod-reuse", LONG_PREMISE)
        .await
        .unwrap();
    let calls = mock.calls.lock().unwrap();
    assert!(
        calls.iter().any(|c| c.contains("故事基调与设定红线")),
        "创世 writer prompt 必须复用训练写作红线: {:?}",
        calls
    );
    assert!(
        calls
            .iter()
            .any(|c| c.contains("StyleDNA 语体基线") || c.contains("原文语体样本与基线")),
        "创世 writer prompt 必须复用风格基线能力"
    );
}
