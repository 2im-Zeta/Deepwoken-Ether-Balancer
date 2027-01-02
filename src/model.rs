use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MANTRAS_RAW: &str = include_str!("../data/mantras.json");
pub const MANTRA_DMG_RAW: &str = include_str!("../data/mantra_dmg.json");
pub const OUTFITS_RAW: &str = include_str!("../data/outfits.json");
pub const TALENT_STATS_RAW: &str = include_str!("../data/talent_stats.json");
pub const SPARK_EFFECTS_RAW: &str = include_str!("../data/spark_effects.json");
pub const CURRENT_DATA_VERSION: u32 = 1;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RegularModStat {
    pub name: String,
    pub tier: u8,
    pub size: i32,
    pub speed: i32,
    pub range: i32,
    pub aoe: i32,
    pub duration: i32,
    pub intensity: i32,
    pub ether: i32,
    pub neuro_ether: i32,
    pub note_vi: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SparkEffectEntry {
    pub mantra_name: String,
    pub spark: String,
    pub effect_vi: String,
    #[serde(default = "default_one_f64")]
    pub ether_mult: f64,
    pub original_gif_url: Option<String>,
    pub modified_gif_url: Option<String>,
}

fn default_one_f64() -> f64 {
    1.0
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SparkEffectsDb {
    pub regular_modifiers: Vec<RegularModStat>,
    pub spark_compatible: BTreeMap<String, Vec<String>>,
    pub effects: Vec<SparkEffectEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModStatDelta {
    pub size: i32,
    pub speed: i32,
    pub range: i32,
    pub aoe: i32,
    pub duration: i32,
    pub intensity: i32,
    pub ether_add: i32,
}

pub fn spark_effects_db() -> &'static SparkEffectsDb {
    static DB: OnceLock<SparkEffectsDb> = OnceLock::new();
    DB.get_or_init(|| serde_json::from_str(SPARK_EFFECTS_RAW).unwrap_or_default())
}

pub fn regular_mod_note(name: &str) -> Option<&'static str> {
    spark_effects_db()
        .regular_modifiers
        .iter()
        .find(|m| m.name.eq_ignore_ascii_case(name))
        .map(|m| m.note_vi.as_str())
        .filter(|s| !s.is_empty())
}

pub fn compute_mod_stat_delta(mods: &BTreeMap<String, u32>, neuro: bool) -> ModStatDelta {
    let mut d = ModStatDelta::default();
    let db = spark_effects_db();
    for (name, &cnt) in mods {
        if cnt == 0 {
            continue;
        }
        let c = cnt as i32;
        if let Some(rm) = db
            .regular_modifiers
            .iter()
            .find(|x| x.name.eq_ignore_ascii_case(name))
        {
            d.size += rm.size * c;
            d.speed += rm.speed * c;
            d.range += rm.range * c;
            d.aoe += rm.aoe * c;
            d.duration += rm.duration * c;
            d.intensity += rm.intensity * c;
            d.ether_add += if neuro { rm.neuro_ether * c } else { rm.ether * c };
        }
    }
    d
}

pub fn format_mod_delta_summary(d: &ModStatDelta) -> String {
    let fmt = |lbl: &str, v: i32| {
        if v > 0 {
            format!("{} +{}", lbl, v)
        } else {
            format!("{} {}", lbl, v)
        }
    };
    let mut parts = Vec::new();
    for (lbl, v) in [
        ("Size", d.size),
        ("Speed", d.speed),
        ("Range", d.range),
        ("AoE", d.aoe),
        ("Duration", d.duration),
        ("Intensity", d.intensity),
    ] {
        if v != 0 {
            parts.push(fmt(lbl, v));
        }
    }
    if d.ether_add != 0 {
        parts.push(fmt("Ether", d.ether_add));
    }
    if parts.is_empty() {
        "Chưa có thay đổi chỉ số.".to_string()
    } else {
        parts.join(" • ")
    }
}

fn norm_spark_tokens(spark: &str) -> Vec<String> {
    spark
        .split('+')
        .map(|s| s.trim().trim_end_matches(" Spark").trim_end_matches(" spark").trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s != "none")
        .collect()
}

pub fn spark_effects_for_mantra(mantra_name: &str) -> Vec<&'static SparkEffectEntry> {
    let mn = mantra_name.trim().to_ascii_lowercase();
    spark_effects_db()
        .effects
        .iter()
        .filter(|e| e.mantra_name.eq_ignore_ascii_case(&mn))
        .collect()
}

pub fn spark_effect_match(mantra_name: &str, spark: &str) -> Option<&'static SparkEffectEntry> {
    let sp = spark.trim();
    if sp.is_empty() || sp.eq_ignore_ascii_case("None") {
        return None;
    }
    let mn = mantra_name.trim();
    let entries = spark_effects_for_mantra(mn);
    if let Some(exact) = entries.iter().copied().find(|e| e.spark.eq_ignore_ascii_case(sp)) {
        return Some(exact);
    }
    // Order-insensitive match for paired sparks (e.g. "Blast + Multiplying" vs "Multiplying + Blast").
    let mut want = norm_spark_tokens(sp);
    if want.is_empty() {
        return None;
    }
    want.sort();
    entries.into_iter().find(|e| {
        if e.spark.contains('(') {
            return false;
        }
        let mut have = norm_spark_tokens(&e.spark);
        have.sort();
        have == want
    })
}

/// Checks Wiki spark compatibility (`None` = no spark selected, `Some(true)` = listed compatible,
/// `Some(false)` = not listed on Wiki — may cause `Incompatible Ingredients`).
pub fn check_spark_compatibility(mantra_name: &str, spark: &str) -> Option<bool> {
    let tokens = norm_spark_tokens(spark);
    if tokens.is_empty() {
        return None;
    }
    if spark_effect_match(mantra_name, spark).is_some() {
        return Some(true);
    }
    let db = spark_effects_db();
    let mn = mantra_name.trim();
    let all_ok = tokens.iter().all(|tok| {
        let compat_hit = db
            .spark_compatible
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(tok))
            .is_some_and(|(_, list)| list.iter().any(|x| x.eq_ignore_ascii_case(mn)));
        let effect_hit = db
            .effects
            .iter()
            .any(|e| e.mantra_name.eq_ignore_ascii_case(mn) && norm_spark_tokens(&e.spark).contains(tok));
        compat_hit || effect_hit
    });
    Some(all_ok)
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OutfitDbEntry {
    pub name: String,
    pub phys: f64,
    pub slash: f64,
    pub blunt: f64,
    pub elem: f64,
    pub flame: f64,
    pub ice: f64,
    pub thunder: f64,
    pub wind: f64,
    pub shadow: f64,
    pub metal: f64,
    pub blood: f64,
    pub ether_regen: i32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TalentStatEntry {
    pub hp: f64,
    pub posture: f64,
    pub phys_res: f64,
    pub elem_res: f64,
}

#[derive(Debug, Clone)]
pub struct DefensiveBreakdown {
    pub total_hp: i32,
    pub base_hp: i32,
    pub power_hp: i32,
    pub ftd_hp: f64,
    pub vit_hp: i32,
    pub eq_hp: i32,
    pub talent_hp_total: f64,
    pub talent_hp_items: Vec<(String, f64)>,

    pub total_posture: f64,
    pub base_posture: f64,
    pub eq_posture: f64,
    pub talent_posture_total: f64,
    pub talent_posture_items: Vec<(String, f64)>,

    pub phys_dr_pct: f64,
    pub phys_ehp: i32,
    pub phys_outfit_pct: f64,
    pub phys_eq_pct: f64,
    pub phys_exo_pct: f64,
    pub has_padded_armor: bool,
    pub has_steel_scales: bool,
    pub phys_talent_pct: f64,

    pub elem_dr_pct: f64,
    pub elem_ehp: i32,
    pub elem_outfit_pct: f64,
    pub elem_eq_pct: f64,
    pub elem_talent_pct: f64,
}

pub fn outfits_db() -> &'static [OutfitDbEntry] {
    static DB: OnceLock<Vec<OutfitDbEntry>> = OnceLock::new();
    DB.get_or_init(|| serde_json::from_str(OUTFITS_RAW).unwrap_or_default())
}

pub fn talent_stats_db() -> &'static BTreeMap<String, TalentStatEntry> {
    static DB: OnceLock<BTreeMap<String, TalentStatEntry>> = OnceLock::new();
    DB.get_or_init(|| serde_json::from_str(TALENT_STATS_RAW).unwrap_or_default())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MantraDmgInfo {
    pub l5: f64,
    pub scale: f64,
    #[serde(default)]
    pub multi: bool,
    #[serde(default)]
    pub no_on_hit: bool,
}

