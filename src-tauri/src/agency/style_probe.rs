//! v0.99.15：文风基线 / 逐章漂移 / AI 腔探针 / 原文语体样本。
//!
//! 真机复盘（2026-11-24 两轮 10 章训练）：`style_dna_applied=true` 且
//! 上一轮 style 均分 6.8，未触发「文风锚点」，writer 只看到 StyleDNA 的
//! 六维指标（句长/词类清单）。10 章批量里每章只喂上一章生成的正文，风格
//! 逐章向冷硬 noir 漂移，原著的碎嘴自嘲与市井诙谐被稀释到 151–152 章
//! 几乎消失。指标文字无法复刻语感，必须在**每一章**都给原文语体样本，
//! 并把「句长/对白占比/第一人称/口语词/比喻」落成可测的基线。
//!
//! 本模块不做 LLM 调用：确定性统计 + 原文段落抽样，供训练执行器注入
//! writer/修订 prompt，并在报告中输出漂移证据。

use serde::{Deserialize, Serialize};

/// 叙述人称：训练/生产都必须沿用原文，不能默认第一人称。
///
/// v0.99.34 真机根因：《从姑获鸟开始》原著第 1 章是第三人称（李阎作叙述
/// 主体），StyleDNA 也检测出 `close_third`，但训练链在红线、名册、前情提要
/// 里无条件写「主角始终是『我』」，10 章续写全部改成第一人称。对人称做
/// 确定性判定（先剥离对白——对白里的「我」不代表叙述人称），再按原文
/// 生成红线与语体指令。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NarrationPov {
    #[serde(rename = "first_person")]
    FirstPerson,
    #[serde(rename = "third_person")]
    ThirdPerson,
    #[default]
    #[serde(rename = "unknown")]
    Unknown,
}

impl NarrationPov {
    pub fn is_first_person(self) -> bool {
        matches!(self, Self::FirstPerson)
    }

    pub fn is_third_person(self) -> bool {
        matches!(self, Self::ThirdPerson)
    }

    /// 报告/日志用中文标签。
    pub fn label(self) -> &'static str {
        match self {
            Self::FirstPerson => "第一人称",
            Self::ThirdPerson => "第三人称",
            Self::Unknown => "未判定",
        }
    }

    /// prompt 用的完整叙述规则。
    pub fn prompt_label(self) -> &'static str {
        match self {
            Self::FirstPerson => "第一人称（叙述主体用「我」）",
            Self::ThirdPerson => "第三人称（叙述主体用主角姓名或「他」，不得改成第一人称「我」）",
            Self::Unknown => "以原文为准（不得擅自改换叙述人称）",
        }
    }
}

/// 语体画像（1–10 分维度之外的确定性基线）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct StyleProfile {
    pub chars: usize,
    pub sentences: usize,
    pub avg_sentence_len: f64,
    pub short_ratio: f64,
    pub dialogue_ratio: f64,
    pub first_person_per_k: f64,
    pub colloquial_per_k: f64,
    pub metaphor_per_k: f64,
    /// 叙述人称（剥离对白后判定）。
    pub narration: NarrationPov,
    /// 叙述（剥离对白后）第一人称密度；对白中的「我」不计。
    pub narration_first_person_per_k: f64,
    /// 参与人称判定的叙述字符数。
    pub narration_chars: usize,
}

pub const COLLOQUIAL_MARKERS: &[&str] = &[
    "呗",
    "啥",
    "咋",
    "甭",
    "咱",
    "俺",
    "老子",
    "爷们",
    "哎",
    "哟",
    "嘿",
    "嘛",
    "咯",
    "喽",
    "嘞",
    "特么",
    "他娘的",
    "狗日的",
    "玩意儿",
    "家伙",
    "折腾",
    "瞎",
    "扯",
    "整",
    "闹",
    "攒",
    "揍",
    "混",
    "赔",
    "赚",
    "坑",
    "骗",
    "事儿",
    "得嘞",
    "成嘞",
    "好嘞",
];

pub const METAPHOR_MARKERS: &[&str] = &["像", "仿佛", "好似", "犹如", "似的", "般"];

/// AI 腔高频指纹（真机编审反复点名的项）。
pub const AI_ISM_MARKERS: &[(&str, &str)] = &[
    ("后槽牙", "后槽牙"),
    ("喉头", "喉头"),
    ("头皮", "头皮"),
    ("脊背", "脊背"),
    ("发麻", "身体反应"),
    ("发凉", "身体反应"),
    ("酥麻", "身体反应"),
    ("钻心", "身体反应"),
    ("一紧", "身体反应"),
    ("不由得", "书面转折"),
    ("下意识", "书面转折"),
    ("仿佛", "比喻"),
    ("似乎", "书面转折"),
];

pub fn profile(plain: &str) -> StyleProfile {
    let text = plain.trim();
    let chars = text.chars().count();
    if chars == 0 {
        return StyleProfile::default();
    }
    let sentences = split_sentences(text);
    let sentence_count = sentences.len().max(1);
    let sentence_chars: usize = sentences
        .iter()
        .map(|s| s.chars().filter(|c| is_chinese_or_digit(*c)).count())
        .sum();
    let avg_sentence_len = sentence_chars as f64 / sentence_count as f64;
    let short = sentences
        .iter()
        .filter(|s| s.chars().filter(|c| is_chinese_or_digit(*c)).count() <= 8)
        .count();
    let dialogue_chars = dialogue_span_chars(text);
    let first_person = count_markers(text, &["我", "咱", "俺"]);
    let colloquial = count_markers(text, COLLOQUIAL_MARKERS);
    let metaphor = count_markers(text, METAPHOR_MARKERS);
    let narration = narration_stats(text);
    StyleProfile {
        chars,
        sentences: sentence_count,
        avg_sentence_len,
        short_ratio: short as f64 / sentence_count as f64,
        dialogue_ratio: dialogue_chars as f64 / chars as f64,
        first_person_per_k: first_person as f64 / chars as f64 * 1000.0,
        colloquial_per_k: colloquial as f64 / chars as f64 * 1000.0,
        metaphor_per_k: metaphor as f64 / chars as f64 * 1000.0,
        narration: narration.pov,
        narration_first_person_per_k: narration.first_person_per_k,
        narration_chars: narration.chars,
    }
}

