use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;
use std::path::PathBuf;

pub const MANTRAS_RAW: &str = include_str!("../data/mantras.json");

#[derive(Debug, Clone)]
pub struct ModifierDef {
    pub name: &'static str,
    pub tier: u8,
    pub eff: &'static str,
}

pub const MODIFIERS: &[ModifierDef] = &[
    ModifierDef { name: "Cloud Stone", tier: 1, eff: "Size +2, Speed -1" },
    ModifierDef { name: "Drift Shard", tier: 1, eff: "Speed +2, Duration -1" },
    ModifierDef { name: "Crystal Lens", tier: 1, eff: "Range +2, Size -1" },
    ModifierDef { name: "Glass Stone", tier: 1, eff: "AoE +2, Duration -1" },
    ModifierDef { name: "Aeon Logstone", tier: 1, eff: "Duration +2, Range -1" },
    ModifierDef { name: "Stratus Stone", tier: 2, eff: "Size +3, Speed -1" },
    ModifierDef { name: "Rush Shard", tier: 2, eff: "Speed +3, Duration -1" },
    ModifierDef { name: "Perfect Lens", tier: 2, eff: "Range +3, Size -1" },
    ModifierDef { name: "Magnifying Stone", tier: 2, eff: "AoE +3, Duration -1" },
    ModifierDef { name: "Eternal Logstone", tier: 2, eff: "Duration +3, Range -1" },
    ModifierDef { name: "Vibrant Gem", tier: 2, eff: "Intensity +2" },
];

pub fn modifier_tier(name: &str) -> Option<u8> {
    MODIFIERS.iter().find(|m| m.name == name).map(|m| m.tier)
}

pub fn short_mod_name(name: &str) -> String {
    name.replace(" Stone", "")
        .replace(" Shard", "")
        .replace(" Lens", "")
        .replace(" Logstone", "")
        .replace(" Gem", "")
}

pub const SPARKS: &[&str] = &[
    "None",
    "Blast",
    "Round",
    "Spring",
    "Tornado",
    "Multiplying",
    "Magnet",
    "Reversal",
    "Blast + Round",
    "Multiplying + Magnet",
];

#[derive(Debug, Clone, Copy)]
pub struct GemDef {
    pub name: &'static str,
    pub color: [u8; 3],
    #[allow(dead_code)]
    pub bg: [u8; 3],
    pub fg: [u8; 3],
}

pub const GEMS: &[GemDef] = &[
    GemDef { name: "None", color: [71, 85, 105], bg: [30, 41, 59], fg: [148, 163, 184] },
    GemDef { name: "Bloodless", color: [239, 68, 68], bg: [63, 21, 25], fg: [252, 165, 165] },
    GemDef { name: "Blue", color: [59, 130, 246], bg: [18, 38, 69], fg: [147, 197, 253] },
    GemDef { name: "Warped Blue", color: [14, 165, 233], bg: [12, 45, 66], fg: [125, 211, 252] },
    GemDef { name: "Blessed", color: [245, 158, 11], bg: [61, 42, 13], fg: [252, 211, 77] },
    GemDef { name: "Insignia", color: [168, 85, 247], bg: [46, 22, 69], fg: [216, 180, 254] },
    GemDef { name: "Wayward", color: [20, 184, 166], bg: [12, 51, 48], fg: [94, 234, 212] },
    GemDef { name: "Wind", color: [34, 197, 94], bg: [16, 54, 30], fg: [134, 239, 172] },
    GemDef { name: "Aegis", color: [148, 163, 184], bg: [37, 49, 66], fg: [203, 213, 225] },
    GemDef { name: "Kyrsan", color: [6, 182, 212], bg: [11, 50, 61], fg: [103, 232, 249] },
    GemDef { name: "Might", color: [249, 115, 22], bg: [63, 31, 12], fg: [253, 186, 116] },
    GemDef { name: "Nocturnal", color: [99, 102, 241], bg: [30, 31, 77], fg: [165, 180, 252] },
    GemDef { name: "Wrath", color: [236, 72, 153], bg: [63, 19, 42], fg: [249, 168, 212] },
];

