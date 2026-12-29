pub mod comparator;
pub mod ocr;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

pub const APP_DATA_DIR_NAME: &str = "ZetaDeepwokenTool";
const LEGACY_SHRINE_DIR_NAME: &str = "DeepwokenShrineChecker";
pub const DEFAULT_GEMINI_MODEL: &str = "gemini-2.5-flash";
pub const GEMINI_MODEL_OPTIONS: &[&str] = &[
    "gemini-2.5-flash",
    "gemini-2.0-flash",
    "gemini-3.8-flash",
    "gemini-3.6-flash",
];

const TALENTS_EMBEDDED: &str = include_str!("../../data/talents.json");

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct TalentDef {
    pub name: String,
    pub rarity: String,
    pub category: String,
    pub reqs: BTreeMap<String, i32>,
    pub is_pre_shrine_hint: bool,
    #[serde(default)]
    pub desc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShrineConfig {
    pub gemini_api_key: String,
    pub gemini_model: String,
    pub filter_non_power: bool,
    pub fuzzy_threshold: f64,
}

impl Default for ShrineConfig {
    fn default() -> Self {
        Self {
            gemini_api_key: String::new(),
            gemini_model: DEFAULT_GEMINI_MODEL.to_string(),
            filter_non_power: true,
            fuzzy_threshold: 0.78,
        }
    }
}

impl ShrineConfig {
    pub fn effective_model(&self) -> &str {
        let m = self.gemini_model.trim();
        if m.is_empty() {
            DEFAULT_GEMINI_MODEL
        } else {
            m
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedShrineProgress {
    pub manual_acquired_talents: BTreeSet<String>,
    pub scanned_talents: Vec<String>,
    pub current_power: i32,
    pub shrine_power: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct ShrineProgressStore {
    builds: BTreeMap<String, SavedShrineProgress>,
}

pub fn talents_db() -> &'static [TalentDef] {
    static DB: OnceLock<Vec<TalentDef>> = OnceLock::new();
    DB.get_or_init(|| {
        if let Ok(exe) = env::current_exe() {
            if let Some(dir) = exe.parent() {
                for p in [dir.join("talents.json"), dir.join("data").join("talents.json")] {
                    if let Ok(raw) = fs::read_to_string(&p) {
                        if let Ok(parsed) = serde_json::from_str::<Vec<TalentDef>>(&raw) {
                            if !parsed.is_empty() {
                                return parsed;
                            }
                        }
                    }
                }
            }
        }
        serde_json::from_str(TALENTS_EMBEDDED).unwrap_or_default()
    })
}

pub fn normalize_talent_key(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = true;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_space = false;
        } else if matches!(ch, '\'' | '’' | '`' | '‘') {
            // Strip apostrophes so "Warrior's" and "Warriors" normalize identically.
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_string()
}

pub fn build_storage_key(build_name: &str) -> String {
    let k = normalize_talent_key(build_name);
    if k.is_empty() {
        "__default_build__".to_string()
    } else {
        k
    }
}

pub fn is_non_power_talent(name: &str, category: &str) -> bool {
    let cat = category.trim().to_ascii_lowercase();
    if matches!(
        cat.as_str(),
        "origin" | "aspect" | "echo" | "quest" | "oath" | "flaw" | "boon" | "innate" | "resonance"
    ) {
        return true;
    }
    let nk = normalize_talent_key(name);
    matches!(
        nk.as_str(),
        "voideye"
            | "grasp of eylis"
            | "voidwalker contract"
            | "chain of perfection"
            | "echolocator"
            | "frostdrawer"
            | "flamecharmer"
            | "galebreather"
            | "thundercaller"
            | "shadowcaster"
            | "ironsinger"
            | "bloodrender"
    )
}

pub fn is_non_power_talent_entry(name: &str, category: &str, rarity: &str) -> bool {
    if is_non_power_talent(name, category) {
        return true;
    }
    matches!(
        rarity.trim().to_ascii_lowercase().as_str(),
        "origin"
            | "aspect"
            | "echo"
            | "quest"
            | "oath"
            | "equipment"
            | "outfit"
            | "weapon"
            | "faction"
            | "innate"
            | "murmur"
            | "spec"
            | "resonance"
            | "flaw"
            | "boon"
    )
}

pub fn shrine_data_dir() -> PathBuf {
    if let Ok(appdata) = env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata).join(APP_DATA_DIR_NAME);
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join(APP_DATA_DIR_NAME);
        }
    }
    env::temp_dir().join(APP_DATA_DIR_NAME)
}

fn legacy_shrine_config_path() -> Option<PathBuf> {
    let appdata = env::var("APPDATA").ok()?;
    if appdata.trim().is_empty() {
        return None;
    }
    Some(PathBuf::from(appdata).join(LEGACY_SHRINE_DIR_NAME).join("config.json"))
}

pub fn config_path() -> PathBuf {
    shrine_data_dir().join("shrine_config.json")
}

pub fn progress_path() -> PathBuf {
    shrine_data_dir().join("shrine_progress.json")
}

pub fn load_config() -> ShrineConfig {
    let p = config_path();
    if let Ok(raw) = fs::read_to_string(&p) {
        if let Ok(cfg) = serde_json::from_str::<ShrineConfig>(&raw) {
            return cfg;
        }
    }
    if let Some(legacy) = legacy_shrine_config_path() {
        if let Ok(raw) = fs::read_to_string(legacy) {
            if let Ok(cfg) = serde_json::from_str::<ShrineConfig>(&raw) {
                return cfg;
            }
        }
    }
    ShrineConfig::default()
}

pub fn save_config(cfg: &ShrineConfig) -> Result<PathBuf, String> {
    let dir = shrine_data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục cấu hình: {}", e))?;
    let path = dir.join("shrine_config.json");
    let data = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Không serialize được shrine_config.json: {}", e))?;
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, &data)
        .and_then(|_| fs::rename(&tmp, &path))
        .is_ok()
    {
        return Ok(path);
    }
    let _ = fs::remove_file(&tmp);
    fs::write(&path, data).map_err(|e| format!("Không ghi được shrine_config.json: {}", e))?;
    Ok(path)
}