/// 从 StyleDNA 派生一个近似语体基线（无前文原文时使用）。
///
/// StyleDNA 是六维指标（句长/对白比例/比喻密度/视角），不是原文样本；这里
/// 只把它转换成 gate 可用的量化基线。`chars` 用 1 表示「有基线但无原文
/// 字符样本」，不会让 `severe_drift_issue` 跳过句长/对白/比喻核对。
pub fn from_style_dna(dna: &crate::domain::style::StyleDNA) -> Option<StyleProfile> {
    let avg_sentence_len = dna.syntax.avg_sentence_length as f64;
    let dialogue_ratio = dna.dialogue.dialogue_ratio.clamp(0.0, 1.0) as f64;
    let metaphor_per_k = dna.rhetoric.metaphor_density.max(0.0) as f64;
    if avg_sentence_len <= 0.0 && dialogue_ratio <= 0.0 && metaphor_per_k <= 0.0 {
        return None;
    }
    let pov = dna.perspective.pov_type.trim().to_ascii_lowercase();
    let narration = match pov.as_str() {
        "first_person" | "first-person" | "第一人称" => NarrationPov::FirstPerson,
        "close_third" | "third_person" | "third-person" | "omniscient" | "multiple"
        | "第三人称" => NarrationPov::ThirdPerson,
        _ => NarrationPov::Unknown,
    };
    let first_person = narration == NarrationPov::FirstPerson;
    Some(StyleProfile {
        chars: 1,
        sentences: 1,
        avg_sentence_len,
        short_ratio: 0.0,
        dialogue_ratio,
        first_person_per_k: if first_person { 20.0 } else { 0.0 },
        // DNA 没有口语词密度字段；保持 0，让 severe_drift_issue 跳过该项，
        // 但句长/对白/比喻仍照常核对。
        colloquial_per_k: 0.0,
        metaphor_per_k,
        narration,
        narration_first_person_per_k: if first_person { 20.0 } else { 0.0 },
        narration_chars: 1,
    })
}

fn is_chinese_or_digit(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c) || c.is_ascii_digit()
}

/// 叙述人称判定的最小叙述字符数（少于这个视为不足/未知）。
const NARRATION_MIN_CHARS: usize = 120;
/// 叙述第一人称密度（每千字）达到该值判为第一人称叙述。
const NARRATION_FIRST_PERSON_PER_K: f64 = 10.0;
/// 叙述第一人称密度低于该值判为第三人称叙述。
const NARRATION_THIRD_PERSON_MAX_PER_K: f64 = 4.0;

struct NarrationStats {
    pov: NarrationPov,
    chars: usize,
    first_person_per_k: f64,
}

/// 剥离对白（“…”/「…」/『…』/英文直引号）后再统计叙述人称。
/// 对白里的「我」只属于人物台词，不能作为叙述人称证据——真机
/// 《从姑获鸟开始》第 1 章只有对白「我叫李阎」，旧逻辑据此把整本
/// 第三人称小说当成第一人称。
fn narration_stats(plain: &str) -> NarrationStats {
    let narration = strip_dialogue_spans(plain);
    let chars = narration
        .chars()
        .filter(|c| is_chinese_or_digit(*c))
        .count();
    if chars < NARRATION_MIN_CHARS {
        return NarrationStats {
            pov: NarrationPov::Unknown,
            chars,
            first_person_per_k: 0.0,
        };
    }
    let first = count_markers(&narration, &["我", "咱", "俺"]);
    let first_per_k = first as f64 / chars as f64 * 1000.0;
    let pov = if first_per_k >= NARRATION_FIRST_PERSON_PER_K {
        NarrationPov::FirstPerson
    } else if first_per_k <= NARRATION_THIRD_PERSON_MAX_PER_K {
        NarrationPov::ThirdPerson
    } else {
        NarrationPov::Unknown
    };
    NarrationStats {
        pov,
        chars,
        first_person_per_k: first_per_k,
    }
}

/// 从一段正文判定叙述人称（对白不计入）。
pub fn detect_narration_pov_text(plain: &str) -> NarrationPov {
    narration_stats(plain).pov
}

/// 从多章上下文判定叙述人称：按逐章票数取多数，避免单章对白比例
/// 造成误判；票数不足（少于 2 章）时返回 Unknown（不强行套一种人称）。
pub fn detect_narration_pov(chapters: &[(usize, String)]) -> NarrationPov {
    let mut first = 0usize;
    let mut third = 0usize;
    for (_, content) in chapters {
        let plain = crate::export::content::content_to_plain_text(content);
        match detect_narration_pov_text(&plain) {
            NarrationPov::FirstPerson => first += 1,
            NarrationPov::ThirdPerson => third += 1,
            NarrationPov::Unknown => {}
        }
    }
    if first >= 2 && first > third {
        NarrationPov::FirstPerson
    } else if third >= 2 && third > first {
        NarrationPov::ThirdPerson
    } else {
        NarrationPov::Unknown
    }
}

