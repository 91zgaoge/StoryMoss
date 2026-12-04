//! 续写资产按拍筛选。0 LLM、0 I/O。
//! 设计：docs/plans/2026-08-14-continue-prompt-asset-selection-design.md
//! 不改 `WriteTimeBundle::to_prompt()` 全局语义。

use crate::{
    agency::story_brief::StoryBrief,
    creative_engine::write_time_bundle::extract_redline_text,
    domain::write_time_bundle::{CoreCharacter, WriteTimeBundle},
};

pub const ADMITTED_CAP: usize = 8;
pub const OUTLINE_CHAR_CAP: usize = 1200;
pub const WORLD_CHAR_CAP: usize = 800;
pub const WORLD_CONCEPT_CHAR_CAP: usize = 400;
pub const WORLD_RULE_CAP: usize = 5;
pub const ROSTER_NAME_CAP: usize = 40;
pub const ASSET_CHAR_BUDGET: usize = 6000;
/// v0.99.1：有《前情提要》/批内账本时，资产块总预算放宽；前情提要是 protected
/// 且排在稳定区最前，确保不会被动态块挤压。
pub const ASSET_CHAR_BUDGET_WITH_MEMORY: usize = 9000;
/// v0.99.3：本地小模型 compact 模式预算（给 Qwren 等 ~4–6k prompt 留余量）。
pub const ASSET_CHAR_BUDGET_COMPACT: usize = 6000;
/// 前情提要渲染上限（与 story_brief 模块一致；由 story_brief 内部再截）。
pub const BACKSTORY_CHAR_CAP: usize = 3600;
/// compact 模式的前情提要上限（保留逐章事实，牺牲部分线索/白名单）。
pub const BACKSTORY_CHAR_CAP_COMPACT: usize = 2200;
/// 本批已续写账本上限（第 11..n-1 章一行）。
pub const BATCH_LEDGER_CHAR_CAP: usize = 1000;
/// compact 账本上限。
pub const BATCH_LEDGER_CHAR_CAP_COMPACT: usize = 600;
/// 已推进进度块上限（compact 再缩）。
pub const PROGRESS_CHAR_CAP: usize = 1600;
pub const PROGRESS_CHAR_CAP_COMPACT: usize = 900;
/// 单拍伏笔块上限：6 条 hint + 使用指令，超出截断但不整块丢弃。
pub const FORESHADOW_CHAR_CAP: usize = 900;
/// 长章双窗：开篇窗口。与 `PRIOR_TAIL_CHAR_CAP` 合计为注入上限。
pub const PRIOR_HEAD_CHAR_CAP: usize = 600;
/// 长章双窗：近文窗口（衔接用）。预算收缩时也优先保住这段。
pub const PRIOR_TAIL_CHAR_CAP: usize = 1800;
/// 节拍卡「谁必须还在场」只看章末近文，不看开篇窗口。
/// 500 字会漏掉刚写完、但仍在近段落里的债务人物；散文近文仍是 1800。
pub const PRIOR_CAST_CHAR_CAP: usize = 1500;
/// 短章整段可进时的上限（开篇+近文）。
pub const PRIOR_PROSE_CHAR_CAP: usize = PRIOR_HEAD_CHAR_CAP + PRIOR_TAIL_CHAR_CAP;
pub const CHAPTER_OUTLINE_CHAR_CAP: usize = 800;
pub const TENSION_ARC_CHAR_CAP: usize = 400;
pub const ROSTER_PREFIX: &str = "本拍未上场（禁止新编下列姓名，亦不得当主角使用）";

/// v0.99.23：生产续写/创世复用训练的写作红线。与训练版相比把「沙盒/原著」
/// 改成「故事」，其余约束（设定边界/语体/推进/承接/白名单/长程/主角/主线/
/// 章末）保持一致；训练显式指令已含 TRAINING_REDLINES 时不重复注入。
pub const PRODUCTION_WRITING_REDLINES: &str = "【故事基调与设定红线（最高优先级；违反即判定该章不合格）】\n\
1. 设定边界：只沿用世界观/故事大纲/前情提要已经出现的术法、门派、行话与器物；以「已确立设定白名单」为唯一合法名单。禁止新增前文未建立的体系性设定、异变器官、超自然规则，禁止超能力对轰。\n\
2. 语体边界：严格遵守【原文语体样本与基线】/【StyleDNA 语体基线】的叙述人称、句长、对白比例、口语颗粒与生活细节密度；叙述人称必须与原文/前文一致（原文第一人称用「我」；原文第三人称用主角姓名或「他」，不得把叙述改成第一人称「我」，对白中的「我」不受此限）；每章至少 3 处市井碎嘴、语气词或主角自嘲（可分散在对话/心理/动作里）；禁止整章冷硬侦探腔、格言式旁白、书面总结腔与翻译腔；禁止用「后槽牙/喉头一紧/发麻/发凉/酥麻/钻心/心里咯噔/后脊梁发麻」等身体反应套语替代动作与对白，同章同类不得重复；「不是……而是……」每章最多一次；比喻每章不超过 3 处，禁止铺陈式明喻连用。\n\
3. 推进边界：每章必须推进前情提要中的至少一条未结线索（或在正文中写明本章暂不收的理由），并制造至少一个可验证的状态变化（信息/关系/目标/风险/情绪）；不得整章重复上一章的地点、动作与对白；每章至少安排一次配角互动；信息必须在对抗或利益交锋中逼出，禁止用角色单向长段解说替代场面。\n\
4. 承接边界：承接锚点与上一章结尾只用于对齐现场与人物状态，禁止复制、改写或复述锚点原文；本章第一段必须写在锚点最后一句话之后发生的新动作/新信息。\n\
5. 设定白名单：只有前情提要的「已确立设定白名单」才算已有设定；AI 自己新造的名词不算既有设定，后续章节不得沿用、放大或写成规则。\n\
6. 长程边界：本批续写必须整体推进前情提要的总脉络与未结线索，不得另起新故事、新主角、新委托；每章只能在不偏离前情提要的方向上制造新事件。\n\
7. 主角身份：主角身份以名册/前情提要为准；叙述人称必须与原文一致，第三人称故事不得把主角改写成第一人称「我」；若名册标注了主角姓名，他人称该姓名/先生均指同一人，禁止把主角叫成配角姓氏，也禁止把主角姓名当成另一名配角。\n\
8. 主线边界：本章先落地【本章故事主线任务】；不得把主线事件推迟到后续章节，不得用电话、短信、转述、跟踪或事后听说替代正面场面；不得另开与故事主线平行的长期支线。\n\
9. 章末边界：只留一个具体强钩（未解动作或一句威胁），禁止电话、短信、跟踪、独白并置的多源堆叠；禁止连续两章用同一钩子模板。";

pub fn names_in_text(character_names: &[impl AsRef<str>], text: &str) -> Vec<String> {
    match_character_names(character_names, text)
}

pub const CONFLICT_VERBS: &[&str] = &["对峙", "反转", "代价", "冲突", "对打", "逼迫", "加压"];

pub fn has_conflict_verb(text: &str) -> bool {
    CONFLICT_VERBS.iter().any(|v| text.contains(v))
}

/// 2 字名 → 全名 + 阿末字；≥3 字再加末两字。禁止单字。
pub fn aliases_for(name: &str) -> Vec<String> {
    let name = name.trim();
    if name.is_empty() {
        return vec![];
    }
    let chars: Vec<char> = name.chars().collect();
    let mut out = vec![name.to_string()];
    if chars.len() >= 2 {
        if let Some(last) = chars.last() {
            let nick = format!("阿{last}");
            if nick != name {
                out.push(nick);
            }
        }
    }
    if chars.len() >= 3 {
        let last2: String = chars[chars.len() - 2..].iter().collect();
        if last2 != name {
            out.push(last2);
        }
    }
    out.retain(|s| s.chars().count() >= 2);
    out.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
    out.dedup();
    out
}

/// 最长别名优先。别名若等于另一角色全名，只归属全名角色。
pub fn match_character_names(names: &[impl AsRef<str>], text: &str) -> Vec<String> {
    let canonical: Vec<String> = names
        .iter()
        .map(|n| n.as_ref().trim().to_string())
        .filter(|n| !n.is_empty())
        .collect();
    let exact: std::collections::HashSet<&str> = canonical.iter().map(|s| s.as_str()).collect();
    let mut pairs: Vec<(usize, String, String)> = Vec::new();
    for canon in &canonical {
        for alias in aliases_for(canon) {
            if alias != *canon && exact.contains(alias.as_str()) {
                continue;
            }
            pairs.push((alias.chars().count(), alias, canon.clone()));
        }
    }
    pairs.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut hit = Vec::new();
    for (_, alias, canon) in pairs {
        if text.contains(&alias) && !hit.iter().any(|n| n == &canon) {
            hit.push(canon);
        }
    }
    hit
}

const CLIMAX_REPLAY_MARKERS: &[&str] = &[
    "行刺",
    "刺杀",
    "刺死",
    "暴起",
    "暴身而起",
    "扎进",
    "刺入",
    "短刃",
    "气绝",
];

use crate::utils::death_text::titles_of;
pub use crate::utils::death_text::{dead_names_in_text, name_is_dead_in_text};

/// 书纲 / 当前场「下一拍」是否还在要求重演近文已经写完的行刺或死亡。
pub fn node_replays_completed_climax(node: &str, shot: &str, names: &[impl AsRef<str>]) -> bool {
    if node.trim().is_empty() || !CLIMAX_REPLAY_MARKERS.iter().any(|m| node.contains(m)) {
        return false;
    }
    let dead = dead_names_in_text(names, shot);
    if dead.is_empty() {
        return false;
    }
    dead.iter()
        .any(|d| node.contains(d.as_str()) || titles_of(d).iter().any(|t| node.contains(t)))
}

/// 增量是否把已死之人再刺一次、再气绝一次。点名尸体本身不算。
pub fn increment_replays_completed_deaths(increment: &str, dead: &[impl AsRef<str>]) -> bool {
    if increment.trim().is_empty() {
        return false;
    }
    dead.iter().any(|n| {
        let name = n.as_ref();
        if name.is_empty() || !increment.contains(name) {
            return false;
        }
        increment.contains("刺入")
            || increment.contains("扎进")
            || increment.contains("气绝身亡")
            || increment.contains("登时气绝")
            || (increment.contains("头脸") && increment.contains("崩裂"))
            || increment.contains("喷溅出一片绿色")
    })
}