#[derive(Debug, Clone)]
pub struct BloodlessEstimate {
    pub can_proc: bool,
    pub no_on_hit_wiki: bool,
    pub heal_hp: f64,
    pub heal_cap: f64,
    pub blue_save: i32,
    pub hp_per_ether: f64,
    pub multi: bool,
    pub high_value: bool,
}

#[derive(Debug, Clone)]
pub struct AutoTuneReport {
    pub reached_target: bool,
    pub combo_cost: i32,
    pub combo_budget: i32,
    pub heavy_count: usize,
    pub heavy_limit: usize,
    pub protected_bloodless: usize,
    pub gems_changed: usize,
    pub mods_trimmed: usize,
}

pub fn mantra_dmg_map() -> &'static BTreeMap<String, MantraDmgInfo> {
    static MAP: OnceLock<BTreeMap<String, MantraDmgInfo>> = OnceLock::new();
    MAP.get_or_init(|| {
        serde_json::from_str(MANTRA_DMG_RAW).unwrap_or_default()
    })
}

pub fn mantra_dmg_info(id: &str) -> Option<&'static MantraDmgInfo> {
    mantra_dmg_map().get(id)
}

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
    ModifierDef { name: "Rush Shard", tier: 2, eff: "Speed +3" },
    ModifierDef { name: "Perfect Lens", tier: 2, eff: "Range +3" },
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
    "Multiplying + Blast",
    "Multiplying + Reversal",
    "Multiplying + Spring",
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
    ("Justicar Neophyte / Familiar Knight (+10%)", 10),
    ("Shock Corps / Inquisition Light (+15%)", 15),
    ("Ignition Deepdelver / Authority Cmdr / Legion (+20%)", 20),
    ("Vigil Sentinel / Titanslayer (+25%)", 25),
    ("Titus's / Warder's / Jade Vigil (+30%)", 30),
    ("Khác (+35%)", 35),
    ("Familiar Arachnid's Cloak (+40%)", 40),
    ("Cala-Mariner (+45%)", 45),
    ("Prophet's Cloak / Black Diver / Ferryman (+50%)", 50),
    ("Arachnid's Weave (+55%)", 55),
    ("Cindergarb / Icebringer's / Sanguine (+75%)", 75),
    ("Heretic's Memento / Cao (+100%)", 100),
];

pub fn outfit_regen_by_name(name: &str) -> i32 {
    if name.trim().is_empty() {
        return 0;
    }
    outfits_db()
        .iter()
        .find(|o| o.name.eq_ignore_ascii_case(name.trim()))
        .map(|o| o.ether_regen)
        .unwrap_or(0)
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
    #[serde(default)]
    pub cha_stat: i32,
    pub wlp_stat: i32,
    pub erud: i32,
    pub equip_ether: i32,
    #[serde(default)]
    pub equip_sanity: i32,
    pub outfit_regen: i32,
    pub manual_ether: bool,
    pub manual_max_ether: i32,
    pub neuro: bool,
    pub im_blue: bool,
    pub swimming: bool,
    pub overload: bool,
    #[serde(default)]
    pub devastating_power: bool,
    #[serde(default)]
    pub deficient: bool,
    #[serde(default)]
    pub magical_resolve: bool,
    #[serde(default)]
    pub keen_recovery: bool,
    #[serde(default = "default_true")]
    pub ignore_wisp_ether: bool,
    #[serde(default)]
    pub bloodless_brain: bool,
    #[serde(default)]
    pub bloodless_nlk: bool,
    #[serde(default)]
    pub bloodless_gank: bool,
    #[serde(default)]
    pub songchant: i32,
    #[serde(default = "default_80")]
    pub bloodless_stat: i32,
    #[serde(default)]
    pub cryonis: bool,
    #[serde(default)]
    pub cryonis_on_ice: bool,
    #[serde(default)]
    pub world_without_song: bool,
    #[serde(default)]
    pub ether_absorption: bool,
    #[serde(default)]
    pub ether_overdrive: bool,
    #[serde(default)]
    pub ether_proselyte: bool,
    #[serde(default)]
    pub saints_overload: bool,
    #[serde(default)]
    pub data_version: u32,
    #[serde(default)]
    pub notes: String,
    #[serde(default = "default_power")]
    pub power: i32,
    #[serde(default)]
    pub ftd_stat: i32,
    #[serde(default)]
    pub vitality: i32,
    #[serde(default)]
    pub outfit_name: String,
    #[serde(default)]
    pub imported_talents: Vec<String>,
    #[serde(default)]
    pub has_exoskeleton: bool,
    pub tempo: i32,
    #[serde(default)]
    pub items: BTreeMap<String, ItemState>,
    #[serde(default)]
    pub equipment_summary: Option<crate::equipment::EquipmentSummary>,
    #[serde(default)]
    pub pre_shrine_stats: BTreeMap<String, i32>,
    #[serde(default)]
    pub post_shrine_stats: BTreeMap<String, i32>,
    #[serde(default)]
    pub final_stats: BTreeMap<String, i32>,
    #[serde(default)]
    pub has_pre_shrine: bool,
    #[serde(default = "default_shrine_power")]
    pub shrine_power: i32,
    #[serde(default = "default_current_power")]
    pub current_power: i32,
    #[serde(default)]
    pub scanned_talents: Vec<String>,
    #[serde(default)]
    pub manual_acquired_talents: std::collections::BTreeSet<String>,
}

fn default_true() -> bool {
    true
}

fn default_power() -> i32 {
    20
}

fn default_80() -> i32 {
    80
}

fn default_shrine_power() -> i32 {
    8
}

fn default_current_power() -> i32 {
    1
}

impl Default for BuildState {
    fn default() -> Self {
        Self {
            build_name: String::new(),
            int_stat: 0,
            cha_stat: 0,
            wlp_stat: 0,
            erud: 3,
            equip_ether: 60,
            equip_sanity: 0,
            outfit_regen: 0,
            manual_ether: false,
            manual_max_ether: 350,
            neuro: false,
            im_blue: false,
            swimming: false,
            overload: false,
            devastating_power: false,
            deficient: false,
            magical_resolve: false,
            keen_recovery: false,
            ignore_wisp_ether: true,
            bloodless_brain: false,
            bloodless_nlk: false,
            bloodless_gank: false,
            songchant: 0,
            bloodless_stat: 80,
            cryonis: false,
            cryonis_on_ice: false,
            world_without_song: false,
            ether_absorption: false,
            ether_overdrive: false,
            ether_proselyte: false,
            saints_overload: false,
            data_version: CURRENT_DATA_VERSION,
            notes: String::new(),
            power: 20,
            ftd_stat: 0,
            vitality: 0,
            outfit_name: String::new(),
            imported_talents: Vec::new(),
            has_exoskeleton: false,
            tempo: 100,
            items: BTreeMap::new(),
            equipment_summary: None,
            pre_shrine_stats: BTreeMap::new(),
            post_shrine_stats: BTreeMap::new(),
            final_stats: BTreeMap::new(),
            has_pre_shrine: false,
            shrine_power: 8,
            current_power: 1,
            scanned_talents: Vec::new(),
            manual_acquired_talents: std::collections::BTreeSet::new(),
        }
    }
}

impl BuildState {
    pub fn selected_mantra_count(&self) -> usize {
        self.items.values().filter(|it| it.selected).count()
    }

    pub fn sync_base_ether_if_outdated(&mut self, mantras: &[Mantra]) -> usize {
        if self.data_version >= CURRENT_DATA_VERSION {
            return 0;
        }
        let mut updated = 0usize;
        for m in mantras {
            if let Some(it) = self.items.get_mut(&m.id) {
                if it.base_ether != m.base_ether {
                    it.base_ether = m.base_ether;
                    updated += 1;
                }
            }
        }
        self.data_version = CURRENT_DATA_VERSION;
        updated
    }

    pub fn devastating_bonus(&self) -> i32 {
        if self.devastating_power {
            (self.selected_mantra_count() as i32 * 10).min(140)
        } else {
            0
        }
    }

