use super::{canonical_stat_key, is_non_power_talent_entry, normalize_talent_key, TalentDef};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct TalentEntry {
    pub name: String,
    pub norm_key: String,
    pub rarity: String,
    pub category: String,
    pub desc: String,
    pub req_summary: String,
    pub reason: String,
    pub acquired_manually: bool,
    pub acquired_scanned: bool,
    pub raw_ocr_text: Option<String>,
    pub match_score: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExtraGroup {
    Power,
    Unbounded,
    Equipment,
    OathQuest,
    Background,
    Unknown,
}

impl ExtraGroup {
    pub const ALL: [ExtraGroup; 6] = [
        ExtraGroup::Power,
        ExtraGroup::Unbounded,
        ExtraGroup::Equipment,
        ExtraGroup::OathQuest,
        ExtraGroup::Background,
        ExtraGroup::Unknown,
    ];

    pub fn id(self) -> u8 {
        match self {
            ExtraGroup::Power => 0,
            ExtraGroup::Unbounded => 1,
            ExtraGroup::Equipment => 2,
            ExtraGroup::OathQuest => 3,
            ExtraGroup::Background => 4,
            ExtraGroup::Unknown => 5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ExtraGroup::Power => "Power (Lệch build)",
            ExtraGroup::Unbounded => "Unbounded",
            ExtraGroup::Equipment => "Equipment / Outfit / Weapon",
            ExtraGroup::OathQuest => "Oath / Quest / Murmur / Faction",
            ExtraGroup::Background => "Origin / Aspect / Echo / Innate",
            ExtraGroup::Unknown => "Khác / Chưa khớp DB",
        }
    }

    pub fn reason(self) -> &'static str {
        match self {
            ExtraGroup::Power => "Lấy dư — cân nhắc Shrine of Chance / Blasphemy",
            ExtraGroup::Unbounded => "Vượt giới hạn 75 stat (không roll từ thẻ Power)",
            ExtraGroup::Equipment => "Talent từ trang bị / outfit / vũ khí",
            ExtraGroup::OathQuest => "Talent từ Oath / Quest / Murmur / Faction",
            ExtraGroup::Background => "Talent nền (Origin / Aspect / Echo / Innate)",
            ExtraGroup::Unknown => "Chưa khớp DB — kiểm tra lại ảnh OCR hoặc nhập tay",
        }
    }
}

pub fn classify_extra_group(e: &TalentEntry) -> ExtraGroup {
    let rar = e.rarity.trim().to_ascii_lowercase();
    let cat = e.category.trim().to_ascii_lowercase();
    if super::is_unbounded_talent(&e.name, &e.category) {
        return ExtraGroup::Unbounded;
    }
    if matches!(rar.as_str(), "equipment" | "outfit" | "weapon" | "spec")
        || matches!(cat.as_str(), "equipment" | "outfit" | "weapon" | "weapon master" | "spec")
    {
        return ExtraGroup::Equipment;
    }
    if matches!(rar.as_str(), "oath" | "quest" | "murmur" | "faction")
        || matches!(cat.as_str(), "oath" | "quest" | "murmur" | "faction" | "oathless")
    {
        return ExtraGroup::OathQuest;
    }
    if matches!(
        rar.as_str(),
        "origin" | "aspect" | "echo" | "innate" | "flaw" | "boon" | "resonance"
    ) || matches!(
        cat.as_str(),
        "origin" | "aspect" | "echo" | "innate" | "flaw" | "boon" | "resonance" | "vortex echo"
    ) || super::is_non_power_talent(&e.name, &e.category)
    {
        return ExtraGroup::Background;
    }
    if e.match_score <= 0.0 && rar.is_empty() && cat.is_empty() {
        return ExtraGroup::Unknown;
    }
    ExtraGroup::Power
}

#[derive(Debug, Clone)]
pub struct ShrineComparison {
    pub pre_shrine_missing: Vec<TalentEntry>,
    pub post_shrine_obtainable: Vec<TalentEntry>,
    pub matched: Vec<TalentEntry>,
    pub extra_off_build: Vec<TalentEntry>,
    pub extra_non_power: Vec<TalentEntry>,
    pub target_count: usize,
    pub obtained_count: usize,
    pub progress_pct: f32,
    pub ready_for_shrine: bool,
    pub status_banner: String,
    pub power_warning: Option<String>,
}

fn is_rarity_or_meta_tag(raw: &str) -> bool {
    matches!(
        raw.trim().trim_end_matches(['.', ':', ';']).trim().to_ascii_lowercase().as_str(),
        "common"
            | "rare"
            | "advanced"
            | "legendary"
            | "uncommon"
            | "mythic"
            | "power"
            | "equipment"
            | "outfit"
            | "weapon"
            | "aspect"
            | "quest"
            | "oath"
            | "origin"
            | "echo"
            | "faction"
            | "murmur"
            | "spec"
            | "boon"
            | "flaw"
            | "resonance"
            | "innate"
            | "talent"
            | "talents"
            | "mantra"
            | "mantras"
            | "attributes"
            | "stats"
            | "search"
            | "card"
            | "pre-shrine"
            | "post-shrine"
            | "pre shrine"
            | "post shrine"
    )
}

fn strip_wrapping_str_pair<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let inner = s.strip_prefix(open)?.strip_suffix(close)?;
    if !inner.is_empty() && !inner.contains(open) && !inner.contains(close) {
        Some(inner)
    } else {
        None
    }
}

fn strip_leading_bracket_tag(s: &str) -> Option<&str> {
    for (open, close) in [('[', ']'), ('(', ')'), ('{', '}')] {
        if let Some(rest) = s.strip_prefix(open) {
            if let Some((tag, after)) = rest.split_once(close) {
                if is_rarity_or_meta_tag(tag) {
                    return Some(after.trim());
                }
            }
        }
    }
    None
}

fn strip_trailing_bracket_tag(s: &str) -> Option<&str> {
    for (open, close) in [('[', ']'), ('(', ')'), ('{', '}')] {
        if let Some(before_close) = s.strip_suffix(close) {
            if let Some((before, tag)) = before_close.rsplit_once(open) {
                if is_rarity_or_meta_tag(tag) {
                    return Some(before.trim());
                }
            }
        }
    }
    None
}

