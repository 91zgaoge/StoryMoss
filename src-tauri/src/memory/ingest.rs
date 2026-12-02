#![allow(dead_code)]
//! 两步思维链Ingest流程
//!
//! 基于llm_wiki方法论：
//! Step 1: 分析 - 使用LLM深入分析内容
//! Step 2: 生成 - 基于分析结果生成结构化知识

use std::{
    collections::HashMap,
    str::FromStr,
    sync::Mutex,
    time::{Duration, Instant},
};

use chrono::Local;
use once_cell::sync::Lazy;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json;
use tauri::Emitter;
use tokio_util::sync::CancellationToken;

use crate::{
    db::{
        models::{Entity, EntityType, Relation, RelationType},
        DbPool,
    },
    embeddings::{embed_entity, EntityEmbeddingRequest},
    llm::LlmService,
    narrative::event::{EventType, NarrativeEvent},
    router::TaskType,
};

/// Ingest作业记录
#[derive(Debug, Clone, Serialize)]
pub struct IngestJob {
    pub id: String,
    pub story_id: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
}

/// Ingest管道
/// Ingest 只需「按任务/提示词要一段生成文本」这一件事——抽成窄接口：
/// 生产传真实 `LlmService`（含任意 Tauri 运行时），测试可注入计数桩，
/// 不必构造 `LlmService<Wry>`（v0.73.0：
/// 让「同内容不再重复走链」可端到端回归）。
#[async_trait::async_trait]
pub trait IngestLlm: Send + Sync + 'static {
    async fn ingest_generate(
        &self,
        task: TaskType,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
    ) -> Result<crate::llm::adapter::GenerateResponse, crate::error::AppError>;
}

#[async_trait::async_trait]
impl<R: tauri::Runtime> IngestLlm for LlmService<R> {
    async fn ingest_generate(
        &self,
        task: TaskType,
        prompt: String,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        context_label: Option<&str>,
    ) -> Result<crate::llm::adapter::GenerateResponse, crate::error::AppError> {
        self.generate_for_task(task, prompt, max_tokens, temperature, context_label)
            .await
    }
}

pub struct IngestPipeline {
    llm_service: std::sync::Arc<dyn IngestLlm>,
    pool: Option<DbPool>,
    app_handle: Option<tauri::AppHandle>,
}

/// 待Ingest的内容
#[derive(Debug, Clone)]
pub struct IngestContent {
    pub text: String,
    pub source: String,
    pub story_id: String,
    pub scene_id: Option<String>,
}

/// Step 1: 内容分析结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentAnalysis {
    /// 识别出的实体
    #[serde(default)]
    pub entities: Vec<AnalyzedEntity>,
    /// 实体间的关系
    #[serde(default)]
    pub relationships: Vec<AnalyzedRelation>,
    /// 关键事件
    #[serde(default)]
    pub events: Vec<AnalyzedEvent>,
    /// 情感分析
    ///
    /// v0.99.31: 本结构唯一没有 `serde(default)` 的字段。真机 12-02（190 章
    /// 导入书）模型漏了 `sentiment` 一项，整份 17k 字符分析被判「JSON 解析
    /// 失败」，Step1 连跑两次 ~100s 的调用重新生成。其余字段都能缺省，情感
    /// 分析缺失时用中性默认即可，不该让整段知识抽取作废。
    #[serde(default)]
    pub sentiment: SentimentAnalysis,
    /// 伏笔和照应
    #[serde(default)]
    pub foreshadowing: Vec<Foreshadowing>,
    /// 主题标签
    #[serde(default)]
    pub themes: Vec<String>,
    /// 世界观增量（仅当本段内容揭示了新的世界观设定时输出）
    #[serde(default)]
    pub world_building: Option<WbDelta>,
    /// 本场景大纲（从正文中还原的场景级纲要）
    #[serde(default)]
    pub scene_outline: Option<SceneOutlineDelta>,
    /// 故事大纲增量（核心冲突/转折点）
    #[serde(default)]
    pub story_delta: Option<StoryDelta>,
    /// 信息流：本段内容中谁获知了什么（知识边界 P0-T2）
    #[serde(default)]
    pub knowledge_updates: Vec<crate::memory::continuity::KnowledgeUpdate>,
    /// 时间线事件：世界真相 / 读者认知 / 揭示状态（P0-T2）
    #[serde(default)]
    pub timeline_events: Vec<crate::memory::continuity::TimelineEventDelta>,
    /// 关键资源归属增量（P0-T3，只登记跨章影响行动边界的物品）
    #[serde(default)]
    pub item_holdings: Vec<crate::memory::continuity::ItemHoldingDelta>,
}

/// 世界观增量
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WbDelta {
    #[serde(default)]
    pub concept: String,
    #[serde(default)]
    pub rules: Vec<WbRuleDelta>,
    #[serde(default)]
    pub history: String,
    #[serde(default)]
    pub cultures: Vec<WbCultureDelta>,
}

/// 世界规则增量
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WbRuleDelta {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub rule_type: String,
    #[serde(default = "default_importance", deserialize_with = "de_int_or_float")]
    pub importance: i32,
}

/// 文化设定增量
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WbCultureDelta {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub customs: Vec<String>,
    #[serde(default)]
    pub values: Vec<String>,
}

/// 场景大纲增量
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SceneOutlineDelta {
    #[serde(default)]
    pub dramatic_goal: String,
    #[serde(default)]
    pub key_events: Vec<String>,
    #[serde(default)]
    pub conflict_type: String,
    #[serde(default)]
    pub setting_location: String,
    #[serde(default)]
    pub setting_time: String,
    #[serde(default)]
    pub atmosphere: String,
    #[serde(default)]
    pub characters_present: Vec<String>,
    #[serde(default)]
    pub emotional_tone: String,
}

/// 故事大纲增量
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StoryDelta {
    #[serde(default)]
    pub core_conflict: String,
    #[serde(default)]
    pub turning_points: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzedEntity {
    pub name: String,
    #[serde(default = "default_entity_type")]
    pub entity_type: String,
    /// 同一人物的其他称呼（姓+称号「苏世子」、称号+名「景亲王曹元寿」、字、号、
    /// 官职、小名）。 中文小说「称人不说名」，这些称呼必须并入同一实体；
    /// 漏掉就会长出幻影人物。
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub mentions: Vec<serde_json::Value>,
    #[serde(default)]
    pub attributes: serde_json::Value,
    /// 角色定位（主角/配角/反派等，仅 Character）
    #[serde(default)]
    pub role_type: String,
    /// 性格画像（仅 Character）
    #[serde(default)]
    pub personality: String,
    /// 出身/经历（仅 Character）
    #[serde(default)]
    pub background: String,
    /// 目标动机（仅 Character）
    #[serde(default)]
    pub goals: String,
    /// 恐惧/弱点（仅 Character）
    #[serde(default)]
    pub fears: String,
    /// 外貌特征（仅 Character）
    #[serde(default)]
    pub appearance: String,
    /// 性别（仅 Character）
    #[serde(default)]
    pub gender: String,
    /// 年龄（仅 Character）
    #[serde(default, deserialize_with = "de_opt_int_or_float")]
    pub age: Option<i32>,
    /// 情感内核：主导情感倾向（仅 Character）
    #[serde(default)]
    pub emotional_core: String,
    /// 情感触发：什么引发强烈反应（仅 Character）
    #[serde(default)]
    pub emotional_trigger: String,
    /// 情感创伤：驱动行为的过往创伤（仅 Character）
    #[serde(default)]
    pub emotional_wound: String,
    /// 情感需求：内心真正渴望（仅 Character）
    #[serde(default)]
    pub emotional_need: String,
    /// 该实体在本段内容中的重要性（0.0-1.0）
    #[serde(default = "default_strength")]
    pub importance_score: f32,
}

fn default_entity_type() -> String {
    "Unknown".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzedRelation {
    pub source: String,
    pub target: String,
    pub relation_type: String,
    #[serde(default)]
    pub evidence: String,
    #[serde(default = "default_strength")]
    pub strength: f32,
    /// 关系描述
    #[serde(default)]
    pub description: String,
    /// 关系动态/当前状态
    #[serde(default)]
    pub dynamic: String,
    /// source 对 target 的情感纽带
    #[serde(default)]
    pub emotional_bond: String,
    /// source 对 target 的情感强度（0.0-1.0）
    #[serde(default = "default_strength")]
    pub emotional_intensity: f32,
    /// target 对 source 的情感纽带
    #[serde(default)]
    pub reverse_emotional_bond: String,
    /// target 对 source 的情感强度（0.0-1.0）
    #[serde(default = "default_strength")]
    pub reverse_emotional_intensity: f32,
}

fn default_strength() -> f32 {
    0.5
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzedEvent {
    pub description: String,
    #[serde(default)]
    pub participants: Vec<String>,
    #[serde(default = "default_importance", deserialize_with = "de_int_or_float")]
    pub importance: i32,
    #[serde(default)]
    pub trigger: String,
    #[serde(default)]
    pub consequence: String,
}

fn default_importance() -> i32 {
    5
}

/// LLM 常把 importance/age 这类整数字段写成 `8.0`、`"8"` 或 `""`；serde
/// 默认直接报 `invalid type: floating point ..., expected i32`。真机日志里
/// 因此整段 KG 提取连续 3 次失败。这里宽容解析：浮点四舍五入，数字字符串
/// 也接受。
fn de_int_or_float<'de, D>(deserializer: D) -> Result<i32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    int_from_json(value).map_err(serde::de::Error::custom)
}

/// v0.99.25: 关系类型宽容解析。
///
/// Step2 的 prompt 用 `Friend/Enemy/Family/...` 引导模型，模型会输出枚举外
/// 的值（真机 v0.99.14 Windows：`同门师兄妹`），旧实现让整段知识 JSON 解析
/// 失败并白白多跑一轮 LLM 重试。
///
/// v0.99.28: 先归一化再降级。模型常返回复合值
/// （`Family/Partner`、`敌对/控制`、`同伙分账/推诿`），v0.99.25 一律降级
/// `RelatedTo` 会丢掉图谱语义（真机 2026-11-27 单日 30+ 次）。
fn de_relation_type_lenient<'de, D>(deserializer: D) -> Result<RelationType, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let Some(raw) = value.as_str() else {
        return Ok(RelationType::RelatedTo);
    };
    if let Some(known) = normalize_relation_type(raw) {
        return Ok(known);
    }
    log::warn!("[Ingest Step2] 未知关系类型「{}」，降级为 RelatedTo", raw);
    Ok(RelationType::RelatedTo)
}

/// 把模型返回的关系类型归一化到 `RelationType`。
///
/// 1. 按 `/`、`|`、`、`、`，`、`与`、`和` 等分隔符拆词，逐词匹配英文枚举名
///    （大小写/下划线不敏感）与常见同义词；
/// 2. 英文复合词按核心关系后缀识别（`PotentialEnemy` → Enemy）；
/// 3. 中文按语义关键词映射（`敌对/控制` → Enemy，`同伙分账/推诿` → Ally）；
/// 4. 仍无法识别返回 `None`，由调用方降级为 `RelatedTo`。
fn normalize_relation_type(raw: &str) -> Option<RelationType> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }

    for token in raw.split(['/', '|', ';', ',', '，', '、', '与', '和']) {
        if let Some(known) = relation_type_from_english_token(token) {
            return Some(known);
        }
    }

    ZH_RELATION_KEYWORDS
        .iter()
        .find(|(needle, _)| raw.contains(*needle))
        .map(|(_, ty)| ty.clone())
}

fn relation_type_from_english_token(token: &str) -> Option<RelationType> {
    let word = token.trim().to_ascii_lowercase().replace('_', "");
    if word.is_empty() {
        return None;
    }

    let exact = match word.as_str() {
        "friend" => Some(RelationType::Friend),
        "enemy" | "hostile" => Some(RelationType::Enemy),
        "family" => Some(RelationType::Family),
        "lover" => Some(RelationType::Lover),
        "mentor" => Some(RelationType::Mentor),
        "rival" | "confrontation" => Some(RelationType::Rival),
        "ally" | "companion" | "partner" => Some(RelationType::Ally),
        "locatedat" => Some(RelationType::LocatedAt),
        "belongsto" => Some(RelationType::BelongsTo),
        "uses" | "use" => Some(RelationType::Uses),
        "owns" | "own" => Some(RelationType::Owns),
        "created" | "create" => Some(RelationType::Created),
        "destroyed" | "destroy" => Some(RelationType::Destroyed),
        "partof" => Some(RelationType::PartOf),
        "leads" | "lead" => Some(RelationType::Leads),
        "memberof" => Some(RelationType::MemberOf),
        "founderof" => Some(RelationType::FounderOf),
        "causes" | "cause" => Some(RelationType::Causes),
        "enables" | "enable" => Some(RelationType::Enables),
        "prevents" | "prevent" => Some(RelationType::Prevents),
        "resultsin" => Some(RelationType::ResultsIn),
        "similarto" => Some(RelationType::SimilarTo),
        "oppositeof" => Some(RelationType::OppositeOf),
        "relatedto" | "related" => Some(RelationType::RelatedTo),
        "evolvesinto" => Some(RelationType::EvolvesInto),
        "supersedes" => Some(RelationType::Supersedes),
        "contradicts" => Some(RelationType::Contradicts),
        "participatesin" => Some(RelationType::ParticipatesIn),
        "setupin" => Some(RelationType::SetUpIn),
        _ => None,
    };
    if exact.is_some() {
        return exact;
    }

    // 英文复合词（PotentialEnemy / SecretAlly / CloseFriend）按核心关系后缀。
    const CORE_SUFFIXES: &[(&str, RelationType)] = &[
        ("friend", RelationType::Friend),
        ("enemy", RelationType::Enemy),
        ("family", RelationType::Family),
        ("lover", RelationType::Lover),
        ("mentor", RelationType::Mentor),
        ("rival", RelationType::Rival),
        ("ally", RelationType::Ally),
    ];
    CORE_SUFFIXES
        .iter()
        .find(|(suffix, _)| word.len() > suffix.len() && word.ends_with(*suffix))
        .map(|(_, ty)| ty.clone())
}