#[cfg(test)]
pub(crate) const WEDDING_ASSASSINATION_TAIL: &str = "\
吉时已到，礼仪主持高呼：一拜天地，苏亦铁与公主双双跪拜。礼仪主持再呼：二拜高堂，苏亦铁急忙跪下，正待低身磕头，眼角一瞥，却惊见身边的公主突然暴身而起，双臂直伸抢前，只听“滋滋滋”数声细响，公主左手射出数道红烟，瞬间将苏会山、曹元佩夫妇罩住，右手明晃晃持了一把短刃，锋芒暴闪，蛇形而上，像一条跃起攻击的毒蛇，快速准狠而又悄无声息，深深扎进了苏会山的胸口。事发突然，苏会山饶是久经沙场的老将，也只来得及用左手格挡了一下，那短刃极为锋利，连带切断了苏会山左手的四个指头。就在这电光石火之间，苏会山的右拳本能般汇聚全身功力，以雷霆万钧之势一拳击中公主，将其打得横飞而出，越过众人头上，摔在几丈之外，七窍喷血，抽搐几下，登时气绝。\
但偷袭已然得手，众目睽睽之下，只见苏会山脸上的笑容还来不及收拢就霎时凝固，即刻扭曲成了一张墨绿而狰狞的面容，随着苏会山一声闷哼，出现了极其恐怖的一幕，苏会山整个头脸皮肉猛然鼓胀崩裂开来，眼球凸出，往四周喷溅出一片绿色血雾，血肉支离破碎，有的落在地上，有的将断未断，挂在白森森的头骨上。\
大堂内外顿时乱成一团，混乱中，景亲王藏在一群贴身护卫后面惊慌失措，几个护卫大叫：“镇北王杀公主了”、“谋反啊”。苏亦铁从震惊中清醒过来，看到苏会山的尸体惨状，悲愤裂目，飞身扑上。";

/// 增量中最后出现的已知地点；与 prev 相同则 None。
pub fn detect_location_shift(
    known: &[String],
    prev: Option<&str>,
    increment: &str,
) -> Option<String> {
    let mut last: Option<(usize, String)> = None;
    for loc in known {
        let loc = loc.trim();
        if loc.is_empty() {
            continue;
        }
        if let Some(idx) = increment.rfind(loc) {
            if last.as_ref().map(|(i, _)| idx >= *i).unwrap_or(true) {
                last = Some((idx, loc.to_string()));
            }
        }
    }
    let n = last.map(|(_, s)| s)?;
    match prev.map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) if p == n => None,
        _ => Some(n),
    }
}

/// 冲突双方升 L2 全卡；其余准入者只用 L1 半卡。
pub fn l2_names_from_cast(present: &[String], parties: &[String]) -> Vec<String> {
    merge_admitted(present, parties, &[], &[])
}

/// 节拍任务文案里点到的角色名（大纲/指令/下一节点/扩张配额/逾期伏笔）。
pub fn mentioned_from_continue_tasks(
    table_names: &[impl AsRef<str>],
    chapter_outline: &str,
    instruction: &str,
    next_node: &str,
    quota_text: Option<&str>,
    overdue: &[String],
) -> Vec<String> {
    let mut blob = String::with_capacity(
        chapter_outline.len()
            + instruction.len()
            + next_node.len()
            + quota_text.map(|s| s.len()).unwrap_or(0)
            + overdue.iter().map(|s| s.len()).sum::<usize>(),
    );
    blob.push_str(chapter_outline);
    blob.push_str(instruction);
    blob.push_str(next_node);
    if let Some(q) = quota_text {
        blob.push_str(q);
    }
    for item in overdue {
        blob.push_str(item);
        blob.push('\n');
    }
    match_character_names(table_names, &blob)
}

/// 本拍录取轨迹：写进 creative_workflow.log，回答「为什么是这几人」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmissionTrace {
    pub shot_window_chars: usize,
    pub present: Vec<String>,
    pub parties: Vec<String>,
    pub mentioned: Vec<String>,
    pub rest: Vec<String>,
    pub admitted: Vec<String>,
    pub l2: Vec<String>,
    pub roster: Vec<String>,
    pub outline_in_chars: usize,
    pub outline_out_chars: usize,
}

pub fn format_admission_trace(t: &AdmissionTrace) -> String {
    fn join(names: &[String]) -> String {
        if names.is_empty() {
            "-".to_string()
        } else {
            names.join("、")
        }
    }
    format!(
        "continue_assets: shot={} present={} parties={} mentioned={} rest={} admitted={} l2={} roster={} outline={}->{}",
        t.shot_window_chars,
        join(&t.present),
        join(&t.parties),
        join(&t.mentioned),
        join(&t.rest),
        join(&t.admitted),
        join(&t.l2),
        join(&t.roster),
        t.outline_in_chars,
        t.outline_out_chars,
    )
}

pub fn emit_admission_trace(t: &AdmissionTrace) {
    log::info!("{}", format_admission_trace(t));
}

pub fn merge_admitted(
    present: &[String],
    parties: &[String],
    mentioned: &[String],
    rest: &[String],
) -> Vec<String> {
    let mut out = Vec::new();
    for src in [present, parties, mentioned, rest] {
        for n in src {
            if n.is_empty() {
                continue;
            }
            if !out.iter().any(|e| e == n) {
                out.push(n.clone());
            }
            if out.len() >= ADMITTED_CAP {
                return out;
            }
        }
    }
    out
}

pub fn truncate_chars(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        s.to_string()
    } else {
        format!("{}…（已截断）", s.chars().take(max).collect::<String>())
    }
}

pub use crate::utils::death_text::{prose_has_completed_death, strip_editor_markup};

/// 从 `scenes.outline_content` 取「章纲」——只丢掉**节拍卡块**形态的部分
/// （`【当前场大纲】` 后的 在场／冲突／情感／下一拍 槽位），其余原样保留。
///
/// v0.64.9 真机事故：卡块被回灌成【本章大纲】后，模型每拍都收到
/// 「在场：…／冲突：加压：甲 与 乙 正面对峙／下一拍：按场景结构推进…」，
/// 于是逐章重演同一个场面（第 11 章整场重演第 10 章）。
/// 但同一标记下也可能是人手写或按正文刷新的**真实场景大纲**（无槽位结构），
/// 那种必须保留——否则误伤手工大纲。
pub fn chapter_plan_from_scene_outline(outline: &str) -> String {
    match outline.find(crate::agency::beat_card::CURRENT_SCENE_OUTLINE_MARK) {
        Some(idx) if looks_like_beat_card_block(&outline[idx..]) => {
            outline[..idx].trim_end().to_string()
        }
        _ => outline.trim_end().to_string(),
    }
}

/// 标记之后是否就是节拍卡块（有 `在场：` 与 `冲突：` 槽位行）。
fn looks_like_beat_card_block(text: &str) -> bool {
    let mut has_present = false;
    let mut has_conflict = false;
    for line in text.lines() {
        let t = line.trim();
        has_present |= t.starts_with("在场：");
        has_conflict |= t.starts_with("冲突：");
        if has_present && has_conflict {
            return true;
        }
    }
    false
}

/// 该场景是否**没有章纲**（只有卡块或为空）——真机里自动分章出来的新章
/// 全是这种状态，续写因此没有章节方向（v0.64.9）。
pub fn chapter_plan_missing(scene_outline: Option<&str>) -> bool {
    scene_outline
        .map(chapter_plan_from_scene_outline)
        .map(|p| p.trim().is_empty())
        .unwrap_or(true)
}

/// 节拍卡「末段已在场」只看本拍镜头，避免开篇/章中人物被当成还在场。
pub fn prior_tail_for_cast(text: &str) -> String {
    let plain = strip_editor_markup(text);
    let n = plain.chars().count();
    if n <= PRIOR_CAST_CHAR_CAP {
        plain
    } else {
        plain.chars().skip(n - PRIOR_CAST_CHAR_CAP).collect()
    }
}

/// 当前章（Append）或最近一场（NextChapter）的前文：短章全文；
/// 长章保留开篇 + 近文，中间省略。不叠更早场次的正文。
pub fn slice_prior_prose(text: &str) -> String {
    let plain = strip_editor_markup(text);
    let n = plain.chars().count();
    if n <= PRIOR_PROSE_CHAR_CAP {
        return plain;
    }
    let head: String = plain.chars().take(PRIOR_HEAD_CHAR_CAP).collect();
    let tail: String = plain.chars().skip(n - PRIOR_TAIL_CHAR_CAP).collect();
    format!("{head}\n…（本章中间已省略）…\n{tail}")
}

/// 观察/主创把「场景规划 / 归纳提纲」写进 story_outlines 后，续写会把规划
/// 当大纲再喂回去，本地模型跟着写规划、390s 烧光前端 600s。切掉提纲，只留情节。
const OUTLINE_PLANNING_MARKERS: &[&str] = &[
    "故事大纲归纳",
    "根据提供的正文片段",
    "建议的下一场景",
    "目标 → 冲突 → 灾难",
    "目标->冲突->灾难",
    "我将按照要求的结构",
    "### 场景一",
    "### 场景二",
    "下一场景规划",
];

pub fn strip_outline_planning(raw: &str) -> String {
    let mut cut = raw.len();
    for marker in OUTLINE_PLANNING_MARKERS {
        if let Some(i) = raw.find(marker) {
            cut = cut.min(i);
        }
    }
    if cut >= raw.len() {
        return raw.to_string();
    }
    raw[..cut].trim().to_string()
}

pub fn condense_story_outline(raw: &str, next_node: &str) -> String {
    condense_story_outline_impl(raw, next_node)
}

/// 稳定前缀版：不注入、也不按 `next_node` 筛选转折点。
/// `next_node` 每拍都会变，必须移到 prompt 的变动区，否则前缀缓存在大纲块
/// 就被打断（见 `render_continue_assets` 的 stable/dynamic 排序）。
pub fn condense_story_outline_stable(raw: &str) -> String {
    condense_story_outline_impl(raw, "")
}

fn condense_story_outline_impl(raw: &str, next_node: &str) -> String {
    let raw = strip_outline_planning(raw.trim());
    let mut blocks: Vec<String> = Vec::new();
    if !raw.is_empty() {
        let mut current = String::new();
        for line in raw.lines() {
            let t = line.trim();
            if t.starts_with('【') && t.contains('】') && !current.is_empty() {
                push_unique_block(&mut blocks, current.trim().to_string());
                current.clear();
            }
            if !current.is_empty() {
                current.push('\n');
            }
            current.push_str(line);
        }
        if !current.trim().is_empty() {
            push_unique_block(&mut blocks, current.trim().to_string());
        }
        if blocks.is_empty() {
            push_unique_block(&mut blocks, raw.to_string());
        }
    }

    let mut core: Option<String> = None;
    // v0.99.15：训练的原著主线投影必须排在 core 之后、转折点之前。
    // 旧顺序把它当普通 other 块放到最后，OUTLINE_CHAR_CAP=1200 截断时
    // 先把 10 章主线任务截掉——而这正是 writer 最需要的硬约束。
    let mut projection: Option<String> = None;
    let mut turning: Vec<String> = Vec::new();
    let mut other: Vec<String> = Vec::new();
    for b in blocks {
        if b.contains("【核心冲突】") && core.is_none() {
            core = Some(b);
        } else if b.contains("【原著主线投影") && projection.is_none() {
            projection = Some(b);
        } else if b.contains("【转折点】") || b.contains("【关键转折点】") {
            if turning.len() < 3 {
                turning.push(b);
            }
        } else if !b.contains("【核心冲突】") && other.len() < 2 {
            other.push(b);
        }
    }

    if turning.len() > 1 && !next_node.trim().is_empty() {
        let overlapped: Vec<String> = turning
            .iter()
            .filter(|t| overlaps(t, next_node))
            .cloned()
            .collect();
        if !overlapped.is_empty() {
            turning = overlapped.into_iter().take(3).collect();
        }
    }

    let mut parts: Vec<String> = Vec::new();
    if let Some(c) = core {
        parts.push(c);
    }
    if let Some(p) = projection {
        parts.push(p);
    }
    parts.extend(turning);
    parts.extend(other);
    let next = next_node.trim();
    if !next.is_empty() && !parts.iter().any(|p| p.contains(next)) {
        parts.push(format!("【下一节点】{next}"));
    }
    if parts.is_empty() && !next.is_empty() {
        parts.push(next.to_string());
    }
    truncate_chars(&parts.join("\n"), OUTLINE_CHAR_CAP)
}