fn strip_trailing_separator_tag(s: &str) -> Option<&str> {
    for sep in [" - ", " – ", " — ", ":"] {
        if let Some((before, tag)) = s.rsplit_once(sep) {
            if is_rarity_or_meta_tag(tag) {
                return Some(before.trim());
            }
        }
    }
    None
}

fn clean_talent_segment(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    for _ in 0..8 {
        let prev = s;
        s = s.trim().trim_end_matches([',', ';']).trim();

        for (open, close) in [
            ("**", "**"),
            ("*", "*"),
            ("__", "__"),
            ("`", "`"),
            ("\"", "\""),
            ("[", "]"),
            ("(", ")"),
            ("{", "}"),
        ] {
            if let Some(inner) = strip_wrapping_str_pair(s, open, close) {
                s = inner.trim();
            }
        }

        for prefix in [
            "- [ ]", "- [x]", "- [X]", "[ ]", "[x]", "[X]", "•", "·", "▪", "▸", "►", "-", "–",
            "—", "*", ">", "+",
        ] {
            if prefix == "*" && s.starts_with("**") {
                continue;
            }
            if let Some(rest) = s.strip_prefix(prefix) {
                s = rest.trim();
            }
        }

        // Strip leading numbering like "1. ", "12) ", or "3: "
        let after_digits = s.trim_start_matches(|c: char| c.is_ascii_digit());
        if after_digits.len() < s.len() {
            if let Some(rest) = after_digits
                .strip_prefix('.')
                .or_else(|| after_digits.strip_prefix(')'))
                .or_else(|| after_digits.strip_prefix(':'))
            {
                if after_digits.starts_with('.')
                    || after_digits.starts_with(')')
                    || rest.starts_with(char::is_whitespace)
                    || rest.is_empty()
                {
                    s = rest.trim();
                }
            }
        }

        if let Some(rest) = strip_leading_bracket_tag(s) {
            s = rest;
        }
        if let Some(rest) = strip_trailing_bracket_tag(s) {
            s = rest;
        }
        if let Some(rest) = strip_trailing_separator_tag(s) {
            s = rest;
        }

        if s == prev {
            break;
        }
    }

    // Trim stray unmatched OCR brackets at the edges while keeping balanced text intact.
    loop {
        let prev = s;
        s = s.trim().trim_matches(['[', ']', '{', '}']).trim();
        if s.starts_with('(') && !s.contains(')') {
            s = s.trim_start_matches('(').trim();
        }
        if s.ends_with(')') && !s.contains('(') {
            s = s.trim_end_matches(')').trim();
        }
        if s == prev {
            break;
        }
    }

    if s.len() >= 2 && s.chars().any(|c| c.is_ascii_alphabetic()) && !is_rarity_or_meta_tag(s) {
        Some(s.to_string())
    } else {
        None
    }
}

/// Parses multi-line OCR/manual talent text into clean candidate lines.
pub fn parse_talent_lines(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in raw.lines() {
        for seg in line.split(['|', '¦', '│']) {
            if let Some(clean) = clean_talent_segment(seg) {
                out.push(clean);
            }
        }
    }
    out
}

fn fuzzy_pair_score(a: &str, b: &str) -> f64 {
    if a == b {
        1.0
    } else {
        0.55 * strsim::jaro_winkler(a, b) + 0.45 * strsim::normalized_levenshtein(a, b)
    }
}

/// Splits a horizontally merged OCR row (e.g. `"Bulldozer LS Ghost m Old Habits Die Hard"` or
/// `"Cold Front Spinning Swordsman"`) into individual known talents from `db`, while preserving
/// single talents (including minor OCR typos) and unknown entries verbatim.
pub fn split_merged_line_against_db(line: &str, db: &[TalentDef]) -> Vec<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() || db.is_empty() {
        return Vec::new();
    }

    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() <= 1 {
        return vec![trimmed.to_string()];
    }

    // Build normalized lookup map (spaced word tokens -> canonical name)
    let mut exact_map: BTreeMap<String, String> = BTreeMap::new();
    let mut max_db_words = 1usize;
    for d in db {
        let tk: Vec<String> = d
            .name
            .split_whitespace()
            .map(normalize_talent_key)
            .filter(|k| !k.is_empty())
            .collect();
        if tk.is_empty() {
            continue;
        }
        max_db_words = max_db_words.max(tk.len());
        exact_map.entry(tk.join(" ")).or_insert_with(|| d.name.clone());
    }

    let norm_words: Vec<String> = words.iter().map(|w| normalize_talent_key(w)).collect();
    let full_key = norm_words
        .iter()
        .filter(|w| !w.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    if let Some(canon) = exact_map.get(&full_key) {
        return vec![canon.clone()];
    }

    // Guard single talents with minor OCR typos (e.g. "Perfect Flsh") so they are never split.
    let q_joined = normalize_talent_key(trimmed);
    let mut best_single: Option<(String, f64)> = None;
    for d in db {
        let d_words = d.name.split_whitespace().count();
        if d_words.abs_diff(words.len()) > 1 {
            continue;
        }
        let dk = normalize_talent_key(&d.name);
        if dk.is_empty() {
            continue;
        }
        let s = fuzzy_pair_score(&q_joined, &dk);
        if s >= 0.85 && best_single.as_ref().is_none_or(|(_, bs)| s > *bs) {
            best_single = Some((d.name.clone(), s));
        }
    }
    if let Some((canon, _)) = best_single {
        return vec![canon];
    }

    // Greedy longest-span exact matching across word boundaries.
    let n = words.len();
    let max_span = max_db_words.min(n);
    let mut extracted: Vec<String> = Vec::new();
    let mut leftover: Vec<&str> = Vec::new();
    let mut matched_any = false;
    let mut i = 0;

    let flush_leftover = |buf: &mut Vec<&str>, out: &mut Vec<String>| {
        if buf.is_empty() {
            return;
        }
        let phrase = buf.join(" ");
        let alpha_len: usize = phrase.chars().filter(|c| c.is_ascii_alphanumeric()).count();
        buf.clear();
        // Drop short icon-noise tokens (e.g. "LS", "m", "ii") between recognized talent pills.
        if alpha_len < 3 {
            return;
        }
        let pk = normalize_talent_key(&phrase);
        let mut best: Option<(String, f64)> = None;
        let p_words = phrase.split_whitespace().count();
        for d in db {
            if d.name.split_whitespace().count().abs_diff(p_words) > 1 {
                continue;
            }
            let dk = normalize_talent_key(&d.name);
            if dk.is_empty() {
                continue;
            }
            let thr = if p_words <= 1 { 0.84 } else { 0.82 };
            let s = fuzzy_pair_score(&pk, &dk);
            if s >= thr && best.as_ref().is_none_or(|(_, bs)| s > *bs) {
                best = Some((d.name.clone(), s));
            }
        }
        if let Some((canon, _)) = best {
            out.push(canon);
        }
    };

    while i < n {
        if norm_words[i].is_empty() {
            i += 1;
            continue;
        }
        let mut hit: Option<(usize, String)> = None;
        let span_limit = max_span.min(n - i);
        for len in (1..=span_limit).rev() {
            let slice = &norm_words[i..i + len];
            if slice.iter().any(|w| w.is_empty()) {
                continue;
            }
            let key = slice.join(" ");
            if let Some(canon) = exact_map.get(&key) {
                // Skip 1-char exact coincidences inside a longer merged line.
                if len == 1 && key.len() < 3 {
                    continue;
                }
                hit = Some((len, canon.clone()));
                break;
            }
        }
        if let Some((len, canon)) = hit {
            flush_leftover(&mut leftover, &mut extracted);
            extracted.push(canon);
            matched_any = true;
            i += len;
        } else {
            leftover.push(words[i]);
            i += 1;
        }
    }
    flush_leftover(&mut leftover, &mut extracted);

    if matched_any {
        extracted
    } else {
        vec![trimmed.to_string()]
    }
}