pub fn gem_def(name: &str) -> GemDef {
    GEMS.iter()
        .copied()
        .find(|g| g.name.eq_ignore_ascii_case(name))
        .unwrap_or(GEMS[0])
}

pub const OUTFIT_OPTIONS: &[(&str, i32)] = &[
    ("Khác / +0%", 0),
    ("Ignition Deepdelver (+20%)", 20),
    ("Khác (+35%)", 35),
    ("Black Diver (+50%)", 50),
    ("Cindergarb / Icebringer's (+75%)", 75),
    ("Cao (+100%)", 100),
];

fn outfit_regen_by_name(name: &str) -> i32 {
    match name {
        "Cindergarb" | "Icebringer's Vestments" => 75,
        "Black Diver" => 50,
        "Ignition Deepdelver" => 20,
        _ => 0,
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mantra {
    pub id: String,
    pub name: String,
    pub category: String,
    #[allow(dead_code)]
    pub section: String,
    #[serde(rename = "type")]
    pub mtype: String,
    pub base_ether: i32,
    #[serde(default)]
    pub default_mods: BTreeMap<String, u32>,
    #[serde(default)]
    pub default_spark: String,
    #[serde(default)]
    pub recommended_gems: String,
    #[serde(default)]
    pub default_gem: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemState {
    pub selected: bool,
    pub combo: bool,
    pub base_ether: i32,
    #[serde(default)]
    pub mods: BTreeMap<String, u32>,
    #[serde(default)]
    pub spark: String,
    #[serde(default)]
    pub gem: String,
}

impl ItemState {
    pub fn from_mantra(m: &Mantra) -> Self {
        Self {
            selected: false,
            combo: false,
            base_ether: m.base_ether,
            mods: m.default_mods.clone(),
            spark: if m.default_spark.is_empty() {
                "None".to_string()
            } else {
                m.default_spark.clone()
            },
            gem: if m.default_gem.is_empty() {
                "None".to_string()
            } else {
                m.default_gem.clone()
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    All,
    Selected,
    Combo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildState {
    pub build_name: String,
    pub int_stat: i32,
    pub wlp_stat: i32,
    pub erud: i32,
    pub equip_ether: i32,
    pub outfit_regen: i32,
    pub manual_ether: bool,
    pub manual_max_ether: i32,
    pub neuro: bool,
    pub im_blue: bool,
    pub swimming: bool,
    pub overload: bool,
    pub tempo: i32,
    #[serde(default)]
    pub items: BTreeMap<String, ItemState>,
}

impl Default for BuildState {
    fn default() -> Self {
        Self {
            build_name: String::new(),
            int_stat: 0,
            wlp_stat: 0,
            erud: 3,
            equip_ether: 60,
            outfit_regen: 0,
            manual_ether: false,
            manual_max_ether: 350,
            neuro: false,
            im_blue: false,
            swimming: false,
            overload: false,
            tempo: 100,
            items: BTreeMap::new(),
        }
    }
}

impl BuildState {
    pub fn max_ether(&self) -> i32 {
        if self.manual_ether {
            return self.manual_max_ether.max(100);
        }
        (120 + self.int_stat * 2 + self.erud * 25 + self.equip_ether).max(100)
    }

    pub fn max_tempo(&self) -> i32 {
        (120.0 + self.wlp_stat as f64 * 0.5 + self.erud as f64 * 5.0).round() as i32
    }

    pub fn reserve(&self) -> i32 {
        let me = self.max_ether();
        40.max((me as f64 * 0.15).round() as i32)
    }

    pub fn combo_budget(&self) -> i32 {
        60.max(self.max_ether() - self.reserve())
    }

    pub fn heavy_limit(&self) -> usize {
        let me = self.max_ether();
        if me < 260 {
            1
        } else if me <= 380 {
            2
        } else {
            3
        }
    }

    pub fn tier_label(&self) -> &'static str {
        let me = self.max_ether();
        if me < 260 {
            "Ít Ether"
        } else if me <= 380 {
            "Ether TB"
        } else {
            "Nhiều Ether"
        }
    }

    pub fn mod_per_type_cap(&self) -> u32 {
        if self.overload { 4 } else { 3 }
    }

    pub fn ensure_item(&mut self, m: &Mantra) -> &mut ItemState {
        self.items
            .entry(m.id.clone())
            .or_insert_with(|| ItemState::from_mantra(m))
    }

    pub fn get_item(&self, m: &Mantra) -> ItemState {
        self.items
            .get(&m.id)
            .cloned()
            .unwrap_or_else(|| ItemState::from_mantra(m))
    }

    pub fn calc_cost(&self, it: &ItemState) -> CostResult {
        let mut t1: u32 = 0;
        let mut t2: u32 = 0;
        let mut total_mods: u32 = 0;
        for (name, &cnt) in &it.mods {
            if cnt == 0 {
                continue;
            }
            match modifier_tier(name) {
                Some(1) => {
                    t1 += cnt;
                    total_mods += cnt;
                }
                Some(2) => {
                    t2 += cnt;
                    total_mods += cnt;
                }
                _ => {}
            }
        }
        let m_neuro = if self.neuro { 0.8 } else { 1.0 };
        let mod_cost = (t1 * 10 + t2 * 20) as f64 * m_neuro;
        let gem_mult = if it.gem == "Blue" {
            if self.im_blue { 0.55 } else { 0.75 }
        } else if it.gem == "Warped Blue" && self.swimming {
            0.50
        } else {
            1.0
        };
        let raw_cost = it.base_ether.max(0) as f64 + mod_cost;
        let final_cost = (raw_cost * gem_mult).round() as i32;
        CostResult {
            final_cost,
            raw_cost: raw_cost.round() as i32,
            mod_cost: mod_cost.round() as i32,
            t1,
            t2,
            total_mods,
            gem_mult,
        }
    }

    pub fn regen_per_sec(&self) -> f64 {
        let max_ether = self.max_ether() as f64;
        let max_tempo = self.max_tempo().max(1) as f64;
        let tempo = self.tempo.clamp(0, self.max_tempo());
        let tempo_ratio = tempo as f64 / max_tempo;
        let outfit_mult = 1.0 + self.outfit_regen.max(0) as f64 / 100.0;
        let regen_pct = if tempo <= 0 {
            0.005
        } else {
            0.005 + 0.023 * tempo_ratio * (1.0 + (outfit_mult - 1.0) * 0.45)
        };
        0.5_f64.max(max_ether * regen_pct)
    }

    pub fn auto_tune(&mut self, mantras: &[Mantra]) -> Result<i32, &'static str> {
        let selected_ids: Vec<String> = mantras
            .iter()
            .filter(|m| self.get_item(m).selected)
            .map(|m| m.id.clone())
            .collect();
        if selected_ids.is_empty() {
            return Err("Hãy chọn ít nhất 1 Mantra trước khi Auto-Tune!");
        }

        let max_ether = self.max_ether();
        let combo_budget = self.combo_budget();
        let heavy_limit = self.heavy_limit();

        // 1) Support / Mobility / Wisp -> Blue Gem
        for m in mantras {
            if selected_ids.contains(&m.id)
                && matches!(m.mtype.as_str(), "Wisp" | "Support" | "Mobility")
            {
                self.ensure_item(m).gem = "Blue".to_string();
            }
        }

        // 2) Keep combo <= combo_budget and heavy count <= heavy_limit
        for _ in 0..40 {
            let combo_list: Vec<&Mantra> = {
                let c: Vec<&Mantra> = mantras
                    .iter()
                    .filter(|m| {
                        let it = self.get_item(m);
                        it.selected && it.combo
                    })
                    .collect();
                if c.is_empty() {
                    mantras
                        .iter()
                        .filter(|m| self.get_item(m).selected)
                        .take(4)
                        .collect()
                } else {
                    c
                }
            };

            let combo_cost: i32 = combo_list
                .iter()
                .map(|m| self.calc_cost(&self.get_item(m)).final_cost)
                .sum();

            let mut heavy_list: Vec<(&Mantra, CostResult)> = mantras
                .iter()
                .filter(|m| self.get_item(m).selected)
                .map(|m| {
                    let it = self.get_item(m);
                    (m, self.calc_cost(&it))
                })
                .filter(|(_, c)| c.final_cost as f64 > max_ether as f64 * 0.25)
                .collect();
            heavy_list.sort_by(|a, b| b.1.final_cost.cmp(&a.1.final_cost));

            if combo_cost <= combo_budget && heavy_list.len() <= heavy_limit {
                break;
            }

            // Convert highest-cost non-Blue in heavy, then combo
            let mut to_blue: Option<String> = heavy_list
                .iter()
                .find(|(m, _)| self.get_item(m).gem != "Blue")
                .map(|(m, _)| m.id.clone());

            if to_blue.is_none() {
                let mut combo_non_blue: Vec<(&Mantra, i32)> = combo_list
                    .iter()
                    .copied()
                    .filter(|m| self.get_item(m).gem != "Blue")
                    .map(|m| (m, self.calc_cost(&self.get_item(m)).final_cost))
                    .collect();
                combo_non_blue.sort_by(|a, b| b.1.cmp(&a.1));
                to_blue = combo_non_blue.first().map(|(m, _)| m.id.clone());
            }

            if let Some(id) = to_blue {
                if let Some(it) = self.items.get_mut(&id) {
                    it.gem = "Blue".to_string();
                    continue;
                }
            }

            // Otherwise trim 1 Tier 2 (else Tier 1) mod from heaviest mantra
            let target_id: Option<String> = heavy_list.first().map(|(m, _)| m.id.clone()).or_else(|| {
                let mut cl: Vec<(&Mantra, i32)> = combo_list
                    .iter()
                    .copied()
                    .map(|m| (m, self.calc_cost(&self.get_item(m)).final_cost))
                    .collect();
                cl.sort_by(|a, b| b.1.cmp(&a.1));
                cl.first().map(|(m, _)| m.id.clone())
            });

            let Some(tid) = target_id else {
                break;
            };
            let Some(it) = self.items.get_mut(&tid) else {
                break;
            };
            let t2_key = it
                .mods
                .iter()
                .find(|(k, &v)| v > 0 && modifier_tier(k) == Some(2))
                .map(|(k, _)| k.clone());
            let t1_key = it
                .mods
                .iter()
                .find(|(k, &v)| v > 0 && modifier_tier(k) == Some(1))
                .map(|(k, _)| k.clone());

            if let Some(k) = t2_key.or(t1_key) {
                if let Some(v) = it.mods.get_mut(&k) {
                    *v = v.saturating_sub(1);
                    if *v == 0 {
                        it.mods.remove(&k);
                    }
                }
            } else {
                break;
            }
        }
        Ok(max_ether)
    }

    pub fn import_builder_json(&mut self, json_str: &str, mantras: &[Mantra]) -> Result<(String, usize, usize), String> {
        let obj: serde_json::Value = serde_json::from_str(json_str).map_err(|_| "File JSON không hợp lệ!".to_string())?;
        self.build_name = obj
            .pointer("/stats/buildName")
            .and_then(|v| v.as_str())
            .unwrap_or("Imported Build")
            .to_string();

        let num = |ptr: &str| -> i32 {
            obj.pointer(ptr)
                .and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
                .unwrap_or(0) as i32
        };

        self.int_stat = num("/attributes/base/Intelligence");
        self.wlp_stat = num("/attributes/base/Willpower");
        self.erud = num("/stats/traits/Erudition");

        let outfit = obj
            .pointer("/stats/meta/Outfit")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        self.outfit_regen = outfit_regen_by_name(outfit);

        let mut eq_ether = 0;
        let mut im_blue = false;
        let mut scan_gear = |g: &serde_json::Value| {
            if !g.is_object() {
                return;
            }
            let gname = g.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if gname.to_ascii_lowercase().contains("bluestone boots") {
                im_blue = true;
            }
            if gname.to_ascii_lowercase().contains("old blood earrings") {
                eq_ether += 5;
            }
            let enchant = g.get("enchant").and_then(|v| v.as_str()).unwrap_or("");
            if enchant.to_ascii_lowercase().contains("drowned") {
                eq_ether += 10;
            }
            if let Some(pips) = g.get("pips").and_then(|v| v.as_array()) {
                for p in pips {
                    let stat = p.get("stat").and_then(|v| v.as_str()).unwrap_or("");
                    let rarity = p.get("rarity").and_then(|v| v.as_str()).unwrap_or("");
                    if stat == "Ether" {
                        eq_ether += match rarity {
                            "Legendary" => 10,
                            "Rare" => 8,
                            _ => 5,
                        };
                    } else if stat == "Sanity" {
                        eq_ether += 6;
                    }
                }
            }
        };

        if let Some(eq) = obj.get("equipment").and_then(|v| v.as_object()) {
            for k in ["Head", "Arms", "Legs", "Torso", "Face", "Earrings"] {
                if let Some(g) = eq.get(k) {
                    scan_gear(g);
                }
            }
            if let Some(rings) = eq.get("Rings").and_then(|v| v.as_array()) {
                for r in rings {
                    scan_gear(r);
                }
            }
        }

        self.equip_ether = eq_ether;
        self.manual_ether = false;
        self.im_blue = im_blue;

        let talents = obj.get("talents").and_then(|v| v.as_array());
        self.neuro = talents
            .map(|arr| {
                arr.iter().any(|t| {
                    t.as_str()
                        .map(|s| s.to_ascii_lowercase().contains("neuroplasticity"))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);
        self.overload = talents
            .map(|arr| {
                arr.iter().any(|t| {
                    t.as_str()
                        .map(|s| s.to_ascii_lowercase().contains("neural overload"))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);

        for m in mantras {
            let it = self.ensure_item(m);
            it.selected = false;
            it.combo = false;
        }

        let norm = |s: &str| -> String {
            s.to_ascii_lowercase()
                .replace(['\'', '’'], "")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        fn alias(k: &str) -> &str {
            match k {
                "ice skates" => "ice skate",
                "shadestep" => "shade step",
                "dash" => "agile dash",
                "coral spear" => "coral burst",
                other => other,
            }
        }

        let raw_mantras: Vec<&str> = obj
            .get("mantras")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();
        let total_raw = raw_mantras.len();

        let mut matched_ids = Vec::new();
        for raw_name in raw_mantras {
            let nk = norm(raw_name);
            let key = alias(&nk);
            if let Some(found) = mantras.iter().find(|m| norm(&m.name) == key) {
                let it = self.ensure_item(found);
                if !it.selected {
                    it.selected = true;
                    matched_ids.push((found.id.clone(), found.mtype.clone()));
                }
            }
        }

        let mut combo_marked = 0;
        for (id, mtype) in &matched_ids {
            if mtype == "Combat" && combo_marked < 4 {
                if let Some(it) = self.items.get_mut(id) {
                    it.combo = true;
                    combo_marked += 1;
                }
            }
        }

        self.tempo = self.max_tempo().min((self.max_tempo() as f64 * 0.8).round() as i32);
        Ok((self.build_name.clone(), matched_ids.len(), total_raw))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CostResult {
    pub final_cost: i32,
    pub raw_cost: i32,
    #[allow(dead_code)]
    pub mod_cost: i32,
    pub t1: u32,
    pub t2: u32,
    pub total_mods: u32,
    pub gem_mult: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostLevel {
    Light,
    Mid,
    Heavy,
}

impl CostLevel {
    pub fn classify(cost: i32, max_ether: i32) -> (Self, &'static str, f32) {
        let pct = if max_ether > 0 {
            cost as f32 / max_ether as f32
        } else {
            0.0
        };
        if pct < 0.15 {
            (Self::Light, "Nhẹ", pct)
        } else if pct <= 0.25 {
            (Self::Mid, "Vừa", pct)
        } else {
            (Self::Heavy, "Nặng", pct)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetEntry {
    pub name: String,
    pub count: usize,
    pub max_ether: i32,
    pub state: BuildState,
}

pub fn load_mantras() -> Vec<Mantra> {
    serde_json::from_str(MANTRAS_RAW).expect("embedded data/mantras.json must be valid JSON")
}

pub fn verify_mantras(mantras: &[Mantra]) -> Result<(), String> {
    if mantras.is_empty() {
        return Err("Empty mantra dataset".to_string());
    }
    let mut ids = HashSet::new();
    for m in mantras {
        if !ids.insert(m.id.as_str()) {
            return Err(format!("Duplicate mantra id: {}", m.id));
        }
    }
    Ok(())
}

pub fn resolve_presets_path() -> PathBuf {
    let mut candidates = Vec::new();
    if let Ok(appdata) = env::var("APPDATA") {
        if !appdata.is_empty() {
            candidates.push(PathBuf::from(appdata).join("DeepwokenEtherBalancer").join("presets"));
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("data_presets"));
        }
    }
    candidates.push(env::temp_dir().join("DeepwokenEtherBalancer_presets"));

    for dir in candidates {
        if fs::create_dir_all(&dir).is_ok() {
            return dir.join("presets.json");
        }
    }
    env::temp_dir().join("presets.json")
}

pub fn load_presets() -> Vec<PresetEntry> {
    let path = resolve_presets_path();
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_presets(list: &[PresetEntry]) -> Result<(), String> {
    let path = resolve_presets_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let data = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, &data).and_then(|_| fs::rename(&tmp, &path)).is_ok() {
        return Ok(());
    }
    let _ = fs::remove_file(&tmp);
    fs::write(&path, data).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mantras_load_with_unique_ids() {
        let mantras = load_mantras();
        assert_eq!(mantras.len(), 244);
        verify_mantras(&mantras).unwrap();
    }

    #[test]
    fn ether_formula_matches_wiki() {
        let mantras = load_mantras();
        let storm = mantras.iter().find(|m| m.name == "Storm Blades").unwrap();
        let mut s = BuildState::default();
        let mut it = ItemState::from_mantra(storm);
        it.mods.clear();
        it.mods.insert("Stratus Stone".into(), 3);
        it.mods.insert("Cloud Stone".into(), 3);
        it.gem = "Blue".into();
        // base 40 + (3*10 + 3*20) = 130 * 0.75 = 97.5 -> 98
        assert_eq!(s.calc_cost(&it).final_cost, 98);
        s.neuro = true;
        // 40 + 90*0.8 = 112 * 0.75 = 84
        assert_eq!(s.calc_cost(&it).final_cost, 84);
        s.im_blue = true;
        // 112 * 0.55 = 61.6 -> 62
        assert_eq!(s.calc_cost(&it).final_cost, 62);

        let arc = mantras.iter().find(|m| m.name == "Arc Suit").unwrap();
        let arc_it = ItemState::from_mantra(arc);
        s.im_blue = false;
        assert_eq!(s.calc_cost(&arc_it).final_cost, 135);
    }

    #[test]
    fn warped_blue_halves_cost_while_swimming() {
        let mut s = BuildState::default();
        let it = ItemState {
            selected: true,
            combo: false,
            base_ether: 80,
            mods: BTreeMap::new(),
            spark: "None".into(),
            gem: "Warped Blue".into(),
        };
        assert_eq!(s.calc_cost(&it).final_cost, 80);
        s.swimming = true;
        assert_eq!(s.calc_cost(&it).final_cost, 40);
    }

    #[test]
    fn zero_tempo_regen_is_half_percent_per_second() {
        let mut s = BuildState::default();
        s.manual_ether = true;
        s.manual_max_ether = 400;
        s.tempo = 0;
        assert!((s.regen_per_sec() - 2.0).abs() < 1e-6);
    }

    #[test]
    fn import_builder_json_parses_stats_and_mantras() {
        let mantras = load_mantras();
        let mut s = BuildState::default();
        let sample = r#"{
            "stats": { "buildName": "Test", "traits": { "Erudition": 4 }, "meta": { "Outfit": "Black Diver" } },
            "attributes": { "base": { "Intelligence": 25, "Willpower": 20 } },
            "talents": ["Neuroplasticity"],
            "equipment": { "Legs": { "name": "Bluestone Boots", "pips": [{ "stat": "Ether", "rarity": "Legendary" }] } },
            "mantras": ["Iceberg", "Ice Skates", "Dash"]
        }"#;
        let (name, matched, total) = s.import_builder_json(sample, &mantras).unwrap();
        assert_eq!(name, "Test");
        assert_eq!(matched, 3);
        assert_eq!(total, 3);
        assert!(s.neuro);
        assert!(s.im_blue);
        assert_eq!(s.outfit_regen, 50);
        assert_eq!(s.max_ether(), 120 + 50 + 100 + 10);
        assert_eq!(s.max_tempo(), 120 + 10 + 20);
    }
}