fn push_unique_block(blocks: &mut Vec<String>, block: String) {
    if !blocks.iter().any(|b| b == &block) {
        blocks.push(block);
    }
}

fn overlaps(a: &str, b: &str) -> bool {
    let needle: String = b.chars().filter(|c| !c.is_whitespace()).take(8).collect();
    (!needle.is_empty() && a.contains(&needle)) || (b.chars().count() >= 2 && a.contains(b.trim()))
}

pub fn build_roster(
    table_names: &[impl AsRef<str>],
    admitted: &[impl AsRef<str>],
    evidence: &str,
) -> Vec<String> {
    table_names
        .iter()
        .map(|n| n.as_ref())
        .filter(|n| !n.is_empty())
        .filter(|n| !admitted.iter().any(|a| a.as_ref() == *n))
        .filter(|n| evidence.contains(*n))
        .map(|n| n.to_string())
        .collect()
}

pub fn render_roster_line(roster: &[String]) -> String {
    if roster.is_empty() {
        return String::new();
    }
    let overflow = roster.len() > ROSTER_NAME_CAP;
    let shown = &roster[..roster.len().min(ROSTER_NAME_CAP)];
    let mut line = format!("{ROSTER_PREFIX}{}", shown.join("、"));
    if overflow {
        line.push_str("等");
    }
    line
}

pub fn filter_relationship_lines(lines: &[String], admitted: &[impl AsRef<str>]) -> Vec<String> {
    lines
        .iter()
        .filter(|line| {
            let Some((src, tgt)) = parse_relationship_ends(line) else {
                return false;
            };
            let src_ok = admitted.iter().any(|n| n.as_ref() == src);
            let tgt_ok = admitted.iter().any(|n| n.as_ref() == tgt);
            src_ok && tgt_ok
        })
        .cloned()
        .collect()
}

fn parse_relationship_ends(line: &str) -> Option<(String, String)> {
    let rest = line.trim().trim_start_matches('■').trim();
    let (left, right) = rest.split_once(" -> ")?;
    let src = left.trim().to_string();
    let tgt = right
        .split(['：', ':'])
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if src.is_empty() || tgt.is_empty() {
        None
    } else {
        Some((src, tgt))
    }
}

pub fn render_admitted_cards(chars: &[CoreCharacter], admitted: &[impl AsRef<str>]) -> String {
    render_layered_admitted_cards(chars, admitted, &[] as &[&str], false)
}

/// `full_card_names` 空 = 准入者全用 L2。否则仅名单内 L2，其余准入
/// L1。`include_l1_emotion` 为 true 时 L1 卡补一行最小情感信息（伤口/需求/
/// 内核），仅在本次续写确实有情感张力/弧光资产时开启，旧故事提示词不变。
pub fn render_layered_admitted_cards(
    chars: &[CoreCharacter],
    admitted: &[impl AsRef<str>],
    full_card_names: &[impl AsRef<str>],
    include_l1_emotion: bool,
) -> String {
    let l2_all = full_card_names.is_empty();
    let mut lines = Vec::new();
    for name in admitted {
        let Some(c) = chars.iter().find(|c| c.name == name.as_ref()) else {
            continue;
        };
        let full = l2_all || full_card_names.iter().any(|n| n.as_ref() == name.as_ref());
        lines.push(if full {
            render_one_card(c)
        } else {
            render_one_card_l1(c, include_l1_emotion)
        });
    }
    if lines.is_empty() {
        return String::new();
    }
    format!("【本拍角色（须遵循当前状态）】\n{}", lines.join("\n"))
}

fn render_one_card_l1(c: &CoreCharacter, include_emotion: bool) -> String {
    let mut parts = vec![format!("姓名：{}", c.name)];
    if let Some(ref id) = c.identity {
        parts.push(format!("身份：{}", id));
    }
    let mut state_parts = vec![];
    if let Some(ref s) = c.physical_state {
        state_parts.push(format!("身体：{}", s));
    }
    if let Some(ref s) = c.mental_state {
        state_parts.push(format!("精神：{}", s));
    }
    if let Some(ref s) = c.location {
        state_parts.push(format!("位置：{}", s));
    }
    if !state_parts.is_empty() {
        parts.push(format!("当前状态：{}", state_parts.join("，")));
    }
    if include_emotion {
        let mut emo = Vec::new();
        if let Some(ref v) = c.emotional_wound {
            if !v.trim().is_empty() {
                emo.push(format!("伤口={}", take_chars(v.trim(), 30)));
            }
        }
        if let Some(ref v) = c.emotional_need {
            if !v.trim().is_empty() {
                emo.push(format!("需求={}", take_chars(v.trim(), 30)));
            }
        }
        if let Some(ref v) = c.emotional_core {
            if !v.trim().is_empty() {
                emo.push(format!("内核={}", take_chars(v.trim(), 30)));
            }
        }
        if !emo.is_empty() {
            parts.push(format!("情感：{}", emo.join("；")));
        }
    }
    format!("- {}", parts.join(" | "))
}

pub(crate) fn render_one_card(c: &CoreCharacter) -> String {
    let mut parts = vec![format!("姓名：{}", c.name)];
    if let Some(ref id) = c.identity {
        parts.push(format!("身份：{}", id));
    }
    let mut state_parts = vec![];
    if let Some(ref s) = c.physical_state {
        state_parts.push(format!("身体：{}", s));
    }
    if let Some(ref s) = c.mental_state {
        state_parts.push(format!("精神：{}", s));
    }
    if let Some(ref s) = c.location {
        state_parts.push(format!("位置：{}", s));
    }
    if !state_parts.is_empty() {
        parts.push(format!("当前状态：{}", state_parts.join("，")));
    }
    if let Some(ref p) = c.personality {
        parts.push(format!("性格：{}", p));
    }
    if let Some(ref v) = c.emotional_core {
        parts.push(format!("情感内核：{}", v));
    }
    if let Some(ref v) = c.emotional_trigger {
        parts.push(format!("情感触发：{}", v));
    }
    if let Some(ref v) = c.emotional_wound {
        parts.push(format!("情感创伤：{}", v));
    }
    if let Some(ref v) = c.emotional_need {
        parts.push(format!("情感需求：{}", v));
    }
    format!("- {}", parts.join(" | "))
}

pub fn condense_world_setting(raw: &str, location: Option<&str>, admitted: &[String]) -> String {
    condense_world_setting_impl(raw, location, admitted)
}

/// 稳定前缀版：概念 + 核心规则按原文顺序，不按当前地点/在场角色重排。
/// 变动的“本拍相关规则”不再插入稳定区，避免每拍改写前缀。
pub fn condense_world_setting_stable(raw: &str) -> String {
    condense_world_setting_impl(raw, None, &[])
}

fn condense_world_setting_impl(raw: &str, location: Option<&str>, admitted: &[String]) -> String {
    if raw.trim().is_empty() {
        return String::new();
    }
    let mut concept = String::new();
    let mut rules: Vec<String> = Vec::new();
    let mut section = "";
    for line in raw.lines() {
        let t = line.trim();
        if t.starts_with("世界概念：") {
            section = "concept";
            concept = t.trim_start_matches("世界概念：").trim().to_string();
            continue;
        }
        if t.starts_with("核心规则：") {
            section = "rules";
            continue;
        }
        if t.starts_with("历史背景：") || t.starts_with("历史：") {
            section = "skip";
            continue;
        }
        if t.starts_with("文化与势力：") {
            section = "skip";
            continue;
        }
        match section {
            "concept" => {
                if !concept.is_empty() {
                    concept.push('\n');
                }
                concept.push_str(t);
            }
            "rules" => {
                let rule = t.trim_start_matches('-').trim();
                if !rule.is_empty() {
                    rules.push(rule.to_string());
                }
            }
            _ => {}
        }
    }
    if concept.is_empty() && rules.is_empty() {
        // 无标题时只留概念预算，避免把历史整段灌进去
        return truncate_chars(raw.trim(), WORLD_CONCEPT_CHAR_CAP);
    }
    let mut preferred: Vec<String> = Vec::new();
    let mut rest: Vec<String> = Vec::new();
    for r in rules {
        let hit_loc = location
            .map(|l| !l.is_empty() && r.contains(l))
            .unwrap_or(false);
        let hit_name = admitted.iter().any(|n| !n.is_empty() && r.contains(n));
        if hit_loc || hit_name {
            preferred.push(r);
        } else {
            rest.push(r);
        }
    }
    preferred.extend(rest);
    preferred.truncate(WORLD_RULE_CAP);

    let mut parts = Vec::new();
    if !concept.is_empty() {
        parts.push(format!(
            "世界概念：{}",
            truncate_chars(&concept, WORLD_CONCEPT_CHAR_CAP)
        ));
    }
    if !preferred.is_empty() {
        let rules_text = preferred
            .iter()
            .map(|r| format!("- {r}"))
            .collect::<Vec<_>>()
            .join("\n");
        parts.push(format!("核心规则：\n{rules_text}"));
    }
    truncate_chars(&parts.join("\n\n"), WORLD_CHAR_CAP)
}

fn take_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect()
    }
}

/// 预算收缩：普通段保标题（从头截）；【前文】保近文（从尾截，
/// 并留下「【前文】」前缀）。
fn shrink_part(s: &str, new_len: usize) -> String {
    let n = s.chars().count();
    if n <= new_len {
        return s.to_string();
    }
    const PRIOR_PREFIX: &str = "【前文】";
    if s.starts_with(PRIOR_PREFIX) {
        let prefix_n = PRIOR_PREFIX.chars().count();
        if new_len <= prefix_n {
            return PRIOR_PREFIX.chars().take(new_len).collect();
        }
        let body: String = s.chars().skip(prefix_n).collect();
        let keep = new_len - prefix_n;
        let bn = body.chars().count();
        let tail = if bn <= keep {
            body
        } else {
            body.chars().skip(bn - keep).collect()
        };
        format!("{PRIOR_PREFIX}{tail}")
    } else {
        s.chars().take(new_len).collect()
    }
}

/// `protected=true` 的段不得删光；超预算时从非保护段（通常是前文）往前截。
/// 预算收缩禁止使用带「已截断」后缀的
/// `truncate_chars`（后缀会让长度不降反升）。
pub fn apply_asset_budget(parts: &[(String, bool)]) -> String {
    apply_asset_budget_with(parts, ASSET_CHAR_BUDGET)
}