/// Computes fuzzy similarity (`jaro_winkler` + `normalized_levenshtein`) against build targets and DB.
pub fn fuzzy_match_talent(
    raw: &str,
    db: &[TalentDef],
    target_talents: &[String],
    threshold: f64,
) -> Option<(String, f64)> {
    let q = normalize_talent_key(raw);
    if q.is_empty() {
        return None;
    }

    let mut best: Option<(String, f64)> = None;
    let mut consider = |candidate: &str| {
        let ck = normalize_talent_key(candidate);
        if ck.is_empty() {
            return;
        }
        let score = if ck == q {
            1.0
        } else {
            let jw = strsim::jaro_winkler(&q, &ck);
            let nl = strsim::normalized_levenshtein(&q, &ck);
            0.55 * jw + 0.45 * nl
        };
        if best.as_ref().is_none_or(|(_, bs)| score > *bs) {
            best = Some((candidate.to_string(), score));
        }
    };

    for t in target_talents {
        consider(t);
    }
    for d in db {
        consider(&d.name);
    }

    best.filter(|(_, s)| *s >= threshold)
}

/// Merges incoming OCR/pasted talents into `existing` without adding normalized or fuzzy-matched duplicates.
/// Returns `(merged_list, added_count)`.
pub fn dedupe_scanned_talents(
    existing: &[String],
    incoming: &[String],
    db: &[TalentDef],
    target_talents: &[String],
    threshold: f64,
) -> (Vec<String>, usize) {
    let mut merged: Vec<String> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    for raw in existing {
        let trimmed = raw.trim();
        let raw_nk = normalize_talent_key(trimmed);
        if trimmed.is_empty() || raw_nk.is_empty() {
            continue;
        }
        let canon_nk = fuzzy_match_talent(trimmed, db, target_talents, threshold)
            .map(|(canon, _)| normalize_talent_key(&canon))
            .filter(|k| !k.is_empty());

        let is_dup = seen.contains(&raw_nk)
            || canon_nk.as_ref().is_some_and(|ck| seen.contains(ck));
        if is_dup {
            continue;
        }
        seen.insert(raw_nk);
        if let Some(ck) = canon_nk {
            seen.insert(ck);
        }
        merged.push(trimmed.to_string());
    }

    let mut added = 0usize;
    for raw in incoming {
        let trimmed = raw.trim();
        let raw_nk = normalize_talent_key(trimmed);
        if trimmed.is_empty() || raw_nk.is_empty() {
            continue;
        }
        let matched = fuzzy_match_talent(trimmed, db, target_talents, threshold);
        let canon_nk = matched
            .as_ref()
            .map(|(canon, _)| normalize_talent_key(canon))
            .filter(|k| !k.is_empty());

        let is_dup = seen.contains(&raw_nk)
            || canon_nk.as_ref().is_some_and(|ck| seen.contains(ck));
        if is_dup {
            continue;
        }
        seen.insert(raw_nk);
        let display = match matched {
            Some((canon, _)) => {
                let ck = normalize_talent_key(&canon);
                if !ck.is_empty() {
                    seen.insert(ck);
                }
                canon
            }
            None => trimmed.to_string(),
        };
        merged.push(display);
        added += 1;
    }

    (merged, added)
}

fn short_stat_label(raw: &str) -> String {
    let ck = canonical_stat_key(raw);
    match ck.as_str() {
        "strength" => "STR".to_string(),
        "fortitude" => "FTD".to_string(),
        "agility" => "AGI".to_string(),
        "intelligence" => "INT".to_string(),
        "willpower" => "WLP".to_string(),
        "charisma" => "CHA".to_string(),
        "light" => "LHT".to_string(),
        "medium" => "MED".to_string(),
        "heavy" => "HVY".to_string(),
        "flamecharm" => "FLM".to_string(),
        "frostdraw" => "FRO".to_string(),
        "thundercall" => "THD".to_string(),
        "galebreathe" => "GAL".to_string(),
        "shadowcast" => "SHD".to_string(),
        "ironsing" => "IRN".to_string(),
        "bloodrend" => "BLD".to_string(),
        other => other.to_ascii_uppercase(),
    }
}

