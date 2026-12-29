use super::{canonical_stat_key, is_non_power_talent, normalize_talent_key, TalentDef};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct TalentEntry {
    pub name: String,
    pub norm_key: String,
    pub rarity: String,
    pub category: String,
    pub req_summary: String,
    pub reason: String,
    pub acquired_manually: bool,
    pub acquired_scanned: bool,
    pub raw_ocr_text: Option<String>,
    pub match_score: f64,
}

#[derive(Debug, Clone)]
pub struct ShrineComparison {
    pub pre_shrine_missing: Vec<TalentEntry>,
    pub post_shrine_obtainable: Vec<TalentEntry>,
    pub matched: Vec<TalentEntry>,
    pub extra_off_build: Vec<TalentEntry>,
    pub target_count: usize,
    pub obtained_count: usize,
    pub progress_pct: f32,
    pub ready_for_shrine: bool,
    pub status_banner: String,
    pub power_warning: Option<String>,
}

/// Parses multi-line OCR/manual talent text into clean candidate lines.
pub fn parse_talent_lines(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let mut s = line.trim();
        for prefix in ["- [ ]", "- [x]", "- [X]", "[ ]", "[x]", "[X]", "•", "·", "-", "*"] {
            if let Some(rest) = s.strip_prefix(prefix) {
                s = rest.trim();
            }
        }
        // Strip leading numbering like "1. " or "12) "
        let trimmed = s.trim_start_matches(|c: char| c.is_ascii_digit());
        if trimmed.len() < s.len() {
            if let Some(rest) = trimmed.strip_prefix('.').or_else(|| trimmed.strip_prefix(')')) {
                s = rest.trim();
            }
        }
        if s.len() >= 2 && s.chars().any(|c| c.is_ascii_alphabetic()) {
            out.push(s.to_string());
        }
    }
    out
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

fn format_reqs(reqs: &BTreeMap<String, i32>) -> String {
    if reqs.is_empty() {
        return String::new();
    }
    let mut parts: Vec<String> = Vec::new();
    for (k, &v) in reqs {
        let ck = canonical_stat_key(k);
        let short = match ck.as_str() {
            "strength" => "STR",
            "fortitude" => "FTD",
            "agility" => "AGI",
            "intelligence" => "INT",
            "willpower" => "WLP",
            "charisma" => "CHA",
            "light" => "LHT",
            "medium" => "MED",
            "heavy" => "HVY",
            "flamecharm" => "FLM",
            "frostdraw" => "FRO",
            "thundercall" => "THD",
            "galebreathe" => "GAL",
            "shadowcast" => "SHD",
            "ironsing" => "IRN",
            "bloodrend" => "BLD",
            other => other,
        };
        parts.push(format!("{} {}", v, short));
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
        if trimmed.is_empty() {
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
        if filter_non_power && is_non_power_talent(tname, cat) {
            continue;
        }
        let rarity = def.map(|d| d.rarity.clone()).unwrap_or_default();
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
                req_summary,
                reason: "Có thể roll sau Shrine of Order".to_string(),
                acquired_manually: false,
                acquired_scanned: false,
                raw_ocr_text: None,
                match_score: 0.0,
            });
        }
    }

    // Extra / Off-Build talents (scanned in screenshots but NOT in target build).
    let mut extra_off_build = Vec::new();
    for (nk, (canon_name, raw_text, score)) in &scanned_map {
        if seen_targets.contains(nk) {
            continue;
        }
        let def = db_map.get(nk).copied();
        let cat = def.map(|d| d.category.as_str()).unwrap_or("");
        if filter_non_power && is_non_power_talent(canon_name, cat) {
            continue;
        }
        extra_off_build.push(TalentEntry {
            name: canon_name.clone(),
            norm_key: nk.clone(),
            rarity: def.map(|d| d.rarity.clone()).unwrap_or_default(),
            category: cat.to_string(),
            req_summary: def.map(|d| format_reqs(&d.reqs)).unwrap_or_default(),
            reason: "Lấy dư — cân nhắc Shrine of Chance / Blasphemy".to_string(),
            acquired_manually: false,
            acquired_scanned: true,
            raw_ocr_text: Some(raw_text.clone()),
            match_score: *score,
        });
    }

    // Also keep entries in a consistent alphabetical order for clean checklist UX.
    pre_shrine_missing.sort_by(|a, b| a.name.cmp(&b.name));
    post_shrine_obtainable.sort_by(|a, b| a.name.cmp(&b.name));
    matched.sort_by(|a, b| a.name.cmp(&b.name));
    extra_off_build.sort_by(|a, b| a.name.cmp(&b.name));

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
            },
            TalentDef {
                name: "Reinforced Armor".into(),
                rarity: "Advanced".into(),
                category: "Bastion".into(),
                reqs: [("fortitude".into(), 90), ("willpower".into(), 30)].into_iter().collect(),
                is_pre_shrine_hint: true,
            },
            TalentDef {
                name: "Exoskeleton".into(),
                rarity: "Rare".into(),
                category: "Bastion".into(),
                reqs: [("fortitude".into(), 40)].into_iter().collect(),
                is_pre_shrine_hint: false,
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
}