pub fn apply_asset_budget_with(parts: &[(String, bool)], budget: usize) -> String {
    let mut items: Vec<(String, bool)> = parts.to_vec();
    for _ in 0..32 {
        let joined = join_nonempty(&items);
        let n = joined.chars().count();
        if n <= budget {
            return joined;
        }
        let Some(i) = items
            .iter()
            .rposition(|(t, protected)| !*protected && !t.is_empty())
        else {
            return take_chars(&joined, budget);
        };
        let over = n - budget;
        let cur = items[i].0.chars().count();
        if cur <= over {
            items[i].0.clear();
        } else {
            let next = shrink_part(&items[i].0, cur - over);
            if next.chars().count() >= cur {
                items[i].0.clear();
            } else {
                items[i].0 = next;
            }
        }
    }
    take_chars(&join_nonempty(&items), budget)
}

fn join_nonempty(items: &[(String, bool)]) -> String {
    items
        .iter()
        .map(|(t, _)| t.as_str())
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub struct ContinueAssetsInput<'a> {
    pub bundle: &'a WriteTimeBundle,
    pub admitted: &'a [String],
    pub roster: &'a [String],
    pub location: Option<&'a str>,
    pub next_node: &'a str,
    pub chapter_outline: &'a str,
    pub progress_lines: &'a [String],
    pub prior_prose: &'a str,
    pub tension_lines: &'a [String],
    pub arc_lines: &'a [String],
    pub logline: Option<&'a str>,
    /// 空 = 准入者全 L2；非空 = 仅这些名字 L2，其余准入 L1。
    pub full_card_names: &'a [String],
    /// P0-T2/T3 连续性约束块（在场物品 / 本拍信息差 / 未公开真相），
    /// 由 `memory::continuity::render_continuity_blocks` 预渲染。
    pub continuity_blocks: &'a [String],
    /// v0.99.1：前情提要（逐章事实/未结线索/人物态/设定白名单）。
    /// 放在稳定区最前（红线之后），全量进入 writer。
    pub story_brief: Option<&'a StoryBrief>,
    /// v0.99.1：本批已续写账本（第 11..n-1 章），动态区，保住不被预算裁掉。
    pub ledger_lines: &'a [String],
    /// v0.99.3：compact 模式（本地小模型）。缩 brief/ledger/progress 与总预算。
    pub compact: bool,
}