pub fn load_build_progress(build_name: &str) -> Option<SavedShrineProgress> {
    let raw = fs::read_to_string(progress_path()).ok()?;
    let store: ShrineProgressStore = serde_json::from_str(&raw).ok()?;
    store.builds.get(&build_storage_key(build_name)).cloned()
}

pub fn save_build_progress(build_name: &str, prog: &SavedShrineProgress) -> Result<(), String> {
    let dir = shrine_data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục lưu tiến độ: {}", e))?;
    let path = dir.join("shrine_progress.json");
    let mut store: ShrineProgressStore = fs::read_to_string(&path)
        .ok()
        .and_then(|r| serde_json::from_str(&r).ok())
        .unwrap_or_default();
    store.builds.insert(build_storage_key(build_name), prog.clone());
    let data = serde_json::to_string_pretty(&store)
        .map_err(|e| format!("Không serialize được shrine_progress.json: {}", e))?;
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, &data)
        .and_then(|_| fs::rename(&tmp, &path))
        .is_ok()
    {
        return Ok(());
    }
    let _ = fs::remove_file(&tmp);
    fs::write(&path, data).map_err(|e| format!("Không ghi được shrine_progress.json: {}", e))?;
    Ok(())
}

/// Estimates Deepwoken Power from a stat map (`330` pts = Power 20, `15` pts per Power).
pub fn estimate_power_from_stats(stats: &BTreeMap<String, i32>) -> i32 {
    let sum: i32 = stats.values().copied().sum();
    if sum <= 45 {
        return 1;
    }
    ((sum - 30 + 14) / 15).clamp(1, 20)
}