/// Returns `(SHORT_LABEL, pre_value, post_value)` for stats where `post < pre`, sorted by biggest drop first.
pub fn stat_drop_summary(
    pre_stats: &BTreeMap<String, i32>,
    post_stats: &BTreeMap<String, i32>,
) -> Vec<(String, i32, i32)> {
    let mut pre_norm: BTreeMap<String, i32> = BTreeMap::new();
    for (k, &v) in pre_stats {
        pre_norm
            .entry(canonical_stat_key(k))
            .and_modify(|cur| *cur = (*cur).max(v))
            .or_insert(v);
    }

    let mut post_norm: BTreeMap<String, i32> = BTreeMap::new();
    for (k, &v) in post_stats {
        post_norm
            .entry(canonical_stat_key(k))
            .and_modify(|cur| *cur = (*cur).max(v))
            .or_insert(v);
    }

    let mut drops = Vec::new();
    for (ck, &pre_v) in &pre_norm {
        let post_v = post_norm.get(ck).copied().unwrap_or(0);
        if post_v < pre_v {
            drops.push((short_stat_label(ck), pre_v, post_v));
        }
    }
    drops.sort_by(|a, b| (b.1 - b.2).cmp(&(a.1 - a.2)).then_with(|| a.0.cmp(&b.0)));
    drops
}

fn format_reqs(reqs: &BTreeMap<String, i32>) -> String {
    if reqs.is_empty() {
        return String::new();
    }
    let mut parts: Vec<String> = Vec::new();
    for (k, &v) in reqs {
        parts.push(format!("{} {}", v, short_stat_label(k)));
    }
    parts.join(", ")
}