pub fn render_continue_assets(input: &ContinueAssetsInput<'_>) -> String {
    let redline = input
        .bundle
        .contract_redlines
        .as_deref()
        .map(|raw| {
            format!(
                "【⚠️ 世界观红线（绝不可违背，违反即判定为严重错误）】\n{}",
                extract_redline_text(raw)
            )
        })
        .unwrap_or_default();

    let outline_raw = input.bundle.story_outline.as_deref().unwrap_or("");
    // 稳定区：大纲不注入下一节点，也不按下一节点筛选转折点。
    let condensed = condense_story_outline_stable(outline_raw);
    let outline = if condensed.is_empty() {
        String::new()
    } else {
        format!(
            "【故事大纲（本场景必须围绕此大纲展开，禁止偏离）】\n{}",
            condensed
        )
    };

    // v0.99.1：前情提要放在稳定区最前（红线之后、大纲之前），整批固定。
    // 这是「前 10 章逐章事实 + 未结线索 + 人物态 + 设定白名单」的唯一权威块；
    // 旧管线只注入上一章 1400 字，长程记忆为零。
    let backstory_cap = if input.compact {
        BACKSTORY_CHAR_CAP_COMPACT
    } else {
        BACKSTORY_CHAR_CAP
    };
    let backstory = input
        .story_brief
        .map(|b| b.render(backstory_cap))
        .unwrap_or_default();

    // v0.99.1：本批已续写账本（动态区）。gate∥writer 并发时调用方会把
    // n-1 的在途稿也折算成一行，保证第 n 章知道第 11..n-1 章实际发生了什么。
    let ledger_cap = if input.compact {
        BATCH_LEDGER_CHAR_CAP_COMPACT
    } else {
        BATCH_LEDGER_CHAR_CAP
    };
    let ledger = if input.ledger_lines.is_empty() {
        String::new()
    } else {
        format!(
            "【本批已续写账本（只写已发生，不写下一拍）】\n{}",
            truncate_chars(&input.ledger_lines.join("\n"), ledger_cap)
        )
    };

    let world = input
        .bundle
        .world_setting
        .as_deref()
        .map(|w| {
            let c = condense_world_setting_stable(w);
            if c.is_empty() {
                String::new()
            } else {
                format!("【世界观设定（须遵循其规则与约束，违反即判定为严重错误）】\n{c}")
            }
        })
        .unwrap_or_default();

    // v0.98.7：续写资产的 render 此前只渲染世界观/角色/大纲/前文，**从未
    // 注入 StyleDNA / style_slice**——训练报告显示 style_dna_applied=true 时
    // 文笔仍持续漂移。风格是章内稳定的写作约束，放进稳定前缀（世界观之后）。
    let style_block = {
        let mut parts: Vec<String> = Vec::new();
        if let Some(blend) = input.bundle.style_blend_text.as_deref() {
            if !blend.trim().is_empty() {
                parts.push(format!(
                    "【风格混合（多风格融合，须兼顾各成分）】\n{}",
                    truncate_chars(blend, 2400)
                ));
            }
        } else if let Some(dna) = input.bundle.style_dna_extension.as_deref() {
            if !dna.trim().is_empty() {
                parts.push(format!(
                    "【风格 DNA 六维指标（写作时必须遵循；对照句式/用词/对话/修辞）】\n{}",
                    truncate_chars(dna, 2400)
                ));
            }
        } else if let Some(summary) = input.bundle.style_dna_summary.as_deref() {
            if !summary.trim().is_empty() {
                parts.push(format!("【主导风格】{}", truncate_chars(summary, 600)));
            }
        }
        if let Some(slice) = input.bundle.style_slice.as_deref() {
            if !slice.trim().is_empty() {
                parts.push(format!(
                    "【文风片段（模仿其语感、句式与细节密度）】\n{}",
                    truncate_chars(slice, 1200)
                ));
            }
        }
        parts.join("\n\n")
    };

    // v0.79.1：把「加载了但没消费」的方法论 / 叙事策略接进稳定区。
    // 这两项章内不变，放在世界观之后、下一节点之前，不打断前缀缓存。
    let methodology = input
        .bundle
        .methodology_extension
        .as_deref()
        .map(|m| {
            format!(
                "【本章方法论（结构约束；不得违反）】\n{}",
                truncate_chars(m, 600)
            )
        })
        .unwrap_or_default();
    let quartet = input
        .bundle
        .narrative_quartet
        .as_deref()
        .map(|q| {
            format!(
                "【叙事策略（本章节奏/幕结构）】\n{}",
                truncate_chars(q, 500)
            )
        })
        .unwrap_or_default();

    // 变动区从这里开始：下一节点每拍都变，必须排在稳定文档之后。
    let next_node = {
        let n = input.next_node.trim();
        if n.is_empty() {
            String::new()
        } else {
            format!("【下一节点】{}", truncate_chars(n, 300))
        }
    };

    // 情感张力/弧光存在时，L1 卡补一行最小情感信息；没有时保持旧提示词不变。
    let include_l1_emotion = !input.tension_lines.is_empty() || !input.arc_lines.is_empty();
    let cards = render_layered_admitted_cards(
        &input.bundle.core_characters,
        input.admitted,
        input.full_card_names,
        include_l1_emotion,
    );
    let roster = render_roster_line(input.roster);
    let rels = filter_relationship_lines(&input.bundle.relationship_lines, input.admitted);
    let relationships = if rels.is_empty() {
        String::new()
    } else {
        format!(
            "【角色情感关系（真实情感，可与表面关系不一致）】\n{}\n要求：言行须与情感关系一致。",
            rels.join("\n")
        )
    };

    let conflicts = input
        .bundle
        .active_conflicts
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            format!(
                "【活跃冲突（本拍须承接，不得当已解决除非正文写明）】\n{}",
                truncate_chars(s, 400)
            )
        })
        .unwrap_or_default();
    let goals = {
        let raw = input.bundle.character_goals.as_deref().unwrap_or("");
        if raw.trim().is_empty() {
            String::new()
        } else {
            let kept: Vec<&str> = raw
                .lines()
                .filter(|line| {
                    input
                        .admitted
                        .iter()
                        .any(|n| !n.is_empty() && line.contains(n.as_str()))
                })
                .collect();
            if kept.is_empty() {
                String::new()
            } else {
                format!(
                    "【角色当前目标】\n{}",
                    truncate_chars(&kept.join("\n"), 400)
                )
            }
        }
    };

    let chapter = if input.chapter_outline.trim().is_empty() {
        input
            .bundle
            .scene_outline
            .as_ref()
            .and_then(|o| o.outline_content.as_deref())
            // v0.64.9：只认「章纲前缀」，节拍卡块（【当前场大纲】在场/冲突/情感/
            // 下一拍）不得当章纲喂回——那是本拍自己的任务卡，回灌等于命令模型
            // 把上一拍原样再演一遍（真机第 11 章重演第 10 章）。
            .map(chapter_plan_from_scene_outline)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| {
                format!(
                    "【本章大纲（必须遵循的章节方向）】\n{}",
                    truncate_chars(&s, CHAPTER_OUTLINE_CHAR_CAP)
                )
            })
            .unwrap_or_default()
    } else {
        format!(
            "【本章大纲（必须遵循的章节方向）】\n{}",
            truncate_chars(input.chapter_outline, CHAPTER_OUTLINE_CHAR_CAP)
        )
    };

    let progress_cap = if input.compact {
        PROGRESS_CHAR_CAP_COMPACT
    } else {
        PROGRESS_CHAR_CAP
    };
    let progress = if input.progress_lines.is_empty() {
        String::new()
    } else {
        format!(
            "【已推进进度（承接此处，推进到下一节点，不得原地踏步）】\n{}",
            truncate_chars(&input.progress_lines.join("\n"), progress_cap)
        )
    };

    let prior = if input.prior_prose.trim().is_empty() {
        String::new()
    } else {
        format!("【前文】{}", input.prior_prose)
    };

    let tensions = if input.tension_lines.is_empty() {
        String::new()
    } else {
        truncate_chars(&input.tension_lines.join("\n"), TENSION_ARC_CHAR_CAP)
    };
    let arcs = if input.arc_lines.is_empty() {
        String::new()
    } else {
        truncate_chars(&input.arc_lines.join("\n"), TENSION_ARC_CHAR_CAP)
    };
    let logline = input
        .logline
        .filter(|s| !s.is_empty())
        .map(|s| format!("【故事Logline】{s}"))
        .unwrap_or_default();

    let mut foreshadow = String::new();
    if !input.bundle.pending_foreshadowings.is_empty() {
        let lines: Vec<String> = input
            .bundle
            .pending_foreshadowings
            .iter()
            .take(8)
            .map(|f| format!("  - {f}"))
            .collect();
        foreshadow.push_str(&format!(
            "【本拍伏笔（必须使用）】\n未回收伏笔（按优先级）：\n{}\n本拍正文必须至少推进其中 1 条：以具体物件、对话或行动落地；未到计划窗口的只可铺垫呼应，不得提前揭示真相。",
            lines.join("\n")
        ));
    }
    if !input.bundle.overdue_foreshadowings.is_empty() {
        if !foreshadow.is_empty() {
            foreshadow.push_str("\n\n");
        }
        let lines: Vec<String> = input
            .bundle
            .overdue_foreshadowings
            .iter()
            .take(2)
            .map(|f| format!("  ⚠️ {f}"))
            .collect();
        foreshadow.push_str(&format!(
            "【⚠️ 逾期伏笔——本拍优先回收】\n{}",
            lines.join("\n")
        ));
    }
    // 预算契约：伏笔块是动态块中最优先保住的内容（旧实现排最后，
    // apply_asset_budget 从尾部裁剪时第一个被清空，直接导致「续写没伏笔」）。
    let foreshadow = if foreshadow.chars().count() > FORESHADOW_CHAR_CAP {
        truncate_chars(&foreshadow, FORESHADOW_CHAR_CAP)
    } else {
        foreshadow
    };

    // 前缀缓存契约：稳定区（红线/故事大纲/世界观/方法论/叙事策略/Logline/
    // 本章大纲）必须在最前且逐字节稳定；下一节点之后的角色卡/名册/关系/
    // 进度/前文等每拍变动内容全部靠后。不要把 next_node 或按本拍筛选的块
    // 移回稳定区。
    let parts = [
        (redline, true),
        (backstory, true),
        (outline, true),
        (world, true),
        (style_block, true),
        (methodology, true),
        (quartet, true),
        (logline, true),
        (chapter, true),
        (next_node, true),
        (cards, true),
        (roster, true),
        (ledger, true),
        (foreshadow, false),
        (relationships, false),
        (conflicts, false),
        (goals, false),
        (progress, false),
        (prior, false),
        (tensions, false),
        (arcs, false),
    ];
    let mut parts: Vec<(String, bool)> = parts.into_iter().collect();
    for block in input.continuity_blocks {
        if block.trim().is_empty() {
            continue;
        }
        parts.push((block.clone(), true));
    }
    let before = join_nonempty(&parts);
    // 有前情提要/账本时放宽总预算；两者都是 protected 且排在前部，
    // 预算收缩优先牺牲动态的 prior/progress，而不是长程记忆。
    // compact 模式（本地小模型）固定 6000，brief/ledger 走更小 cap。
    let budget = if input.compact {
        ASSET_CHAR_BUDGET_COMPACT
    } else if input.story_brief.is_some() || !input.ledger_lines.is_empty() {
        ASSET_CHAR_BUDGET_WITH_MEMORY
    } else {
        ASSET_CHAR_BUDGET
    };
    let out = apply_asset_budget_with(&parts, budget);
    let truncated = out.chars().count() < before.chars().count();
    log::info!(
        "continue_assets: admitted={} l2={} roster={} chars={} truncated={} brief={} ledger={} compact={}",
        input.admitted.join("、"),
        if input.full_card_names.is_empty() {
            input.admitted.join("、")
        } else {
            input.full_card_names.join("、")
        },
        input.roster.join("、"),
        out.chars().count(),
        truncated,
        input.story_brief.map(|b| b.chapters.len()).unwrap_or(0),
        input.ledger_lines.len(),
        input.compact
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::write_time_bundle::{GenreCategory, StoryMeta, WriteTimeBundle};

    fn core(name: &str) -> CoreCharacter {
        CoreCharacter {
            name: name.into(),
            identity: Some("身份".into()),
            physical_state: None,
            mental_state: None,
            location: None,
            personality: Some("性格".into()),
            emotional_core: Some(format!("{name}的情感内核")),
            emotional_trigger: None,
            emotional_wound: None,
            emotional_need: None,
        }
    }

    fn empty_bundle() -> WriteTimeBundle {
        WriteTimeBundle {
            contract_redlines: Some(r#"{"world_rules":"禁止时间旅行"}"#.into()),
            core_characters: vec![],
            relationship_lines: vec![],
            scene_outline: None,
            story_outline: Some("【核心冲突】皇权裂痕\n【核心冲突】皇权裂痕".into()),
            world_setting: Some("世界概念：阴阳两界。".into()),
            genre_antipatterns: vec![],
            style_slice: None,
            story_meta: StoryMeta {
                title: "镇魂".into(),
                genre: None,
                tone: None,
                pacing: None,
                description: None,
            },
            genre_category: GenreCategory::Speculative,
            narrative_phase_guidance: None,
            pending_foreshadowings: vec!["旧剑将出鞘".into()],
            overdue_foreshadowings: vec![],
            style_dna_summary: None,
            narrative_quartet: None,
            style_dna_extension: None,
            methodology_extension: None,
            genre_profile_strategy: Some("不得进本拍".into()),
            secondary_genre_profile_strategy: None,
            writing_strategy_constraints: None,
            runtime_contract: None,
            reference_scene_fewshots: vec![],
            related_entity_summaries: vec![],
            active_conflicts: None,
            character_goals: None,
            chase_debt_text: None,
            genre_reference: Some("题材表不得进".into()),
            style_blend_text: None,
            rotation_ledger_text: None,
        }
    }

    #[test]
    fn condense_outline_dedupes_repeated_core_conflict() {
        let stacked = "【核心冲突】皇权裂痕\n【转折点】密诏\n".repeat(10);
        let out = condense_story_outline(&stacked, "推进到密诏败露");
        let count = out.matches("【核心冲突】皇权裂痕").count();
        assert_eq!(count, 1, "got: {out}");
        assert!(out.chars().count() <= 1200);
        assert!(out.contains("密诏败露") || out.contains("密诏"));
    }

    #[test]
    fn condense_outline_empty_falls_back_to_next_node() {
        let out = condense_story_outline("   ", "下一节点：入宫");
        assert!(out.contains("入宫"), "got: {out}");
        assert!(!out.contains("【核心冲突】【核心冲突】"));
    }

    #[test]
    fn condense_outline_strips_planning_dump_glued_to_turning_point() {
        let raw = "【核心冲突】政治势力以联姻为掩护刺杀镇北王苏会山\n\
                   【转折点】明成公主拜堂时发难，用毒烟与短刃重创苏会山\n\
                   ## 故事大纲归纳与后续规划\n\
                   根据提供的正文片段，我将按照要求的结构进行归纳。\n\
                   ### 场景一：目标场景\n\
                   **目标 → 冲突 → 灾难**\n\
                   建议的下一场景类型：目标场景";
        let out = condense_story_outline(raw, "推进当前冲突");
        assert!(out.contains("【核心冲突】"), "got: {out}");
        assert!(out.contains("拜堂时发难"), "got: {out}");
        assert!(!out.contains("故事大纲归纳"), "规划不得进续写大纲: {out}");
        assert!(!out.contains("根据提供的正文片段"), "got: {out}");
        assert!(!out.contains("建议的下一场景"), "got: {out}");
    }

    #[test]
    fn merge_admitted_priority_and_cap_eight() {
        let present = vec!["甲".into(), "乙".into(), "丙".into()];
        let parties = vec!["丁".into()];
        let mentioned = vec!["戊".into(), "己".into()];
        let rest = vec!["庚".into(), "辛".into(), "壬".into(), "癸".into()];
        let got = merge_admitted(&present, &parties, &mentioned, &rest);
        assert_eq!(got, vec!["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛"]);
        assert_eq!(got.len(), 8);
        assert!(!got.iter().any(|n| n == "壬" || n == "癸"));
    }

    #[test]
    fn names_in_text_intersects_character_table() {
        let names = ["苏亦铁", "周奕辰", "何双"];
        let text = "苏亦铁推开殿门，何双跟在后面。";
        let got = names_in_text(&names, text);
        assert_eq!(got, vec!["苏亦铁", "何双"]);
        assert!(!got.iter().any(|n| n == "周奕辰"));
    }

    #[test]
    fn roster_excludes_admitted_and_orphans() {
        let table = ["苏亦铁", "何双", "周奕辰", "赵奎"];
        let admitted = ["苏亦铁"];
        let evidence = "何双在茶馆坐下。赵奎守门。";
        let got = build_roster(&table, &admitted, evidence);
        assert!(!got.iter().any(|n| n == "苏亦铁"));
        assert!(got.contains(&"何双".to_string()));
        assert!(got.contains(&"赵奎".to_string()));
        assert!(
            !got.iter().any(|n| n == "周奕辰"),
            "脏名不得进名单: {got:?}"
        );
    }

    #[test]
    fn roster_line_format_and_cap() {
        let names: Vec<String> = (0..45).map(|i| format!("角{i:02}")).collect();
        let line = render_roster_line(&names);
        assert!(line.starts_with("本拍未上场（禁止新编下列姓名，亦不得当主角使用）"));
        assert!(line.ends_with("等"));
        assert!(!line.contains("情感内核"));
    }

    #[test]
    fn relationships_require_both_ends_admitted() {
        let lines = vec![
            "■ 甲 -> 乙：社会关系=同僚 ｜ 情感=恨[0.9]".into(),
            "■ 甲 -> 丙：社会关系=路人 ｜ 情感=无[0.1]".into(),
        ];
        let admitted = ["甲", "乙"];
        let got = filter_relationship_lines(&lines, &admitted);
        assert_eq!(got.len(), 1);
        assert!(got[0].contains("甲 -> 乙"));
        assert!(!got.iter().any(|l| l.contains("丙")));
    }

    #[test]
    fn render_cards_only_admitted_and_renames_heading() {
        let chars = vec![core("甲"), core("乙"), core("丙")];
        let admitted = ["甲", "乙"];
        let text = render_admitted_cards(&chars, &admitted);
        assert!(text.contains("【本拍角色（须遵循当前状态）】"));
        assert!(!text.contains("【登场角色（必须严格遵循其当前状态）】"));
        assert!(text.contains("情感内核：甲的情感内核"));
        assert!(text.contains("情感内核：乙的情感内核"));
        assert!(!text.contains("情感内核：丙的情感内核"));
    }

    #[test]
    fn condense_world_drops_history_and_cultures() {
        let raw = "世界概念：阴阳两界裂开了一道缝，缝里是旧朝的祭法。\n\n核心规则：\n- 夜行：入夜后阳气不可过界\n- 血契：以血换名\n\n历史背景：三千年前的巫祭。\n\n文化与势力：\n- 阴司：收魂";
        let out = condense_world_setting(raw, Some("茶馆"), &["苏亦铁".into()]);
        assert!(out.contains("世界概念"));
        assert!(out.contains("夜行") || out.contains("核心规则"));
        assert!(!out.contains("三千年前"));
        assert!(!out.contains("阴司"));
        assert!(out.chars().count() <= 800);
    }

    #[test]
    fn budget_keeps_redline_cards_roster_truncates_prior() {
        let redline = "【⚠️ 世界观红线（绝不可违背，违反即判定为严重错误）】\n禁止时间旅行";
        let cards = "【本拍角色（须遵循当前状态）】\n- 姓名：甲 | 情感内核：核";
        let roster = format!("{ROSTER_PREFIX}乙、丙");
        let prior = format!("【前文】{}", "哈".repeat(8000));
        let out = apply_asset_budget(&[
            (redline.to_string(), true),
            (cards.to_string(), true),
            (roster.clone(), true),
            (prior, false),
        ]);
        assert!(out.chars().count() <= ASSET_CHAR_BUDGET);
        assert!(out.contains("禁止时间旅行"));
        assert!(out.contains("情感内核：核"));
        assert!(out.contains(&roster));
    }

    #[test]
    fn twenty_chars_three_present_full_cards_rest_roster() {
        let mut bundle = empty_bundle();
        let names: Vec<String> = (0..20).map(|i| format!("角色{:02}", i)).collect();
        bundle.core_characters = names.iter().map(|n| core(n)).collect();
        bundle.relationship_lines = vec![
            "■ 角色00 -> 角色01：社会关系=同僚 ｜ 情感=恨[0.9]".into(),
            "■ 角色00 -> 角色19：社会关系=路人 ｜ 情感=无[0.1]".into(),
        ];
        let present = vec!["角色00".into(), "角色01".into(), "角色02".into()];
        let evidence: String = names.join("、");
        let roster = build_roster(&names, &present, &evidence);
        let input = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &present,
            roster: &roster,
            location: None,
            next_node: "下一节点",
            chapter_outline: "本章：角色00对质",
            progress_lines: &[],
            prior_prose: "前文末段。",
            tension_lines: &[],
            arc_lines: &[],
            logline: Some("一句话"),
            full_card_names: &[],
            continuity_blocks: &[],
            story_brief: None,
            ledger_lines: &[],
            compact: false,
        };
        let out = render_continue_assets(&input);
        assert!(out.contains("情感内核：角色00的情感内核"));
        assert!(out.contains("情感内核：角色01的情感内核"));
        assert!(out.contains("情感内核：角色02的情感内核"));
        assert!(!out.contains("情感内核：角色19的情感内核"));
        assert!(!out.contains("必须严格遵循其当前状态"));
        assert!(out.contains(ROSTER_PREFIX));
        assert!(out.contains("角色19"));
        assert!(out.contains("角色00 -> 角色01"));
        assert!(!out.contains("角色00 -> 角色19"));
        assert_eq!(out.matches("【核心冲突】皇权裂痕").count(), 1);
        assert!(!out.contains("题材表不得进"));
        assert!(!out.contains("不得进本拍"));
        assert!(out.contains("旧剑将出鞘"));
        assert!(out.chars().count() <= ASSET_CHAR_BUDGET);
    }

    #[test]
    fn slice_prior_prose_keeps_opening_and_ending_of_long_chapter() {
        let opening = "开篇标记青梧镇雨夜。".repeat(60);
        let middle = "中间标记不该出现。".repeat(200);
        let ending = "章末标记他扣上匣子。".repeat(180);
        let out = slice_prior_prose(&format!("{opening}{middle}{ending}"));
        assert!(out.contains("开篇标记青梧镇雨夜"), "out={out}");
        assert!(out.contains("章末标记他扣上匣子"), "out={out}");
        assert!(out.contains("本章中间已省略"), "out={out}");
        assert!(
            !out.contains("中间标记不该出现"),
            "中间不得整段灌入 out={}",
            out.chars().take(200).collect::<String>()
        );
    }

    #[test]
    fn slice_prior_prose_strips_html_and_keeps_last_paragraph() {
        let html = format!("<p>{}</p><p>乙收刀，转身离开客栈。</p>", "甲".repeat(3000));
        let out = slice_prior_prose(&html);
        assert!(!out.contains("<p>"), "out={out}");
        assert!(!out.contains("</p>"), "out={out}");
        assert!(out.contains("乙收刀，转身离开客栈"), "out={out}");
        assert!(out.contains("甲"), "开篇窗口应仍有甲 out={out}");
    }

    #[test]
    fn slice_prior_prose_short_chapter_kept_in_full() {
        let text = "短章全文都要进。他推开门。";
        assert_eq!(slice_prior_prose(text), text);
    }

    #[test]
    fn budget_shrinks_prior_from_the_tail() {
        let redline = "【⚠️ 世界观红线（绝不可违背，违反即判定为严重错误）】\n禁止时间旅行";
        let cards = "【本拍角色（须遵循当前状态）】\n- 姓名：甲 | 情感内核：核";
        let roster = format!("{ROSTER_PREFIX}乙、丙");
        let prior = format!("【前文】{}章末必须留下", "哈".repeat(8000));
        let out = apply_asset_budget(&[
            (redline.to_string(), true),
            (cards.to_string(), true),
            (roster.clone(), true),
            (prior, false),
        ]);
        assert!(out.chars().count() <= ASSET_CHAR_BUDGET);
        assert!(out.contains("禁止时间旅行"));
        assert!(out.contains("章末必须留下"), "预算截前文须保近文 out={out}");
    }

    /// 旧实现只取前 3 条且把伏笔块放动态尾部，预算裁剪时整块最先被清空；
    /// 契约：伏笔块必须出现在最终资产里且带「至少推进 1 条」的硬指令。
    #[test]
    fn foreshadow_block_survives_budget_pressure() {
        let mut bundle = empty_bundle();
        bundle.pending_foreshadowings = (1..=6)
            .map(|i| format!("【重要】 未回收伏笔: 伏笔{i}"))
            .collect();
        bundle.overdue_foreshadowings = vec!["旧剑将出鞘（逾期）".into()];
        let prior = "哈".repeat(9000);
        let tensions = vec![format!("{}", "哼".repeat(3000))];
        let arcs = vec![format!("{}", "啊".repeat(3000))];
        let input = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &[],
            roster: &[],
            location: None,
            next_node: "下一节点",
            chapter_outline: "本章大纲",
            progress_lines: &[],
            prior_prose: prior.as_str(),
            tension_lines: &tensions,
            arc_lines: &arcs,
            logline: None,
            full_card_names: &[],
            continuity_blocks: &[],
            story_brief: None,
            ledger_lines: &[],
            compact: false,
        };
        let out = render_continue_assets(&input);
        assert!(
            out.contains("【本拍伏笔（必须使用）】"),
            "伏笔块丢失: {out}"
        );
        assert!(out.contains("本拍正文必须至少推进其中 1 条"));
        assert!(out.contains("逾期伏笔"));
        assert!(out.contains("伏笔6"), "6 条 hint 均须进入上下文");
        assert!(out.chars().count() <= ASSET_CHAR_BUDGET);
    }

    #[test]
    fn prior_tail_for_cast_is_shot_window() {
        let long = format!("{}客栈乙扣上匣子。", "闲笔。".repeat(400));
        let tail = prior_tail_for_cast(&long);
        assert!(tail.chars().count() <= PRIOR_CAST_CHAR_CAP);
        assert!(tail.contains("客栈乙"));
        assert!(!tail.contains("青梧甲"));
    }

    #[test]
    fn aliases_for_two_char_name_includes_a_prefix() {
        let a = aliases_for("沈砚");
        assert!(a.contains(&"沈砚".into()));
        assert!(a.contains(&"阿砚".into()));
        assert!(!a.iter().any(|s| s.chars().count() == 1));
    }

    #[test]
    fn match_character_names_alias_and_no_single_char() {
        let names: Vec<String> = vec!["沈砚".into(), "白芷".into()];
        let hit = match_character_names(&names, "阿砚握着罗盘，白芷在侧。");
        assert!(hit.contains(&"沈砚".into()));
        assert!(hit.contains(&"白芷".into()));
        let miss = match_character_names(&names, "白雪落在石阶上。");
        assert!(!miss.contains(&"白芷".into()));
    }

    #[test]
    fn match_character_names_exact_name_wins_over_alias() {
        let names: Vec<String> = vec!["沈砚".into(), "阿砚".into()];
        let hit = match_character_names(&names, "阿砚先开口。");
        assert_eq!(hit, vec!["阿砚".to_string()]);
    }

    #[test]
    fn detect_location_shift_picks_last_known_place_in_increment() {
        let known = vec!["雨巷".into(), "钟楼".into()];
        let got = detect_location_shift(&known, Some("雨巷"), "他们离开雨巷，潜入钟楼底层。");
        assert_eq!(got.as_deref(), Some("钟楼"));
        assert!(detect_location_shift(&known, Some("雨巷"), "继续对话。").is_none());
    }

    #[test]
    fn render_includes_continuity_blocks() {
        let bundle = empty_bundle();
        let blocks = vec![
            "【本拍信息差（绝不可泄露）】\n  - 「徐棠」尚不知道：这封信是哥哥寄的（不得说出、不得由叙述点破）".to_string(),
        ];
        let input = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &[],
            roster: &[],
            location: None,
            next_node: "",
            chapter_outline: "",
            progress_lines: &[],
            prior_prose: "",
            tension_lines: &[],
            arc_lines: &[],
            logline: None,
            full_card_names: &[],
            continuity_blocks: &blocks,
            story_brief: None,
            ledger_lines: &[],
            compact: false,
        };
        let out = render_continue_assets(&input);
        assert!(out.contains("本拍信息差"), "{out}");
        assert!(out.contains("这封信是哥哥寄的"), "{out}");
    }

    #[test]
    fn render_injects_style_dna_in_stable_region() {
        // v0.98.7：续写资产此前从未注入 StyleDNA，训练报告 style_dna_applied
        // = true 但文笔持续漂移。风格块必须进入稳定前缀（世界观之后）。
        let mut bundle = empty_bundle();
        bundle.style_dna_extension = Some("【风格DNA: 市井江湖】\n- 偏好词类: 市井口语".into());
        bundle.world_setting = Some("世界概念：阴脉江湖。".into());
        bundle.story_outline = Some("【核心冲突】周成立足金城".into());
        let input = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &[],
            roster: &[],
            location: None,
            next_node: "",
            chapter_outline: "",
            progress_lines: &[],
            prior_prose: "",
            tension_lines: &[],
            arc_lines: &[],
            logline: None,
            full_card_names: &[],
            continuity_blocks: &[],
            story_brief: None,
            ledger_lines: &[],
            compact: false,
        };
        let out = render_continue_assets(&input);
        assert!(out.contains("风格 DNA 六维指标"), "{out}");
        assert!(out.contains("市井口语"), "{out}");
        let style_pos = out.find("风格 DNA 六维指标").unwrap();
        let world_pos = out.find("世界观设定").unwrap();
        assert!(world_pos < style_pos, "风格块应在世界观之后（稳定区）");
    }

    #[test]
    fn render_continue_assets_keeps_stable_docs_before_per_beat_blocks() {
        let mut bundle = empty_bundle();
        bundle.core_characters = vec![core("甲"), core("乙")];
        bundle.story_outline = Some("【核心冲突】皇权裂痕\n【转折点】密诏".into());
        bundle.world_setting = Some(
            "世界概念：阴阳两界。\n核心规则：\n- 夜行：入夜后阳气不可过界\n- 血契：以血换名".into(),
        );
        let admitted_a = vec!["甲".into()];
        let admitted_b = vec!["乙".into()];
        let roster_a = vec!["乙".into()];
        let roster_b = vec!["甲".into()];
        let progress_a = vec!["进度甲".to_string()];
        let progress_b = vec!["进度乙".to_string()];
        let input_a = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &admitted_a,
            roster: &roster_a,
            location: Some("雨巷"),
            next_node: "推进密诏败露",
            chapter_outline: "本章：甲对质",
            progress_lines: &progress_a,
            prior_prose: "前文甲。",
            tension_lines: &[],
            arc_lines: &[],
            logline: Some("一句话"),
            full_card_names: &[],
            continuity_blocks: &[],
            story_brief: None,
            ledger_lines: &[],
            compact: false,
        };
        let input_b = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &admitted_b,
            roster: &roster_b,
            location: Some("钟楼"),
            next_node: "转往钟楼",
            chapter_outline: "本章：甲对质",
            progress_lines: &progress_b,
            prior_prose: "前文乙。",
            tension_lines: &[],
            arc_lines: &[],
            logline: Some("一句话"),
            full_card_names: &[],
            continuity_blocks: &[],
            story_brief: None,
            ledger_lines: &[],
            compact: false,
        };
        let out_a = render_continue_assets(&input_a);
        let out_b = render_continue_assets(&input_b);
        let marker = "【下一节点】";
        let prefix_a = &out_a[..out_a.find(marker).expect("应有下一节点")];
        let prefix_b = &out_b[..out_b.find(marker).expect("应有下一节点")];
        assert_eq!(
            prefix_a, prefix_b,
            "稳定前缀不得随下一节点/地点/在场角色变化"
        );

        let idx = |needle: &str| out_a.find(needle).expect(needle);
        let i_redline = idx("【⚠️ 世界观红线");
        let i_outline = idx("【故事大纲");
        let i_world = idx("【世界观设定");
        let i_logline = idx("【故事Logline】");
        let i_chapter = idx("【本章大纲");
        let i_next = idx(marker);
        let i_cards = idx("【本拍角色");
        assert!(i_redline < i_outline);
        assert!(i_outline < i_world);
        assert!(i_world < i_logline);
        assert!(i_logline < i_chapter);
        assert!(i_chapter < i_next);
        assert!(i_next < i_cards);
    }

    #[test]
    fn condense_outline_stable_never_injects_next_node() {
        let raw = "【核心冲突】皇权裂痕\n【转折点】密诏";
        let unstable = condense_story_outline(raw, "推进密诏败露");
        let stable = condense_story_outline_stable(raw);
        assert!(unstable.contains("密诏败露"));
        assert!(!stable.contains("下一节点"));
        assert!(!stable.contains("密诏败露"));
        assert!(stable.contains("【核心冲突】皇权裂痕"));
    }

    #[test]
    fn condense_world_stable_keeps_prompt_order() {
        let raw = "世界概念：阴阳两界。\n核心规则：\n- 夜行：入夜后阳气不可过界\n- 血契：以血换名";
        let stable = condense_world_setting_stable(raw);
        assert!(
            stable.find("夜行").unwrap() < stable.find("血契").unwrap(),
            "稳定版不得按本拍地点重排规则：{stable}"
        );
    }

    #[test]
    fn render_includes_filtered_conflicts_and_goals() {
        let mut bundle = empty_bundle();
        bundle.active_conflicts = Some("皇权裂痕".into());
        bundle.character_goals = Some("阿岩：讨回公道\n路人：无关目标".into());
        let admitted = vec!["阿岩".into()];
        let input = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &admitted,
            roster: &[],
            location: None,
            next_node: "下一节点",
            chapter_outline: "",
            progress_lines: &[],
            prior_prose: "",
            tension_lines: &[],
            arc_lines: &[],
            logline: None,
            full_card_names: &[],
            continuity_blocks: &[],
            story_brief: None,
            ledger_lines: &[],
            compact: false,
        };
        let out = render_continue_assets(&input);
        assert!(out.contains("皇权裂痕"), "{out}");
        assert!(out.contains("讨回公道"), "{out}");
        assert!(!out.contains("无关目标"), "{out}");
        assert!(out.chars().count() <= ASSET_CHAR_BUDGET);
    }

    #[test]
    fn prior_tail_for_cast_keeps_name_within_1500_not_opening() {
        let opening = "青梧甲在雨里立誓。";
        let gap = "闲笔。".repeat(800);
        let debt = "债主甲还站在门口。";
        let near = "闲笔。".repeat(100);
        let ending = "客栈乙扣上匣子。";
        let text = format!("{opening}{gap}{debt}{near}{ending}");
        let tail = prior_tail_for_cast(&text);
        assert!(tail.chars().count() <= PRIOR_CAST_CHAR_CAP);
        assert!(
            tail.contains("债主甲"),
            "1500 近文应收进刚出场的债主 tail={tail}"
        );
        assert!(tail.contains("客栈乙"), "tail={tail}");
        assert!(!tail.contains("青梧甲"), "开篇不得进近文窗口 tail={tail}");
    }

    #[test]
    fn mentioned_from_continue_tasks_picks_quota_and_foreshadow_names() {
        let names = vec![
            "客栈乙".to_string(),
            "债主甲".to_string(),
            "路人丙".to_string(),
        ];
        let hit = mentioned_from_continue_tasks(
            &names,
            "",
            "续写",
            "下一拍对质",
            Some("本拍必须让债主甲把人情摊开"),
            &["逾期：路人丙的玉佩仍未现身".into()],
        );
        assert!(hit.contains(&"债主甲".to_string()), "hit={hit:?}");
        assert!(hit.contains(&"路人丙".to_string()), "hit={hit:?}");
        assert!(!hit.contains(&"客栈乙".to_string()), "hit={hit:?}");
    }

    #[test]
    fn format_admission_trace_names_who_and_why() {
        let line = format_admission_trace(&AdmissionTrace {
            shot_window_chars: PRIOR_CAST_CHAR_CAP,
            present: vec!["客栈乙".into()],
            parties: vec!["债主甲".into()],
            mentioned: vec!["债主甲".into()],
            rest: vec![],
            admitted: vec!["客栈乙".into(), "债主甲".into()],
            l2: vec!["客栈乙".into(), "债主甲".into()],
            roster: vec!["路人丙".into()],
            outline_in_chars: 8000,
            outline_out_chars: 400,
        });
        assert!(line.contains("shot=1500"), "{line}");
        assert!(line.contains("present=客栈乙"), "{line}");
        assert!(line.contains("mentioned=债主甲"), "{line}");
        assert!(line.contains("admitted=客栈乙、债主甲"), "{line}");
        assert!(line.contains("outline=8000->400"), "{line}");
    }

    #[test]
    fn layered_cards_l1_omits_emotional_core_without_emotion_assets() {
        let chars = vec![core("客栈乙"), core("债主甲")];
        let admitted = vec!["客栈乙".to_string(), "债主甲".to_string()];
        let l2 = vec!["客栈乙".to_string()];
        let text = render_layered_admitted_cards(&chars, &admitted, &l2, false);
        assert!(text.contains("情感内核：客栈乙的情感内核"), "{text}");
        assert!(!text.contains("情感内核：债主甲的情感内核"), "{text}");
        assert!(text.contains("姓名：债主甲"), "{text}");
    }

    #[test]
    fn layered_cards_l1_adds_minimal_emotion_when_active() {
        let chars = vec![core("客栈乙"), core("债主甲")];
        let admitted = vec!["客栈乙".to_string(), "债主甲".to_string()];
        let l2 = vec!["客栈乙".to_string()];
        let text = render_layered_admitted_cards(&chars, &admitted, &l2, true);
        assert!(text.contains("情感：内核=债主甲的情感内核"), "{text}");
    }

    #[test]
    fn wedding_climax_marks_king_and_princess_dead_not_son() {
        let names = ["苏会山", "明成公主", "苏亦铁", "曹元佩", "景亲王"];
        let dead = dead_names_in_text(&names, super::WEDDING_ASSASSINATION_TAIL);
        assert!(dead.contains(&"苏会山".into()), "dead={dead:?}");
        assert!(dead.contains(&"明成公主".into()), "dead={dead:?}");
        assert!(!dead.contains(&"苏亦铁".into()), "dead={dead:?}");
        assert!(!dead.contains(&"曹元佩".into()), "dead={dead:?}");
        assert!(!dead.contains(&"景亲王".into()), "dead={dead:?}");
    }

    #[test]
    fn rewind_increment_replays_completed_stab() {
        let increment = "\
苏亦铁的动作带着撕裂般的怒意。明成公主手中一柄短刃闪烁着寒光，将短刃狠狠刺入了苏会山的胸口。\
苏会山头脸崩裂，喷溅出一片绿色血雾。明成公主发出一声惊愕的轻呼，随后气绝身亡。";
        assert!(increment_replays_completed_deaths(
            increment,
            &["苏会山".to_string(), "明成公主".to_string()]
        ));
        assert!(!increment_replays_completed_deaths(
            "苏亦铁扑向苏会山的尸体，悲愤裂目。景亲王的护卫大喊谋反。",
            &["苏会山".to_string(), "明成公主".to_string()]
        ));
    }

    #[test]
    fn scene_outline_stab_node_is_already_done_after_climax() {
        let names = ["苏会山", "明成公主", "苏亦铁"];
        assert!(node_replays_completed_climax(
            "明成公主于二拜高堂行刺苏会山",
            super::WEDDING_ASSASSINATION_TAIL,
            &names
        ));
        assert!(!node_replays_completed_climax(
            "苏亦铁当众驳斥谋反指控",
            super::WEDDING_ASSASSINATION_TAIL,
            &names
        ));
    }

    /// v0.64.9 真机契约：卡块不得当章纲喂回；只有卡块的场景视为「无章纲」。
    #[test]
    fn chapter_plan_ignores_beat_card_block() {
        let card_block = "【当前场大纲】\n在场：明成公主、苏亦铁\n冲突：加压：明成公主 与 苏亦铁 正面对峙，赌注未解，不得只靠对话过渡。\n情感：明成公主：内核=另一桩死亡的引线\n下一拍：按场景结构推进：目标→冲突→灾难或反应→困境→决定。";
        assert_eq!(chapter_plan_from_scene_outline(card_block), "");
        assert!(chapter_plan_missing(Some(card_block)));
        assert!(chapter_plan_missing(None));
        assert!(chapter_plan_missing(Some("   ")));

        let with_plan = format!("本章：曹元佩烧名册换取苏家脱身。\n\n{card_block}");
        assert_eq!(
            chapter_plan_from_scene_outline(&with_plan),
            "本章：曹元佩烧名册换取苏家脱身。"
        );
        assert!(!chapter_plan_missing(Some(&with_plan)));

        // 标记之后是真实场景大纲（无槽位结构）→ 整段保留，不得误伤
        let hand_written = "【当前场大纲】沈砚与阿苔在钟楼底层核对断灯绳与七枚铜钱，\
                            陆离持封文书闯入，三人围绕谁先出手僵持。";
        assert_eq!(
            chapter_plan_from_scene_outline(hand_written),
            hand_written.trim_end()
        );
        assert!(!chapter_plan_missing(Some(hand_written)));
    }

    fn sample_brief() -> crate::agency::story_brief::StoryBrief {
        use crate::agency::story_brief::{BriefChapter, BriefTerm, BriefThread, StoryBrief};
        StoryBrief {
            start_chapter: 134,
            end_chapter: 143,
            context_chapters: 10,
            protagonist: "周成".into(),
            narration_pov: Default::default(),
            arc_summary: "周成从立足金城走到武警医院截护士。".into(),
            chapters: (134..=143)
                .map(|n| BriefChapter {
                    chapter: n,
                    summary: format!("第{n}章：已发生事实。"),
                    ..Default::default()
                })
                .collect(),
            threads: vec![BriefThread {
                id: "t-fomosa".into(),
                description: "赵开来承诺赠送福摩萨夜总会道场，需去见邵卫江。".into(),
                status: "open".into(),
                next_expected: "近期去福摩萨夜总会。".into(),
            }],
            cast_states: vec![],
            canon_terms: vec![BriefTerm {
                term: "福摩萨夜总会".into(),
                kind: "地点".into(),
                note: "赵开来承诺的道场线索".into(),
            }],
            source: "test".into(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn render_puts_full_backstory_before_story_outline() {
        let bundle = empty_bundle();
        let brief = sample_brief();
        let input = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &[],
            roster: &[],
            location: None,
            next_node: "下一节点",
            chapter_outline: "",
            progress_lines: &[],
            prior_prose: "",
            tension_lines: &[],
            arc_lines: &[],
            logline: None,
            full_card_names: &[],
            continuity_blocks: &[],
            story_brief: Some(&brief),
            ledger_lines: &[],
            compact: false,
        };
        let out = render_continue_assets(&input);
        let brief_pos = out.find("【前情提要").expect("必须注入前情提要");
        let outline_pos = out.find("【故事大纲").expect("故事大纲仍在");
        assert!(brief_pos < outline_pos, "前情提要在稳定区最前");
        for n in 134..=143 {
            assert!(out.contains(&format!("第{n}章")), "缺第 {n} 章: {out}");
        }
        assert!(out.contains("t-fomosa"));
        assert!(out.contains("福摩萨夜总会"));
    }

    #[test]
    fn render_keeps_backstory_under_budget_pressure() {
        let mut bundle = empty_bundle();
        bundle.style_dna_extension = Some("风".repeat(2400));
        let brief = sample_brief();
        let prior = "前".repeat(9000);
        let input = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &[],
            roster: &[],
            location: None,
            next_node: "下一节点",
            chapter_outline: "",
            progress_lines: &[],
            prior_prose: prior.as_str(),
            tension_lines: &[],
            arc_lines: &[],
            logline: None,
            full_card_names: &[],
            continuity_blocks: &[],
            story_brief: Some(&brief),
            ledger_lines: &[],
            compact: false,
        };
        let out = render_continue_assets(&input);
        assert!(
            out.contains("第134章") && out.contains("第143章"),
            "预算压力下前情提要不能被裁: {out}"
        );
        assert!(out.contains("t-fomosa"));
    }

    #[test]
    fn render_includes_batch_ledger() {
        let bundle = empty_bundle();
        let ledger = vec![
            "第11章：医院走廊截住小护士｜章末：小护士否认身份。".to_string(),
            "第12章：电梯口闻到纸烟｜章末：追踪到双塔巷。".to_string(),
        ];
        let input = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &[],
            roster: &[],
            location: None,
            next_node: "下一节点",
            chapter_outline: "",
            progress_lines: &[],
            prior_prose: "",
            tension_lines: &[],
            arc_lines: &[],
            logline: None,
            full_card_names: &[],
            continuity_blocks: &[],
            story_brief: None,
            ledger_lines: &ledger,
            compact: false,
        };
        let out = render_continue_assets(&input);
        assert!(out.contains("【本批已续写账本"));
        assert!(out.contains("第11章"));
        assert!(out.contains("第12章"));
    }

    #[test]
    fn compact_mode_reduces_brief_and_budget() {
        let bundle = empty_bundle();
        let mut brief = sample_brief();
        for chapter in &mut brief.chapters {
            chapter.summary = format!("{}（{}）", chapter.summary, "中段事实。".repeat(20));
        }
        let full_input = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &[],
            roster: &[],
            location: None,
            next_node: "下一节点",
            chapter_outline: "",
            progress_lines: &[],
            prior_prose: "",
            tension_lines: &[],
            arc_lines: &[],
            logline: None,
            full_card_names: &[],
            continuity_blocks: &[],
            story_brief: Some(&brief),
            ledger_lines: &[],
            compact: false,
        };
        let compact_input = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &[],
            roster: &[],
            location: None,
            next_node: "下一节点",
            chapter_outline: "",
            progress_lines: &[],
            prior_prose: "",
            tension_lines: &[],
            arc_lines: &[],
            logline: None,
            full_card_names: &[],
            continuity_blocks: &[],
            story_brief: Some(&brief),
            ledger_lines: &[],
            compact: true,
        };
        let full = render_continue_assets(&full_input);
        let compact = render_continue_assets(&compact_input);
        assert!(compact.contains("【前情提要"));
        assert!(
            compact.chars().count() <= full.chars().count(),
            "compact 应更小"
        );
    }

    #[test]
    fn compact_mode_progress_and_ledger_caps() {
        let bundle = empty_bundle();
        let ledger: Vec<String> = (11..=20)
            .map(|n| format!("第{n}章：{}", "账本".repeat(200)))
            .collect();
        let input = ContinueAssetsInput {
            bundle: &bundle,
            admitted: &[],
            roster: &[],
            location: None,
            next_node: "下一节点",
            chapter_outline: "",
            progress_lines: &ledger,
            prior_prose: "",
            tension_lines: &[],
            arc_lines: &[],
            logline: None,
            full_card_names: &[],
            continuity_blocks: &[],
            story_brief: None,
            ledger_lines: &ledger,
            compact: true,
        };
        let out = render_continue_assets(&input);
        assert!(
            out.chars().count() <= 6000,
            "compact 资产块应受 6000 预算约束"
        );
    }
}