fn strip_dialogue_spans(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        let close = match c {
            '“' => Some('”'),
            '「' => Some('」'),
            '『' => Some('』'),
            '"' => Some('"'),
            _ => None,
        };
        if let Some(close) = close {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != close {
                j += 1;
            }
            // 没有配对闭合时按普通字符处理，避免把后半章全当成对白丢掉。
            if j >= chars.len() {
                out.push(c);
                i += 1;
                continue;
            }
            i = j + 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

fn split_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        if matches!(c, '。' | '！' | '？' | '；' | '\n' | '\r') {
            let trimmed = current.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
            current.clear();
        } else {
            current.push(c);
        }
    }
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        out.push(trimmed.to_string());
    }
    out
}

fn count_markers(text: &str, markers: &[&str]) -> usize {
    markers.iter().map(|m| text.matches(m).count()).sum()
}

fn dialogue_span_chars(text: &str) -> usize {
    let pairs = [('“', '”'), ('「', '」'), ('『', '』')];
    let chars: Vec<char> = text.chars().collect();
    let mut total = 0usize;
    for (open, close) in pairs {
        let mut i = 0usize;
        while i < chars.len() {
            if chars[i] != open {
                i += 1;
                continue;
            }
            let mut j = i + 1;
            while j < chars.len() && chars[j] != close {
                j += 1;
            }
            if j > i + 1 {
                total += j - i - 1;
            }
            i = j + 1;
        }
    }
    total
}

/// 报告用基线一行。
pub fn baseline_line(p: &StyleProfile) -> String {
    if p.chars == 0 {
        return "原文语体基线：不可用（上下文为空）".to_string();
    }
    format!(
        "原文语体基线：叙述人称 {}（叙述第一人称 {:.1}/千字）；平均句长 {:.1} 字；对白占比 {:.0}%；第一人称 {:.1}/千字；口语词 {:.1}/千字；比喻 {:.1}/千字；短句占比 {:.0}%。",
        p.narration.prompt_label(),
        p.narration_first_person_per_k,
        p.avg_sentence_len,
        p.dialogue_ratio * 100.0,
        p.first_person_per_k,
        p.colloquial_per_k,
        p.metaphor_per_k,
        p.short_ratio * 100.0
    )
}

/// 逐章漂移探针：只列偏离基线 ±25% 的指标；全在阈值内时返回一句「正常」。
pub fn drift_report(baseline: &StyleProfile, generated: &[(i32, String)]) -> String {
    if baseline.chars == 0 {
        return "文风漂移探针：无基线（上下文为空）".to_string();
    }
    let mut flagged: Vec<String> = Vec::new();
    for (number, text) in generated {
        if text.trim().is_empty() {
            continue;
        }
        let p = profile(text);
        let mut items: Vec<String> = Vec::new();
        if deviation(p.avg_sentence_len, baseline.avg_sentence_len, 0.25) {
            items.push(format!(
                "句长 {:.1}（基线 {:.1}）",
                p.avg_sentence_len, baseline.avg_sentence_len
            ));
        }
        let dialogue_delta = p.dialogue_ratio - baseline.dialogue_ratio;
        if dialogue_delta.abs() > 0.12 {
            items.push(format!(
                "对白 {:.0}%（基线 {:.0}%）",
                p.dialogue_ratio * 100.0,
                baseline.dialogue_ratio * 100.0
            ));
        }
        if deviation(p.colloquial_per_k, baseline.colloquial_per_k, 0.30) {
            items.push(format!(
                "口语词 {:.1}/千字（基线 {:.1}）",
                p.colloquial_per_k, baseline.colloquial_per_k
            ));
        }
        if deviation(p.first_person_per_k, baseline.first_person_per_k, 0.30) {
            items.push(format!(
                "第一人称 {:.1}/千字（基线 {:.1}）",
                p.first_person_per_k, baseline.first_person_per_k
            ));
        }
        if p.metaphor_per_k > baseline.metaphor_per_k * 2.0 && p.metaphor_per_k >= 1.0 {
            items.push(format!(
                "比喻密度 {:.1}/千字（基线 {:.1}）",
                p.metaphor_per_k, baseline.metaphor_per_k
            ));
        }
        if !items.is_empty() {
            flagged.push(format!("第{number}章 {}", items.join("、")));
        }
    }
    if flagged.is_empty() {
        "文风漂移探针：各章句长/对白/第一人称/口语词/比喻均在基线 ±25% 内".to_string()
    } else {
        crate::agency::continue_assets::truncate_chars(
            &format!("文风漂移探针：{}", flagged.join("｜")),
            520,
        )
    }
}