/// Checks whether a target talent MUST be acquired before Shrine of Order.
/// Returns `Some(reason)` if Pre-Shrine, else `None` (Post-Shrine obtainable).
fn pre_shrine_reason(
    def: Option<&TalentDef>,
    has_pre_shrine: bool,
    pre_stats: &BTreeMap<String, i32>,
    post_stats: &BTreeMap<String, i32>,
) -> Option<String> {
    if !has_pre_shrine {
        return None;
    }
    let d = def?;
    let mut dropped = Vec::new();
    for (rk, &req_val) in &d.reqs {
        if req_val <= 0 {
            continue;
        }
        let ck = canonical_stat_key(rk);
        let pre_v = pre_stats.get(&ck).copied().unwrap_or(0);
        let post_v = post_stats.get(&ck).copied().unwrap_or(0);
        if pre_v >= req_val && post_v < req_val {
            dropped.push(format!("{} ({}→{})", ck.to_ascii_uppercase(), pre_v, post_v));
        }
    }
    if !dropped.is_empty() {
        return Some(format!("Stat giảm sau Shrine: {}", dropped.join(", ")));
    }
    if d.is_pre_shrine_hint {
        // Only hint Pre-Shrine when all reqs were actually satisfied pre-shrine (or stats empty).
        let satisfied_pre = d.reqs.is_empty()
            || d.reqs.iter().all(|(rk, &req_val)| {
                let ck = canonical_stat_key(rk);
                pre_stats.get(&ck).copied().unwrap_or(0) >= req_val
            });
        let satisfied_post = !d.reqs.is_empty()
            && d.reqs.iter().all(|(rk, &req_val)| {
                let ck = canonical_stat_key(rk);
                post_stats.get(&ck).copied().unwrap_or(0) >= req_val
            });
        if satisfied_pre && !satisfied_post {
            return Some("Thường lấy trước Shrine (stat/yêu cầu)".to_string());
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub fn compare_talents(
    target_talents: &[String],
    scanned_raw: &[String],
    manual_acquired: &BTreeSet<String>,
    db: &[TalentDef],
    has_pre_shrine: bool,
    pre_stats: &BTreeMap<String, i32>,
    post_stats: &BTreeMap<String, i32>,
    current_power: i32,
    shrine_power: i32,
    filter_non_power: bool,
    fuzzy_threshold: f64,
) -> ShrineComparison {
    let db_map: BTreeMap<String, &TalentDef> = db
        .iter()
        .map(|d| (normalize_talent_key(&d.name), d))
        .collect();

    // Build normalized lookup of scanned talents using fuzzy matching.
    let mut scanned_map: BTreeMap<String, (String, String, f64)> = BTreeMap::new();
    for raw in scanned_raw {
        let trimmed = raw.trim();
        if trimmed.is_empty() || is_rarity_or_meta_tag(trimmed) {
            continue;
        }
        if let Some((canon_name, score)) = fuzzy_match_talent(trimmed, db, target_talents, fuzzy_threshold) {
            let nk = normalize_talent_key(&canon_name);
            let replace = scanned_map.get(&nk).is_none_or(|(_, _, s)| score > *s);
            if replace {
                scanned_map.insert(nk, (canon_name, trimmed.to_string(), score));
            }
        } else {
            let nk = normalize_talent_key(trimmed);
            if !nk.is_empty() {
                scanned_map
                    .entry(nk)
                    .or_insert_with(|| (trimmed.to_string(), trimmed.to_string(), 0.0));
            }
        }
    }

    let manual_norm: BTreeSet<String> = manual_acquired
        .iter()
        .map(|s| normalize_talent_key(s))
        .filter(|s| !s.is_empty())
        .collect();

    // Deduplicate target talents while filtering Origin/Aspect/Echo/Quest if enabled.
    let mut seen_targets = BTreeSet::new();
    let mut pre_shrine_missing = Vec::new();
    let mut post_shrine_obtainable = Vec::new();
    let mut matched = Vec::new();

    for tname in target_talents {
        let nk = normalize_talent_key(tname);
        if nk.is_empty() || !seen_targets.insert(nk.clone()) {
            continue;
        }
        let def = db_map.get(&nk).copied();
        let cat = def.map(|d| d.category.as_str()).unwrap_or("");
        let rarity = def.map(|d| d.rarity.clone()).unwrap_or_default();
        if filter_non_power && is_non_power_talent_entry(tname, cat, &rarity) {
            continue;
        }
        let desc = def.map(|d| d.desc.clone()).unwrap_or_default();
        let req_summary = def.map(|d| format_reqs(&d.reqs)).unwrap_or_default();
        let pre_reason = pre_shrine_reason(def, has_pre_shrine, pre_stats, post_stats);

        let scan_hit = scanned_map.get(&nk);
        let manual_hit = manual_norm.contains(&nk);

        if scan_hit.is_some() || manual_hit {
            matched.push(TalentEntry {
                name: tname.clone(),
                norm_key: nk,
                rarity,
                category: cat.to_string(),
                desc,
                req_summary,
                reason: pre_reason.unwrap_or_default(),
                acquired_manually: manual_hit,
                acquired_scanned: scan_hit.is_some(),
                raw_ocr_text: scan_hit.map(|(_, r, _)| r.clone()),
                match_score: scan_hit.map(|(_, _, sc)| *sc).unwrap_or(1.0),
            });
        } else if let Some(reason) = pre_reason {
            pre_shrine_missing.push(TalentEntry {
                name: tname.clone(),
                norm_key: nk,
                rarity,
                category: cat.to_string(),
                desc,
                req_summary,
                reason,
                acquired_manually: false,
                acquired_scanned: false,
                raw_ocr_text: None,
                match_score: 0.0,
            });
        } else {
            post_shrine_obtainable.push(TalentEntry {
                name: tname.clone(),
                norm_key: nk,
                rarity,
                category: cat.to_string(),
                desc,
                req_summary,
                reason: "Có thể roll sau Shrine of Order".to_string(),
                acquired_manually: false,
                acquired_scanned: false,
                raw_ocr_text: None,
                match_score: 0.0,
            });
        }
    }

    // Extra / Off-Build talents (scanned in screenshots but NOT in target build),
    // cleanly separated between Power off-build and non-Power categories (Unbounded, Equipment, etc.).
    let mut extra_off_build = Vec::new();
    let mut extra_non_power = Vec::new();
    for (nk, (canon_name, raw_text, score)) in &scanned_map {
        if seen_targets.contains(nk) || is_rarity_or_meta_tag(canon_name) {
            continue;
        }
        let def = db_map.get(nk).copied();
        let cat = def.map(|d| d.category.as_str()).unwrap_or("");
        let rarity = def.map(|d| d.rarity.clone()).unwrap_or_default();
        let mut entry = TalentEntry {
            name: canon_name.clone(),
            norm_key: nk.clone(),
            rarity,
            category: cat.to_string(),
            desc: def.map(|d| d.desc.clone()).unwrap_or_default(),
            req_summary: def.map(|d| format_reqs(&d.reqs)).unwrap_or_default(),
            reason: String::new(),
            acquired_manually: false,
            acquired_scanned: true,
            raw_ocr_text: Some(raw_text.clone()),
            match_score: *score,
        };
        entry.reason = classify_extra_group(&entry).reason().to_string();
        if filter_non_power && is_non_power_talent_entry(canon_name, cat, &entry.rarity) {
            extra_non_power.push(entry);
        } else {
            extra_off_build.push(entry);
        }
    }

    // Also keep entries in a consistent alphabetical order for clean checklist UX.
    pre_shrine_missing.sort_by(|a, b| a.name.cmp(&b.name));
    post_shrine_obtainable.sort_by(|a, b| a.name.cmp(&b.name));
    matched.sort_by(|a, b| a.name.cmp(&b.name));
    extra_off_build.sort_by(|a, b| a.name.cmp(&b.name));
    extra_non_power.sort_by(|a, b| a.name.cmp(&b.name));

    let target_count = pre_shrine_missing.len() + post_shrine_obtainable.len() + matched.len();
    let obtained_count = matched.len();
    let progress_pct = if target_count > 0 {
        (obtained_count as f32 / target_count as f32 * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };

    let ready_for_shrine = target_count > 0 && pre_shrine_missing.is_empty();
    let status_banner = if target_count == 0 {
        "Chưa có dữ liệu talent của build — hãy import link hoặc file .json.".to_string()
    } else if ready_for_shrine {
        "Sẵn sàng Shrine of Order".to_string()
    } else {
        format!(
            "Chưa sẵn sàng — còn thiếu {} talent Pre-Shrine",
            pre_shrine_missing.len()
        )
    };

    let power_warning = if has_pre_shrine
        && current_power >= shrine_power
        && !pre_shrine_missing.is_empty()
    {
        Some(format!(
            "Cảnh báo: Bạn đã đạt Power {} (≥ mốc Shrine Power {}) nhưng vẫn còn thiếu {} talent Pre-Shrine!",
            current_power,
            shrine_power,
            pre_shrine_missing.len()
        ))
    } else {
        None
    };

    ShrineComparison {
        pre_shrine_missing,
        post_shrine_obtainable,
        matched,
        extra_off_build,
        extra_non_power,
        target_count,
        obtained_count,
        progress_pct,
        ready_for_shrine,
        status_banner,
        power_warning,
    }
}

pub fn format_checklist(
    cmp: &ShrineComparison,
    build_name: &str,
    current_power: i32,
    shrine_power: i32,
) -> String {
    let title = if build_name.trim().is_empty() {
        "Deepwoken Build"
    } else {
        build_name.trim()
    };
    let mut out = format!(
        "=== Checklist Talent: {} (Power {}/20 • Shrine {}) ===\nTiến độ: {}/{} ({:.0}%) — {}\n\n",
        title, current_power, shrine_power, cmp.obtained_count, cmp.target_count, cmp.progress_pct, cmp.status_banner
    );
    if !cmp.pre_shrine_missing.is_empty() {
        out.push_str("Pre-Shrine Missing:\n");
        for e in &cmp.pre_shrine_missing {
            out.push_str(&format!("[ ] {}\n", e.name));
        }
        out.push('\n');
    }
    if !cmp.post_shrine_obtainable.is_empty() {
        out.push_str("Post-Shrine Obtainable:\n");
        for e in &cmp.post_shrine_obtainable {
            out.push_str(&format!("[ ] {}\n", e.name));
        }
        out.push('\n');
    }
    if !cmp.matched.is_empty() {
        out.push_str("Đã có (Matched):\n");
        for e in &cmp.matched {
            let src = match (e.acquired_scanned, e.acquired_manually) {
                (true, true) => " [Từ ảnh + Đánh dấu tay]",
                (false, true) => " [Đánh dấu tay]",
                _ => "",
            };
            out.push_str(&format!("[x] {}{}\n", e.name, src));
        }
        out.push('\n');
    }
    if !cmp.extra_off_build.is_empty() {
        out.push_str("Lấy dư (Extra / Off-Build):\n");
        for e in &cmp.extra_off_build {
            out.push_str(&format!("- {}\n", e.name));
        }
    }
    out
}

/// Formats only missing Pre-Shrine and Post-Shrine talents for pasting into Discord.
pub fn format_missing_only(cmp: &ShrineComparison, build_name: &str) -> String {
    let title = if build_name.trim().is_empty() {
        "Deepwoken Build"
    } else {
        build_name.trim()
    };
    let mut out = format!(
        "=== Talent còn thiếu: {} ({}/{}) ===\nTrạng thái: {}\n",
        title, cmp.obtained_count, cmp.target_count, cmp.status_banner
    );
    if cmp.target_count == 0 {
        return out;
    }
    if cmp.pre_shrine_missing.is_empty() && cmp.post_shrine_obtainable.is_empty() {
        out.push_str("\nĐã đủ toàn bộ talent của build!\n");
        return out;
    }
    if !cmp.pre_shrine_missing.is_empty() {
        out.push_str("\nPre-Shrine Missing:\n");
        for e in &cmp.pre_shrine_missing {
            if e.req_summary.is_empty() {
                out.push_str(&format!("[ ] {}\n", e.name));
            } else {
                out.push_str(&format!("[ ] {} ({})\n", e.name, e.req_summary));
            }
        }
    }
    if !cmp.post_shrine_obtainable.is_empty() {
        out.push_str("\nPost-Shrine Obtainable:\n");
        for e in &cmp.post_shrine_obtainable {
            if e.req_summary.is_empty() {
                out.push_str(&format!("[ ] {}\n", e.name));
            } else {
                out.push_str(&format!("[ ] {} ({})\n", e.name, e.req_summary));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_db_and_stats() -> (Vec<TalentDef>, BTreeMap<String, i32>, BTreeMap<String, i32>, Vec<String>) {
        let db = vec![
            TalentDef {
                name: "Ghost".into(),
                rarity: "Advanced".into(),
                category: "Agility".into(),
                reqs: [("agility".into(), 40)].into_iter().collect(),
                is_pre_shrine_hint: true,
                desc: "Sample mobility talent.".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Reinforced Armor".into(),
                rarity: "Advanced".into(),
                category: "Bastion".into(),
                reqs: [("fortitude".into(), 90), ("willpower".into(), 30)].into_iter().collect(),
                is_pre_shrine_hint: true,
                desc: "Sample pre-shrine defense talent.".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Exoskeleton".into(),
                rarity: "Rare".into(),
                category: "Bastion".into(),
                reqs: [("fortitude".into(), 40)].into_iter().collect(),
                is_pre_shrine_hint: false,
                desc: "Sample bastion talent.".into(),
                ..Default::default()
            },
        ];
        let pre: BTreeMap<String, i32> = [
            ("agility".into(), 40),
            ("fortitude".into(), 90),
            ("willpower".into(), 30),
        ]
        .into_iter()
        .collect();
        let post: BTreeMap<String, i32> = [
            ("agility".into(), 25),
            ("fortitude".into(), 65),
            ("willpower".into(), 15),
        ]
        .into_iter()
        .collect();
        let targets = vec!["Ghost".into(), "Reinforced Armor".into(), "Exoskeleton".into()];
        (db, pre, post, targets)
    }

    #[test]
    fn ticking_last_pre_shrine_talent_marks_ready_for_shrine() {
        let (db, pre, post, targets) = sample_db_and_stats();
        let scanned = vec!["Ghost".into()];
        let mut manual = BTreeSet::new();

        let before = compare_talents(&targets, &scanned, &manual, &db, true, &pre, &post, 8, 8, true, 0.78);
        assert!(!before.ready_for_shrine);
        assert_eq!(before.pre_shrine_missing.len(), 1);
        assert_eq!(before.pre_shrine_missing[0].name, "Reinforced Armor");
        assert!(before.power_warning.is_some());

        manual.insert(normalize_talent_key("Reinforced Armor"));
        let after = compare_talents(&targets, &scanned, &manual, &db, true, &pre, &post, 8, 8, true, 0.78);
        assert!(after.ready_for_shrine);
        assert_eq!(after.status_banner, "Sẵn sàng Shrine of Order");
        assert_eq!(after.pre_shrine_missing.len(), 0);
        assert_eq!(after.obtained_count, 2);
        assert!(after.matched.iter().any(|e| e.name == "Reinforced Armor" && e.acquired_manually));
        assert!(after.power_warning.is_none());

        let md = format_checklist(&after, "Test", 8, 8);
        assert!(md.contains("[x] Reinforced Armor [Đánh dấu tay]"));
        assert!(md.contains("[ ] Exoskeleton"));
    }

    #[test]
    fn unticking_last_pre_shrine_talent_reverts_to_missing_one() {
        let (db, pre, post, targets) = sample_db_and_stats();
        let scanned = vec!["Ghost".into()];
        let mut manual: BTreeSet<String> = [normalize_talent_key("Reinforced Armor")].into_iter().collect();

        let ready = compare_talents(&targets, &scanned, &manual, &db, true, &pre, &post, 7, 8, true, 0.78);
        assert!(ready.ready_for_shrine);

        manual.remove(&normalize_talent_key("Reinforced Armor"));
        let reverted = compare_talents(&targets, &scanned, &manual, &db, true, &pre, &post, 7, 8, true, 0.78);
        assert!(!reverted.ready_for_shrine);
        assert_eq!(reverted.pre_shrine_missing.len(), 1);
        assert_eq!(reverted.pre_shrine_missing[0].name, "Reinforced Armor");
    }

    #[test]
    fn missing_post_shrine_only_does_not_block_shrine_ready() {
        let (db, pre, post, targets) = sample_db_and_stats();
        let scanned = vec!["Ghost".into(), "Reinforced Armor".into()];
        let manual = BTreeSet::new();

        let cmp = compare_talents(&targets, &scanned, &manual, &db, true, &pre, &post, 9, 9, true, 0.78);
        assert!(cmp.ready_for_shrine);
        assert_eq!(cmp.status_banner, "Sẵn sàng Shrine of Order");
        assert_eq!(cmp.post_shrine_obtainable.len(), 1);
        assert_eq!(cmp.post_shrine_obtainable[0].name, "Exoskeleton");
    }

    #[test]
    fn extra_scanned_talent_classified_as_off_build() {
        let (db, pre, post, targets) = sample_db_and_stats();
        let scanned = vec!["Ghost".into(), "Carnivore".into()];
        let manual = BTreeSet::new();

        let cmp = compare_talents(&targets, &scanned, &manual, &db, true, &pre, &post, 5, 8, true, 0.78);
        assert_eq!(cmp.extra_off_build.len(), 1);
        assert_eq!(cmp.extra_off_build[0].name, "Carnivore");
    }

    #[test]
    fn fuzzy_matching_normalizes_ocr_typos() {
        let (db, _, _, targets) = sample_db_and_stats();
        let m1 = fuzzy_match_talent("Reinforcd Armr", &db, &targets, 0.78).unwrap();
        assert_eq!(m1.0, "Reinforced Armor");
        assert!(m1.1 >= 0.78);

        let m2 = fuzzy_match_talent("Exoskelton", &db, &targets, 0.78).unwrap();
        assert_eq!(m2.0, "Exoskeleton");
        assert!(m2.1 >= 0.78);

        let m3 = fuzzy_match_talent("Gh0st", &db, &targets, 0.75).unwrap();
        assert_eq!(m3.0, "Ghost");
    }

    #[test]
    fn compare_talents_propagates_desc_to_entries() {
        let (db, pre, post, targets) = sample_db_and_stats();
        let scanned = vec!["Ghost".into()];
        let manual = BTreeSet::new();

        let cmp = compare_talents(&targets, &scanned, &manual, &db, true, &pre, &post, 6, 8, true, 0.78);
        assert_eq!(cmp.matched[0].desc, "Sample mobility talent.");
        assert_eq!(cmp.pre_shrine_missing[0].desc, "Sample pre-shrine defense talent.");
        assert_eq!(cmp.post_shrine_obtainable[0].desc, "Sample bastion talent.");
    }

    #[test]
    fn stat_drop_summary_normalizes_and_sorts_largest_drop_first() {
        let pre: BTreeMap<String, i32> = [
            ("fortitude".into(), 90),
            ("AGI".into(), 45),
            ("willpower".into(), 30),
            ("strength".into(), 20),
            ("Light Wep.".into(), 40),
        ]
        .into_iter()
        .collect();
        let post: BTreeMap<String, i32> = [
            ("ftd".into(), 65),
            ("agility".into(), 25),
            ("willpower".into(), 30),
            ("strength".into(), 35),
        ]
        .into_iter()
        .collect();

        let drops = stat_drop_summary(&pre, &post);
        assert_eq!(
            drops,
            vec![
                ("LHT".to_string(), 40, 0),
                ("FTD".to_string(), 90, 65),
                ("AGI".to_string(), 45, 25),
            ]
        );
    }

    #[test]
    fn dedupe_scanned_talents_handles_overlapping_ocr_and_fuzzy_matches() {
        let (db, _, _, targets) = sample_db_and_stats();
        let existing = vec![
            "Ghost".to_string(),
            "Reinforcd Armr".to_string(),
            "Custom One".to_string(),
        ];
        let incoming = vec![
            "Gh0st".to_string(),
            "ghost!".to_string(),
            "Reinforced Armor".to_string(),
            "custom one".to_string(),
            "Exoskelton".to_string(),
            "Exoskeleton".to_string(),
            "New Offbuild".to_string(),
            "new offbuild!".to_string(),
        ];

        let (merged, added) = dedupe_scanned_talents(&existing, &incoming, &db, &targets, 0.78);
        assert_eq!(added, 2);
        assert_eq!(
            merged,
            vec![
                "Ghost".to_string(),
                "Reinforcd Armr".to_string(),
                "Custom One".to_string(),
                "Exoskeleton".to_string(),
                "New Offbuild".to_string(),
            ]
        );
    }

    #[test]
    fn format_missing_only_excludes_matched_and_extra_and_handles_complete() {
        let (db, pre, post, targets) = sample_db_and_stats();
        let scanned = vec!["Ghost".into(), "Carnivore".into()];
        let manual = BTreeSet::new();

        let cmp = compare_talents(&targets, &scanned, &manual, &db, true, &pre, &post, 7, 8, true, 0.78);
        let text = format_missing_only(&cmp, "Frost Heavy");
        assert!(text.contains("Frost Heavy (1/3)"));
        assert!(text.contains("Pre-Shrine Missing:"));
        assert!(text.contains("[ ] Reinforced Armor (90 FTD, 30 WLP)"));
        assert!(text.contains("Post-Shrine Obtainable:"));
        assert!(text.contains("[ ] Exoskeleton (40 FTD)"));
        assert!(!text.contains("Ghost"));
        assert!(!text.contains("Carnivore"));

        let complete_scan = vec!["Ghost".into(), "Reinforced Armor".into(), "Exoskeleton".into()];
        let done_cmp = compare_talents(&targets, &complete_scan, &manual, &db, true, &pre, &post, 10, 8, true, 0.78);
        let done_text = format_missing_only(&done_cmp, "");
        assert!(done_text.contains("Deepwoken Build (3/3)"));
        assert!(done_text.contains("Đã đủ toàn bộ talent của build!"));
    }

    #[test]
    fn parse_talent_lines_handles_ocr_artifacts() {
        let raw = "\
1. [Rare] **Ghost** [Advanced] | 2. Exoskeleton (Rare)
* **Ghost**
- **Ghost**
* *Exoskeleton*
- [x] Warrior's Respite - Common
• [ ] Reinforced Armor | Rare
| [Common] | {Carnivore} |
All-knowing — Uncommon
Iron Will: Common
[Unclosed Bracket
Ghost]
(Common)
---
";
        let parsed = parse_talent_lines(raw);
        assert_eq!(
            parsed,
            vec![
                "Ghost",
                "Exoskeleton",
                "Ghost",
                "Ghost",
                "Exoskeleton",
                "Warrior's Respite",
                "Reinforced Armor",
                "Carnivore",
                "All-knowing",
                "Iron Will",
                "Unclosed Bracket",
                "Ghost",
            ]
        );
    }

    #[test]
    fn non_power_rarity_filtering_excludes_equipment_oath_outfit_and_keeps_core_rarities() {
        let db = vec![
            TalentDef {
                name: "Ghost".into(),
                rarity: "Advanced".into(),
                category: "Agility".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Exoskeleton".into(),
                rarity: "Rare".into(),
                category: "Bastion".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Warrior's Respite".into(),
                rarity: "Common".into(),
                category: "Survival".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Skillful Recovery".into(),
                rarity: "Equipment".into(),
                category: "Gear".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Oath: Arcwarder".into(),
                rarity: "Oath".into(),
                category: "Arcwarder".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Ironhide Cloak".into(),
                rarity: "Outfit".into(),
                category: "Armor".into(),
                ..Default::default()
            },
        ];
        let targets = vec![
            "Ghost".into(),
            "Exoskeleton".into(),
            "Warrior's Respite".into(),
            "Skillful Recovery".into(),
            "Oath: Arcwarder".into(),
        ];
        let scanned = vec!["Ironhide Cloak".into()];
        let manual = BTreeSet::new();
        let empty = BTreeMap::new();

        let filtered = compare_talents(&targets, &scanned, &manual, &db, false, &empty, &empty, 10, 8, true, 0.78);
        let kept: Vec<&str> = filtered
            .post_shrine_obtainable
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(kept, vec!["Exoskeleton", "Ghost", "Warrior's Respite"]);
        assert!(filtered.extra_off_build.is_empty());

        let unfiltered = compare_talents(&targets, &scanned, &manual, &db, false, &empty, &empty, 10, 8, false, 0.78);
        assert_eq!(unfiltered.target_count, 5);
        assert_eq!(unfiltered.extra_off_build.len(), 1);
        assert_eq!(unfiltered.extra_off_build[0].name, "Ironhide Cloak");
    }

    #[test]
    fn split_merged_line_extracts_known_talents_and_guards_typos() {
        let db = vec![
            TalentDef { name: "Bulldozer".into(), ..Default::default() },
            TalentDef { name: "Ghost".into(), ..Default::default() },
            TalentDef { name: "Old Habits Die Hard".into(), ..Default::default() },
            TalentDef { name: "Cold Front".into(), ..Default::default() },
            TalentDef { name: "Spinning Swordsman".into(), ..Default::default() },
            TalentDef { name: "Exoskeleton".into(), ..Default::default() },
            TalentDef { name: "Perfect Flash".into(), ..Default::default() },
        ];

        assert_eq!(
            split_merged_line_against_db("Bulldozer LS Ghost m Old Habits Die Hard", &db),
            vec!["Bulldozer", "Ghost", "Old Habits Die Hard"]
        );
        assert_eq!(
            split_merged_line_against_db("Cold Front Spinning Swordsman", &db),
            vec!["Cold Front", "Spinning Swordsman"]
        );
        assert_eq!(
            split_merged_line_against_db("Exoskelton m Ghost", &db),
            vec!["Exoskeleton", "Ghost"]
        );
        assert_eq!(
            split_merged_line_against_db("Perfect Flsh", &db),
            vec!["Perfect Flash"]
        );
        assert_eq!(
            split_merged_line_against_db("Mystery Brand New Talent", &db),
            vec!["Mystery Brand New Talent"]
        );
    }

    #[test]
    fn extra_groups_separate_unbounded_equipment_oath_background_and_drop_headers() {
        let db = vec![
            TalentDef {
                name: "Dancing Guard".into(),
                rarity: "Common".into(),
                category: "Bulwark".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Fortitude Unbounded".into(),
                rarity: "Common".into(),
                category: "Boundless Potential".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Willpower Unbounded".into(),
                rarity: "Common".into(),
                category: "Boundless Potential".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Ironhide Cloak".into(),
                rarity: "Outfit".into(),
                category: "Armor".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Oath: Arcwarder".into(),
                rarity: "Oath".into(),
                category: "Arcwarder".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Voideye".into(),
                rarity: "Origin".into(),
                category: "Origin".into(),
                ..Default::default()
            },
        ];

        assert!(parse_talent_lines("ASPECT\nEQUIPMENT\nPOWER\nDancing Guard") == vec!["Dancing Guard"]);

        let targets = vec!["Ghost".into()];
        let scanned = vec![
            "ASPECT".into(),
            "EQUIPMENT".into(),
            "POWER".into(),
            "Dancing Guard".into(),
            "Fortitude Unbounded".into(),
            "Willpower Unbounded".into(),
            "Ironhide Cloak".into(),
            "Oath: Arcwarder".into(),
            "Voideye".into(),
            "TotallyUnknownCard".into(),
        ];
        let cmp = compare_talents(
            &targets,
            &scanned,
            &BTreeSet::new(),
            &db,
            false,
            &BTreeMap::new(),
            &BTreeMap::new(),
            10,
            8,
            true,
            0.78,
        );

        let power_names: Vec<&str> = cmp.extra_off_build.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(power_names, vec!["Dancing Guard", "TotallyUnknownCard"]);
        assert_eq!(classify_extra_group(&cmp.extra_off_build[0]), ExtraGroup::Power);
        assert_eq!(classify_extra_group(&cmp.extra_off_build[1]), ExtraGroup::Unknown);

        let grouped: Vec<(&str, ExtraGroup)> = cmp
            .extra_non_power
            .iter()
            .map(|e| (e.name.as_str(), classify_extra_group(e)))
            .collect();
        assert_eq!(
            grouped,
            vec![
                ("Fortitude Unbounded", ExtraGroup::Unbounded),
                ("Ironhide Cloak", ExtraGroup::Equipment),
                ("Oath: Arcwarder", ExtraGroup::OathQuest),
                ("Voideye", ExtraGroup::Background),
                ("Willpower Unbounded", ExtraGroup::Unbounded),
            ]
        );
    }
}