// ---- v0.93.0 P3-D1/D3：叙事数据回流写作上下文 ----

/// D1：叙事节奏块（最近 6 场的强度/情感/事件类型，来自叙事分析落库）。
/// 给 writer 一个确定性节奏参照：连续高强度要缓冲，低强度不超 2 场。
pub fn render_narrative_rhythm_block(pool: &crate::db::DbPool, story_id: &str) -> Option<String> {
    let scenes = crate::db::repositories::SceneRepository::new(pool.clone())
        .get_by_story(story_id)
        .ok()?;
    let mut rows: Vec<_> = scenes
        .into_iter()
        .filter(|s| s.narrative_intensity.is_some() || s.narrative_event_types.is_some())
        .collect();
    if rows.is_empty() {
        return None;
    }
    rows.sort_by_key(|s| s.sequence_number);
    let recent: Vec<&crate::db::Scene> = rows.iter().rev().take(6).collect();
    let mut out = String::from("【叙事节奏（最近场次，来自叙事分析）】\n");
    for s in recent.iter().rev() {
        let intensity = s
            .narrative_intensity
            .map(|f| format!("{f:.1}"))
            .unwrap_or_else(|| "-".into());
        let sentiment: String = match s.narrative_sentiment {
            Some(v) if v > 0.2 => "正".to_string(),
            Some(v) if v < -0.2 => "负".to_string(),
            Some(_) => "中性".to_string(),
            None => "-".to_string(),
        };
        let types = s
            .narrative_event_types
            .as_deref()
            .map(|raw| {
                serde_json::from_str::<Vec<String>>(raw)
                    .unwrap_or_else(|_| vec![raw.chars().take(24).collect()])
                    .join("/")
            })
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "-".into());
        let title: String = s
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(|t| t.chars().take(14).collect())
            .unwrap_or_else(|| "-".into());
        out.push_str(&format!(
            "- #{} {} 强度={} 情感={} 类型={}\n",
            s.sequence_number, title, intensity, sentiment, types
        ));
    }
    out.push_str(
        "节奏参照：连续 2 场高强度后安排缓冲/回响；低强度连续不得超过 2 场；事件类型保持多样。\n",
    );
    Some(out)
}