/// 中文关系关键词。顺序即优先级：敌对/冲突在前，避免
/// `利用与栽赃` 被后面的 `利用` 抢先映射成 Uses。
const ZH_RELATION_KEYWORDS: &[(&str, RelationType)] = &[
    ("敌对", RelationType::Enemy),
    ("仇敌", RelationType::Enemy),
    ("敌人", RelationType::Enemy),
    ("仇恨", RelationType::Enemy),
    ("刺杀", RelationType::Enemy),
    ("反杀", RelationType::Enemy),
    ("栽赃", RelationType::Enemy),
    ("陷害", RelationType::Enemy),
    ("对抗", RelationType::Enemy),
    ("冲突", RelationType::Enemy),
    ("宿敌", RelationType::Rival),
    ("对手", RelationType::Rival),
    ("竞争", RelationType::Rival),
    ("对峙", RelationType::Rival),
    ("较量", RelationType::Rival),
    ("家人", RelationType::Family),
    ("亲属", RelationType::Family),
    ("血缘", RelationType::Family),
    ("父子", RelationType::Family),
    ("母女", RelationType::Family),
    ("兄弟", RelationType::Family),
    ("姐妹", RelationType::Family),
    ("夫妻", RelationType::Family),
    ("爱慕", RelationType::Lover),
    ("恋人", RelationType::Lover),
    ("情侣", RelationType::Lover),
    ("暗恋", RelationType::Lover),
    ("师徒", RelationType::Mentor),
    ("师父", RelationType::Mentor),
    ("师傅", RelationType::Mentor),
    ("弟子", RelationType::Mentor),
    ("门徒", RelationType::Mentor),
    ("导师", RelationType::Mentor),
    ("主仆", RelationType::MemberOf),
    ("上下级", RelationType::MemberOf),
    ("下属", RelationType::MemberOf),
    ("隶属", RelationType::MemberOf),
    ("朋友", RelationType::Friend),
    ("好友", RelationType::Friend),
    ("挚友", RelationType::Friend),
    ("同门", RelationType::Ally),
    ("同伙", RelationType::Ally),
    ("盟友", RelationType::Ally),
    ("同伴", RelationType::Ally),
    ("伙伴", RelationType::Ally),
    ("合作", RelationType::Ally),
    ("搭档", RelationType::Ally),
    ("合谋", RelationType::Ally),
    ("护卫", RelationType::Ally),
    ("属于", RelationType::BelongsTo),
    ("拥有", RelationType::Owns),
    ("持有", RelationType::Owns),
    ("佩戴", RelationType::Owns),
    ("使用", RelationType::Uses),
    ("利用", RelationType::Uses),
    ("位于", RelationType::LocatedAt),
    ("所在", RelationType::LocatedAt),
    ("创造", RelationType::Created),
    ("创建", RelationType::Created),
    ("摧毁", RelationType::Destroyed),
    ("毁灭", RelationType::Destroyed),
    ("领导", RelationType::Leads),
    ("统领", RelationType::Leads),
    ("创立", RelationType::FounderOf),
    ("参与", RelationType::ParticipatesIn),
    ("违逆", RelationType::Contradicts),
    ("反噬", RelationType::Contradicts),
    ("矛盾", RelationType::Contradicts),
];

fn de_opt_int_or_float<'de, D>(deserializer: D) -> Result<Option<i32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    if value.is_null() {
        return Ok(None);
    }
    if let serde_json::Value::String(s) = &value {
        if s.trim().is_empty() {
            return Ok(None);
        }
    }
    int_from_json(value)
        .map(Some)
        .map_err(serde::de::Error::custom)
}

fn int_from_json(value: serde_json::Value) -> Result<i32, String> {
    match value {
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(i as i32)
            } else if let Some(u) = n.as_u64() {
                Ok(u as i32)
            } else if let Some(f) = n.as_f64() {
                Ok(f.round() as i32)
            } else {
                Err("期望整数，收到无法解析的数字".to_string())
            }
        }
        serde_json::Value::String(s) => s
            .trim()
            .parse::<i32>()
            .map_err(|_| format!("期望整数，收到字符串 {s:?}")),
        other => Err(format!("期望整数，收到 {other}")),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentimentAnalysis {
    #[serde(default)]
    pub overall: String,
    #[serde(default = "default_intensity")]
    pub intensity: f32,
    #[serde(default)]
    pub arc: Vec<SentimentPoint>,
}

/// v0.99.31: 与字段级 `default` 保持一致（中性 0.5），供
/// `ContentAnalysis.sentiment` 缺省时使用；`#[derive(Default)]` 会得到 0.0，
/// 把「未给出情感强度」误读成「绝对平静」。
impl Default for SentimentAnalysis {
    fn default() -> Self {
        Self {
            overall: "中性".to_string(),
            intensity: default_intensity(),
            arc: Vec::new(),
        }
    }
}