fn flatten_stat_group(val: Option<&serde_json::Value>) -> BTreeMap<String, i32> {
    let mut out = BTreeMap::new();
    let Some(obj) = val.and_then(|v| v.as_object()) else {
        return out;
    };
    for grp in ["base", "weapon", "attunement"] {
        if let Some(sub) = obj.get(grp).and_then(|v| v.as_object()) {
            for (k, v) in sub {
                let n = v
                    .as_i64()
                    .or_else(|| v.as_f64().map(|f| f as i64))
                    .unwrap_or(0) as i32;
                let norm_k = canonical_stat_key(k);
                out.insert(norm_k, n);
            }
        }
    }
    out
}

pub fn canonical_stat_key(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "strength" | "str" => "strength",
        "fortitude" | "ftd" => "fortitude",
        "agility" | "agi" => "agility",
        "intelligence" | "int" => "intelligence",
        "willpower" | "wlp" => "willpower",
        "charisma" | "cha" => "charisma",
        "light wep." | "light wep" | "light" | "lht" => "light",
        "medium wep." | "medium wep" | "medium" | "med" => "medium",
        "heavy wep." | "heavy wep" | "heavy" | "hvy" => "heavy",
        "flamecharm" | "flame" | "flm" => "flamecharm",
        "frostdraw" | "frost" | "fro" => "frostdraw",
        "thundercall" | "thunder" | "thd" => "thundercall",
        "galebreathe" | "gale" | "gal" => "galebreathe",
        "shadowcast" | "shadow" | "shd" => "shadowcast",
        "ironsing" | "iron" | "irn" => "ironsing",
        "bloodrend" | "blood" | "bld" => "bloodrend",
        other => return other.to_string(),
    }
    .to_string()
}

pub struct ExtractedShrineStats {
    pub pre_shrine_stats: BTreeMap<String, i32>,
    pub post_shrine_stats: BTreeMap<String, i32>,
    pub has_pre_shrine: bool,
    pub shrine_power: i32,
}

pub fn extract_shrine_from_builder_json(obj: &serde_json::Value) -> ExtractedShrineStats {
    let pre = flatten_stat_group(obj.get("preShrine"));
    let pre_sum: i32 = pre.values().copied().sum();
    let final_attrs = flatten_stat_group(obj.get("attributes"));
    let post_raw = flatten_stat_group(obj.get("postShrine"));
    let post_sum: i32 = post_raw.values().copied().sum();

    let has_pre_shrine = pre_sum > 0 && pre_sum < 330;
    let post_shrine_stats = if post_sum > 0 { post_raw } else { final_attrs };
    let shrine_power = if has_pre_shrine {
        estimate_power_from_stats(&pre).clamp(8, 20)
    } else {
        8
    };

    ExtractedShrineStats {
        pre_shrine_stats: pre,
        post_shrine_stats,
        has_pre_shrine,
        shrine_power,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talent_def_desc_deserialization_defaults_and_reads_value() {
        let legacy_json = r#"{
            "name": "Ghost",
            "rarity": "Advanced",
            "category": "Agility",
            "reqs": { "agility": 40 },
            "is_pre_shrine_hint": true
        }"#;
        let legacy: TalentDef = serde_json::from_str(legacy_json).expect("legacy json");
        assert_eq!(legacy.name, "Ghost");
        assert_eq!(legacy.desc, "");
        assert!(legacy.is_pre_shrine_hint);

        let with_desc_json = r#"{
            "name": "Exoskeleton",
            "rarity": "Rare",
            "category": "Bastion",
            "reqs": { "fortitude": 40 },
            "is_pre_shrine_hint": false,
            "desc": "Grants natural armor that absorbs damage."
        }"#;
        let with_desc: TalentDef = serde_json::from_str(with_desc_json).expect("with desc json");
        assert_eq!(with_desc.name, "Exoskeleton");
        assert_eq!(with_desc.desc, "Grants natural armor that absorbs damage.");
        assert_eq!(with_desc.reqs.get("fortitude").copied(), Some(40));

        let empty_desc_json = r#"{
            "name": "Reinforced Armor",
            "desc": ""
        }"#;
        let empty_desc: TalentDef = serde_json::from_str(empty_desc_json).expect("empty desc json");
        assert_eq!(empty_desc.name, "Reinforced Armor");
        assert_eq!(empty_desc.desc, "");
    }
}