/// D3：追读债块（active/overdue 汇总 + 到期最近的债），提醒 writer 兑付。
pub fn render_chase_debt_block(pool: &crate::db::DbPool, story_id: &str) -> Option<String> {
    let debts = crate::db::ChaseDebtRepository::new(pool.clone())
        .get_active_by_story(story_id)
        .unwrap_or_default();
    if debts.is_empty() {
        return None;
    }
    let overdue = debts.iter().filter(|d| d.status == "overdue").count();
    let total: f64 = debts.iter().map(|d| d.current_amount).sum();
    let mut out = format!(
        "【追读债（读者期待账本）】active={}，overdue={}，合计强度 {:.1}\n",
        debts.len(),
        overdue,
        total
    );
    let mut sorted = debts;
    sorted.sort_by(|a, b| a.due_chapter.cmp(&b.due_chapter));
    for d in sorted.iter().take(4) {
        out.push_str(&format!(
            "- {}：源第{}章，应第{}章前兑付，当前强度 {:.1}{}\n",
            d.debt_type,
            d.source_chapter,
            d.due_chapter,
            d.current_amount,
            if d.status == "overdue" {
                "（已逾期）"
            } else {
                ""
            }
        ));
    }
    out.push_str("优先在本章或下一章给出明确的兑付进展（哪怕部分）。\n");
    Some(out)
}