/// 叙述人称探针：按章统计「原文第三人称 → 续写第一人称」的漂移。
///
/// 这是真机《从姑获鸟开始》的核心错误：原件是第三人称限知，续写 10 章
/// 全部以「我」叙述。文风漂移探针虽然会报第一人称密度偏高，但报告把它
/// 误读成「第一人称自嘲下降」，下一轮继续强化。必须单独输出人称证据。
pub fn pov_report(baseline: &StyleProfile, generated: &[(i32, String)]) -> String {
    if baseline.chars == 0 || baseline.narration == NarrationPov::Unknown {
        return "叙述人称探针：原文人称未判定（上下文不足），以原文样本为准".to_string();
    }
    let mut drift: Vec<i32> = Vec::new();
    let mut first_density: Vec<f64> = Vec::new();
    let mut kept: Vec<i32> = Vec::new();
    for (number, text) in generated {
        if text.trim().is_empty() {
            continue;
        }
        let p = profile(text);
        if baseline.narration == NarrationPov::ThirdPerson
            && p.narration == NarrationPov::FirstPerson
        {
            drift.push(*number);
            first_density.push(p.narration_first_person_per_k);
        } else if baseline.narration == NarrationPov::FirstPerson
            && p.narration == NarrationPov::ThirdPerson
        {
            drift.push(*number);
            first_density.push(p.narration_first_person_per_k);
        } else {
            kept.push(*number);
        }
    }
    let base = baseline.narration_first_person_per_k;
    if !drift.is_empty() {
        let min = first_density.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = first_density.iter().cloned().fold(0.0, f64::max);
        format!(
            "叙述人称探针：原文{}；续写 {} 章改换人称（第{} 章；叙述第一人称 {:.1}–{:.1}/千字，原文基线 {:.1}/千字）",
            baseline.narration.label(),
            drift.len(),
            drift
                .iter()
                .take(10)
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join("、"),
            min,
            max,
            base
        )
    } else {
        format!(
            "叙述人称探针：原文{}，续写保持{}（{} 章核对）",
            baseline.narration.label(),
            baseline.narration.label(),
            kept.len()
        )
    }
}

/// 单章 AI 腔硬核对：真机 editor 点名「心里咯噔×2、后脊梁发麻×2、铺陈
/// 明喻连用」时，聚合探针（10 章合计）会被稀释。这里按章统计，命中重复
/// 套语或比喻密度 >4/千字时，gate 强制修订一次。
pub fn ai_ism_issue(plain: &str) -> Option<String> {
    if plain.trim().is_empty() {
        return None;
    }
    let mut flags: Vec<String> = Vec::new();
    let gez = plain.matches("咯噔").count();
    if gez >= 2 {
        flags.push(format!("咯噔×{gez}"));
    }
    let spine = plain.matches("后脊梁").count() + plain.matches("脊背").count();
    let numb = plain.matches("发麻").count() + plain.matches("发凉").count();
    if spine >= 1 && numb >= 1 {
        flags.push(format!("脊背反应×{}", spine + numb));
    }
    let molar = plain.matches("后槽牙").count();
    if molar >= 1 {
        flags.push(format!("后槽牙×{molar}"));
    }
    let tight = plain.matches("心里一紧").count();
    if tight >= 2 {
        flags.push(format!("心里一紧×{tight}"));
    }
    let nb = count_not_but(plain);
    if nb >= 2 {
        flags.push(format!("不是…而是×{nb}"));
    }
    let p = profile(plain);
    if p.metaphor_per_k > 4.0 {
        flags.push(format!("比喻密度 {:.1}/千字", p.metaphor_per_k));
    }
    if flags.is_empty() {
        None
    } else {
        Some(format!(
            "AI 腔套语重复：{}。优先用动作、对白与平直命名，删掉铺陈式明喻与身体反应成对。",
            flags.join("｜")
        ))
    }
}

fn deviation(value: f64, baseline: f64, ratio: f64) -> bool {
    if baseline <= f64::EPSILON {
        return value > f64::EPSILON;
    }
    ((value - baseline) / baseline).abs() > ratio
}

/// 严重文风漂移 → gate 强制修订问题。
///
/// 真机 2026-11-24 报告：144–153 章句长 9.5–13.3（原文 19.2）、口语词
/// 1.1–1.4/千字（原文 3.3）；149 章 editor 直接判 style 5「冷硬 noir」。
/// 只有 editor 分数触发不够（多数章 style 7 仍通过），这里用确定性指标
/// 兜底：句长偏短 + 口语词不足（或比喻密度超基线 2.5 倍）时，即使 editor
/// 放行也要求修订一次。
pub fn severe_drift_issue(baseline: &StyleProfile, plain: &str) -> Option<String> {
    if baseline.chars == 0 || plain.trim().is_empty() {
        return None;
    }
    let p = profile(plain);
    let mut flags: Vec<String> = Vec::new();
    let short =
        baseline.avg_sentence_len > 0.0 && p.avg_sentence_len < baseline.avg_sentence_len * 0.75;
    let colloquial =
        baseline.colloquial_per_k > 0.5 && p.colloquial_per_k < baseline.colloquial_per_k * 0.65;
    let low_dialogue = p.dialogue_ratio + 0.20 < baseline.dialogue_ratio;
    let metaphor = baseline.metaphor_per_k > 0.3
        && p.metaphor_per_k > baseline.metaphor_per_k * 1.5
        && p.metaphor_per_k > 3.0;
    if short {
        flags.push(format!(
            "平均句长 {:.1} 字（原文 {:.1}）",
            p.avg_sentence_len, baseline.avg_sentence_len
        ));
    }
    if colloquial {
        flags.push(format!(
            "口语词 {:.1}/千字（原文 {:.1}）",
            p.colloquial_per_k, baseline.colloquial_per_k
        ));
    }
    if low_dialogue {
        flags.push(format!(
            "对白占比 {:.0}%（原文 {:.0}%）",
            p.dialogue_ratio * 100.0,
            baseline.dialogue_ratio * 100.0
        ));
    }
    if metaphor {
        flags.push(format!(
            "比喻密度 {:.1}/千字（原文 {:.1}）",
            p.metaphor_per_k, baseline.metaphor_per_k
        ));
    }
    if flags.len() < 2 && !metaphor {
        return None;
    }
    Some(format!(
        "文风严重偏离原文基线：{}。必须按【原文语体样本与基线】恢复原文句长节奏、市井口语与自嘲，禁止冷硬 noir 化与短句堆叠。",
        flags.join("；")
    ))
}