fn default_intensity() -> f32 {
    0.5
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentimentPoint {
    #[serde(default)]
    pub position: f32,
    #[serde(default)]
    pub sentiment: String,
    #[serde(default = "default_intensity")]
    pub intensity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Foreshadowing {
    #[serde(default)]
    pub content: String,
    #[serde(default = "default_fore_type")]
    pub type_: String,
    #[serde(default)]
    pub related_to: Vec<String>,
    /// v0.62.0 P2-C：埋设处的原文摘录（证据锚定）
    #[serde(default)]
    pub evidence: String,
}

/// 单次 ingest 自动登记伏笔的上限（P2-C：防伏笔爆炸，其余留给人工确认）
const MAX_NEW_FORESHADOWINGS_PER_INGEST: usize = 5;

fn default_fore_type() -> String {
    "setup".to_string()
}

/// Step 2: 生成的知识
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedKnowledge {
    #[serde(default)]
    pub entities: Vec<EntityProfile>,
    #[serde(default)]
    pub relations: Vec<RelationProfile>,
    #[serde(default)]
    pub events: Vec<EventProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityProfile {
    #[serde(default)]
    pub name: String,
    pub entity_type: EntityType,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub attributes: serde_json::Value,
    #[serde(default = "default_importance", deserialize_with = "de_int_or_float")]
    pub importance: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationProfile {
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub target: String,
    #[serde(deserialize_with = "de_relation_type_lenient")]
    pub relation_type: RelationType,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_strength")]
    pub strength: f32,
    #[serde(default)]
    pub evolution: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventProfile {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_importance", deserialize_with = "de_int_or_float")]
    pub importance: i32,
    #[serde(default)]
    pub impact: String,
}

/// 从 LLM 响应中提取 JSON，处理 markdown 代码块、前导文字等常见格式问题
fn extract_json(content: &str) -> Result<String, String> {
    let trimmed = content.trim();
    // 尝试提取 ```json ... ``` 或 ``` ... ``` 中的内容
    if let Some(start) = trimmed.find("```") {
        let after_start = &trimmed[start + 3..];
        let code_start = if after_start.starts_with("json") || after_start.starts_with("JSON") {
            after_start[4..].trim_start()
        } else {
            after_start.trim_start()
        };
        if let Some(end) = code_start.find("```") {
            // 围栏内的内容仍可能有尾部多余文本，用括号匹配精确提取
            let inner = code_start[..end].trim();
            return Ok(crate::narrative::extract_and_sanitize_json(inner)?);
        }
    }
    // fallback: 用括号匹配提取第一个完整 JSON 对象
    // （不使用 rfind('}')，因为 LLM 可能在 JSON 后输出包含 } 的额外文本）
    crate::narrative::extract_and_sanitize_json(trimmed)
}

impl IngestPipeline {
    pub fn new(llm_service: impl IngestLlm) -> Self {
        Self {
            llm_service: std::sync::Arc::new(llm_service),
            pool: None,
            app_handle: None,
        }
    }

    pub fn with_pool(mut self, pool: DbPool) -> Self {
        self.pool = Some(pool);
        self
    }

    pub fn with_app_handle(mut self, app_handle: tauri::AppHandle) -> Self {
        self.app_handle = Some(app_handle);
        self
    }

    pub fn pool(&self) -> Option<&DbPool> {
        self.pool.as_ref()
    }

    /// 执行两步思维链Ingest，自动追踪作业状态
    pub async fn ingest(
        &self,
        content: &IngestContent,
    ) -> Result<IngestResult, Box<dyn std::error::Error>> {
        self.ingest_with_cancel(content, None).await
    }

    /// 支持取消令牌的 ingest 版本。
    pub async fn ingest_with_cancel(
        &self,
        content: &IngestContent,
        cancel: Option<&CancellationToken>,
    ) -> Result<IngestResult, Box<dyn std::error::Error>> {
        if let Some(token) = cancel {
            if token.is_cancelled() {
                log::info!(
                    "[IngestPipeline] Ingest cancelled before start for story {}",
                    content.story_id
                );
                return Err("ingest cancelled".into());
            }
        }

        // v0.73.0：同内容结果复用（见下文缓存说明）——命中即整链跳过，
        // 不再发任何 LLM 调用；未命中则照常跑并在成功后写缓存。
        if let Some(cached) = ingest_result_cache_lookup(&content.story_id, &content.text) {
            log::info!(
                "[IngestPipeline] 同内容命中结果缓存（跳过重复 ingest）story={} source={}",
                content.story_id,
                content.source
            );
            return Ok(cached);
        }

        let job_id = uuid::Uuid::new_v4().to_string();
        let resource_type = content
            .scene_id
            .as_ref()
            .map(|_| "scene".to_string())
            .unwrap_or_else(|| "chapter".to_string());

        // 插入 pending 记录
        if let Err(e) = self.create_job(
            &job_id,
            &content.story_id,
            &resource_type,
            content.scene_id.as_deref(),
        ) {
            log::warn!("[IngestPipeline] Failed to create job record: {}", e);
        }

        let result = self.run_ingest(content, cancel).await;

        match &result {
            Ok(ingested) => {
                // 成功结果写缓存：同内容的第二次 ingest（另一条后台路径）
                // 直接复用，0 次 LLM。
                ingest_result_cache_store(&content.story_id, &content.text, ingested);
                if let Err(e) = self.complete_job(&job_id) {
                    log::warn!("[IngestPipeline] Failed to complete job record: {}", e);
                }
            }
            Err(e) => {
                let error_msg = e.to_string();
                if let Err(e) = self.fail_job(&job_id, &error_msg) {
                    log::warn!("[IngestPipeline] Failed to fail job record: {}", e);
                }
            }
        }

        result
    }

    async fn run_ingest(
        &self,
        content: &IngestContent,
        cancel: Option<&CancellationToken>,
    ) -> Result<IngestResult, Box<dyn std::error::Error>> {
        // Step 1: 分析阶段 — 实体、关系、情感、伏笔、主题
        let analysis = self.analyze_content(content, cancel).await?;

        // Step 1a: 资产回流 — 将分析出的写作资产 upsert 到生产资产表
        // (characters/character_relationships/world_buildings/scenes.
        // outline_content/ story_outlines)。新角色在此先注册（source='
        // ingest'），下游 persist_character_states
        // 才能按名匹配到。桥接内部逐条 log::warn， 失败不影响 ingest
        // 主流程。
        if let Some(pool) = &self.pool {
            let synced = crate::memory::asset_bridge::sync_assets_from_analysis(
                pool,
                &content.story_id,
                content.scene_id.as_deref(),
                &analysis,
            );
            if synced > 0 {
                log::info!(
                    "[Ingest] 资产回流同步 {} 项到生产资产表 (story_id={})",
                    synced,
                    content.story_id
                );
            }
        }

        // Step 1b: 将分析出的伏笔持久化到 foreshadowing_tracker，
        // 接通"续写中隐含埋设伏笔 → 自动追踪 → 后续续写提醒回收"闭环。
        if let Err(e) = self.persist_foreshadowings(&analysis.foreshadowing, content) {
            log::warn!("[Ingest] 保存伏笔失败: {}", e);
        }

        // Step 1c: 将角色实体的位置/情绪状态写入 character_states，
        // 接通审计报告 P0-2：此前 character_states 表运行时为空，
        // 导致 build_writer_prompt 的【角色当前状态】段永远为空。
        if let Err(e) = self.persist_character_states(&analysis.entities, content) {
            log::warn!("[Ingest] 保存角色状态失败: {}", e);
        }

        // Step 1d: 知识边界与物品归属（P0-T2 / P0-T3）。
        // 信息流修复此前的断链：角色知道了什么不再是永久冻结的 COALESCE 旧值；
        // 时间线事件承载「世界真相 / 读者认知 / 揭示状态」三层；
        // 物品归属账本只登记跨章影响行动边界的关键资源。
        if let Some(pool) = &self.pool {
            if let Err(e) = crate::memory::continuity::persist_knowledge_updates(
                pool,
                &content.story_id,
                content.scene_id.as_deref(),
                None,
                &analysis.knowledge_updates,
            ) {
                log::warn!("[Ingest] 保存角色知情变更失败: {}", e);
            }
            if let Err(e) = crate::memory::continuity::persist_timeline_events(
                pool,
                &content.story_id,
                content.scene_id.as_deref(),
                None,
                &analysis.timeline_events,
            ) {
                log::warn!("[Ingest] 保存时间线事件失败: {}", e);
            }
            // P3-B：规则类新增物进入待确认队列（未经作者确认不作为硬约束）。
            if let Some(wb) = &analysis.world_building {
                for rule in &wb.rules {
                    if rule.importance
                        >= crate::story_system::pending_review::RULE_REVIEW_MIN_IMPORTANCE
                    {
                        let _ = crate::story_system::pending_review::note_pending_review(
                            pool,
                            &content.story_id,
                            "world_rule",
                            &rule.name,
                            &rule.description,
                        );
                    }
                }
            }
            if let Err(e) = crate::memory::continuity::persist_item_holdings(
                pool,
                &content.story_id,
                content.scene_id.as_deref(),
                None,
                &analysis.item_holdings,
            ) {
                log::warn!("[Ingest] 保存物品归属失败: {}", e);
            }
        }

        // Step 2/3：两步行内 LLM 都只依赖 Step 1 的分析结果，彼此独立——
        // v0.73.0 起并发跑，把这条链的墙钟从一个接一个的三连降到两轮
        // （本地单槽模型由服务端排队，外网模型则真正并行）。两步的提示词、
        // 解析与重试策略均未改动，产出与串行时一致。
        // 注意：两步的错误类型是 `Box<dyn Error>`（非 Send）——join 期间跨越
        // 另一支的 await 会污染整个 future 的 Send 性（Tauri 命令要求 Send），
        // 故在 join 内先收敛为 `String`，join 外再还原为 `Box<dyn Error>`。
        let (knowledge_res, events_res) = tokio::join!(
            async {
                self.generate_knowledge(&analysis, cancel)
                    .await
                    .map_err(|e| e.to_string())
            },
            async {
                self.extract_narrative_events(content, &analysis, cancel)
                    .await
                    .map_err(|e| e.to_string())
            },
        );
        // Step 2: 生成阶段 — 结构化知识档案
        let knowledge = knowledge_res.map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;

        // Step 3: LitSeg 叙事事件提取 — 从文本中提取推动情节的关键事件
        let mut narrative_events = events_res.unwrap_or_default();

        // Step 3b: 构建事件因果链并保存到数据库
        Self::build_event_chain(&mut narrative_events);
        if let Err(e) = self.save_narrative_events(&narrative_events) {
            log::warn!("[Ingest] 保存叙事事件失败: {}", e);
        }

        // 转换为数据库模型
        let new_entities = self.convert_entities(&knowledge.entities, content);

        // 实体链接：查询已有实体，按名称去重，返回 name -> id 映射
        let (entities, name_to_id) = self.link_entities(new_entities, &content.story_id).await?;

        // 转换关系，使用链接后的实体ID
        let relations = self.convert_relations(&knowledge.relations, content, &name_to_id);

        Ok(IngestResult {
            analysis,
            knowledge,
            entities,
            relations,
            narrative_events,
        })
    }

    fn create_job(
        &self,
        job_id: &str,
        story_id: &str,
        resource_type: &str,
        resource_id: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        let Some(pool) = &self.pool else {
            return Ok(());
        };
        let conn = pool
            .get()
            .map_err(|e| rusqlite::Error::InvalidParameterName(e.to_string()))?;
        let now = Local::now().to_rfc3339();
        conn.execute(
            "INSERT INTO ingest_jobs (id, story_id, resource_type, resource_id, status, \
             created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![job_id, story_id, resource_type, resource_id, "pending", now],
        )?;
        self.emit_job_updated(story_id);
        Ok(())
    }

    fn complete_job(&self, job_id: &str) -> Result<(), rusqlite::Error> {
        let Some(pool) = &self.pool else {
            return Ok(());
        };
        let conn = pool
            .get()
            .map_err(|e| rusqlite::Error::InvalidParameterName(e.to_string()))?;
        let now = Local::now().to_rfc3339();
        conn.execute(
            "UPDATE ingest_jobs SET status = ?1, completed_at = ?2 WHERE id = ?3",
            rusqlite::params!["completed", now, job_id],
        )?;
        if let Ok(story_id) = conn.query_row(
            "SELECT story_id FROM ingest_jobs WHERE id = ?1",
            [job_id],
            |row| row.get::<_, String>(0),
        ) {
            self.emit_job_updated(&story_id);
        }
        Ok(())
    }

    fn fail_job(&self, job_id: &str, error_message: &str) -> Result<(), rusqlite::Error> {
        let Some(pool) = &self.pool else {
            return Ok(());
        };
        let conn = pool
            .get()
            .map_err(|e| rusqlite::Error::InvalidParameterName(e.to_string()))?;
        let now = Local::now().to_rfc3339();
        conn.execute(
            "UPDATE ingest_jobs SET status = ?1, error_message = ?2, completed_at = ?3 WHERE id = \
             ?4",
            rusqlite::params!["failed", error_message, now, job_id],
        )?;
        if let Ok(story_id) = conn.query_row(
            "SELECT story_id FROM ingest_jobs WHERE id = ?1",
            [job_id],
            |row| row.get::<_, String>(0),
        ) {
            self.emit_job_updated(&story_id);
        }
        Ok(())
    }

    fn emit_job_updated(&self, story_id: &str) {
        if let Some(app) = &self.app_handle {
            let _ = app.emit(
                "ingest-job-updated",
                serde_json::json!({ "story_id": story_id }),
            );
        }
    }

    /// 查询最近 N 条 ingest 作业
    pub fn get_recent_jobs(
        story_id: &str,
        limit: i32,
        pool: &DbPool,
    ) -> Result<Vec<IngestJob>, rusqlite::Error> {
        let conn = pool
            .get()
            .map_err(|e| rusqlite::Error::InvalidParameterName(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, story_id, resource_type, resource_id, status, error_message, created_at, \
             completed_at
             FROM ingest_jobs WHERE story_id = ?1 ORDER BY created_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(rusqlite::params![story_id, limit], |row| {
            Ok(IngestJob {
                id: row.get(0)?,
                story_id: row.get(1)?,
                resource_type: row.get(2)?,
                resource_id: row.get(3)?,
                status: row.get(4)?,
                error_message: row.get(5)?,
                created_at: row.get(6)?,
                completed_at: row.get(7)?,
            })
        })?;
        rows.collect()
    }

    /// Step 1: 使用LLM分析内容
    async fn analyze_content(
        &self,
        content: &IngestContent,
        cancel: Option<&CancellationToken>,
    ) -> Result<ContentAnalysis, Box<dyn std::error::Error>> {
        if let Some(token) = cancel {
            if token.is_cancelled() {
                return Err("ingest cancelled before analyze_content".into());
            }
        }

        // v0.21.0: 优先从 PromptRegistry 读取覆盖
        let base_prompt = if let Some(pool) = self.pool.as_ref() {
            let tpl = crate::prompts::registry::resolve_prompt(pool, "memory_content_analysis")
                .ok()
                .or_else(|| crate::prompts::registry::resolve_prompt_default("memory_content_analysis"))
                .unwrap_or_else(|| r#"你是一位专业的小说分析师。请深入分析以下小说内容，提取结构化信息。

【内容】
{}

【来源】
{}

【输出要求】
仅输出一个合法 JSON 对象：不要 markdown 代码块围栏（```），不要注释，不要任何额外说明文字。结构如下（无依据的字段省略即可，不要编造）：
{{
  "entities": [
    {{
      "name": "实体名称（必须是文本中明确出现的名字，禁止编造）",
      "entity_type": "Character", // 可选值: Character(人物), Location(地点), Item(物品), Organization(组织), Concept(概念), Event(事件)
      "mentions": ["文本中出现该实体的具体片段，引用原文1-2句"],
      "attributes": {{"location": "当前位置", "mood": "当前情绪", "goal": "当前目标"}},
      "role_type": "主角/配角/反派/导师/盟友等（仅 Character）",
      "personality": "性格画像（仅 Character，文本有依据时填写）",
      "background": "出身/经历（仅 Character）",
      "goals": "目标动机（仅 Character）",
      "fears": "恐惧/弱点（仅 Character）",
      "appearance": "外貌特征（仅 Character）",
      "gender": "性别（仅 Character，明确时填写）",
      "age": 25, // 年龄整数，未知则省略（仅 Character）
      "emotional_core": "情感内核：角色的主导情感倾向（仅 Character）",
      "emotional_trigger": "情感触发：什么引发强烈情感反应（仅 Character）",
      "emotional_wound": "情感创伤：驱动行为的过往创伤（仅 Character）",
      "emotional_need": "情感需求：角色内心真正渴望什么（仅 Character）",
      "importance_score": 0.9 // 0.0-1.0，该实体在本段内容中的重要性
    }}
  ],
  "relationships": [
    {{
      "source": "源角色名称",
      "target": "目标角色名称",
      "relation_type": "关系类型（如: 朋友/敌人/家人/师徒/上下级/爱慕/仇恨/竞争）",
      "evidence": "支持该关系的原文引用",
      "strength": 0.8, // 0.0-1.0 的浮点数
      "description": "关系描述",
      "dynamic": "关系动态/当前状态（如: 面和心不和/渐行渐远）",
      "emotional_bond": "source 对 target 的情感纽带",
      "emotional_intensity": 0.9, // 0.0-1.0 的浮点数
      "reverse_emotional_bond": "target 对 source 的情感纽带",
      "reverse_emotional_intensity": 0.7 // 0.0-1.0 的浮点数
    }}
  ],
  "events": [
    {{
      "description": "事件描述（30字以内）",
      "participants": ["参与者1", "参与者2"],
      "importance": 8, // 1-10 的整数
      "trigger": "触发原因",
      "consequence": "后果影响"
    }}
  ],
  "sentiment": {{
    "overall": "positive", // 可选值: positive/negative/neutral
    "intensity": 0.7, // 0.0-1.0 的浮点数
    "arc": [{{"position": 0.5, "sentiment": "tense", "intensity": 0.8}}]
  }},
  "foreshadowing": [
    {{
      "content": "伏笔内容",
      "type_": "setup", // 可选值: setup(埋下)/payoff(回收)
      "related_to": ["相关内容"],
      "evidence": "埋设该伏笔的原文摘录（原句，供后续复核定位）"
    }}
  ],
  "themes": ["主题1", "主题2"],
  "world_building": {{
    "concept": "本段内容揭示的世界观概念增量",
    "rules": [{{"name": "规则名", "description": "规则描述", "rule_type": "magic/technology/social/physical/biological/historical/cultural/custom 之一", "importance": 7}}],
    "history": "历史背景增量",
    "cultures": [{{"name": "文化名", "description": "描述", "customs": ["习俗1"], "values": ["价值观1"]}}]
  }},
  "scene_outline": {{
    "dramatic_goal": "本场景的戏剧目标",
    "key_events": ["关键事件1", "关键事件2"],
    "conflict_type": "冲突类型",
    "setting_location": "场景地点",
    "setting_time": "场景时间",
    "atmosphere": "氛围",
    "characters_present": ["出场角色名"],
    "emotional_tone": "情感基调"
  }},
  "story_delta": {{
    "core_conflict": "本段内容揭示或推进的故事核心冲突",
    "turning_points": ["本段出现的情节转折点"]
  }},
  "knowledge_updates": [
    {{
      "character": "获知信息的角色名（必须是文本中明确出现的角色）",
      "fact": "该角色在本次内容中获知的事实（一句话，可含关键人名/物名）",
      "evidence": "支持该信息流的原文引用"
    }}
  ],
  "timeline_events": [
    {{
      "objective_fact": "客观发生了什么（世界真相，作者侧视角，不与角色认知混淆）",
      "reader_knowledge": "读者此刻知道或以为的事实（可省略）",
      "reveal_status": "hidden", // hidden(未揭示)/partial(部分揭示)/revealed(已向读者揭示)
      "participants": ["相关角色名"],
      "evidence": "原文依据"
    }}
  ],
  "item_holdings": [
    {{
      "item": "物品名（必须是文本中明确出现的物品）",
      "holder": "当前持有者角色名（lost/destroy 时可省略）",
      "action": "acquire", // acquire(获得)/transfer(转手)/lose(遗失)/destroy(损毁)
      "evidence": "原文依据"
    }}
  ]
}}

【Few-shot示例】
输入: "林枫站在青云山顶，望着远处的云海。他握紧手中的长剑，心中暗暗发誓要找到杀害师父的凶手。"
输出: {{
  "entities": [
    {{"name": "林枫", "entity_type": "Character", "mentions": ["林枫站在青云山顶"],
     "attributes": {{"location": "青云山顶", "mood": "悲愤/决心"}},
     "role_type": "主角", "personality": "坚毅重情", "goals": "为师父复仇",
     "emotional_core": "压抑的悲愤", "emotional_trigger": "提及师父之死",
     "emotional_wound": "师父被杀", "emotional_need": "为恩师讨回公道",
     "importance_score": 0.95}},
    {{"name": "青云山", "entity_type": "Location", "mentions": ["林枫站在青云山顶"], "attributes": {{}}}},
    {{"name": "长剑", "entity_type": "Item", "mentions": ["握紧手中的长剑"], "attributes": {{}}}}
  ],
  "relationships": [
    {{"source": "林枫", "target": "师父", "relation_type": "师徒", "evidence": "要找到杀害师父的凶手",
     "strength": 0.9, "description": "师父已遇害，林枫誓报此仇", "dynamic": "阴阳两隔",
     "emotional_bond": "敬爱与孺慕", "emotional_intensity": 0.9,
     "reverse_emotional_bond": "舐犊之情", "reverse_emotional_intensity": 0.8}}
  ],
  "events": [
    {{"description": "林枫在青云山顶发誓复仇", "participants": ["林枫"], "importance": 9, "trigger": "师父被杀", "consequence": "林枫决心复仇"}}
  ],
  "sentiment": {{"overall": "negative", "intensity": 0.8, "arc": [{{"position": 0.5, "sentiment": "determined", "intensity": 0.9}}]}},
  "foreshadowing": [{{"content": "要找到杀害师父的凶手", "type_": "setup", "related_to": ["复仇主线"]}}],
  "themes": ["复仇", "成长"],
  "scene_outline": {{
    "dramatic_goal": "林枫立誓复仇",
    "key_events": ["林枫登青云山顶远眺", "握紧长剑暗中立誓"],
    "conflict_type": "内心冲突",
    "setting_location": "青云山顶",
    "atmosphere": "苍凉肃杀",
    "characters_present": ["林枫"],
    "emotional_tone": "悲愤决绝"
  }},
  "story_delta": {{"core_conflict": "林枫与杀师凶手之间的血仇", "turning_points": ["林枫正式踏上复仇之路"]}}
}}

【重要规则】
1. 实体名称必须是文本中明确出现的名字，禁止编造或推断未命名的实体
2. 实体类型必须严格使用: Character/Location/Item/Organization/Concept/Event 之一
3. 角色画像字段（role_type/personality/background/goals/fears/appearance/gender/age/4个 emotional_*）仅对 entity_type=Character 填写，且必须有文本依据，无依据则省略
4. 关系必须有明确的原文证据支持，禁止臆测
5. world_building/scene_outline/story_delta 仅在有实质增量时输出，没有则整个字段省略
6. 事件重要性评估: 1(轻微提及) 到 10(核心转折)
7. 只输出纯 JSON：不要 markdown 代码块围栏，不要注释，不要尾随逗号
8. 如果文本中没有足够信息，对应字段返回空数组或整个省略即可，不要编造
9. knowledge_updates 仅在文本明确写出「某角色获知/被告知/发现某信息」时输出；角色原本就知道的事不算
10. timeline_events 仅在出现值得跨章追踪的秘密/真相/揭示时输出：objective_fact 写客观事实（作者侧），reader_knowledge 写读者此刻的认知，两者不得混写；reveal_status 默认 hidden，只有文本明确向读者揭示时才写 partial/revealed
11. item_holdings 只登记跨章影响行动边界的关键物品（信物/武器/钥匙/凭证等），一次性道具不登记；action 取 acquire/transfer/lose/destroy
12. foreshadowing 的 evidence 必须是正文原句摘录（不得改写），用于后续埋设与回收的定位复核"#.to_string());
            let mut vars = std::collections::HashMap::new();
            vars.insert("content".to_string(), content.text.clone());
            crate::prompts::engine::TemplateEngine::render_with_conditions(&tpl, &vars)
        } else {
            format!(
                r#"你是一位专业的小说分析师。请深入分析以下小说内容，提取结构化信息。

【内容】
{}

【来源】
{}

【输出要求】
仅输出一个合法 JSON 对象：不要 markdown 代码块围栏（```），不要注释，不要任何额外说明文字。结构如下（无依据的字段省略即可，不要编造）：
{{
  "entities": [
    {{
      "name": "实体名称（必须是文本中明确出现的名字，禁止编造）",
      "entity_type": "Character", // 可选值: Character(人物), Location(地点), Item(物品), Organization(组织), Concept(概念), Event(事件)
      "mentions": ["文本中出现该实体的具体片段，引用原文1-2句"],
      "attributes": {{"location": "当前位置", "mood": "当前情绪", "goal": "当前目标"}},
      "role_type": "主角/配角/反派/导师/盟友等（仅 Character）",
      "personality": "性格画像（仅 Character，文本有依据时填写）",
      "background": "出身/经历（仅 Character）",
      "goals": "目标动机（仅 Character）",
      "fears": "恐惧/弱点（仅 Character）",
      "appearance": "外貌特征（仅 Character）",
      "gender": "性别（仅 Character，明确时填写）",
      "age": 25, // 年龄整数，未知则省略（仅 Character）
      "emotional_core": "情感内核：角色的主导情感倾向（仅 Character）",
      "emotional_trigger": "情感触发：什么引发强烈情感反应（仅 Character）",
      "emotional_wound": "情感创伤：驱动行为的过往创伤（仅 Character）",
      "emotional_need": "情感需求：角色内心真正渴望什么（仅 Character）",
      "importance_score": 0.9 // 0.0-1.0，该实体在本段内容中的重要性
    }}
  ],
  "relationships": [
    {{
      "source": "源角色名称",
      "target": "目标角色名称",
      "relation_type": "关系类型（如: 朋友/敌人/家人/师徒/上下级/爱慕/仇恨/竞争）",
      "evidence": "支持该关系的原文引用",
      "strength": 0.8, // 0.0-1.0 的浮点数
      "description": "关系描述",
      "dynamic": "关系动态/当前状态（如: 面和心不和/渐行渐远）",
      "emotional_bond": "source 对 target 的情感纽带",
      "emotional_intensity": 0.9, // 0.0-1.0 的浮点数
      "reverse_emotional_bond": "target 对 source 的情感纽带",
      "reverse_emotional_intensity": 0.7 // 0.0-1.0 的浮点数
    }}
  ],
  "events": [
    {{
      "description": "事件描述（30字以内）",
      "participants": ["参与者1", "参与者2"],
      "importance": 8, // 1-10 的整数
      "trigger": "触发原因",
      "consequence": "后果影响"
    }}
  ],
  "sentiment": {{
    "overall": "positive", // 可选值: positive/negative/neutral
    "intensity": 0.7, // 0.0-1.0 的浮点数
    "arc": [{{"position": 0.5, "sentiment": "tense", "intensity": 0.8}}]
  }},
  "foreshadowing": [
    {{
      "content": "伏笔内容",
      "type_": "setup", // 可选值: setup(埋下)/payoff(回收)
      "related_to": ["相关内容"],
      "evidence": "埋设该伏笔的原文摘录（原句，供后续复核定位）"
    }}
  ],
  "themes": ["主题1", "主题2"],
  "world_building": {{
    "concept": "本段内容揭示的世界观概念增量",
    "rules": [{{"name": "规则名", "description": "规则描述", "rule_type": "magic/technology/social/physical/biological/historical/cultural/custom 之一", "importance": 7}}],
    "history": "历史背景增量",
    "cultures": [{{"name": "文化名", "description": "描述", "customs": ["习俗1"], "values": ["价值观1"]}}]
  }},
  "scene_outline": {{
    "dramatic_goal": "本场景的戏剧目标",
    "key_events": ["关键事件1", "关键事件2"],
    "conflict_type": "冲突类型",
    "setting_location": "场景地点",
    "setting_time": "场景时间",
    "atmosphere": "氛围",
    "characters_present": ["出场角色名"],
    "emotional_tone": "情感基调"
  }},
  "story_delta": {{
    "core_conflict": "本段内容揭示或推进的故事核心冲突",
    "turning_points": ["本段出现的情节转折点"]
  }},
  "knowledge_updates": [
    {{
      "character": "获知信息的角色名（必须是文本中明确出现的角色）",
      "fact": "该角色在本次内容中获知的事实（一句话，可含关键人名/物名）",
      "evidence": "支持该信息流的原文引用"
    }}
  ],
  "timeline_events": [
    {{
      "objective_fact": "客观发生了什么（世界真相，作者侧视角，不与角色认知混淆）",
      "reader_knowledge": "读者此刻知道或以为的事实（可省略）",
      "reveal_status": "hidden", // hidden(未揭示)/partial(部分揭示)/revealed(已向读者揭示)
      "participants": ["相关角色名"],
      "evidence": "原文依据"
    }}
  ],
  "item_holdings": [
    {{
      "item": "物品名（必须是文本中明确出现的物品）",
      "holder": "当前持有者角色名（lost/destroy 时可省略）",
      "action": "acquire", // acquire(获得)/transfer(转手)/lose(遗失)/destroy(损毁)
      "evidence": "原文依据"
    }}
  ]
}}

【Few-shot示例】
输入: "林枫站在青云山顶，望着远处的云海。他握紧手中的长剑，心中暗暗发誓要找到杀害师父的凶手。"
输出: {{
  "entities": [
    {{"name": "林枫", "entity_type": "Character", "mentions": ["林枫站在青云山顶"],
     "attributes": {{"location": "青云山顶", "mood": "悲愤/决心"}},
     "role_type": "主角", "personality": "坚毅重情", "goals": "为师父复仇",
     "emotional_core": "压抑的悲愤", "emotional_trigger": "提及师父之死",
     "emotional_wound": "师父被杀", "emotional_need": "为恩师讨回公道",
     "importance_score": 0.95}},
    {{"name": "青云山", "entity_type": "Location", "mentions": ["林枫站在青云山顶"], "attributes": {{}}}},
    {{"name": "长剑", "entity_type": "Item", "mentions": ["握紧手中的长剑"], "attributes": {{}}}}
  ],
  "relationships": [
    {{"source": "林枫", "target": "师父", "relation_type": "师徒", "evidence": "要找到杀害师父的凶手",
     "strength": 0.9, "description": "师父已遇害，林枫誓报此仇", "dynamic": "阴阳两隔",
     "emotional_bond": "敬爱与孺慕", "emotional_intensity": 0.9,
     "reverse_emotional_bond": "舐犊之情", "reverse_emotional_intensity": 0.8}}
  ],
  "events": [
    {{"description": "林枫在青云山顶发誓复仇", "participants": ["林枫"], "importance": 9, "trigger": "师父被杀", "consequence": "林枫决心复仇"}}
  ],
  "sentiment": {{"overall": "negative", "intensity": 0.8, "arc": [{{"position": 0.5, "sentiment": "determined", "intensity": 0.9}}]}},
  "foreshadowing": [{{"content": "要找到杀害师父的凶手", "type_": "setup", "related_to": ["复仇主线"]}}],
  "themes": ["复仇", "成长"],
  "scene_outline": {{
    "dramatic_goal": "林枫立誓复仇",
    "key_events": ["林枫登青云山顶远眺", "握紧长剑暗中立誓"],
    "conflict_type": "内心冲突",
    "setting_location": "青云山顶",
    "atmosphere": "苍凉肃杀",
    "characters_present": ["林枫"],
    "emotional_tone": "悲愤决绝"
  }},
  "story_delta": {{"core_conflict": "林枫与杀师凶手之间的血仇", "turning_points": ["林枫正式踏上复仇之路"]}}
}}

【重要规则】
1. 实体名称必须是文本中明确出现的名字，禁止编造或推断未命名的实体
2. 实体类型必须严格使用: Character/Location/Item/Organization/Concept/Event 之一
3. 角色画像字段（role_type/personality/background/goals/fears/appearance/gender/age/4个 emotional_*）仅对 entity_type=Character 填写，且必须有文本依据，无依据则省略
4. 关系必须有明确的原文证据支持，禁止臆测
5. world_building/scene_outline/story_delta 仅在有实质增量时输出，没有则整个字段省略
6. 事件重要性评估: 1(轻微提及) 到 10(核心转折)
7. 只输出纯 JSON：不要 markdown 代码块围栏，不要注释，不要尾随逗号
8. 如果文本中没有足够信息，对应字段返回空数组或整个省略即可，不要编造
9. knowledge_updates 仅在文本明确写出「某角色获知/被告知/发现某信息」时输出；角色原本就知道的事不算
10. timeline_events 仅在出现值得跨章追踪的秘密/真相/揭示时输出：objective_fact 写客观事实（作者侧），reader_knowledge 写读者此刻的认知，两者不得混写；reveal_status 默认 hidden，只有文本明确向读者揭示时才写 partial/revealed
11. item_holdings 只登记跨章影响行动边界的关键物品（信物/武器/钥匙/凭证等），一次性道具不登记；action 取 acquire/transfer/lose/destroy
12. foreshadowing 的 evidence 必须是正文原句摘录（不得改写），用于后续埋设与回收的定位复核"#,
                content.text, content.source
            )
        };
        let mut last_error: Option<String> = None;
        for attempt in 0..3 {
            if let Some(token) = cancel {
                if token.is_cancelled() {
                    return Err("ingest cancelled during analyze_content".into());
                }
            }

            let mut prompt = base_prompt.clone();
            if let Some(ref err) = last_error {
                prompt.push_str(&format!(
                    "\n\n【修正要求】之前输出存在问题: \
                     {}。请务必修正后，仅输出合法的JSON对象，不要添加任何markdown代码块标记。",
                    err
                ));
            }
            let response = self
                .llm_service
                .ingest_generate(
                    TaskType::Analysis,
                    prompt,
                    None,
                    None,
                    Some("记忆-内容分析"),
                )
                .await?;
            let json_str = match extract_json(&response.content) {
                Ok(s) => s,
                Err(e) => {
                    last_error = Some(format!("JSON提取失败: {}", e));
                    log::warn!(
                        "[Ingest Step1] Attempt {}: JSON extraction failed: {}. Preview: {}",
                        attempt + 1,
                        e,
                        &response.content.chars().take(200).collect::<String>()
                    );
                    continue;
                }
            };
            match serde_json::from_str::<ContentAnalysis>(&json_str) {
                Ok(analysis) => {
                    if let Err(e) = validate_content_analysis(&analysis) {
                        last_error = Some(e);
                        log::warn!(
                            "[Ingest Step1] Attempt {}: validation failed: {}",
                            attempt + 1,
                            last_error.as_ref().unwrap()
                        );
                        continue;
                    }
                    return Ok(analysis);
                }
                Err(e) => {
                    last_error = Some(format!("JSON解析失败: {}", e));
                    log::warn!(
                        "[Ingest Step1] Attempt {}: JSON parse error: {}. Preview: {}",
                        attempt + 1,
                        e,
                        &json_str.chars().take(300).collect::<String>()
                    );
                }
            }
        }

        Err(format!(
            "[Ingest Step1] 3次尝试均失败. 最后错误: {}",
            last_error.unwrap_or_default()
        )
        .into())
    }

    /// Step 2: 基于分析生成结构化知识
    async fn generate_knowledge(
        &self,
        analysis: &ContentAnalysis,
        cancel: Option<&CancellationToken>,
    ) -> Result<GeneratedKnowledge, Box<dyn std::error::Error>> {
        if let Some(token) = cancel {
            if token.is_cancelled() {
                return Err("ingest cancelled before generate_knowledge".into());
            }
        }

        let analysis_json = serde_json::to_string_pretty(analysis)?;

        let base_prompt = format!(
            r#"基于以下内容分析结果，生成知识库条目：

【分析结果】
{}

请生成详细的知识档案，按以下JSON格式输出：
{{
  "entities": [
    {{
      "name": "实体名称",
      "entity_type": "Character/Location/Item/Organization/Concept/Event",
      "description": "详细描述",
      "attributes": {{}},
      "importance": 8
    }}
  ],
  "relations": [
    {{
      "source": "源实体",
      "target": "目标实体",
      "relation_type": "Friend/Enemy/Family/Lover/Mentor/Rival/Ally/BelongsTo/Owns/Uses/LocatedAt/MemberOf/Leads/PartOf/RelatedTo",
      "description": "关系描述",
      "strength": 0.8,
      "evolution": "关系发展趋势"
    }}
  ],
  "events": [
    {{
      "title": "事件标题",
      "description": "详细描述",
      "importance": 9,
      "impact": "对故事的影响"
    }}
  ]
}}

注意：
1. 为每个实体生成完整档案
2. 计算关系强度（0-1）
3. 评估事件重要性（1-10）
4. relation_type 只能从上面列表中选择一个，不要组合或自造（如 Family/Partner）
5. 确保JSON格式正确"#,
            analysis_json
        );

        let mut last_error: Option<String> = None;
        for attempt in 0..3 {
            if let Some(token) = cancel {
                if token.is_cancelled() {
                    return Err("ingest cancelled during generate_knowledge".into());
                }
            }

            let mut prompt = base_prompt.clone();
            if let Some(ref err) = last_error {
                prompt.push_str(&format!(
                    "\n\n【修正要求】之前输出存在问题: \
                     {}。请务必修正后，仅输出合法的JSON对象，不要添加任何markdown代码块标记。",
                    err
                ));
            }
            let response = self
                .llm_service
                .ingest_generate(
                    TaskType::WorldBuilding,
                    prompt,
                    None,
                    None,
                    Some("记忆-生成知识"),
                )
                .await?;
            let json_str = match extract_json(&response.content) {
                Ok(s) => s,
                Err(e) => {
                    last_error = Some(format!("JSON提取失败: {}", e));
                    log::warn!(
                        "[Ingest Step2] Attempt {}: JSON extraction failed: {}. Preview: {}",
                        attempt + 1,
                        e,
                        &response.content.chars().take(200).collect::<String>()
                    );
                    continue;
                }
            };
            match serde_json::from_str::<GeneratedKnowledge>(&json_str) {
                Ok(knowledge) => {
                    if let Err(e) = validate_generated_knowledge(&knowledge) {
                        last_error = Some(e);
                        log::warn!(
                            "[Ingest Step2] Attempt {}: validation failed: {}",
                            attempt + 1,
                            last_error.as_ref().unwrap()
                        );
                        continue;
                    }
                    return Ok(knowledge);
                }
                Err(e) => {
                    last_error = Some(format!("JSON解析失败: {}", e));
                    log::warn!(
                        "[Ingest Step2] Attempt {}: JSON parse error: {}. Preview: {}",
                        attempt + 1,
                        e,
                        &json_str.chars().take(300).collect::<String>()
                    );
                }
            }
        }

        Err(format!(
            "[Ingest Step2] 3次尝试均失败. 最后错误: {}",
            last_error.unwrap_or_default()
        )
        .into())
    }

    // ==================== LitSeg Step 3: 叙事事件提取 ====================

    /// Step 3: LitSeg 叙事事件提取 — 从文本中提取推动情节发展的关键事件
    async fn extract_narrative_events(
        &self,
        content: &IngestContent,
        analysis: &ContentAnalysis,
        cancel: Option<&CancellationToken>,
    ) -> Result<Vec<NarrativeEvent>, Box<dyn std::error::Error>> {
        if let Some(token) = cancel {
            if token.is_cancelled() {
                return Err("ingest cancelled before extract_narrative_events".into());
            }
        }

        // 构建提示词
        let characters: Vec<String> = analysis
            .entities
            .iter()
            .filter(|e| e.entity_type == "Character")
            .map(|e| e.name.clone())
            .collect();

        // v0.19.0: 从 PromptRegistry 读取提示词模板
        let prompt_text = if let Some(ref pool) = self.pool {
            if let Ok(tpl) =
                crate::prompts::registry::resolve_prompt(pool, "narrative_event_extraction")
            {
                let mut result = tpl;
                result = result.replace("{{characters}}", &characters.join(", "));
                result = result.replace("{{prior_events}}", "无");
                result = result.replace("{{content}}", &content.text);
                result
            } else {
                Self::fallback_narrative_event_extraction_prompt(&characters, &content.text)
            }
        } else {
            Self::fallback_narrative_event_extraction_prompt(&characters, &content.text)
        };

        let mut last_error: Option<String> = None;
        for _attempt in 0..3 {
            if let Some(token) = cancel {
                if token.is_cancelled() {
                    return Err("ingest cancelled during extract_narrative_events".into());
                }
            }

            let mut current_prompt = prompt_text.clone();
            if let Some(ref err) = last_error {
                current_prompt.push_str(&format!(
                    "\n\n【修正要求】之前输出存在问题: {}。请务必修正后，仅输出合法的JSON数组，不要添加任何markdown代码块标记。",
                    err
                ));
            }

            let response = self
                .llm_service
                .ingest_generate(
                    TaskType::Analysis,
                    current_prompt,
                    None,
                    None,
                    Some("记忆-叙事事件提取"),
                )
                .await?;
            let json_str = match crate::narrative::extract_and_sanitize_json(&response.content) {
                Ok(s) => s,
                Err(e) => {
                    last_error = Some(format!("JSON提取失败: {}", e));
                    continue;
                }
            };

            match serde_json::from_str::<Vec<NarrativeEventExtraction>>(&json_str) {
                Ok(extractions) => {
                    let events = self.convert_to_narrative_events(extractions, content);
                    return Ok(events);
                }
                Err(e) => {
                    last_error = Some(format!("JSON解析失败: {}", e));
                    continue;
                }
            }
        }

        Err(format!(
            "[Ingest Step3] 3次尝试均失败. 最后错误: {}",
            last_error.unwrap_or_default()
        )
        .into())
    }

    /// v0.19.0: 叙事事件提取的 fallback 提示词（当 PromptRegistry 不可用时）
    fn fallback_narrative_event_extraction_prompt(characters: &[String], content: &str) -> String {
        format!(
            "你是一个专业的叙事分析专家。你的任务是从小说文本中提取推动情节发展的关键事件。\n\n\
            分析标准：\n\
            1. 「有效事件」= 真正推动情节发展的关键节点，不是过渡性描述\n\
            2. 事件强度（0.0-1.0）反映对后续情节的影响程度\n\
            3. 如果角色发生内在改变（信念、态度、关系本质），标记为角色弧光\n\
            4. 伏笔埋设和回收是独立事件，即使在同一场景中\n\
            5. 保持与已有事件链的因果一致性\n\n\
            输出 JSON 格式的事件数组。\n\n\
            【角色列表】\n{}\n\n\
            【已有事件链（前序）】\n无\n\n\
            【当前文本】\n{}\n\n\
            请输出 JSON 格式的事件数组，每个事件包含：\n\
            - event_type: 事件类型（introduction/turning_point/climax/resolution/revelation/conflict_eruption/character_arc/foreshadow_setup/foreshadow_payoff/transition）\n\
            - intensity: 事件强度（0.0-1.0）\n\
            - sentiment: 情感极性（-1.0 到 +1.0）\n\
            - description: 事件描述（20-50字）\n\
            - involved_character_ids: 涉及的角色 ID 数组\n\
            - conflict_types: 涉及的冲突类型数组\n\n\
            只输出 JSON，不要其他文字。",
            characters.join(", "),
            content
        )
    }

    /// 将 LLM 提取结果转换为 NarrativeEvent
    fn convert_to_narrative_events(
        &self,
        extractions: Vec<NarrativeEventExtraction>,
        content: &IngestContent,
    ) -> Vec<NarrativeEvent> {
        extractions
            .into_iter()
            .enumerate()
            .map(|(idx, ext)| NarrativeEvent {
                id: format!("nev_{}_{}", content.story_id, idx),
                story_id: content.story_id.clone(),
                chapter_number: 0, // 由调用方填充
                scene_id: content.scene_id.clone(),
                event_type: ext.event_type,
                intensity: ext.intensity.clamp(0.0, 1.0),
                sentiment: ext.sentiment.clamp(-1.0, 1.0),
                description: ext.description,
                involved_character_ids: ext.involved_character_ids,
                conflict_types: ext
                    .conflict_types
                    .iter()
                    .filter_map(|c| crate::db::ConflictType::from_str(c).ok())
                    .collect(),
                preceding_event_id: None,
                following_event_id: None,
                act_number: 1,
                position_in_act: 1,
                created_at: Local::now(),
            })
            .collect()
    }

    /// 构建事件因果链 — 基于事件类型和描述推断前后关系
    pub fn build_event_chain(events: &mut [NarrativeEvent]) {
        if events.len() < 2 {
            return;
        }

        // 按事件类型排序：introduction -> foreshadow_setup -> conflict_eruption
        // -> turning_point -> climax -> resolution -> foreshadow_payoff
        let type_order = |et: &EventType| match et {
            EventType::Introduction => 0,
            EventType::ForeshadowSetup => 1,
            EventType::Transition => 2,
            EventType::ConflictEruption => 3,
            EventType::CharacterArc => 4,
            EventType::TurningPoint => 5,
            EventType::Revelation => 6,
            EventType::Climax => 7,
            EventType::Resolution => 8,
            EventType::ForeshadowPayoff => 9,
        };

        // 按类型顺序排序（稳定排序保留原始顺序）
        events.sort_by_key(|e| type_order(&e.event_type));

        // 建立因果链
        for i in 0..events.len() - 1 {
            let next_id = events[i + 1].id.clone();
            events[i].following_event_id = Some(next_id);
            let prev_id = events[i].id.clone();
            events[i + 1].preceding_event_id = Some(prev_id);
        }
    }

    /// 保存叙事事件到数据库 — 融合后：直接更新 scenes 表的 narrative 字段
    fn save_narrative_events(&self, events: &[NarrativeEvent]) -> Result<(), rusqlite::Error> {
        let Some(pool) = &self.pool else {
            return Ok(());
        };
        let conn = pool
            .get()
            .map_err(|e| rusqlite::Error::InvalidParameterName(e.to_string()))?;

        for event in events {
            let scene_id = match &event.scene_id {
                Some(id) => id,
                None => continue,
            };

            let event_types_json = serde_json::to_string(&[event.event_type.to_string()])
                .unwrap_or_else(|_| "[]".to_string());
            let result = conn.execute(
                "UPDATE scenes SET
                    narrative_intensity = ?2,
                    narrative_sentiment = ?3,
                    narrative_event_types = ?4,
                    narrative_preceding_scene_id = ?5,
                    narrative_following_scene_id = ?6,
                    act_number = ?7,
                    position_in_act = ?8
                 WHERE id = ?1",
                params![
                    scene_id,
                    event.intensity,
                    event.sentiment,
                    event_types_json,
                    event.preceding_event_id.as_ref().map(|s| s.as_str()),
                    event.following_event_id.as_ref().map(|s| s.as_str()),
                    event.act_number,
                    event.position_in_act,
                ],
            );

            if let Err(e) = result {
                log::warn!(
                    "[Ingest] 更新场景叙事字段失败 (scene_id={}): {}",
                    scene_id,
                    e
                );
            }
        }
        Ok(())
    }

    /// 将分析阶段提取的伏笔持久化到 foreshadowing_tracker。
    ///
    /// 接通审计报告 P0-1：续写中隐含埋设的伏笔此前只在内存中分析，
    /// 从不写入 foreshadowing_tracker，导致回收账本不完整、
    /// 后续续写的"待回收/逾期伏笔"提示会漏报。
    ///
    /// 仅注册 type_=setup 的伏笔（status=setup）。
    /// payoff 类型表示此处回收了既有伏笔，需按 related_to 模糊匹配既有记录
    /// 再 mark_payoff，但匹配不可靠，故暂不自动回收，留给用户/审计确认。
    /// 按 (story_id, content) 去重，防止同一伏笔重复登记。
    fn persist_foreshadowings(
        &self,
        foreshadowings: &[Foreshadowing],
        content: &IngestContent,
    ) -> Result<(), rusqlite::Error> {
        let Some(pool) = &self.pool else {
            return Ok(());
        };
        if foreshadowings.is_empty() {
            return Ok(());
        }
        let conn = pool
            .get()
            .map_err(|e| rusqlite::Error::InvalidParameterName(e.to_string()))?;

        let mut registered = 0usize;
        for fs in foreshadowings {
            // 仅追踪"埋下"型伏笔
            if fs.type_ != "setup" {
                continue;
            }
            // v0.62.0 P2-C：单次 ingest
            // 自动新建上限，防伏笔爆炸（对齐外部项目经验）
            if registered >= MAX_NEW_FORESHADOWINGS_PER_INGEST {
                log::info!(
                    "[Ingest] 伏笔自动登记达到上限 {}，其余留给人工确认 (story_id={})",
                    MAX_NEW_FORESHADOWINGS_PER_INGEST,
                    content.story_id
                );
                break;
            }
            let trimmed = fs.content.trim();
            if trimmed.is_empty() {
                continue;
            }

            // 去重：同一 story 下已有相同 content 的 setup 伏笔则跳过
            let exists: bool = conn
                .query_row(
                    "SELECT COUNT(*) > 0 FROM foreshadowing_tracker \
                     WHERE story_id = ?1 AND content = ?2 AND status = 'setup'",
                    params![&content.story_id, trimmed],
                    |row| row.get(0),
                )
                .unwrap_or(false);
            if exists {
                continue;
            }

            let id = uuid::Uuid::new_v4().to_string();
            let now = chrono::Local::now().to_rfc3339();
            // importance 默认 5（中等），无 LLM 显式重要性评分时保守取值
            let importance = 5_i32;
            // v0.62.0 P2-C：证据锚定——记录埋设处的原文摘录（供复核与定位）
            let evidence = {
                let text = fs.evidence.trim();
                if text.is_empty() {
                    None
                } else {
                    Some(text.to_string())
                }
            };
            conn.execute(
                "INSERT INTO foreshadowing_tracker \
                 (id, story_id, content, setup_scene_id, status, importance, evidence, created_at) \
                 VALUES (?1, ?2, ?3, ?4, 'setup', ?5, ?6, ?7)",
                params![
                    &id,
                    &content.story_id,
                    trimmed,
                    content.scene_id.as_ref().map(|s| s.as_str()),
                    importance,
                    evidence,
                    now,
                ],
            )?;
            registered += 1;
        }

        if registered > 0 {
            log::info!(
                "[Ingest] 自动登记 {} 条伏笔到 foreshadowing_tracker (story_id={})",
                registered,
                content.story_id
            );
        }
        Ok(())
    }

    /// 将分析阶段提取的 Character 实体属性写入 character_states 表。
    ///
    /// 接通审计报告 P0-2：此前 character_states
    /// 表运行时为空（有人读、无人写）， 导致 build_writer_prompt
    /// 的【角色当前状态】段永远为空， 续写 LLM 看不到角色当前的位置/情绪/
    /// 目标。
    ///
    /// 从 AnalyzedEntity.attributes（serde_json::Value 对象）中提取
    /// location/mood/emotion/goal 等字段，按角色名匹配 characters 表得到
    /// character_id， 再 INSERT OR REPLACE 到 character_states。
    fn persist_character_states(
        &self,
        entities: &[AnalyzedEntity],
        content: &IngestContent,
    ) -> Result<(), rusqlite::Error> {
        let Some(pool) = &self.pool else {
            return Ok(());
        };
        let characters: Vec<AnalyzedEntity> = entities
            .iter()
            .filter(|e| e.entity_type.eq_ignore_ascii_case("Character"))
            .cloned()
            .collect();
        if characters.is_empty() {
            return Ok(());
        }
        let conn = pool
            .get()
            .map_err(|e| rusqlite::Error::InvalidParameterName(e.to_string()))?;

        let mut updated = 0usize;
        let now = chrono::Local::now().to_rfc3339();
        for ch in &characters {
            let name = ch.name.trim();
            if name.is_empty() {
                continue;
            }
            // 按名称匹配 characters 表，得到 character_id
            let character_id: Option<String> = conn
                .query_row(
                    "SELECT id FROM characters WHERE story_id = ?1 AND name = ?2",
                    params![&content.story_id, name],
                    |row| row.get(0),
                )
                .ok();
            let Some(character_id) = character_id else {
                continue; // 实体名未在 characters 表登记，跳过
            };

            // 从 attributes JSON 提取位置/情绪/目标
            let attrs = &ch.attributes;
            let location = json_str_field(attrs, &["location", "current_location", "位置"]);
            let emotion = json_str_field(attrs, &["mood", "emotion", "current_emotion", "情绪"]);
            let goal = json_str_field(attrs, &["goal", "active_goal", "目标"]);

            // INSERT OR REPLACE：保留既有 secrets/arc_progress（COALESCE 回填）
            conn.execute(
                "INSERT OR REPLACE INTO character_states (
                    id, story_id, character_id, current_location, current_emotion,
                    active_goal, secrets_known, secrets_unknown, arc_progress, last_updated
                ) VALUES (
                    COALESCE((SELECT id FROM character_states WHERE character_id = ?1), ?2),
                    ?3, ?1, ?4, ?5, ?6,
                    COALESCE((SELECT secrets_known FROM character_states WHERE character_id = ?1), '[]'),
                    COALESCE((SELECT secrets_unknown FROM character_states WHERE character_id = ?1), '[]'),
                    COALESCE((SELECT arc_progress FROM character_states WHERE character_id = ?1), 0.0),
                    ?7
                )",
                params![
                    &character_id,
                    uuid::Uuid::new_v4().to_string(),
                    &content.story_id,
                    location,
                    emotion,
                    goal,
                    now,
                ],
            )?;
            // P1：把本段抽到的 mood 折成 12 维情绪状态，写入情感回路表，
            // 供下一拍压力场读取。用同一连接，避免嵌套 pool.get
            // 造成测试池死锁。
            if let Some(ref emo_text) = emotion {
                let vector = crate::emotion_circuit::EmotionVector::from_text(emo_text);
                if !vector.is_zero() {
                    let chapter_number: Option<i32> = content.scene_id.as_deref().and_then(|sid| {
                        conn.query_row(
                            "SELECT sequence_number FROM scenes WHERE id = ?1",
                            [sid],
                            |row| row.get(0),
                        )
                        .ok()
                    });
                    let cause_event: String = content.text.chars().take(80).collect();
                    let vector_json =
                        serde_json::to_string(&vector).unwrap_or_else(|_| "{}".to_string());
                    let _ = conn.execute(
                        "INSERT INTO character_emotion_states \
                         (id, story_id, character_id, scene_id, chapter_number, beat_index, \
                          vector_json, intensity, active_goal, defense, cause_event, source, created_at) \
                         VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, ?8, NULL, ?9, 'ingest', ?10)",
                        params![
                            uuid::Uuid::new_v4().to_string(),
                            &content.story_id,
                            &character_id,
                            content.scene_id,
                            chapter_number,
                            vector_json,
                            vector.dominant().1,
                            goal,
                            cause_event,
                            now,
                        ],
                    );
                }
            }
            updated += 1;
        }

        if updated > 0 {
            log::info!(
                "[Ingest] 更新 {} 个角色状态到 character_states (story_id={})",
                updated,
                content.story_id
            );
        }
        Ok(())
    }

    /// 转换为数据库实体模型，并生成嵌入向量
    fn convert_entities(&self, profiles: &[EntityProfile], content: &IngestContent) -> Vec<Entity> {
        profiles
            .iter()
            .map(|profile| {
                // 生成实体嵌入
                let embedding = self.generate_entity_embedding(profile);

                Entity {
                    id: uuid::Uuid::new_v4().to_string(),
                    story_id: content.story_id.clone(),
                    name: profile.name.clone(),
                    entity_type: profile.entity_type.clone(),
                    attributes: profile.attributes.clone(),
                    embedding,
                    first_seen: Local::now(),
                    last_updated: Local::now(),
                    confidence_score: None,
                    access_count: 0,
                    last_accessed: None,
                    is_archived: false,
                    archived_at: None,

                    source: None,
                    is_auto_generated: None,
                }
            })
            .collect()
    }

    /// 为单个实体生成嵌入向量
    fn generate_entity_embedding(&self, profile: &EntityProfile) -> Option<Vec<f32>> {
        // 将 serde_json::Value 转换为 HashMap
        let attributes: HashMap<String, serde_json::Value> = match &profile.attributes {
            serde_json::Value::Object(map) => {
                map.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
            }
            _ => HashMap::new(),
        };

        let request = EntityEmbeddingRequest {
            entity_id: profile.name.clone(), // 临时ID
            name: profile.name.clone(),
            description: Some(profile.description.clone()),
            entity_type: profile.entity_type.to_string(),
            attributes,
        };

        match embed_entity(&request) {
            Ok(embedding) => {
                log::debug!("Generated embedding for entity: {}", profile.name);
                Some(embedding)
            }
            Err(e) => {
                log::warn!(
                    "Failed to generate embedding for entity {}: {}",
                    profile.name,
                    e
                );
                None
            }
        }
    }

    /// 转换为数据库关系模型，使用实体链接后的ID
    fn convert_relations(
        &self,
        profiles: &[RelationProfile],
        content: &IngestContent,
        name_to_id: &std::collections::HashMap<String, String>,
    ) -> Vec<Relation> {
        profiles
            .iter()
            .filter_map(|profile| {
                let source_id = name_to_id.get(&profile.source)?;
                let target_id = name_to_id.get(&profile.target)?;
                Some(Relation {
                    id: uuid::Uuid::new_v4().to_string(),
                    story_id: content.story_id.clone(),
                    source_id: source_id.clone(),
                    target_id: target_id.clone(),
                    relation_type: profile.relation_type.clone(),
                    strength: profile.strength,
                    evidence: vec![content.source.clone()],
                    first_seen: Local::now(),
                    confidence_score: None,
                })
            })
            .collect()
    }

    /// 查询 story_id 下的现有实体（用于实体链接去重）
    async fn load_existing_entities(
        &self,
        story_id: &str,
    ) -> Result<Vec<Entity>, Box<dyn std::error::Error>> {
        let Some(pool) = &self.pool else {
            return Ok(vec![]);
        };
        let pool = pool.clone();
        let story_id = story_id.to_string();

        let entities = tokio::task::spawn_blocking(move || {
            let conn = pool
                .get()
                .map_err(|e| rusqlite::Error::InvalidParameterName(e.to_string()))?;
            let mut stmt = conn.prepare(
                "SELECT id, story_id, name, entity_type, attributes, embedding, first_seen, \
                 last_updated FROM kg_entities WHERE story_id = ?1",
            )?;
            let rows = stmt.query_map([&story_id], |row| {
                let entity_type_str: String = row.get(3)?;
                let entity_type =
                    EntityType::from_str(&entity_type_str).unwrap_or(EntityType::Character);
                let attributes_str: String = row.get(4).unwrap_or_default();
                let attributes =
                    serde_json::from_str(&attributes_str).unwrap_or(serde_json::Value::Null);
                let embedding_bytes: Option<Vec<u8>> = row.get(5)?;
                let embedding = embedding_bytes.map(|bytes| {
                    bytes
                        .chunks_exact(4)
                        .map(|b| f32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
                        .collect()
                });

                Ok(Entity {
                    id: row.get(0)?,
                    story_id: row.get(1)?,
                    name: row.get(2)?,
                    entity_type,
                    attributes,
                    embedding,
                    first_seen: row.get(6)?,
                    last_updated: row.get(7)?,
                    confidence_score: None,
                    access_count: 0,
                    last_accessed: None,
                    is_archived: false,
                    archived_at: None,

                    source: None,
                    is_auto_generated: None,
                })
            })?;
            let result: Result<Vec<_>, _> = rows.collect();
            result
        })
        .await
        .map_err(|e| format!("spawn_blocking failed: {}", e))??;

        Ok(entities)
    }

    /// 查询 story 下的别称 → 规范名映射（`character_aliases` 指向
    /// `characters`）。作者改名后旧称呼登记为别称，这里用它把旧称呼在
    /// 实体链接阶段接回本人，避免旧名重新长出一个幻影角色。
    async fn load_alias_canonical_names(
        &self,
        story_id: &str,
    ) -> Result<std::collections::HashMap<String, String>, Box<dyn std::error::Error>> {
        let Some(pool) = &self.pool else {
            return Ok(std::collections::HashMap::new());
        };
        let pool = pool.clone();
        let story_id = story_id.to_string();

        let map = tokio::task::spawn_blocking(move || {
            let conn = pool
                .get()
                .map_err(|e| rusqlite::Error::InvalidParameterName(e.to_string()))?;
            let mut stmt = conn.prepare(
                "SELECT ca.alias, c.name FROM character_aliases ca \
                 JOIN characters c ON c.id = ca.character_id \
                 WHERE ca.story_id = ?1",
            )?;
            let rows = stmt.query_map([&story_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            let result: Result<std::collections::HashMap<_, _>, _> = rows.collect();
            result
        })
        .await
        .map_err(|e| format!("spawn_blocking failed: {}", e))??;

        Ok(map)
    }

    /// 实体链接：按名称去重，合并属性，返回 (去重后实体列表, name -> final_id
    /// 映射)
    async fn link_entities(
        &self,
        new_entities: Vec<Entity>,
        story_id: &str,
    ) -> Result<(Vec<Entity>, std::collections::HashMap<String, String>), Box<dyn std::error::Error>>
    {
        let existing = self.load_existing_entities(story_id).await?;
        let alias_names = self.load_alias_canonical_names(story_id).await?;

        let mut final_entities = Vec::new();
        let mut name_to_id: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();

        for new_entity in new_entities {
            // 先按精确名匹配；未命中再看别称表，把旧称呼接回规范名实体。
            let matched = existing
                .iter()
                .find(|e| e.name == new_entity.name)
                .or_else(|| {
                    alias_names
                        .get(&new_entity.name)
                        .and_then(|canonical| existing.iter().find(|e| &e.name == canonical))
                });
            if let Some(existing_entity) = matched {
                // 命中已有实体：复用ID，合并属性，保留最新嵌入
                name_to_id.insert(new_entity.name.clone(), existing_entity.id.clone());
                let merged_attrs =
                    merge_json_objects(&existing_entity.attributes, &new_entity.attributes);
                final_entities.push(Entity {
                    id: existing_entity.id.clone(),
                    story_id: new_entity.story_id,
                    // 别称命中时保留规范名，避免 upsert 把实体改回旧称呼
                    name: existing_entity.name.clone(),
                    entity_type: new_entity.entity_type,
                    attributes: merged_attrs,
                    embedding: new_entity
                        .embedding
                        .or_else(|| existing_entity.embedding.clone()),
                    first_seen: existing_entity.first_seen,
                    last_updated: Local::now(),
                    confidence_score: new_entity
                        .confidence_score
                        .or(existing_entity.confidence_score),
                    access_count: existing_entity.access_count,
                    last_accessed: existing_entity.last_accessed,
                    is_archived: existing_entity.is_archived,
                    archived_at: existing_entity.archived_at,

                    source: None,
                    is_auto_generated: None,
                });
            } else {
                // 新实体
                name_to_id.insert(new_entity.name.clone(), new_entity.id.clone());
                final_entities.push(new_entity);
            }
        }

        Ok((final_entities, name_to_id))
    }
}

/// 合并两个 JSON 对象，overlay 覆盖 base 中的同名字段。
///
/// 唯一的例外：base 已有非空值时，overlay 的空值（空串 / null / 空数组 /
/// 空对象）不覆盖。角色编辑后的 ingest 可能对作者刚填的字段返回空串，
/// 直接覆盖会把用户输入抹掉；非空的新值仍然照常刷新。
fn merge_json_objects(base: &serde_json::Value, overlay: &serde_json::Value) -> serde_json::Value {
    match (base, overlay) {
        (serde_json::Value::Object(base_map), serde_json::Value::Object(overlay_map)) => {
            let mut result = base_map.clone();
            for (k, v) in overlay_map.iter() {
                let should_write = match result.get(k) {
                    None => true,
                    Some(existing) => !value_is_empty(v) || value_is_empty(existing),
                };
                if should_write {
                    result.insert(k.clone(), v.clone());
                }
            }
            serde_json::Value::Object(result)
        }
        _ => overlay.clone(),
    }
}

fn value_is_empty(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => true,
        serde_json::Value::String(s) => s.trim().is_empty(),
        serde_json::Value::Array(a) => a.is_empty(),
        serde_json::Value::Object(o) => o.is_empty(),
        _ => false,
    }
}

/// 从 JSON 对象中按候选键名提取第一个非空字符串值。
/// 用于从 AnalyzedEntity.attributes 提取 location/mood/goal 等字段，
/// 兼容 LLM 返回的不同键名拼写。
fn json_str_field(value: &serde_json::Value, keys: &[&str]) -> Option<String> {
    let obj = value.as_object()?;
    for key in keys {
        if let Some(v) = obj.get(*key) {
            if let Some(s) = v.as_str() {
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    None
}

/// 验证 ContentAnalysis 的结构有效性
fn validate_content_analysis(analysis: &ContentAnalysis) -> Result<(), String> {
    let valid_types = [
        "Character",
        "Location",
        "Item",
        "Organization",
        "Concept",
        "Event",
    ];
    for (i, entity) in analysis.entities.iter().enumerate() {
        if entity.name.trim().is_empty() {
            return Err(format!("Entity[{}]: name is empty", i));
        }
        if !valid_types.contains(&entity.entity_type.as_str()) {
            return Err(format!(
                "Entity[{}]: invalid entity_type '{}', expected one of {:?}",
                i, entity.entity_type, valid_types
            ));
        }
    }
    for (i, rel) in analysis.relationships.iter().enumerate() {
        if rel.source.trim().is_empty() || rel.target.trim().is_empty() {
            return Err(format!("Relation[{}]: source or target is empty", i));
        }
        if rel.relation_type.trim().is_empty() {
            return Err(format!("Relation[{}]: relation_type is empty", i));
        }
        if rel.strength < 0.0 || rel.strength > 1.0 {
            return Err(format!(
                "Relation[{}]: strength {} out of range [0,1]",
                i, rel.strength
            ));
        }
    }
    for (i, event) in analysis.events.iter().enumerate() {
        if event.description.trim().is_empty() {
            return Err(format!("Event[{}]: description is empty", i));
        }
        if event.importance < 1 || event.importance > 10 {
            return Err(format!(
                "Event[{}]: importance {} out of range [1,10]",
                i, event.importance
            ));
        }
    }
    Ok(())
}

/// 验证 GeneratedKnowledge 的结构有效性
fn validate_generated_knowledge(knowledge: &GeneratedKnowledge) -> Result<(), String> {
    for (i, entity) in knowledge.entities.iter().enumerate() {
        if entity.name.trim().is_empty() {
            return Err(format!("EntityProfile[{}]: name is empty", i));
        }
        if entity.importance < 1 || entity.importance > 10 {
            return Err(format!(
                "EntityProfile[{}]: importance {} out of range [1,10]",
                i, entity.importance
            ));
        }
    }
    for (i, rel) in knowledge.relations.iter().enumerate() {
        if rel.source.trim().is_empty() || rel.target.trim().is_empty() {
            return Err(format!("RelationProfile[{}]: source or target is empty", i));
        }
        if rel.strength < 0.0 || rel.strength > 1.0 {
            return Err(format!(
                "RelationProfile[{}]: strength {} out of range [0,1]",
                i, rel.strength
            ));
        }
    }
    for (i, event) in knowledge.events.iter().enumerate() {
        if event.title.trim().is_empty() {
            return Err(format!("EventProfile[{}]: title is empty", i));
        }
        if event.importance < 1 || event.importance > 10 {
            return Err(format!(
                "EventProfile[{}]: importance {} out of range [1,10]",
                i, event.importance
            ));
        }
    }
    Ok(())
}

/// LitSeg 叙事事件提取 — LLM 响应结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NarrativeEventExtraction {
    pub event_type: EventType,
    pub intensity: f32,
    pub sentiment: f32,
    pub description: String,
    pub involved_character_ids: Vec<String>,
    pub conflict_types: Vec<String>,
}

/// Ingest结果
#[derive(Debug, Clone)]
pub struct IngestResult {
    pub analysis: ContentAnalysis,
    pub knowledge: GeneratedKnowledge,
    pub entities: Vec<Entity>,
    pub relations: Vec<Relation>,
    /// LitSeg: 叙事事件提取结果
    pub narrative_events: Vec<NarrativeEvent>,
}

// =============================================================================
// v0.73.0：同内容 ingest 结果缓存（消除重复走链）
// =============================================================================
//
// 同一章正文会被两条后台路径各 ingest 一次：续写后的「资产回流」
// （`agency::continue_loop::run_asset_ingest`，source=`agency:scene:*`）与
// 停笔 30s 后的自动提交（`SceneCommitService::run_kg_ingest`，
// source=`chapter:*`）。此前两次都要完整跑「分析 → 生成知识 → 叙事事件」
// 三次 LLM 调用（各最多 3 次重试），而这些 LLM 调用还共享全局单槽
// `BACKGROUND_LLM_SEMAPHORE`——一次重复就是最长 9 次串行调用。
//
// 正文指纹相同的第二次 ingest 直接复用第一次的结果：调用方拿到的
// analysis/entities/relations/narrative_events 与重新跑一次等价，但 0 次 LLM。
// 缓存只在**成功**后写入、TTL 到期或超过容量即淘汰；正文一变指纹就不同，
// 天然不会复用旧结果。关系证据标记沿用首次调用的 source（`agency:scene:*`
// 或 `chapter:*`）——两种标记都会被场景编辑的撤回路径同时匹配
// （`relation_retract` 的 stale_markers），语义不变。

/// 缓存条数上限（每条约几 KB；超出淘汰最旧）。
const INGEST_CACHE_CAP: usize = 16;
/// 缓存有效期：覆盖「续写 → 30s 提交」窗口，且不让隔夜的旧结果留存。
const INGEST_CACHE_TTL: Duration = Duration::from_secs(900);

struct CachedIngest {
    story_id: String,
    hash: u64,
    stored_at: Instant,
    result: IngestResult,
}

static INGEST_RESULT_CACHE: Lazy<Mutex<Vec<CachedIngest>>> = Lazy::new(|| Mutex::new(Vec::new()));

/// FNV-1a 64：正文去首尾空白后的指纹（变一字节即不同）。
pub fn ingest_text_hash(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.trim().as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// 查缓存：同一故事 + 同一正文指纹在 TTL 内已成功 ingest → 返回结果副本。
pub fn ingest_result_cache_lookup(story_id: &str, text: &str) -> Option<IngestResult> {
    if text.trim().is_empty() {
        return None;
    }
    let hash = ingest_text_hash(text);
    let mut cache = INGEST_RESULT_CACHE
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    cache.retain(|e| e.stored_at.elapsed() < INGEST_CACHE_TTL);
    cache
        .iter()
        .rev()
        .find(|e| e.story_id == story_id && e.hash == hash)
        .map(|e| e.result.clone())
}

/// 写缓存（仅成功结果；同签名旧条目先删）。
pub fn ingest_result_cache_store(story_id: &str, text: &str, result: &IngestResult) {
    if text.trim().is_empty() {
        return;
    }
    let hash = ingest_text_hash(text);
    let mut cache = INGEST_RESULT_CACHE
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    cache.retain(|e| {
        e.stored_at.elapsed() < INGEST_CACHE_TTL && !(e.story_id == story_id && e.hash == hash)
    });
    cache.push(CachedIngest {
        story_id: story_id.to_string(),
        hash,
        stored_at: Instant::now(),
        result: result.clone(),
    });
    while cache.len() > INGEST_CACHE_CAP {
        cache.remove(0);
    }
}

/// 测试/复算辅助：清空缓存（缓存是进程级，跨测试需隔离）。
pub fn clear_ingest_result_cache() {
    INGEST_RESULT_CACHE
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clear();
}

/// Ingest批次（用于批量处理）
pub struct IngestBatch {
    pub contents: Vec<IngestContent>,
}

impl IngestBatch {
    pub fn new() -> Self {
        Self { contents: vec![] }
    }

    pub fn add(&mut self, content: IngestContent) {
        self.contents.push(content);
    }

    pub async fn process(
        &self,
        pipeline: &IngestPipeline,
    ) -> Vec<Result<IngestResult, Box<dyn std::error::Error>>> {
        use futures::future::join_all;

        let futures: Vec<_> = self
            .contents
            .iter()
            .map(|content| pipeline.ingest(content))
            .collect();

        join_all(futures).await
    }
}

impl Default for IngestBatch {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connection::create_test_pool;

    // ---- v0.73.0：同内容 ingest 结果缓存（消除重复走链） ----

    /// 缓存是进程级全局：涉及 `clear_ingest_result_cache` 的用例必须串行
    /// （否则并行用例互相清空导致假红）。
    static CACHE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn sample_ingest_result() -> IngestResult {
        IngestResult {
            analysis: ContentAnalysis {
                entities: vec![],
                relationships: vec![],
                events: vec![],
                sentiment: SentimentAnalysis {
                    overall: String::new(),
                    intensity: 0.0,
                    arc: vec![],
                },
                foreshadowing: vec![],
                themes: vec![],
                world_building: None,
                scene_outline: None,
                story_delta: None,
                knowledge_updates: vec![],
                timeline_events: vec![],
                item_holdings: vec![],
            },
            knowledge: GeneratedKnowledge {
                entities: vec![],
                relations: vec![],
                events: vec![],
            },
            entities: vec![],
            relations: vec![],
            narrative_events: vec![],
        }
    }

    /// 同一故事 + 同一正文指纹命中；正文一变、换故事、空正文、
    /// 清缓存后均不命中； 同签名重复写入只留一条。（**单测试内完成**：
    /// 缓存是进程级全局， 拆成两个并行用例会互相 clear。）
    #[test]
    fn ingest_cache_round_trip_guards_and_dedupe() {
        let _guard = CACHE_TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        clear_ingest_result_cache();
        let result = sample_ingest_result();
        ingest_result_cache_store("story-a", "苏福贵把匣子推到案上。", &result);

        assert!(
            ingest_result_cache_lookup("story-a", "苏福贵把匣子推到案上。").is_some(),
            "同内容应命中"
        );
        assert!(
            ingest_result_cache_lookup("story-a", "  苏福贵把匣子推到案上。\n").is_some(),
            "首尾空白不算内容变化"
        );
        assert!(
            ingest_result_cache_lookup("story-a", "苏福贵把匣子推到案下。").is_none(),
            "正文改动一字即不得复用"
        );
        assert!(
            ingest_result_cache_lookup("story-b", "苏福贵把匣子推到案上。").is_none(),
            "跨故事不得复用"
        );

        // 空正文不入缓存
        ingest_result_cache_store("story-a", "   ", &result);
        assert!(
            ingest_result_cache_lookup("story-a", "   ").is_none(),
            "空正文不入缓存"
        );

        // 同签名重复 store 只保留最新一条（不重复堆积）
        ingest_result_cache_store("story-a", "正文", &result);
        ingest_result_cache_store("story-a", "正文", &result);
        {
            let cached = INGEST_RESULT_CACHE
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            assert_eq!(
                cached
                    .iter()
                    .filter(|e| e.story_id == "story-a" && e.hash == ingest_text_hash("正文"))
                    .count(),
                1,
                "同签名应只留一条"
            );
        }

        clear_ingest_result_cache();
        assert!(
            ingest_result_cache_lookup("story-a", "苏福贵把匣子推到案上。").is_none(),
            "清缓存后不得命中（测试隔离）"
        );
    }

    #[test]
    fn merge_json_objects_does_not_erase_existing_with_empty_overlay() {
        let base = serde_json::json!({
            "background": "档案室",
            "personality": "",
            "goals": "查清真相",
        });
        let overlay = serde_json::json!({
            "background": "",
            "personality": "冷静强势",
            "goals": null,
            "appearance": "工装",
        });
        let merged = merge_json_objects(&base, &overlay);
        assert_eq!(merged["background"], "档案室", "空值不得覆盖作者已填内容");
        assert_eq!(merged["personality"], "冷静强势", "空字段应被新值补齐");
        assert_eq!(merged["goals"], "查清真相", "null 不得覆盖已有值");
        assert_eq!(merged["appearance"], "工装", "新字段照常写入");
    }

    #[test]
    fn ingest_text_hash_is_stable_and_change_sensitive() {
        assert_eq!(ingest_text_hash("abc"), ingest_text_hash(" abc \n"));
        assert_ne!(ingest_text_hash("abc"), ingest_text_hash("abd"));
    }

    /// 改名后旧称呼登记为别称：再次 ingest 到旧名文本时，实体链接必须
    /// 复用原实体 id、保留规范名，不能重新长出一个幻影角色。
    #[tokio::test]
    async fn link_entities_reuses_canonical_entity_for_renamed_alias() {
        use chrono::Local;

        struct NoopLlm;
        #[async_trait::async_trait]
        impl IngestLlm for NoopLlm {
            async fn ingest_generate(
                &self,
                _task: TaskType,
                _prompt: String,
                _max_tokens: Option<i32>,
                _temperature: Option<f32>,
                _context_label: Option<&str>,
            ) -> Result<crate::llm::adapter::GenerateResponse, crate::error::AppError> {
                Ok(crate::llm::adapter::GenerateResponse {
                    content: r#"{"entities":[]}"#.to_string(),
                    model: "noop".to_string(),
                    tokens_used: 0,
                    cost: 0.0,
                    tool_calls: vec![],
                })
            }
        }

        let pool = create_test_pool().unwrap();
        let story = crate::db::StoryRepository::new(pool.clone())
            .create(crate::db::CreateStoryRequest {
                title: "别称链接".to_string(),
                description: None,
                genre: None,
                style_dna_id: None,
                genre_profile_id: None,
                methodology_id: None,
                reference_book_id: None,
            })
            .unwrap();
        let now = Local::now().to_rfc3339();
        let conn = pool.get().unwrap();
        conn.execute(
            "INSERT INTO kg_entities (id, story_id, name, entity_type, attributes, first_seen, \
             last_updated, is_archived) VALUES ('kg-lin', ?1, '林夏', 'Character', '{}', ?2, ?2, 0)",
            rusqlite::params![&story.id, &now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO characters (id, story_id, name, source, is_auto_generated, created_at, \
             updated_at) VALUES ('legacy-lin', ?1, '林夏', 'user_created', 0, ?2, ?2)",
            rusqlite::params![&story.id, &now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO character_aliases (id, story_id, character_id, alias, source, created_at) \
             VALUES ('alias-1', ?1, 'legacy-lin', '林琳', 'rename', ?2)",
            rusqlite::params![&story.id, &now],
        )
        .unwrap();
        drop(conn);

        let pipeline = IngestPipeline::new(NoopLlm).with_pool(pool);
        let new_entity = Entity {
            id: uuid::Uuid::new_v4().to_string(),
            story_id: story.id.clone(),
            name: "林琳".to_string(),
            entity_type: EntityType::Character,
            attributes: serde_json::json!({"background": "档案室"}),
            embedding: None,
            first_seen: Local::now(),
            last_updated: Local::now(),
            confidence_score: None,
            access_count: 0,
            last_accessed: None,
            is_archived: false,
            archived_at: None,
            source: None,
            is_auto_generated: None,
        };
        let (entities, name_to_id) = pipeline
            .link_entities(vec![new_entity], &story.id)
            .await
            .unwrap();

        assert_eq!(entities.len(), 1);
        assert_eq!(entities[0].id, "kg-lin", "必须复用原实体 id");
        assert_eq!(entities[0].name, "林夏", "保留规范名，不得被旧称呼改回");
        assert_eq!(
            name_to_id.get("林琳").map(String::as_str),
            Some("kg-lin"),
            "关系抽取按旧称呼也能挂回原实体"
        );
    }

    /// 端到端：同内容第二次 `ingest()` 命中缓存 → **0 次 LLM**；
    /// 正文一变 → 重新走链（计数上升）。
    #[tokio::test]
    async fn ingest_second_call_with_same_text_skips_llm_entirely() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        /// 计数桩：按提示词形态返回各自可解析的最小 JSON。
        struct CountingStub {
            calls: std::sync::Arc<AtomicUsize>,
        }

        #[async_trait::async_trait]
        impl super::IngestLlm for CountingStub {
            async fn ingest_generate(
                &self,
                _task: TaskType,
                prompt: String,
                _max_tokens: Option<i32>,
                _temperature: Option<f32>,
                _context_label: Option<&str>,
            ) -> Result<crate::llm::adapter::GenerateResponse, crate::error::AppError> {
                self.calls.fetch_add(1, Ordering::SeqCst);
                let content = if prompt.contains("叙事事件") || prompt.contains("事件提取")
                {
                    r#"{"events":[]}"#
                } else if prompt.contains("知识库条目") {
                    r#"{"entities":[],"relations":[],"events":[]}"#
                } else {
                    r#"{"entities":[],"relationships":[],"events":[],"sentiment":{"overall":"中性","intensity":0.3,"arc":[]}}"#
                };
                Ok(crate::llm::adapter::GenerateResponse {
                    content: content.to_string(),
                    model: "counting-stub".to_string(),
                    tokens_used: 1,
                    cost: 0.0,
                    tool_calls: vec![],
                })
            }
        }

        let _guard = CACHE_TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        clear_ingest_result_cache();
        let calls = std::sync::Arc::new(AtomicUsize::new(0));
        let pool = create_test_pool().unwrap();
        let pipeline = IngestPipeline::new(CountingStub {
            calls: calls.clone(),
        })
        .with_pool(pool.clone());
        let content = IngestContent {
            text: "苏福贵把匣子推到案上，景亲王没有看匣，只看着他。".to_string(),
            source: "test:cache".to_string(),
            story_id: "cache-story".to_string(),
            scene_id: None,
        };

        pipeline
            .ingest(&content)
            .await
            .expect("第一次 ingest 应成功");
        let first_calls = calls.load(Ordering::SeqCst);
        assert!(
            first_calls >= 3,
            "第一次应真的走链（分析/知识/事件 ≥3 次 LLM），实际 {first_calls}"
        );

        pipeline
            .ingest(&content)
            .await
            .expect("第二次 ingest 应成功");
        assert_eq!(
            calls.load(Ordering::SeqCst),
            first_calls,
            "同内容第二次 ingest 不得再调 LLM（应命中缓存）"
        );

        let mut changed = content.clone();
        changed.text = "苏福贵把匣子推到案下。".to_string();
        pipeline
            .ingest(&changed)
            .await
            .expect("改文后 ingest 应成功");
        assert!(
            calls.load(Ordering::SeqCst) > first_calls,
            "正文一变应重新走链（计数必须上升）"
        );
        clear_ingest_result_cache();
    }

    #[test]
    fn test_extract_json_from_markdown_code_block() {
        let content = "```json\n{\"title\": \"test\", \"genre\": \"科幻\"}\n```\n";
        let result = extract_json(content).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(parsed["title"], "test");
        assert_eq!(parsed["genre"], "科幻");
    }

    #[test]
    fn test_extract_json_returns_error_for_unparseable_input() {
        let content = "没有 JSON 的纯文本";
        let result = extract_json(content);
        assert!(result.is_err());
    }

    #[test]
    fn test_build_event_chain_orders_events_and_links_causally() {
        let mut events = vec![
            NarrativeEvent {
                id: "climax".to_string(),
                event_type: EventType::Climax,
                ..Default::default()
            },
            NarrativeEvent {
                id: "intro".to_string(),
                event_type: EventType::Introduction,
                ..Default::default()
            },
            NarrativeEvent {
                id: "turning".to_string(),
                event_type: EventType::TurningPoint,
                ..Default::default()
            },
        ];

        IngestPipeline::build_event_chain(&mut events);

        assert_eq!(events[0].event_type, EventType::Introduction);
        assert_eq!(events[1].event_type, EventType::TurningPoint);
        assert_eq!(events[2].event_type, EventType::Climax);
        assert_eq!(events[0].following_event_id, Some("turning".to_string()));
        assert_eq!(events[1].preceding_event_id, Some("intro".to_string()));
        assert_eq!(events[1].following_event_id, Some("climax".to_string()));
        assert_eq!(events[2].preceding_event_id, Some("turning".to_string()));
    }

    #[test]
    fn test_get_recent_jobs_returns_inserted_jobs_in_descending_order() {
        let pool = create_test_pool().unwrap();
        let story_id = "story_1";
        let conn = pool.get().unwrap();

        conn.execute(
            "INSERT INTO ingest_jobs (id, story_id, resource_type, resource_id, status, \
             created_at) VALUES (?1, ?2, 'chapter', NULL, 'pending', ?3)",
            rusqlite::params!["job_1", story_id, "2026-07-08T10:00:00Z"],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ingest_jobs (id, story_id, resource_type, resource_id, status, \
             created_at, completed_at) VALUES (?1, ?2, 'scene', 'scene_1', 'completed', ?3, ?4)",
            rusqlite::params![
                "job_2",
                story_id,
                "2026-07-08T10:05:00Z",
                "2026-07-08T10:06:00Z"
            ],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ingest_jobs (id, story_id, resource_type, resource_id, status, \
             created_at, completed_at, error_message) VALUES (?1, ?2, 'scene', 'scene_2', 'failed', \
             ?3, ?4, ?5)",
            rusqlite::params![
                "job_3",
                story_id,
                "2026-07-08T10:10:00Z",
                "2026-07-08T10:11:00Z",
                "timeout"
            ],
        )
        .unwrap();

        let jobs = IngestPipeline::get_recent_jobs(story_id, 10, &pool).unwrap();
        assert_eq!(jobs.len(), 3);
        assert_eq!(jobs[0].id, "job_3");
        assert_eq!(jobs[0].status, "failed");
        assert_eq!(jobs[0].error_message, Some("timeout".to_string()));
        assert_eq!(jobs[0].resource_id, Some("scene_2".to_string()));
        assert_eq!(jobs[1].id, "job_2");
        assert_eq!(jobs[1].status, "completed");
        assert_eq!(jobs[2].id, "job_1");
        assert_eq!(jobs[2].status, "pending");
    }

    #[test]
    fn test_get_recent_jobs_returns_empty_for_unknown_story() {
        let pool = create_test_pool().unwrap();
        let jobs = IngestPipeline::get_recent_jobs("nonexistent_story", 10, &pool).unwrap();
        assert!(jobs.is_empty());
    }

    /// v0.80.4: 真机日志「invalid type: floating point ..., expected i32」
    /// 与 `unknown variant Companion` 会让整段 KG 提取 3 次全败并回滚。
    #[test]
    fn generated_knowledge_accepts_float_and_string_integers_and_companion() {
        let json = r#"{
            "entities": [
                {"name": "陈砚", "entity_type": "Character", "importance": 8.0}
            ],
            "relations": [
                {"source": "陈砚", "target": "沈望舒", "relation_type": "Companion", "strength": 0.8}
            ],
            "events": [
                {"title": "补缺角", "description": "陈砚补档案缺角", "importance": "9"}
            ]
        }"#;
        let knowledge: GeneratedKnowledge = serde_json::from_str(json).unwrap();
        assert_eq!(knowledge.entities[0].importance, 8);
        assert!(
            matches!(knowledge.relations[0].relation_type, RelationType::Ally),
            "Companion 应归入 Ally，实际 {:?}",
            knowledge.relations[0].relation_type
        );
        assert_eq!(knowledge.events[0].importance, 9);
    }

    #[test]
    fn analyzed_entity_age_accepts_float_and_empty_string() {
        let entity: AnalyzedEntity = serde_json::from_str(r#"{"name":"陈砚","age":35.4}"#).unwrap();
        assert_eq!(entity.age, Some(35));

        let entity: AnalyzedEntity = serde_json::from_str(r#"{"name":"陈砚","age":""}"#).unwrap();
        assert_eq!(entity.age, None);
    }

    /// v0.99.31: 真机 12-02（190 章导入书）`[Ingest Step1] Attempt 1/2: JSON
    /// parse error: missing field 'sentiment'`——模型漏了这一个字段，整份
    /// 17k 字符分析被判解析失败，Step1 白跑两次 ~100s 的调用。sentiment 是
    /// 纯描述性字段，缺失时应取中性默认，而不是让整段知识抽取作废。
    #[test]
    fn content_analysis_defaults_missing_sentiment() {
        let json = r#"{
            "entities": [{"name": "周成", "entity_type": "Character"}],
            "relationships": [
                {"source": "周成", "target": "邵卫江", "relation_type": "Enemy", "strength": 0.8}
            ],
            "events": [{"description": "周成推门而入", "importance": 6}]
        }"#;
        let analysis: ContentAnalysis = serde_json::from_str(json).unwrap();
        assert_eq!(analysis.entities.len(), 1);
        assert_eq!(analysis.relationships.len(), 1);
        assert_eq!(analysis.events.len(), 1);
        assert_eq!(analysis.sentiment.overall, "中性");
        assert_eq!(analysis.sentiment.intensity, 0.5);
        assert!(analysis.sentiment.arc.is_empty());
        // 缺省默认也要能通过 Step1 的结构校验（validation 不依赖 sentiment）
        assert!(validate_content_analysis(&analysis).is_ok());
        // 显式给出的 sentiment 仍按原样解析，不被缺省覆盖
        let with_sentiment: ContentAnalysis = serde_json::from_str(
            r#"{"entities":[],"relationships":[],"events":[],
                "sentiment":{"overall":"压抑","intensity":0.9,"arc":[]}}"#,
        )
        .unwrap();
        assert_eq!(with_sentiment.sentiment.overall, "压抑");
        assert_eq!(with_sentiment.sentiment.intensity, 0.9);
    }

    /// v0.99.25: 真机日志「unknown variant `同门师兄妹`」——Step2 prompt 的
    /// `Friend/Enemy/Family/...` 会诱导模型自造类型。无法识别的类型应降级为
    /// RelatedTo，而不是让整段知识 JSON 解析失败（旧行为会白跑一轮重试）。
    ///
    /// v0.99.28: 可识别的复合/中文类型先归一化，不再一律降级。
    #[test]
    fn generated_knowledge_normalizes_relation_types_and_falls_back() {
        let json = r#"{
            "entities": [],
            "relations": [
                {"source": "周成", "target": "宋菀蘅", "relation_type": "同门师兄妹", "strength": 0.7},
                {"source": "周成", "target": "周府", "relation_type": "BelongsTo", "strength": 0.9},
                {"source": "周成", "target": "齐少杰", "relation_type": "Family/Partner", "strength": 0.8},
                {"source": "周成", "target": "三理教", "relation_type": "敌对/控制", "strength": 0.8},
                {"source": "周成", "target": "老曹", "relation_type": "同伙分账/推诿", "strength": 0.6},
                {"source": "周成", "target": "无名氏", "relation_type": "奇妙难解", "strength": 0.5}
            ],
            "events": []
        }"#;
        let knowledge: GeneratedKnowledge = serde_json::from_str(json).unwrap();
        assert!(
            matches!(knowledge.relations[0].relation_type, RelationType::Ally),
            "同门师兄妹应归入 Ally，实际 {:?}",
            knowledge.relations[0].relation_type
        );
        assert!(matches!(
            knowledge.relations[1].relation_type,
            RelationType::BelongsTo
        ));
        assert!(
            matches!(knowledge.relations[2].relation_type, RelationType::Family),
            "Family/Partner 应取 Family，实际 {:?}",
            knowledge.relations[2].relation_type
        );
        assert!(
            matches!(knowledge.relations[3].relation_type, RelationType::Enemy),
            "敌对/控制 应归入 Enemy，实际 {:?}",
            knowledge.relations[3].relation_type
        );
        assert!(
            matches!(knowledge.relations[4].relation_type, RelationType::Ally),
            "同伙分账/推诿 应归入 Ally，实际 {:?}",
            knowledge.relations[4].relation_type
        );
        assert!(
            matches!(
                knowledge.relations[5].relation_type,
                RelationType::RelatedTo
            ),
            "真正未知的类型应降级为 RelatedTo，实际 {:?}",
            knowledge.relations[5].relation_type
        );
    }

    #[test]
    fn normalize_relation_type_handles_compound_and_chinese_values() {
        // 真机 2026-11-27 Ingest Step2 实际返回值
        for (raw, expected) in [
            ("Friend/Informant", "Friend"),
            ("Negotiation/Rival", "Rival"),
            ("Ally/Informant", "Ally"),
            ("PotentialEnemy", "Enemy"),
            ("Manipulation/Use", "Uses"),
            ("仇敌", "Enemy"),
            ("合谋", "Ally"),
            ("主仆", "MemberOf"),
            ("违逆/反噬", "Contradicts"),
            ("属于", "BelongsTo"),
            ("DoctorPatient/SecretHarm", "RelatedTo"),
        ] {
            let got = normalize_relation_type(raw)
                .map(|t| t.to_string())
                .unwrap_or_else(|| "RelatedTo".to_string());
            assert_eq!(got, expected, "relation_type={raw}");
        }
    }
}