    pub fn defensive_breakdown(&self) -> DefensiveBreakdown {
        let base_hp = 220;
        let power_hp = self.power.clamp(1, 20) * 4;
        let ftd = self.ftd_stat.max(0) as f64;
        let ftd_hp = if ftd <= 50.0 {
            ftd * 0.5
        } else {
            25.0 + (ftd - 50.0) * 0.25
        };
        let vit_hp = self.vitality.clamp(0, 6) * 10;

        let eq_hp = self
            .equipment_summary
            .as_ref()
            .map(|e| e.total_health)
            .unwrap_or(0);
        let eq_posture = self
            .equipment_summary
            .as_ref()
            .and_then(|e| e.totals.get("Posture"))
            .map(|s| s.value as f64)
            .unwrap_or(0.0);

        // Merge imported build talents with innate talents from equipped gear (deduplicated)
        let mut all_talents: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for t in &self.imported_talents {
            let k = t.trim().to_ascii_lowercase();
            if !k.is_empty() && seen.insert(k) {
                all_talents.push(t.trim().to_string());
            }
        }
        if let Some(ref eq) = self.equipment_summary {
            for t in &eq.innate_talents {
                let k = t.trim().to_ascii_lowercase();
                if !k.is_empty() && seen.insert(k) {
                    all_talents.push(t.trim().to_string());
                }
            }
        }

        let tdb = talent_stats_db();
        let mut talent_hp_items = Vec::new();
        let mut talent_posture_items = Vec::new();
        let mut talent_hp_total = 0.0;
        let mut talent_posture_total = 0.0;
        let mut phys_talent_pct = 0.0;
        let mut elem_talent_pct = 0.0;
        for tn in &all_talents {
            if let Some(st) = tdb.get(tn) {
                if st.hp != 0.0 {
                    talent_hp_total += st.hp;
                    talent_hp_items.push((tn.clone(), st.hp));
                }
                if st.posture != 0.0 {
                    talent_posture_total += st.posture;
                    talent_posture_items.push((tn.clone(), st.posture));
                }
                phys_talent_pct += st.phys_res;
                elem_talent_pct += st.elem_res;
            }
        }
        talent_hp_items.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.0.cmp(&b.0)));
        talent_posture_items.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.0.cmp(&b.0)));

        let total_hp = (base_hp as f64 + power_hp as f64 + ftd_hp + vit_hp as f64 + eq_hp as f64 + talent_hp_total).round() as i32;
        let base_posture = 20.0;
        let total_posture = base_posture + eq_posture + talent_posture_total;

        // Outfit resistances (matching deepwoken.co outfits DB)
        let outfit_row = if !self.outfit_name.is_empty() {
            outfits_db()
                .iter()
                .find(|o| o.name.eq_ignore_ascii_case(&self.outfit_name))
        } else {
            None
        };

        let has_padded_armor = all_talents
            .iter()
            .any(|t| t.eq_ignore_ascii_case("Padded Armor"));
        let has_steel_scales = all_talents
            .iter()
            .any(|t| t.eq_ignore_ascii_case("Steel Scales"));

        let (out_slash_mult, out_blunt_mult, phys_outfit_pct, out_el_mults, elem_outfit_pct) =
            if let Some(o) = outfit_row {
                let slash_mult = (1.0 - o.phys / 100.0) * (1.0 - o.slash / 100.0);
                let blunt_mult = (1.0 - o.phys / 100.0) * (1.0 - o.blunt / 100.0);
                let phys_avg = (1.0 - (slash_mult + blunt_mult) * 0.5) * 100.0;

                let e_base = 1.0 - o.elem / 100.0;
                let el_mults = [
                    e_base * (1.0 - o.flame / 100.0),
                    e_base * (1.0 - o.ice / 100.0),
                    e_base * (1.0 - o.thunder / 100.0),
                    e_base * (1.0 - o.wind / 100.0),
                    e_base * (1.0 - o.shadow / 100.0),
                    e_base * (1.0 - o.metal / 100.0),
                    e_base * (1.0 - o.blood / 100.0),
                ];
                let elem_avg = (1.0 - el_mults.iter().sum::<f64>() / 7.0) * 100.0;
                (slash_mult, blunt_mult, phys_avg, el_mults, elem_avg)
            } else {
                (1.0, 1.0, 0.0, [1.0; 7], 0.0)
            };

        let el_keys = [
            "Fire Armor",
            "Ice Armor",
            "Lightning Armor",
            "Wind Armor",
            "Shadow Armor",
            "Ironsing Armor",
            "Blood Armor",
        ];

        let (phys_eq_pct, elem_eq_base_pct, elem_eq_pct, eq_el_mults) =
            if let Some(ref eq) = self.equipment_summary {
                let mut per_el_mults = [1.0_f64; 7];
                let mut per_el_sum = 0.0_f64;
                for (i, key) in el_keys.iter().enumerate() {
                    let mut found_on_item = false;
                    for item in &eq.items {
                        for st in &item.stats {
                            if st.stat.eq_ignore_ascii_case(key) && st.value != 0.0 {
                                found_on_item = true;
                                per_el_mults[i] *= 1.0 - st.value as f64 / 100.0;
                            }
                        }
                    }
                    if let Some(tot) = eq.totals.get(*key) {
                        per_el_sum += tot.value as f64;
                        if !found_on_item && tot.value != 0.0 {
                            per_el_mults[i] *= 1.0 - tot.value as f64 / 100.0;
                        }
                    }
                }
                (
                    eq.total_phys as f64,
                    eq.total_elem as f64,
                    eq.total_elem as f64 + per_el_sum / 7.0,
                    per_el_mults,
                )
            } else {
                (0.0, 0.0, 0.0, [1.0; 7])
            };

        let phys_exo_pct = if self.has_exoskeleton {
            let under = (40 - self.ftd_stat.clamp(15, 40)).max(0) as f64;
            (10.0 - under * 0.125).clamp(6.875, 10.0)
        } else {
            0.0
        };

        let phys_common = (1.0 - phys_eq_pct / 100.0)
            * (1.0 - phys_exo_pct / 100.0)
            * (1.0 - phys_talent_pct / 100.0);
        let slash_mult = (out_slash_mult
            * phys_common
            * if has_steel_scales { 0.97 } else { 1.0 })
        .clamp(0.05, 1.0);
        let blunt_mult = (out_blunt_mult
            * phys_common
            * if has_padded_armor { 0.97 } else { 1.0 })
        .clamp(0.05, 1.0);
        let phys_avg_mult = (slash_mult + blunt_mult) * 0.5;
        let phys_dr_pct = ((1.0 - phys_avg_mult) * 100.0).clamp(0.0, 95.0);
        let phys_ehp =
            ((total_hp as f64 / slash_mult + total_hp as f64 / blunt_mult) * 0.5).round() as i32;

        // Per-element multiplicative stacking & per-element EHP average (matching deepwoken.co)
        let elem_common = (1.0 - elem_eq_base_pct / 100.0) * (1.0 - elem_talent_pct / 100.0);
        let mut el_mult_sum = 0.0_f64;
        let mut el_ehp_sum = 0.0_f64;
        for i in 0..7 {
            let em = (out_el_mults[i] * elem_common * eq_el_mults[i]).clamp(0.05, 1.0);
            el_mult_sum += em;
            el_ehp_sum += total_hp as f64 / em;
        }
        let elem_dr_pct = ((1.0 - el_mult_sum / 7.0) * 100.0).clamp(0.0, 95.0);
        let elem_ehp = (el_ehp_sum / 7.0).round() as i32;

        DefensiveBreakdown {
            total_hp,
            base_hp,
            power_hp,
            ftd_hp,
            vit_hp,
            eq_hp,
            talent_hp_total,
            talent_hp_items,
            total_posture,
            base_posture,
            eq_posture,
            talent_posture_total,
            talent_posture_items,
            phys_dr_pct,
            phys_ehp,
            phys_outfit_pct,
            phys_eq_pct,
            phys_exo_pct,
            has_padded_armor,
            has_steel_scales,
            phys_talent_pct,
            elem_dr_pct,
            elem_ehp,
            elem_outfit_pct,
            elem_eq_pct,
            elem_talent_pct,
        }
    }

    pub fn max_ether_exact(&self) -> f64 {
        if self.manual_ether {
            return self.manual_max_ether.max(100) as f64;
        }
        (120.0
            + self.int_stat as f64 * 2.0
            + self.cha_stat as f64 * 1.5
            + self.erud as f64 * 25.0
            + self.equip_ether as f64
            + self.equip_sanity as f64
            + self.devastating_bonus() as f64)
            .max(100.0)
    }

    pub fn tempo_gain_pct(&self) -> i32 {
        self.erud.max(0) * 5
    }

    pub fn magical_resolve_pct(&self) -> f64 {
        if self.magical_resolve {
            (self.wlp_stat.clamp(0, 100) as f64 / 100.0) * 4.2
        } else {
            0.0
        }
    }

    /// Net Ether consumed per feinted mantra cast.
    /// Deepwoken wastes 100% Ether on feint; Keen Recovery refunds 100% on landed M1 (200% at INT >= 55).
    pub fn feint_net_cost(&self, single_cast_cost: i32, count: u32, land_m1: bool) -> i32 {
        let burned = single_cast_cost * count as i32;
        if !land_m1 || !self.keen_recovery {
            burned
        } else if self.int_stat >= 55 {
            -burned
        } else {
            0
        }
    }

    pub fn max_ether(&self) -> i32 {
        self.max_ether_exact().round() as i32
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

    pub fn over_cap_modifiers(&self, mantras: &[Mantra]) -> Vec<(String, String, u32)> {
        let cap = self.mod_per_type_cap();
        let mut out = Vec::new();
        for m in mantras {
            if let Some(it) = self.items.get(&m.id) {
                if !it.selected {
                    continue;
                }
                let max_cnt = it.mods.values().copied().max().unwrap_or(0);
                if max_cnt > cap {
                    out.push((m.id.clone(), m.name.clone(), max_cnt));
                }
            }
        }
        out
    }

    pub fn clamp_modifiers_to_cap(&mut self) -> usize {
        let cap = self.mod_per_type_cap();
        let mut trimmed = 0usize;
        for it in self.items.values_mut() {
            for cnt in it.mods.values_mut() {
                if *cnt > cap {
                    trimmed += (*cnt - cap) as usize;
                    *cnt = cap;
                }
            }
        }
        trimmed
    }

    pub fn blue_gem_mult(&self) -> f64 {
        if self.im_blue { 0.55 } else { 0.75 }
    }

    pub fn item_gem_mult(&self, gem: &str) -> f64 {
        if gem == "Blue" {
            self.blue_gem_mult()
        } else if gem == "Warped Blue" && self.swimming {
            0.50
        } else {
            1.0
        }
    }

    pub fn bloodless_cap(&self) -> f64 {
        match (self.bloodless_nlk, self.bloodless_brain) {
            (false, false) => 15.0,
            (false, true) => 20.0,
            (true, false) => 30.0,
            (true, true) => 35.0,
        }
    }

    pub fn bloodless_heal_from_scaled(&self, scaled_dmg: f64) -> f64 {
        let nlk_mult = if self.bloodless_nlk { 0.67 } else { 1.0 };
        (scaled_dmg.max(0.0) * 0.8 * nlk_mult * 0.3).min(self.bloodless_cap())
    }

    pub fn active_special_talents(&self) -> Vec<(&'static str, &'static str)> {
        let mut out = Vec::new();
        if self.cryonis {
            out.push(("Cryonis", "Giảm 40% Ether cho mantra Frostdraw khi đứng trên băng."));
        }
        if self.world_without_song {
            out.push(("A World Without Song", "Mỗi 3 hit Wind Mantra proc Suffocating (4 hit nếu <75 Gale, 5 hit nếu <40)."));
        }
        if self.ether_absorption {
            out.push(("Ether Absorption", "Hồi thêm Ether khi bị trúng sát thương từ Mantra địch."));
        }
        if self.ether_overdrive {
            out.push(("Ether Overdrive", "+5% PEN và gỡ bỏ giới hạn 50% Mantra PEN."));
        }
        if self.ether_proselyte {
            out.push(("Ether Proselyte", "Tăng +1 Level cho mantra hệ < Lv.5; đổi hệ theo Saint Stance."));
        }
        if self.saints_overload {
            out.push(("Saint's Overload", "Sau khi xoay đủ stance: +15% scaling hệ và +10% hiệu quả Modifier."));
        }
        out
    }

    pub fn bloodless_estimate(&self, m: &Mantra, it: &ItemState) -> Option<BloodlessEstimate> {
        let info = mantra_dmg_info(&m.id)?;
        let no_on_hit_wiki = info.no_on_hit;
        let can_proc = !no_on_hit_wiki && !matches!(m.mtype.as_str(), "Wisp" | "Support" | "Mobility");
        let mult_targets = if self.bloodless_gank { 2.0 } else { 1.0 };
        let stat = self.bloodless_stat.clamp(0, 100) as f64;
        let sc = self.songchant.clamp(0, 6) as f64;
        let scaled_base = if m.category == "Oath" {
            info.l5 * (1.0 + sc * 0.02)
        } else {
            info.l5 * (1.0 + (info.scale / 1000.0) * stat * (1.0 + sc * 0.075))
        };
        let scaled_dmg = scaled_base * mult_targets;
        let heal_cap = self.bloodless_cap();
        let heal_hp = if can_proc {
            self.bloodless_heal_from_scaled(scaled_dmg)
        } else {
            0.0
        };
        let base_c = self.mantra_cost(m, it);
        let raw_cost = if self.cryonis_on_ice && m.category == "Frostdraw" {
            (base_c.raw_cost as f64 * 0.60).round() as i32
        } else {
            base_c.raw_cost
        };
        let blue_cost = (raw_cost as f64 * self.blue_gem_mult()).round() as i32;
        let blue_save = (raw_cost - blue_cost).max(0);
        let hp_per_ether = if blue_save > 0 {
            heal_hp / blue_save as f64
        } else {
            0.0
        };
        let high_value = can_proc && heal_hp >= 12.0 && hp_per_ether >= 0.75;
        Some(BloodlessEstimate {
            can_proc,
            no_on_hit_wiki,
            heal_hp,
            heal_cap,
            blue_save,
            hp_per_ether,
            multi: info.multi,
            high_value,
        })
    }

    pub fn mantra_cost(&self, m: &Mantra, it: &ItemState) -> CostResult {
        let mut c = self.calc_cost(it);
        if self.cryonis_on_ice && m.category == "Frostdraw" {
            let final_c = (c.final_cost as f64 * 0.60).round() as i32;
            c.final_cost = final_c;
        }
        c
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
        let m_neuro = if self.neuro { 0.9 } else { 1.0 };
        let mod_cost = (t1 * 10 + t2 * 20) as f64 * m_neuro;
        let gem_mult = self.item_gem_mult(&it.gem);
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
        let flaw_mult = if self.deficient { 0.8 } else { 1.0 };
        0.5_f64.max(max_ether * regen_pct * flaw_mult)
    }

    pub fn auto_tune(&mut self, mantras: &[Mantra]) -> Result<AutoTuneReport, &'static str> {
        let selected_ids: Vec<String> = mantras
            .iter()
            .filter(|m| {
                self.get_item(m).selected && !(self.ignore_wisp_ether && m.mtype == "Wisp")
            })
            .map(|m| m.id.clone())
            .collect();
        if selected_ids.is_empty() {
            return Err("Hãy chọn ít nhất 1 Mantra combat/utility trước khi Auto-Tune!");
        }

        let max_ether = self.max_ether();
        let combo_budget = self.combo_budget();
        let heavy_limit = self.heavy_limit();
        let blue_mult = self.blue_gem_mult();
        let mut gems_changed = 0usize;
        let mut mods_trimmed = 0usize;

        // 1) Support / Mobility / (Wisp if not ignored) / Wiki no-on-hit -> Blue Gem
        // Never downgrade a cheaper gem (e.g. Warped Blue -50% while swimming).
        for m in mantras {
            if !selected_ids.contains(&m.id) {
                continue;
            }
            let no_on_hit = mantra_dmg_info(&m.id).map(|d| d.no_on_hit).unwrap_or(false);
            if matches!(m.mtype.as_str(), "Wisp" | "Support" | "Mobility") || no_on_hit {
                let cur_mult = self.item_gem_mult(&self.get_item(m).gem);
                if blue_mult + 1e-6 < cur_mult {
                    self.ensure_item(m).gem = "Blue".to_string();
                    gems_changed += 1;
                }
            }
        }

        // 2) Keep combo <= combo_budget and heavy count <= heavy_limit
        for _ in 0..40 {
            let combo_list: Vec<&Mantra> = {
                let c: Vec<&Mantra> = mantras
                    .iter()
                    .filter(|m| {
                        let it = self.get_item(m);
                        it.selected && it.combo && selected_ids.contains(&m.id)
                    })
                    .collect();
                if c.is_empty() {
                    mantras
                        .iter()
                        .filter(|m| selected_ids.contains(&m.id))
                        .take(4)
                        .collect()
                } else {
                    c
                }
            };

            let combo_cost: i32 = combo_list
                .iter()
                .map(|m| self.mantra_cost(m, &self.get_item(m)).final_cost)
                .sum();

            let mut heavy_list: Vec<(&Mantra, CostResult)> = mantras
                .iter()
                .filter(|m| selected_ids.contains(&m.id))
                .map(|m| {
                    let it = self.get_item(m);
                    (m, self.mantra_cost(m, &it))
                })
                .filter(|(_, c)| c.final_cost as f64 > max_ether as f64 * 0.25)
                .collect();
            heavy_list.sort_by(|a, b| b.1.final_cost.cmp(&a.1.final_cost));
            let heavy_count = heavy_list.len();

            if combo_cost <= combo_budget && heavy_count <= heavy_limit {
                break;
            }

            let is_upgradable = |it: &ItemState| -> bool {
                blue_mult + 1e-6 < self.item_gem_mult(&it.gem)
            };
            let is_protected_bloodless = |m: &Mantra, it: &ItemState| -> bool {
                it.gem == "Bloodless"
                    && self
                        .bloodless_estimate(m, it)
                        .map(|e| e.high_value)
                        .unwrap_or(false)
            };

            // Pass A: convert highest-cost non-protected eligible mantra (never downgrade Warped Blue!)
            let mut to_blue: Option<String> = heavy_list
                .iter()
                .find(|(m, _)| {
                    let it = self.get_item(m);
                    is_upgradable(&it) && !is_protected_bloodless(m, &it)
                })
                .map(|(m, _)| m.id.clone());

            if to_blue.is_none() {
                let mut combo_candidates: Vec<(&Mantra, i32)> = combo_list
                    .iter()
                    .copied()
                    .filter(|m| {
                        let it = self.get_item(m);
                        is_upgradable(&it) && !is_protected_bloodless(m, &it)
                    })
                    .map(|m| (m, self.mantra_cost(m, &self.get_item(m)).final_cost))
                    .collect();
                combo_candidates.sort_by(|a, b| b.1.cmp(&a.1));
                to_blue = combo_candidates.first().map(|(m, _)| m.id.clone());
            }

            // Pass B: if still over budget, sacrifice lowest HP/Ether Bloodless first
            if to_blue.is_none() {
                let mut bloodless_pool: Vec<(&Mantra, f64, i32)> = heavy_list
                    .iter()
                    .map(|(m, _)| *m)
                    .chain(combo_list.iter().copied())
                    .filter(|m| {
                        let it = self.get_item(m);
                        it.gem == "Bloodless" && is_upgradable(&it)
                    })
                    .map(|m| {
                        let it = self.get_item(m);
                        let ratio = self
                            .bloodless_estimate(m, &it)
                            .map(|e| e.hp_per_ether)
                            .unwrap_or(0.0);
                        let cost = self.mantra_cost(m, &it).final_cost;
                        (m, ratio, cost)
                    })
                    .collect();
                bloodless_pool.sort_by(|a, b| {
                    a.1.partial_cmp(&b.1)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| b.2.cmp(&a.2))
                });
                to_blue = bloodless_pool.first().map(|(m, _, _)| m.id.clone());
            }

            if let Some(id) = to_blue {
                if let Some(it) = self.items.get_mut(&id) {
                    it.gem = "Blue".to_string();
                    gems_changed += 1;
                    continue;
                }
            }

            // Pass C: otherwise trim 1 Tier 2 (else Tier 1) mod from heaviest mantra
            let target_id: Option<String> = heavy_list.first().map(|(m, _)| m.id.clone()).or_else(|| {
                let mut cl: Vec<(&Mantra, i32)> = combo_list
                    .iter()
                    .copied()
                    .map(|m| (m, self.mantra_cost(m, &self.get_item(m)).final_cost))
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
                    mods_trimmed += 1;
                }
            } else {
                break;
            }
        }

        // Recompute final metrics after last step (handles loop hitting 40 cleanly)
        let final_combo: Vec<&Mantra> = {
            let c: Vec<&Mantra> = mantras
                .iter()
                .filter(|m| {
                    let it = self.get_item(m);
                    it.selected && it.combo && selected_ids.contains(&m.id)
                })
                .collect();
            if c.is_empty() {
                mantras
                    .iter()
                    .filter(|m| selected_ids.contains(&m.id))
                    .take(4)
                    .collect()
            } else {
                c
            }
        };
        let combo_cost: i32 = final_combo
            .iter()
            .map(|m| self.mantra_cost(m, &self.get_item(m)).final_cost)
            .sum();
        let heavy_count = mantras
            .iter()
            .filter(|m| {
                selected_ids.contains(&m.id)
                    && self.mantra_cost(m, &self.get_item(m)).final_cost as f64 > max_ether as f64 * 0.25
            })
            .count();
        let reached_target = combo_cost <= combo_budget && heavy_count <= heavy_limit;
        let protected_bloodless = mantras
            .iter()
            .filter(|m| {
                if !selected_ids.contains(&m.id) {
                    return false;
                }
                let it = self.get_item(m);
                it.gem == "Bloodless"
                    && self
                        .bloodless_estimate(m, &it)
                        .map(|e| e.high_value)
                        .unwrap_or(false)
            })
            .count();

        Ok(AutoTuneReport {
            reached_target,
            combo_cost,
            combo_budget,
            heavy_count,
            heavy_limit,
            protected_bloodless,
            gems_changed,
            mods_trimmed,
        })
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
        self.cha_stat = num("/attributes/base/Charisma");
        self.wlp_stat = num("/attributes/base/Willpower");
        self.ftd_stat = num("/attributes/base/Fortitude");
        let raw_power = num("/stats/power");
        self.power = if raw_power > 0 { raw_power.clamp(1, 20) } else { 20 };
        self.vitality = num("/stats/traits/Vitality").clamp(0, 6);
        self.erud = num("/stats/traits/Erudition");
        self.songchant = num("/stats/traits/Songchant").clamp(0, 6);

        let max_att = obj
            .pointer("/attributes/attunement")
            .and_then(|v| v.as_object())
            .map(|m| {
                m.values()
                    .filter_map(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
                    .max()
                    .unwrap_or(0) as i32
            })
            .unwrap_or(0);
        let max_wep = obj
            .pointer("/attributes/weapon")
            .and_then(|v| v.as_object())
            .map(|m| {
                m.values()
                    .filter_map(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)))
                    .max()
                    .unwrap_or(0) as i32
            })
            .unwrap_or(0);
        let best_stat = if max_att > 0 { max_att } else { max_wep };
        self.bloodless_stat = if best_stat > 0 { best_stat.clamp(0, 100) } else { 80 };

        let outfit = obj
            .pointer("/stats/meta/Outfit")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        self.outfit_name = if outfit.eq_ignore_ascii_case("None") {
            String::new()
        } else {
            outfit.to_string()
        };
        self.outfit_regen = outfit_regen_by_name(outfit);

        let eq_sum = crate::equipment::summarize_build_equipment(&obj);
        self.equip_ether = eq_sum.total_ether;
        self.equip_sanity = eq_sum.total_sanity;
        self.manual_ether = false;
        self.im_blue = eq_sum.has_bluestone_boots;
        self.equipment_summary = Some(eq_sum);

        let talents = obj.get("talents").and_then(|v| v.as_array());
        self.imported_talents = talents
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let shrine_ext = crate::shrine::extract_shrine_from_builder_json(&obj);
        self.pre_shrine_stats = shrine_ext.pre_shrine_stats;
        self.post_shrine_stats = shrine_ext.post_shrine_stats;
        self.final_stats.clear();
        if let Some(attrs) = obj.get("attributes").and_then(|v| v.as_object()) {
            for grp in ["base", "weapon", "attunement"] {
                if let Some(sub) = attrs.get(grp).and_then(|v| v.as_object()) {
                    for (k, v) in sub {
                        let n = v
                            .as_i64()
                            .or_else(|| v.as_f64().map(|f| f as i64))
                            .unwrap_or(0) as i32;
                        self.final_stats
                            .insert(crate::shrine::canonical_stat_key(k), n);
                    }
                }
            }
        }
        self.has_pre_shrine = shrine_ext.has_pre_shrine;
        if shrine_ext.has_pre_shrine {
            self.shrine_power = shrine_ext.shrine_power;
        }

        self.has_exoskeleton = self
            .imported_talents
            .iter()
            .any(|s| s.eq_ignore_ascii_case("Exoskeleton"));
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
        self.devastating_power = outfit.eq_ignore_ascii_case("Pathfinder Arch-Sorcerer")
            || talents
                .map(|arr| {
                    arr.iter().any(|t| {
                        t.as_str()
                            .map(|s| s.to_ascii_lowercase().contains("devastating power"))
                            .unwrap_or(false)
                    })
                })
                .unwrap_or(false);
        self.magical_resolve = talents
            .map(|arr| {
                arr.iter().any(|t| {
                    t.as_str()
                        .map(|s| s.to_ascii_lowercase().contains("magical resolve"))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);
        self.keen_recovery = talents
            .map(|arr| {
                arr.iter().any(|t| {
                    t.as_str()
                        .map(|s| s.to_ascii_lowercase().contains("keen recovery"))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);
        let has_tal = |needle: &str| -> bool {
            self.imported_talents
                .iter()
                .any(|s| s.eq_ignore_ascii_case(needle))
        };
        self.cryonis = has_tal("Cryonis");
        self.cryonis_on_ice = false;
        self.world_without_song = has_tal("A World Without Song");
        self.ether_absorption = has_tal("Ether Absorption");
        self.ether_overdrive = has_tal("Ether Overdrive");
        self.ether_proselyte = has_tal("Ether Proselyte");
        self.saints_overload = has_tal("Saint's Overload");
        self.deficient = ["flaw1", "flaw2", "flaw3"].iter().any(|fk| {
            obj.pointer(&format!("/stats/{}", fk))
                .and_then(|v| v.as_str())
                .map(|s| s.eq_ignore_ascii_case("Deficient"))
                .unwrap_or(false)
        });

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
                "static flash clones" => "(static flash clones)",
                "warden blades" => "wardens blades",
                "judgement" => "judgment",
                "shadow meteor" => "shadow meteors",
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
            let found_opt = mantras.iter().find(|m| norm(&m.name) == key).or_else(|| {
                mantras.iter().find(|m| {
                    let stripped = norm(&m.name).trim_matches(|c| c == '(' || c == ')').trim().to_string();
                    stripped == key
                })
            });
            if let Some(found) = found_opt {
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

fn backup_corrupt_presets_file(path: &Path) -> Option<String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let fname = format!("presets.corrupt.{}.bak", ts);
    let bak = path.with_file_name(&fname);
    if fs::copy(path, &bak).is_ok() {
        Some(fname)
    } else {
        None
    }
}

pub fn load_presets_from_path(path: &Path) -> (Vec<PresetEntry>, Option<String>) {
    let Ok(text) = fs::read_to_string(path) else {
        return (Vec::new(), None);
    };
    if text.trim().is_empty() {
        return (Vec::new(), None);
    }
    match serde_json::from_str::<Vec<PresetEntry>>(&text) {
        Ok(list) => (list, None),
        Err(e) => {
            let bak = backup_corrupt_presets_file(path);
            let msg = if let Some(bname) = bak {
                format!(
                    "File presets.json bị hỏng ({}) — đã sao lưu sang {} để tránh mất dữ liệu.",
                    e, bname
                )
            } else {
                format!(
                    "File presets.json bị hỏng ({}) — vui lòng sao lưu thủ công trước khi lưu đè!",
                    e
                )
            };
            (Vec::new(), Some(msg))
        }
    }
}

pub fn load_presets_checked() -> (Vec<PresetEntry>, Option<String>) {
    load_presets_from_path(&resolve_presets_path())
}

pub fn save_presets_to_path(path: &Path, list: &[PresetEntry]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    // Safety net: if an existing file is corrupt JSON, preserve a backup before writing
    if let Ok(existing) = fs::read_to_string(path) {
        if !existing.trim().is_empty() && serde_json::from_str::<Vec<PresetEntry>>(&existing).is_err() {
            let _ = backup_corrupt_presets_file(path);
        }
    }
    let data = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, &data).and_then(|_| fs::rename(&tmp, path)).is_ok() {
        return Ok(());
    }
    let _ = fs::remove_file(&tmp);
    fs::write(path, data).map_err(|e| e.to_string())
}

pub fn save_presets(list: &[PresetEntry]) -> Result<(), String> {
    save_presets_to_path(&resolve_presets_path(), list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mantras_load_with_unique_ids() {
        let mantras = load_mantras();
        assert_eq!(mantras.len(), 247);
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
        // base 50 + (3*10 + 3*20) = 140 * 0.75 = 105
        assert_eq!(s.calc_cost(&it).final_cost, 105);
        s.neuro = true;
        // 50 + 90*0.9 = 131 * 0.75 = 98.25 -> 98
        assert_eq!(s.calc_cost(&it).final_cost, 98);
        s.im_blue = true;
        // 131 * 0.55 = 72.05 -> 72
        assert_eq!(s.calc_cost(&it).final_cost, 72);

        let arc = mantras.iter().find(|m| m.name == "Arc Suit").unwrap();
        let arc_it = ItemState::from_mantra(arc);
        s.im_blue = false;
        // base 50 + (3*10 + 6*20)*0.9 = 185 * 0.75 = 138.75 -> 139
        assert_eq!(s.calc_cost(&arc_it).final_cost, 139);

        // Flame Wisp: base 70 + 3 Aeon (T1) + 3 Eternal (T2), no Gem -> 160 without Neuro, 151 with Neuro (-10%)
        let fw = mantras.iter().find(|m| m.name == "Flame Wisp").unwrap();
        let mut fw_it = ItemState::from_mantra(fw);
        fw_it.gem = "None".to_string();
        s.neuro = false;
        assert_eq!(s.calc_cost(&fw_it).final_cost, 160);
        s.neuro = true;
        assert_eq!(s.calc_cost(&fw_it).final_cost, 151);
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
        assert_eq!(s.max_ether(), 120 + 50 + 100 + 12);
        assert_eq!(s.max_tempo(), 120 + 10 + 20);
        let eq = s.equipment_summary.as_ref().unwrap();
        assert_eq!(eq.total_ether, 12);
        assert_eq!(eq.total_health, 3);
    }

    #[test]
    fn max_ether_includes_charisma_and_sanity_pips() {
        let mut s = BuildState::default();
        s.int_stat = 0;
        s.cha_stat = 35;
        s.erud = 3;
        s.equip_ether = 55;
        s.equip_sanity = 12;
        s.wlp_stat = 25;
        // 120 + 52.5 + 75 + 55 + 12 = 314.5 (matches deepwoken.co G7VNrFHX exactly!)
        assert!((s.max_ether_exact() - 314.5).abs() < 1e-6);
        assert_eq!(s.max_ether(), 315);
        assert_eq!(s.max_tempo(), 148);
        assert_eq!(s.tempo_gain_pct(), 15);
    }

    #[test]
    fn head_arms_legs_ether_and_stars_match_deepwoken_co() {
        let sample = r#"{
            "equipment": {
                "Head": { "name": "Necrotic Cowl", "qualityStars": 3, "pips": [{"rarity":"Rare","stat":"Ether"}] },
                "Rings": [
                    { "name": "Moon Ring", "qualityStars": 2, "pips": [{"rarity":"Rare","stat":"Ether"}, {"rarity":"Legendary","stat":"Ether"}] }
                ]
            }
        }"#;
        let v: serde_json::Value = serde_json::from_str(sample).unwrap();
        let sum = crate::equipment::summarize_build_equipment(&v);
        // Head Rare Ether (+10) + Ring Rare Ether (+8) + Ring Leg Ether (+10) = 28
        assert_eq!(sum.total_ether, 28);
        // Head qualityStars = +3 HP
        assert_eq!(sum.total_health, 3);
    }

    #[test]
    fn feint_cost_and_keen_recovery_match_wiki() {
        let mut s = BuildState::default();
        // Default: feinting burns 100% Ether (no refund)
        assert_eq!(s.feint_net_cost(80, 1, false), 80);
        assert_eq!(s.feint_net_cost(80, 2, true), 160);

        // With Keen Recovery, INT < 55: landed M1 refunds 100% -> 0 net cost
        s.keen_recovery = true;
        s.int_stat = 30;
        assert_eq!(s.feint_net_cost(80, 1, true), 0);
        assert_eq!(s.feint_net_cost(80, 1, false), 80);

        // With Keen Recovery, INT >= 55: landed M1 refunds 200% -> -cost net gain
        s.int_stat = 55;
        assert_eq!(s.feint_net_cost(80, 1, true), -80);
    }

    #[test]
    fn auto_tune_skips_wisps_when_ignored() {
        let mantras = load_mantras();
        let wisp = mantras.iter().find(|m| m.mtype == "Wisp").unwrap();
        let combat = mantras.iter().find(|m| m.mtype == "Combat").unwrap();
        let mut s = BuildState::default();
        assert!(s.ignore_wisp_ether);
        let wit = s.ensure_item(wisp);
        wit.selected = true;
        wit.gem = "Blessed".into();
        let cit = s.ensure_item(combat);
        cit.selected = true;
        cit.combo = true;
        s.auto_tune(&mantras).unwrap();
        assert_eq!(s.get_item(wisp).gem, "Blessed");
    }

    #[test]
    fn gale_lunge_and_migration_match_wiki() {
        let mantras = load_mantras();
        let gale = mantras.iter().find(|m| m.name == "Gale Lunge").unwrap();
        let shadow = mantras.iter().find(|m| m.name == "Shadow Eruption").unwrap();
        let whirl = mantras.iter().find(|m| m.name == "Champion's Whirlthrow").unwrap();
        let twister = mantras.iter().find(|m| m.name == "Twister Kicks").unwrap();
        assert_eq!(gale.base_ether, 65);
        assert_eq!(shadow.base_ether, 65);
        assert_eq!(whirl.base_ether, 85);
        assert_eq!(twister.base_ether, 60);

        // Simulate old preset saved with data_version = 0 and stale base_ether = 40
        let mut old = BuildState::default();
        old.data_version = 0;
        let mut it = ItemState::from_mantra(gale);
        it.selected = true;
        it.base_ether = 40;
        old.items.insert(gale.id.clone(), it);
        let changed = old.sync_base_ether_if_outdated(&mantras);
        assert_eq!(changed, 1);
        assert_eq!(old.get_item(gale).base_ether, 65);
        assert_eq!(old.data_version, CURRENT_DATA_VERSION);
        // Second call must not overwrite manual edits once migrated
        old.items.get_mut(&gale.id).unwrap().base_ether = 70;
        assert_eq!(old.sync_base_ether_if_outdated(&mantras), 0);
        assert_eq!(old.get_item(gale).base_ether, 70);
    }

    #[test]
    fn auto_tune_preserves_warped_blue_while_swimming() {
        let mantras = load_mantras();
        let m = mantras.iter().find(|m| m.name == "Gale Lunge").unwrap();
        let mut s = BuildState::default();
        s.manual_ether = true;
        s.manual_max_ether = 150;
        s.swimming = true;
        let it = s.ensure_item(m);
        it.selected = true;
        it.combo = true;
        it.gem = "Warped Blue".into();
        let _ = s.auto_tune(&mantras).unwrap();
        assert_eq!(s.get_item(m).gem, "Warped Blue");
    }

    #[test]
    fn auto_tune_reports_unreached_target() {
        let mantras = load_mantras();
        let m = mantras.iter().find(|m| m.name == "Skyshatter Kick").unwrap();
        let mut s = BuildState::default();
        s.manual_ether = true;
        s.manual_max_ether = 80; // combo_budget = 50, even Blue Skyshatter = 90 > 50
        let it = s.ensure_item(m);
        it.selected = true;
        it.combo = true;
        it.mods.clear();
        let report = s.auto_tune(&mantras).unwrap();
        assert!(!report.reached_target);
        assert!(report.combo_cost > report.combo_budget);
    }

    #[test]
    fn auto_tune_prefers_keeping_high_value_bloodless() {
        let mantras = load_mantras();
        let burn = mantras.iter().find(|m| m.name == "Burning Servants").unwrap(); // 30E, 15HP -> 1.88 HP/E
        let sky = mantras.iter().find(|m| m.name == "Skyshatter Kick").unwrap(); // 120E, 15HP -> 0.50 HP/E
        let mut s = BuildState::default();
        s.manual_ether = true;
        s.manual_max_ether = 180; // budget = 140 (reserve 40); 30+120=150 > 140 forces tuning Skyshatter first
        let bit = s.ensure_item(burn);
        bit.selected = true;
        bit.combo = true;
        bit.gem = "Bloodless".into();
        bit.mods.clear();
        let sit = s.ensure_item(sky);
        sit.selected = true;
        sit.combo = true;
        sit.gem = "Bloodless".into();
        sit.mods.clear();
        let report = s.auto_tune(&mantras).unwrap();
        assert_eq!(s.get_item(burn).gem, "Bloodless");
        assert_eq!(s.get_item(sky).gem, "Blue");
        assert_eq!(report.protected_bloodless, 1);
    }

    #[test]
    fn bloodless_heal_math_matches_wiki() {
        let mut s = BuildState::default();
        assert!((s.bloodless_heal_from_scaled(62.5) - 15.0).abs() < 1e-6);
        assert!((s.bloodless_heal_from_scaled(100.0) - 15.0).abs() < 1e-6);
        s.bloodless_brain = true;
        assert!((s.bloodless_heal_from_scaled(83.34) - 20.0).abs() < 0.05);
        s.bloodless_brain = false;
        s.bloodless_nlk = true;
        assert!((s.bloodless_heal_from_scaled(186.6) - 30.0).abs() < 0.05);
        s.bloodless_brain = true;
        assert!((s.bloodless_heal_from_scaled(218.0) - 35.0).abs() < 0.05);
    }

    #[test]
    fn presets_corrupt_backup_does_not_silently_wipe() {
        let dir = env::temp_dir().join(format!(
            "deb_preset_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("presets.json");
        fs::write(&p, "{ broken json ").unwrap();
        let (list, warn) = load_presets_from_path(&p);
        assert!(list.is_empty());
        assert!(warn.is_some());
        let has_bak = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().starts_with("presets.corrupt."));
        assert!(has_bak);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clamp_modifiers_to_cap_handles_overload_off() {
        let mantras = load_mantras();
        let m = mantras.iter().find(|m| m.name == "Gale Lunge").unwrap();
        let mut s = BuildState::default();
        s.overload = true;
        let it = s.ensure_item(m);
        it.selected = true;
        it.mods.insert("Stratus Stone".into(), 4);
        s.overload = false;
        assert_eq!(s.over_cap_modifiers(&mantras).len(), 1);
        assert_eq!(s.clamp_modifiers_to_cap(), 1);
        assert_eq!(s.get_item(m).mods.get("Stratus Stone").copied(), Some(3));
        assert!(s.over_cap_modifiers(&mantras).is_empty());
    }

    #[test]
    fn import_builder_json_matches_static_flash_clones() {
        let mantras = load_mantras();
        let mut s = BuildState::default();
        let sample = r#"{
            "stats": { "buildName": "Alias Test", "traits": { "Erudition": 0 }, "meta": {} },
            "attributes": { "base": { "Intelligence": 0, "Charisma": 0, "Willpower": 0 } },
            "talents": [],
            "mantras": ["Static Flash Clones", "Lightning Clones"]
        }"#;
        let (_, matched, total) = s.import_builder_json(sample, &mantras).unwrap();
        assert_eq!(total, 2);
        assert_eq!(matched, 2);
    }

    #[test]
    fn defensive_breakdown_matches_prophets_cloak_and_wiki() {
        let mut s = BuildState::default();
        s.power = 20;
        s.ftd_stat = 50;
        s.vitality = 6;
        s.outfit_name = "Prophet's Cloak".into();
        s.has_exoskeleton = true;
        s.imported_talents = vec!["Exoskeleton".into(), "To The Finish".into(), "Unwavering Resolve".into()];
        let mut eq = crate::equipment::EquipmentSummary::default();
        eq.total_health = 116;
        eq.total_phys = 28.0;
        eq.totals.insert(
            "Posture".into(),
            crate::equipment::StatEntry { stat: "Posture".into(), value: 4.5, percentage: false },
        );
        s.equipment_summary = Some(eq);

        let d = s.defensive_breakdown();
        // HP: 220 + 80 + 25 + 60 + 116 + 5 (Exoskeleton non-VOI is +0 HP, To The Finish +5) = 506
        assert_eq!(d.total_hp, 506);
        assert_eq!(d.talent_hp_total, 5.0);
        // Posture: 20 + 4.5 + 2 (Unwavering Resolve) = 26.5
        assert!((d.total_posture - 26.5).abs() < 1e-6);
        // vs Physical: 1 - 0.75 * 0.72 * 0.90 = 51.4%
        assert!((d.phys_dr_pct - 51.4).abs() < 0.05);
        // vs Attunement: Prophet's Cloak (25% base, +20% flame, +20% ice) -> 29.2857% -> 29.3%
        assert!((d.elem_dr_pct - 29.2857).abs() < 0.05);
        // Per-element EHP average: (5 * 506/0.75 + 2 * 506/0.60) / 7 = 722.86 -> 723 EHP
        assert_eq!(d.elem_ehp, 723);
    }

    #[test]
    fn padded_steel_and_per_element_stacking_match_deepwoken_co() {
        // Matches noriyuuta.'s EFsIXK6y (Snowdrifter kicker):
        // HP 518, Icebringer's Vestments (25% phys, 30% elem, +25% ice), Eq 24% phys, Exo 10%, Padded+Steel
        let mut s = BuildState::default();
        s.power = 20;
        s.ftd_stat = 50;
        s.vitality = 4;
        s.outfit_name = "Icebringer's Vestments".into();
        s.has_exoskeleton = true;
        s.imported_talents = vec![
            "Exoskeleton".into(),
            "Padded Armor".into(),
            "Steel Scales".into(),
            "To The Finish".into(),
            "Bloodiron Spirit".into(),
            "Master Frostdrawer".into(),
            "Galebreathe Unbounded".into(),
            "Master Galebreather".into(),
        ];
        let mut eq = crate::equipment::EquipmentSummary::default();
        eq.total_health = 123;
        eq.total_phys = 24.0;
        s.equipment_summary = Some(eq);

        let d = s.defensive_breakdown();
        assert_eq!(d.total_hp, 518);
        assert!(d.has_padded_armor);
        assert!(d.has_steel_scales);
        // vs Phys: 1 - 0.75 * 0.76 * 0.90 * 0.97 = 50.239% -> 50.2%, EHP 1041
        assert!((d.phys_dr_pct - 50.239).abs() < 0.05);
        assert_eq!(d.phys_ehp, 1041);
        // vs Elem: 32.5%, per-element EHP average = (6 * 518/0.70 + 518/0.525) / 7 = 775.24 -> 775
        assert!((d.elem_dr_pct - 32.5).abs() < 0.05);
        assert_eq!(d.elem_ehp, 775);

        // Verify multiplicative stacking of two separate Wind Armor pieces (+10% each -> 0.81, not 0.80)
        let mut s2 = BuildState::default();
        s2.power = 20;
        let mut eq2 = crate::equipment::EquipmentSummary::default();
        let wind_item = |slot: &str| crate::equipment::EquippedItemSummary {
            slot: slot.into(),
            name: "Wind Gear".into(),
            rarity: "Rare".into(),
            stars: 0,
            enchant: String::new(),
            set_name: String::new(),
            innate_talents: Vec::new(),
            pips_summary: Vec::new(),
            stats: vec![crate::equipment::StatEntry {
                stat: "Wind Armor".into(),
                value: 10.0,
                percentage: true,
            }],
            innate_stats: Vec::new(),
            rolled_pips: Vec::new(),
            star_hp_bonus: 0,
            drowned_bonus: false,
        };
        eq2.items.push(wind_item("Ring 1"));
        eq2.items.push(wind_item("Ring 2"));
        eq2.totals.insert(
            "Wind Armor".into(),
            crate::equipment::StatEntry { stat: "Wind Armor".into(), value: 20.0, percentage: true },
        );
        s2.equipment_summary = Some(eq2);
        let d2 = s2.defensive_breakdown();
        // (6 * 1.0 + 1 * 0.81) / 7 = 0.972857 -> 2.7143% (additive would have been 2.8571%)
        assert!((d2.elem_dr_pct - (1.0 - (6.0 + 0.81) / 7.0) * 100.0).abs() < 0.01);
    }

    #[test]
    fn songchant_stat_cryonis_and_outfit_regen_work() {
        let mantras = load_mantras();
        // Outfit regen comes straight from data/outfits.json (no hardcoding!)
        let err = serde_json::from_str::<Vec<OutfitDbEntry>>(OUTFITS_RAW).err();
        assert!(err.is_none(), "data/outfits.json parse failed: {:?}", err);
        assert!(outfits_db().len() >= 100);
        assert_eq!(outfit_regen_by_name("Authority Commander"), 20);
        assert_eq!(outfit_regen_by_name("Legion Centurion"), 20);
        assert_eq!(outfit_regen_by_name("Pathfinder Arch-Sorcerer"), 50);
        assert_eq!(outfit_regen_by_name("Prophet's Cloak"), 50);
        assert_eq!(outfit_regen_by_name("Icebringer's Vestments"), 75);
        assert_eq!(outfit_regen_by_name("Heretic's Memento"), 100);

        // New mantras exist with Wiki ether costs
        assert_eq!(mantras.iter().find(|m| m.name == "Bone Wisp").unwrap().base_ether, 100);
        assert_eq!(mantras.iter().find(|m| m.name == "Ice Chains").unwrap().base_ether, 70);
        assert_eq!(mantras.iter().find(|m| m.name == "Shadow Meteors").unwrap().base_ether, 70);
        assert_eq!(mantras.iter().find(|m| m.name == "Slice n' Dice").unwrap().base_ether, 60);

        // Cryonis reduces Frostdraw mantra cost by 40% when standing on ice
        let ice = mantras.iter().find(|m| m.name == "Ice Carve").unwrap();
        let gale = mantras.iter().find(|m| m.name == "Gale Lunge").unwrap();
        let mut s = BuildState::default();
        let it_ice = ItemState::from_mantra(ice);
        let it_gale = ItemState::from_mantra(gale);
        let normal_ice = s.mantra_cost(ice, &it_ice).final_cost;
        let normal_gale = s.mantra_cost(gale, &it_gale).final_cost;
        s.cryonis_on_ice = true;
        assert_eq!(
            s.mantra_cost(ice, &it_ice).final_cost,
            (normal_ice as f64 * 0.60).round() as i32
        );
        // Non-Frostdraw unchanged
        assert_eq!(s.mantra_cost(gale, &it_gale).final_cost, normal_gale);

        // Bloodless scales up with Songchant and bloodless_stat
        let fire = mantras.iter().find(|m| m.name == "Burning Servants").unwrap();
        let it_f = ItemState::from_mantra(fire);
        s.bloodless_stat = 40;
        s.songchant = 0;
        let low = s.bloodless_estimate(fire, &it_f).unwrap().heal_hp;
        s.bloodless_stat = 100;
        s.songchant = 6;
        let high = s.bloodless_estimate(fire, &it_f).unwrap().heal_hp;
        assert!(high >= low);

        // Aliases: Warden Blades -> Warden's Blades, Shadow Meteor -> Shadow Meteors
        let mut si = BuildState::default();
        let sample = r#"{
            "stats": { "buildName": "Alias2", "traits": { "Songchant": 6, "Erudition": 2 }, "meta": { "Outfit": "Authority Commander" } },
            "attributes": { "base": {}, "attunement": { "Frostdraw": 90 } },
            "talents": ["Cryonis", "Ether Overdrive"],
            "mantras": ["Warden Blades", "Shadow Meteor", "Bone Wisp"]
        }"#;
        let (_, matched, total) = si.import_builder_json(sample, &mantras).unwrap();
        assert_eq!((matched, total), (3, 3));
        assert_eq!(si.outfit_regen, 20);
        assert_eq!(si.songchant, 6);
        assert_eq!(si.bloodless_stat, 90);
        assert!(si.cryonis && si.ether_overdrive);
    }

    #[test]
    fn spark_effects_db_and_mod_delta_work() {
        let db = spark_effects_db();
        assert_eq!(db.regular_modifiers.len(), 11);
        assert!(db.effects.len() >= 70);

        let mut mods = BTreeMap::new();
        mods.insert("Cloud Stone".to_string(), 2);
        mods.insert("Vibrant Gem".to_string(), 1);
        let d_std = compute_mod_stat_delta(&mods, false);
        assert_eq!((d_std.size, d_std.speed, d_std.intensity, d_std.ether_add), (4, -2, 2, 40));
        let d_neuro = compute_mod_stat_delta(&mods, true);
        assert_eq!(d_neuro.ether_add, 36);
        assert!(format_mod_delta_summary(&d_std).contains("Size +4"));
        assert!(format_mod_delta_summary(&d_std).contains("Speed -2"));
        assert!(format_mod_delta_summary(&d_std).contains("Ether +40"));

        let sg = spark_effect_match("Shadow Gun", "Blast").expect("Shadow Gun Blast");
        assert!((sg.ether_mult - 3.0).abs() < 1e-6);
        assert!(sg.original_gif_url.as_deref().unwrap_or("").contains("format=original"));
        assert!(sg.modified_gif_url.as_deref().unwrap_or("").contains("format=original"));

        // Order-insensitive paired spark match
        assert!(spark_effect_match("Shade Devour", "Multiplying + Blast").is_some());
        assert_eq!(check_spark_compatibility("Shadow Gun", "Blast"), Some(true));
        assert_eq!(check_spark_compatibility("Fire Gun", "Tornado"), Some(false));
        assert_eq!(check_spark_compatibility("Fire Gun", "None"), None);
    }
}