#[cfg(test)]
mod narrative_block_tests {
    use super::*;
    use crate::db::connection::create_test_pool;

    #[test]
    fn narrative_rhythm_block_lists_recent_scenes_and_empty_returns_none() {
        let pool = create_test_pool().unwrap();
        let story = crate::db::repositories::StoryRepository::new(pool.clone())
            .create(crate::db::dto::CreateStoryRequest {
                title: "节奏书".into(),
                description: None,
                genre: None,
                style_dna_id: None,
                genre_profile_id: None,
                methodology_id: None,
                reference_book_id: None,
            })
            .unwrap();
        // 无叙事数据 → None（不占提示词预算）
        assert!(render_narrative_rhythm_block(&pool, &story.id).is_none());

        let repo = crate::db::repositories::SceneRepository::new(pool.clone());
        let scene = repo.create(&story.id, 1, Some("雨夜")).unwrap();
        let conn = pool.get().unwrap();
        conn.execute(
            "UPDATE scenes SET narrative_intensity = 0.8, narrative_sentiment = -0.5, \
             narrative_event_types = ?1 WHERE id = ?2",
            rusqlite::params![r#"["reveal","conflict"]"#, scene.id],
        )
        .unwrap();
        let block = render_narrative_rhythm_block(&pool, &story.id).expect("应有节奏块");
        assert!(block.contains("叙事节奏"));
        assert!(block.contains("强度=0.8"));
        assert!(block.contains("负"));
        assert!(
            block.contains("reveal/conflict"),
            "事件类型应解析为数组: {block}"
        );
    }

    #[test]
    fn chase_debt_block_empty_is_none() {
        let pool = create_test_pool().unwrap();
        let story = crate::db::repositories::StoryRepository::new(pool.clone())
            .create(crate::db::dto::CreateStoryRequest {
                title: "无债书".into(),
                description: None,
                genre: None,
                style_dna_id: None,
                genre_profile_id: None,
                methodology_id: None,
                reference_book_id: None,
            })
            .unwrap();
        assert!(render_chase_debt_block(&pool, &story.id).is_none());
    }
}