/// 叙述人称漂移 → gate 硬拦截问题。
///
/// 与句长/口语等文风指标不同，人称是叙事结构错误（第三人称原著写成
/// 第一人称「我」会改变故事的信息边界与人物关系），不能被 editor 的
/// style 分掩盖。非空时即使在编辑审计放行也强制修订一次。
pub fn pov_drift_issue(baseline: &StyleProfile, plain: &str) -> Option<String> {
    if baseline.chars == 0 || plain.trim().is_empty() {
        return None;
    }
    if baseline.narration == NarrationPov::Unknown {
        return None;
    }
    let p = profile(plain);
    let base_first = baseline.narration_first_person_per_k;
    let draft_first = p.narration_first_person_per_k;
    let switched = baseline.narration != p.narration && p.narration != NarrationPov::Unknown;
    // 即使整章被判定为 Unknown（叙述不足 120 字），叙述第一人称密度远高于
    // 第三人称基线也判漂移。
    let density_drift = baseline.narration == NarrationPov::ThirdPerson
        && draft_first > 12.0
        && draft_first > base_first * 3.0;
    if !switched && !density_drift {
        return None;
    }
    if baseline.narration == NarrationPov::ThirdPerson
        && (p.narration == NarrationPov::FirstPerson || density_drift)
    {
        return Some(format!(
            "叙述人称漂移：原文是第三人称（叙述第一人称基线 {:.1}/千字），本章改为第一人称叙述（{:.1}/千字）。\
             修订时必须把叙述主体改回第三人称：以主角姓名或「他」叙述，叙述中的「我」一律改成姓名/「他」；\
             对白中的「我」不受此限。",
            base_first, draft_first
        ));
    }
    if baseline.narration == NarrationPov::FirstPerson && p.narration == NarrationPov::ThirdPerson {
        return Some(format!(
            "叙述人称漂移：原文是第一人称（叙述第一人称基线 {:.1}/千字），本章改为第三人称叙述（{:.1}/千字）。\
             修订时必须把叙述主体改回第一人称「我」；对白不受此限。",
            base_first, draft_first
        ));
    }
    None
}

/// AI 腔探针：统计高频指纹，指出重复最多的三项。
pub fn ai_ism_report(generated: &[(i32, String)]) -> String {
    let mut counts: std::collections::HashMap<&'static str, usize> =
        std::collections::HashMap::new();
    let mut body_reaction = 0usize;
    let mut not_but = 0usize;
    let mut metaphor = 0usize;
    for (_, text) in generated {
        if text.trim().is_empty() {
            continue;
        }
        for (marker, label) in AI_ISM_MARKERS {
            let n = text.matches(marker).count();
            if n > 0 {
                *counts.entry(*label).or_insert(0) += n;
            }
            if *label == "身体反应" {
                body_reaction += n;
            }
            if *label == "比喻" {
                metaphor += n;
            }
        }
        not_but += count_not_but(text);
    }
    let profile_all = profile(
        &generated
            .iter()
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
    );
    let mut parts: Vec<String> = Vec::new();
    if let Some((label, n)) = counts
        .iter()
        .max_by_key(|(_, n)| *n)
        .filter(|(_, n)| **n >= 3)
    {
        parts.push(format!("{label}×{n}"));
    }
    if body_reaction >= 3 {
        parts.push(format!("身体反应×{body_reaction}"));
    }
    if not_but >= 2 {
        parts.push(format!("不是…而是×{not_but}"));
    }
    if metaphor >= 3 {
        parts.push(format!(
            "比喻×{metaphor}（{:.1}/千字）",
            profile_all.metaphor_per_k
        ));
    }
    if parts.is_empty() {
        "AI 腔探针：未检出高频 AI 腔".to_string()
    } else {
        format!("AI 腔探针：{}", parts.join("｜"))
    }
}

