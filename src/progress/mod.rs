pub mod planner;

use crate::shrine::{
    build_storage_key, canonical_stat_key, comparator::parse_talent_lines,
    estimate_power_from_stats, normalize_talent_key, shrine_data_dir,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

pub const CANONICAL_STATS: &[(&str, &str)] = &[
    ("strength", "STR"),
    ("fortitude", "FTD"),
    ("agility", "AGI"),
    ("intelligence", "INT"),
    ("willpower", "WLP"),
    ("charisma", "CHA"),
    ("light", "LHT"),
    ("medium", "MED"),
    ("heavy", "HVY"),
    ("flamecharm", "FLM"),
    ("frostdraw", "FRO"),
    ("thundercall", "THD"),
    ("galebreathe", "GAL"),
    ("shadowcast", "SHD"),
    ("ironsing", "IRN"),
    ("bloodrend", "BLD"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProgressTab {
    #[default]
    Plan,
    Next,
    Talents,
    Live,
    Me,
}

impl ProgressTab {
    #[allow(dead_code)]
    pub const ALL: &'static [Self] = &[
        Self::Plan,
        Self::Next,
        Self::Talents,
        Self::Live,
        Self::Me,
    ];

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Plan => "Plan",
            Self::Next => "Next",
            Self::Talents => "Talents",
            Self::Live => "Live",
            Self::Me => "Me",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProgressTalentSort {
    #[default]
    Riskiest,
    Unlock,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProgressState {
    pub my_stats: BTreeMap<String, i32>,
    pub shrine_done: bool,
    pub extra_aces: i32,
    pub completed_powers: BTreeSet<i32>,
    pub obtained_mantras: BTreeSet<String>,
    pub selected_monitor: usize,
    pub overlay_enabled: bool,
    pub active_tab: ProgressTab,
    pub talents_sort: ProgressTalentSort,
    pub expanded_powers: BTreeSet<i32>,
    pub show_done_collapsed: bool,
    pub show_deck_for: BTreeSet<i32>,
    pub stat_popover_power: Option<i32>,
    pub popout_on_top: bool,
    pub in_game_paste_text: String,
}

impl Default for ProgressState {
    fn default() -> Self {
        Self {
            my_stats: BTreeMap::new(),
            shrine_done: false,
            extra_aces: 0,
            completed_powers: BTreeSet::new(),
            obtained_mantras: BTreeSet::new(),
            selected_monitor: 0,
            overlay_enabled: true,
            active_tab: ProgressTab::Plan,
            talents_sort: ProgressTalentSort::Riskiest,
            expanded_powers: BTreeSet::new(),
            show_done_collapsed: false,
            show_deck_for: BTreeSet::new(),
            stat_popover_power: None,
            popout_on_top: false,
            in_game_paste_text: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct ProgressStateStore {
    builds: BTreeMap<String, ProgressState>,
}

fn progress_state_path() -> PathBuf {
    shrine_data_dir().join("progress_state.json")
}

pub fn load_progress_state(build_name: &str) -> ProgressState {
    let raw = match fs::read_to_string(progress_state_path()) {
        Ok(r) => r,
        Err(_) => return ProgressState::default(),
    };
    let store: ProgressStateStore = match serde_json::from_str(&raw) {
        Ok(s) => s,
        Err(_) => return ProgressState::default(),
    };
    store
        .builds
        .get(&build_storage_key(build_name))
        .cloned()
        .unwrap_or_default()
}

pub fn save_progress_state(build_name: &str, st: &ProgressState) -> Result<(), String> {
    let dir = shrine_data_dir();
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Không tạo được thư mục lưu Progress: {}", e))?;
    let path = dir.join("progress_state.json");
    let mut store: ProgressStateStore = fs::read_to_string(&path)
        .ok()
        .and_then(|r| serde_json::from_str(&r).ok())
        .unwrap_or_default();
    store
        .builds
        .insert(build_storage_key(build_name), st.clone());
    let data = serde_json::to_string_pretty(&store)
        .map_err(|e| format!("Không serialize được progress_state.json: {}", e))?;
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, &data)
        .and_then(|_| fs::rename(&tmp, &path))
        .is_ok()
    {
        return Ok(());
    }
    let _ = fs::remove_file(&tmp);
    fs::write(&path, data).map_err(|e| format!("Không ghi được progress_state.json: {}", e))?;
    Ok(())
}

pub fn estimate_power(stats: &BTreeMap<String, i32>) -> i32 {
    let sum: i32 = stats.values().copied().filter(|&v| v > 0).sum();
    if sum <= 0 {
        return 0;
    }
    estimate_power_from_stats(stats).clamp(0, 20)
}

fn is_canonical_stat(ck: &str) -> bool {
    CANONICAL_STATS.iter().any(|(k, _)| *k == ck)
}

fn parse_stat_number(raw: &str) -> Option<i32> {
    let cleaned = raw
        .trim()
        .trim_start_matches('+')
        .split('/')
        .next()?
        .trim();
    if cleaned.is_empty() || !cleaned.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let val: i32 = cleaned.parse().ok()?;
    (0..=100).contains(&val).then_some(val)
}

fn parse_single_stat_pair(raw: &str) -> Option<(String, i32)> {
    let s = raw
        .trim()
        .trim_start_matches(['•', '·', '-', '–', '—', '*'])
        .trim();
    if s.is_empty() {
        return None;
    }

    // Label first with explicit separator: "Strength: 40", "Willpower - 30", "STR = 25"
    for sep in [":", "=", " - ", " – ", " — "] {
        if let Some((lhs, rhs)) = s.rsplit_once(sep) {
            let ck = canonical_stat_key(lhs.trim());
            if is_canonical_stat(&ck) {
                if let Some(val) = parse_stat_number(rhs) {
                    return Some((ck, val));
                }
            }
        }
    }

    // Label first with whitespace: "Fortitude 90", "Light Wep. 25"
    if let Some((lhs, rhs)) = s.rsplit_once(char::is_whitespace) {
        let ck = canonical_stat_key(lhs.trim());
        if is_canonical_stat(&ck) {
            if let Some(val) = parse_stat_number(rhs) {
                return Some((ck, val));
            }
        }
    }

    // Number first: "40 STR", "40STR", "25 Light Wep."
    let trimmed = s.trim_start_matches('+');
    let digit_len = trimmed
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_len > 0 && digit_len < trimmed.len() {
        let (num_part, label_part) = trimmed.split_at(digit_len);
        if let Some(val) = parse_stat_number(num_part) {
            let label = label_part.trim().trim_start_matches([':', '-', '–', '—', '=']).trim();
            let ck = canonical_stat_key(label);
            if is_canonical_stat(&ck) {
                return Some((ck, val));
            }
        }
    }

    None
}

fn is_section_header(raw: &str) -> bool {
    let norm = raw
        .trim()
        .trim_matches(['=', '-', '—', '–', ':', '*'])
        .trim()
        .to_ascii_lowercase();
    matches!(
        norm.as_str(),
        "stats"
            | "attributes"
            | "base stats"
            | "weapon stats"
            | "attunements"
            | "elements"
            | "body"
            | "mind"
            | "weapons"
            | "talents"
            | "mantras"
            | "pre-shrine"
            | "post-shrine"
            | "pre shrine"
            | "post shrine"
            | "build"
    )
}

pub fn parse_ingame_build_text(raw: &str) -> (BTreeMap<String, i32>, Vec<String>) {
    let mut stats = BTreeMap::new();
    let mut talents = Vec::new();
    let mut seen_talents = BTreeSet::new();

    for line in raw.lines() {
        for seg in line.split(['|', '¦', '│']) {
            let trimmed = seg.trim();
            if trimmed.is_empty() || is_section_header(trimmed) {
                continue;
            }
            if let Some((stat_key, val)) = parse_single_stat_pair(trimmed) {
                stats.insert(stat_key, val);
                continue;
            }
            for t in parse_talent_lines(trimmed) {
                if is_section_header(&t) {
                    continue;
                }
                let nk = normalize_talent_key(&t);
                if !nk.is_empty() && seen_talents.insert(nk) {
                    talents.push(t);
                }
            }
        }
    }

    (stats, talents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_state_serde_defaults_cleanly() {
        let st: ProgressState = serde_json::from_str("{}").expect("default json");
        assert!(!st.show_done_collapsed);
        assert!(st.expanded_powers.is_empty());
        assert_eq!(st.active_tab, ProgressTab::Plan);
        assert_eq!(st.talents_sort, ProgressTalentSort::Riskiest);
        assert_eq!(st.extra_aces, 0);
        assert!(!st.shrine_done);
        assert!(!st.popout_on_top);
        assert!(st.obtained_mantras.is_empty());
        assert_eq!(st.selected_monitor, 0);
        assert!(st.overlay_enabled);
        assert_eq!(ProgressTab::ALL[1], ProgressTab::Next);
        assert_eq!(ProgressTab::Next.label(), "Next");
    }

    #[test]
    fn parse_ingame_build_text_extracts_stats_and_talents() {
        let raw = "\
Attributes:
Strength: 40
40 AGI
Fortitude 90
Willpower - 30
Light Wep.: 25
INT: 10 | CHA: 15
Talents:
• [Rare] Exoskeleton
Ghost (Advanced)
Warrior's Respite
";
        let (stats, talents) = parse_ingame_build_text(raw);
        assert_eq!(stats.get("strength").copied(), Some(40));
        assert_eq!(stats.get("agility").copied(), Some(40));
        assert_eq!(stats.get("fortitude").copied(), Some(90));
        assert_eq!(stats.get("willpower").copied(), Some(30));
        assert_eq!(stats.get("light").copied(), Some(25));
        assert_eq!(stats.get("intelligence").copied(), Some(10));
        assert_eq!(stats.get("charisma").copied(), Some(15));
        assert_eq!(talents, vec!["Exoskeleton", "Ghost", "Warrior's Respite"]);
        assert_eq!(estimate_power(&BTreeMap::new()), 0);
        assert!((1..=20).contains(&estimate_power(&stats)));
    }
}