fn count_not_but(text: &str) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let mut count = 0usize;
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '不' && i + 1 < chars.len() && chars[i + 1] == '是' {
            let mut j = i + 2;
            while j < chars.len() && j < i + 46 {
                if chars[j] == '而' && j + 1 < chars.len() && chars[j + 1] == '是' {
                    count += 1;
                    i = j + 2;
                    break;
                }
                j += 1;
            }
            if j >= chars.len() || j >= i + 46 {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    count
}

/// 原文语体样本：口语样本（对白密集、口语词多）+ 叙述样本（平均句长不
/// 低于基线、对白占比低）。full 最多 4 段/1800 字，compact 1 口语 + 1
/// 叙述/900 字。`pov` 决定叙述人称约束：第三人称原文必须显式禁止把叙述
/// 改成第一人称「我」（真机《从姑获鸟开始》10 章全被改成人称）。
pub fn build_exemplar(context: &[(usize, String)], compact: bool, pov: NarrationPov) -> String {
    let baseline = profile(
        &context
            .iter()
            .map(|(_, content)| crate::export::content::content_to_plain_text(content))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    let mut voice: std::collections::BTreeMap<usize, (String, i32)> =
        std::collections::BTreeMap::new();
    let mut narrative: std::collections::BTreeMap<usize, (String, i32)> =
        std::collections::BTreeMap::new();
    for (number, content) in context {
        let plain = crate::utils::text::TextUtils::strip_leading_chapter_heading(
            &crate::export::content::content_to_plain_text(content),
        );
        for passage in candidate_passages(&plain) {
            let voice_score = passage_score(&passage);
            let entry = voice
                .entry(*number)
                .or_insert((passage.clone(), voice_score));
            if voice_score > entry.1 {
                *entry = (passage.clone(), voice_score);
            }
            let n_score = narrative_score(&passage, &baseline);
            if n_score > 0 {
                let entry = narrative
                    .entry(*number)
                    .or_insert((passage.clone(), n_score));
                if n_score > entry.1 {
                    *entry = (passage, n_score);
                }
            }
        }
    }
    if voice.is_empty() && narrative.is_empty() {
        return String::new();
    }
    // v0.99.18：不再只取首/中/尾章。全量按段落得分排序；v0.99.19 调权重：
    // 全量只取 1 段口语，叙述取 2 段——真机 report 显示模型仍把句长写短，
    // 口语样本（短对话）会强化短句，必须让叙述长句样本占多数样本位。
    let mut voice_pool: Vec<(usize, String, i32)> =
        voice.into_iter().map(|(n, (p, s))| (n, p, s)).collect();
    voice_pool.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    let mut picked: Vec<(&str, usize, String)> = voice_pool
        .into_iter()
        .take(1)
        .map(|(number, passage, _)| ("口语", number, passage))
        .collect();
    let mut narrative_pool: Vec<(usize, String, i32)> =
        narrative.into_iter().map(|(n, (p, s))| (n, p, s)).collect();
    narrative_pool.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    let narrative_take = if compact { 1 } else { 2 };
    for (number, passage, _) in narrative_pool.into_iter().take(narrative_take) {
        picked.push(("叙述", number, passage));
    }

    let cap = if compact { 900 } else { 1800 };
    let header = match pov {
        NarrationPov::FirstPerson => {
            "【原文语体样本与基线（逐章对照；模仿其句长、口语颗粒、第一人称碎嘴、市井物象与自嘲；禁止改成冷硬侦探腔/书面总结腔）】".to_string()
        }
        NarrationPov::ThirdPerson => {
            "【原文语体样本与基线（逐章对照；模仿其句长、口语颗粒、第三人称叙述、市井物象与自嘲；禁止改成第一人称「我」或冷硬侦探腔/书面总结腔）】".to_string()
        }
        NarrationPov::Unknown => {
            "【原文语体样本与基线（逐章对照；模仿其句长、口语颗粒、叙述人称、市井物象与自嘲；禁止改成冷硬侦探腔/书面总结腔）】".to_string()
        }
    };
    let voice_rule = match pov {
        NarrationPov::FirstPerson => {
            "本章句长/对白/第一人称/口语词/比喻应落在原文基线 ±25% 内；叙述沿用第一人称「我」；"
        }
        NarrationPov::ThirdPerson => {
            "本章句长/对白/口语词/比喻应落在原文基线 ±25% 内；叙述必须保持第三人称（用主角姓名或「他」作叙述主体，禁止把叙述改成第一人称「我」；对白中的「我」不受此限，但不得让叙述主体变成「我」）；"
        }
        NarrationPov::Unknown => {
            "本章句长/对白/口语词/比喻应落在原文基线 ±25% 内；叙述人称必须与原文一致（原文第一人称用「我」，原文第三人称用姓名/「他」），不得擅自改换；"
        }
    };
    let mut out = String::new();
    out.push_str(&format!("{header}\n{}\n", baseline_line(&baseline)));
    out.push_str(&format!(
        "写作硬约束：{voice_rule}\
         每章至少 3 处市井碎嘴、语气词或主角自嘲；禁止整章冷硬侦探腔、格言式旁白与书面总结腔；\
         禁止用「后槽牙/喉头一紧/发麻/发凉/酥麻/钻心/心里咯噔/后脊梁发麻」等身体反应套语替代动作与对白，同章同类不得重复；\
         「不是……而是……」每章最多一次；比喻每章不超过 3 处，禁止铺陈式明喻连用。\
         叙述样本用于校准长句与连接词节奏，口语样本用于校准市井对白；两类都要模仿，不能只写短句。\n"
    ));
    for (kind, number, passage) in picked.iter() {
        let passage: String = passage.chars().take(420).collect();
        out.push_str(&format!("[{kind}样本·第{number}章] {passage}\n"));
    }
    crate::agency::continue_assets::truncate_chars(&out, cap)
}

/// 叙述样本评分：优先「平均句长不低于原文基线、对白占比低」的段落。
/// 真机生成句长 9.5–13.3（原文 19.2），只抽口语/对白样本会继续强化短句。
fn narrative_score(passage: &str, baseline: &StyleProfile) -> i32 {
    let p = profile(passage);
    if p.sentences < 2 || p.dialogue_ratio > 0.25 {
        return 0;
    }
    let mut score = 0i32;
    if baseline.avg_sentence_len > 0.0 && p.avg_sentence_len >= baseline.avg_sentence_len {
        score += 4;
    } else if baseline.avg_sentence_len > 0.0
        && p.avg_sentence_len >= baseline.avg_sentence_len * 0.85
    {
        score += 2;
    }
    if p.chars >= 150 {
        score += 1;
    }
    score
}

fn candidate_passages(plain: &str) -> Vec<String> {
    let sentences = split_sentences(plain);
    let mut out = Vec::new();
    let mut current = String::new();
    let mut count = 0usize;
    for sentence in sentences {
        let s = sentence.trim();
        if s.chars().count() < 4 {
            continue;
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(s);
        count += 1;
        let len = current.chars().count();
        if len >= 120 && count >= 2 {
            out.push(current.clone());
            current.clear();
            count = 0;
        }
        if len >= 420 {
            current.clear();
            count = 0;
        }
    }
    if !current.trim().is_empty() && current.chars().count() >= 80 {
        out.push(current);
    }
    out
}

fn passage_score(passage: &str) -> i32 {
    let mut score = 0i32;
    if passage.contains('“') || passage.contains('「') || passage.contains('『') {
        score += 3;
    }
    let colloquial = count_markers(passage, COLLOQUIAL_MARKERS);
    if colloquial >= 3 {
        score += 3;
    } else if colloquial >= 1 {
        score += 1;
    }
    let first_person = passage.matches('我').count();
    if first_person >= 3 {
        score += 2;
    }
    const INTERIOR: [&str; 8] = [
        "我心里",
        "我寻思",
        "我琢磨",
        "我合计",
        "我想着",
        "我暗",
        "我骂",
        "我盘算",
    ];
    if INTERIOR.iter().any(|m| passage.contains(m)) {
        score += 2;
    }
    let len = passage.chars().count();
    if (120..=360).contains(&len) {
        score += 1;
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_detects_dialogue_and_colloquial() {
        let text = "我说：“咋整？甭跟我扯。”我心里琢磨，这事儿得整明白。";
        let p = profile(text);
        assert!(p.dialogue_ratio > 0.2);
        assert!(p.colloquial_per_k > 0.0);
        assert!(p.first_person_per_k > 0.0);
    }

    #[test]
    fn drift_report_flags_shorter_sentences_and_missing_dialogue() {
        let baseline = profile(
            "我 说 道 ： “ 你 这 是 干 啥 ？ 咱 们 得 整 明 白 。 ” 我 心 里 琢 磨 着 ， 这 事 儿 不 能 瞎 扯 。",
        );
        let generated = vec![(
            144,
            "风从巷口灌进来。他没有回头。灯灭了。门关上。远处传来脚步。".to_string(),
        )];
        let line = drift_report(&baseline, &generated);
        assert!(line.contains("第144章"));
        assert!(line.contains("对白") || line.contains("句长"));
    }

    #[test]
    fn severe_drift_issue_flags_short_sentences_and_low_colloquial() {
        let baseline = profile(
            &"我蹲在门槛上，叼着半根烟，心里琢磨着这买卖咋整，嘴上跟老曹扯两句啥，甭管值不值当。"
                .repeat(4),
        );
        let draft = "他推门。门轴响了。灯灭了。风进来。街上没人。";
        let issue = severe_drift_issue(&baseline, draft).expect("应判严重漂移");
        assert!(issue.contains("句长") || issue.contains("口语词"));
        assert!(issue.contains("原文语体样本"));
        let normal =
            "我蹲在门槛上，叼着半根烟，看着院里那棵老槐树的影子一点一点挪到墙根，心里琢磨着这买卖咋整，嘴上还得跟老曹扯两句啥，甭管值不值当。";
        assert!(severe_drift_issue(&baseline, normal).is_none());
    }

    #[test]
    fn compact_exemplar_keeps_both_voice_and_narrative_samples() {
        let context = vec![
            (
                134,
                "我蹲在门槛上，叼着半根烟：“咋整？甭跟老子扯那些没用的。”我心里琢磨，这事儿得整个明白。".repeat(4),
            ),
            (
                135,
                "我蹲在门槛上，看着院里那棵老槐树的影子一点一点挪到墙根，心里琢磨着这趟买卖到底值不值当，嘴上还得跟老曹扯两句闲篇。".repeat(4),
            ),
        ];
        let exemplar = build_exemplar(&context, true, NarrationPov::FirstPerson);
        assert!(exemplar.contains("口语样本"), "{exemplar}");
        assert!(
            exemplar.contains("叙述样本"),
            "compact 必须保留叙述样本: {exemplar}"
        );
    }

    #[test]
    fn ai_ism_issue_flags_repeated_body_reactions_per_chapter() {
        let text = "心里咯噔一下，后脊梁发麻。像老门轴，又像没人要的澡盆。";
        let issue = ai_ism_issue(text).expect("应判单章 AI 腔");
        assert!(
            issue.contains("咯噔") || issue.contains("脊背") || issue.contains("比喻"),
            "{issue}"
        );
        assert!(ai_ism_issue("他推门，灯灭了。").is_none());
    }

    #[test]
    fn ai_ism_report_counts_not_but_and_body_reactions() {
        let generated = vec![(
            144,
            "不是他不想，而是他不能。后槽牙咬了一下，喉头一紧，头皮发麻，脊背发凉。不是风，而是雨。".to_string(),
        )];
        let line = ai_ism_report(&generated);
        assert!(line.contains("不是…而是"));
        assert!(line.contains("身体反应") || line.contains("后槽牙"));
    }

    #[test]
    fn baseline_from_style_dna_enforces_sentence_length_without_prose() {
        use crate::domain::style::StyleDNA;
        let mut dna = StyleDNA::new("生产风格");
        dna.syntax.avg_sentence_length = 30;
        dna.dialogue.dialogue_ratio = 0.35;
        dna.rhetoric.metaphor_density = 1.0;
        dna.perspective.pov_type = "first_person".into();
        let baseline = from_style_dna(&dna).expect("DNA 有指标，应生成基线");
        assert_eq!(baseline.avg_sentence_len, 30.0);
        assert!((baseline.dialogue_ratio - 0.35).abs() < 1e-6);
        assert!(baseline_line(&baseline).contains("30.0"));
        let issue =
            severe_drift_issue(&baseline, "他推门。灯灭了。风进来。").expect("短句应触发漂移");
        assert!(issue.contains("句长") || issue.contains("对白"));
    }

    #[test]
    fn exemplar_prefers_colloquial_dialogue_passages() {
        let context = vec![
            (
                134,
                "我走进院子。风很大。院墙很旧。屋檐上落着灰。".repeat(4),
            ),
            (
                135,
                "我蹲在门槛上，叼着半根烟：“咋整？甭跟老子扯那些没用的。”我心里琢磨，这事儿得整个明白。".repeat(3),
            ),
            (
                136,
                "夜里有雨。灯很暗。街上没人。".repeat(4),
            ),
        ];
        let exemplar = build_exemplar(&context, false, NarrationPov::FirstPerson);
        assert!(exemplar.contains("原文语体基线"));
        assert!(exemplar.contains("咋整") || exemplar.contains("甭跟"));
        assert!(exemplar.contains("写作硬约束"));
    }

    #[test]
    fn narration_pov_ignores_dialogue_self_identification() {
        // 真机《从姑获鸟开始》第 1 章只有对白「我叫李阎」，叙述是第三人称。
        // 旧逻辑把对白里的「我」当叙述人称，整本被当成第一人称改写。
        let chapter = format!(
            "李阎推门进屋。他看见桌上放着一把刀。李阎把手伸过去，又缩回来。门外有人走动。\
             他低声问自己：这是不是圈套。李阎想起昨天的事，脸上没什么。他退了一步。\
             “我叫李阎。”他说。{}",
            "李阎贴着墙根听了一会儿，屋里还是没人应声。他弯腰捡起地上的纸，又放下。\
             门外脚步远了，他这才把门闩上。"
                .repeat(4)
        );
        assert_eq!(
            detect_narration_pov_text(&chapter),
            NarrationPov::ThirdPerson
        );
        let chapters = vec![
            (1usize, chapter.clone()),
            (2usize, chapter.clone()),
            (3usize, chapter.clone()),
        ];
        assert_eq!(detect_narration_pov(&chapters), NarrationPov::ThirdPerson);
    }

    #[test]
    fn narration_pov_detects_first_person_original() {
        let chapter = format!(
            "我推门进屋。我看见桌上放着一把刀。我把手伸过去，又缩回来。门外有人走动。\
             我低声问自己：这是不是圈套。我想起昨天的事，脸上没什么。我退了一步。{}",
            "我贴着墙根听了一会儿，屋里还是没人应声。我弯腰捡起地上的纸，又放下。\
             门外脚步远了，我这才把门闩上。"
                .repeat(4)
        );
        assert_eq!(
            detect_narration_pov_text(&chapter),
            NarrationPov::FirstPerson
        );
        assert_eq!(profile(&chapter).narration, NarrationPov::FirstPerson);
    }

    #[test]
    fn pov_drift_issue_flags_third_person_original_rewritten_as_first() {
        let original = format!(
            "李阎推门进屋。他看见桌上放着一把刀。李阎把手伸过去，又缩回来。门外有人走动。\
             他低声问自己：这是不是圈套。李阎想起昨天的事，脸上没什么。他退了一步。{}",
            "李阎贴着墙根听了一会儿，屋里还是没人应声。他弯腰捡起地上的纸，又放下。\
             门外脚步远了，他这才把门闩上。"
                .repeat(4)
        );
        let baseline = profile(&original);
        assert_eq!(baseline.narration, NarrationPov::ThirdPerson);
        let rewritten = format!(
            "我推门进屋。我看见桌上放着一把刀。我把手伸过去，又缩回来。门外有人走动。\
             我低声问自己：这是不是圈套。我想起昨天的事，脸上没什么。我退了一步。{}",
            "我贴着墙根听了一会儿，屋里还是没人应声。我弯腰捡起地上的纸，又放下。\
             门外脚步远了，我这才把门闩上。"
                .repeat(4)
        );
        let issue =
            pov_drift_issue(&baseline, &rewritten).expect("第三人称原著写成第一人称应判漂移");
        assert!(issue.contains("叙述人称漂移"), "{issue}");
        assert!(issue.contains("第三人称"), "{issue}");
        assert!(issue.contains("第一人称"), "{issue}");
        // 对白里出现「我」不触发漂移。
        let kept = format!(
            "李阎推门进屋。他看见桌上放着一把刀。李阎把手伸过去，又缩回来。\
             “我先把门闩上。”他说。{}",
            "李阎贴着墙根听了一会儿，屋里还是没人应声。他弯腰捡起地上的纸，又放下。\
             门外脚步远了，他这才把门闩上。"
                .repeat(4)
        );
        assert!(pov_drift_issue(&baseline, &kept).is_none(), "{kept}");
        let report = pov_report(&baseline, &[(11, rewritten), (12, kept.clone())]);
        assert!(report.contains("叙述人称探针"), "{report}");
        assert!(report.contains("改换人称"), "{report}");
        assert!(report.contains("第11"), "{report}");
    }

    #[test]
    fn exemplar_third_person_forbids_first_person_narration() {
        let context = vec![
            (
                11usize,
                "李阎推门进屋。他看见桌上放着一把刀。门外有人走动，他退了一步。\
                 李阎贴着墙根听了一会儿，屋里还是没人应声。他弯腰捡起地上的纸，又放下。"
                    .repeat(6),
            ),
            (
                12usize,
                "他走在雨里。街上有灯，有车，有人低声说话。李阎低着头，把领子竖起来。\
                 他没有回头，只听见身后的脚步声越来越近。"
                    .repeat(6),
            ),
        ];
        let exemplar = build_exemplar(&context, true, NarrationPov::ThirdPerson);
        assert!(exemplar.contains("第三人称"), "{exemplar}");
        assert!(
            exemplar.contains("禁止把叙述改成第一人称「我」"),
            "{exemplar}"
        );
        assert!(
            !exemplar.contains("模仿其句长、口语颗粒、第一人称碎嘴"),
            "{exemplar}"
        );
    }
}
