use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

const EQUIPMENT_DB_RAW: &str = include_str!("../data/equipment.json");

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DbInnateStat {
    stat: String,
    value: f32,
    #[serde(default)]
    percentage: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DbEquipment {
    name: String,
    #[allow(dead_code)]
    #[serde(rename = "type", default)]
    slot_type: String,
    #[serde(default)]
    rarity: String,
    #[serde(default)]
    set: String,
    #[serde(default)]
    innate_stats: Vec<DbInnateStat>,
    #[serde(default)]
    innate_talents: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatEntry {
    pub stat: String,
    pub value: f32,
    pub percentage: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RolledPip {
    pub rarity: String,
    pub stat: String,
    pub value: f32,
    pub percentage: bool,
    #[serde(default)]
    pub is_bundled_sanity: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EquippedItemSummary {
    pub slot: String,
    pub name: String,
    pub rarity: String,
    pub stars: u32,
    pub enchant: String,
    pub set_name: String,
    pub innate_talents: Vec<String>,
    pub pips_summary: Vec<String>,
    pub stats: Vec<StatEntry>,
    #[serde(default)]
    pub innate_stats: Vec<StatEntry>,
    #[serde(default)]
    pub rolled_pips: Vec<RolledPip>,
    #[serde(default)]
    pub star_hp_bonus: i32,
    #[serde(default)]
    pub drowned_bonus: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EquipmentSummary {
    pub items: Vec<EquippedItemSummary>,
    pub totals: BTreeMap<String, StatEntry>,
    pub sets: Vec<(String, usize)>,
    pub innate_talents: Vec<String>,
    pub weapon_label: String,
    pub outfit_label: String,
    pub has_bluestone_boots: bool,
    pub total_ether: i32,
    pub total_health: i32,
    pub total_posture: i32,
    pub total_sanity: i32,
    pub total_phys: f32,
    pub total_elem: f32,
}

fn load_db() -> &'static [DbEquipment] {
    static DB: OnceLock<Vec<DbEquipment>> = OnceLock::new();
    DB.get_or_init(|| serde_json::from_str(EQUIPMENT_DB_RAW).unwrap_or_default())
}

fn normalize_set_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("emnity") {
        "Enmity".to_string()
    } else {
        trimmed.to_string()
    }
}

fn normalize_stat_name(raw: &str) -> (String, bool) {
    let s = raw.trim();
    match s.to_ascii_lowercase().as_str() {
        "health" | "hp" => ("Health".into(), false),
        "ether" | "eth" => ("Ether".into(), false),
        "posture" | "pos" => ("Posture".into(), false),
        "sanity" | "san" => ("Sanity".into(), false),
        "carry load" => ("Carry Load".into(), false),
        "physical armor" => ("Physical Armor".into(), true),
        "elemental armor" => ("Elemental Armor".into(), true),
        "monster armor" => ("Monster Armor".into(), true),
        "damage vs. monsters" | "damage vs monsters" | "dvm" => ("Damage vs. Monsters".into(), true),
        "stealth" => ("Stealth".into(), true),
        "ice armor" => ("Ice Armor".into(), true),
        "fire armor" => ("Fire Armor".into(), true),
        "lightning armor" => ("Lightning Armor".into(), true),
        "wind armor" => ("Wind Armor".into(), true),
        "shadow armor" => ("Shadow Armor".into(), true),
        "ironsing armor" => ("Ironsing Armor".into(), true),
        "blood armor" => ("Blood Armor".into(), true),
        "anchor" => ("Anchor".into(), false),
        _ => (s.to_string(), s.to_ascii_lowercase().contains("armor")),
    }
}

pub fn pip_value(slot: &str, rarity: &str, stat: &str) -> (f32, bool) {
    let (norm_stat, default_pct) = normalize_stat_name(stat);
    let r = rarity.trim().to_ascii_lowercase();
    let sl = slot.trim().to_ascii_lowercase();

    let is_head = sl == "head";
    let is_arms = sl == "arms";
    let is_legs = sl == "legs";
    let is_torso = sl == "torso";
    let is_face = sl == "face";
    let is_earrings = sl == "earrings";
    let is_ring = sl.starts_with("ring");

    let val: f32 = match norm_stat.as_str() {
        "Health" => {
            if is_ring {
                match r.as_str() { "legendary" => 4.0, "rare" => 3.0, "uncommon" => 2.0, _ => 0.0 }
            } else if is_arms {
                match r.as_str() { "legendary" => 5.0, "rare" => 4.0, "uncommon" => 4.0, "common" => 3.0, _ => 0.0 }
            } else if is_head || is_legs {
                match r.as_str() { "legendary" => 5.0, "rare" => 4.0, "uncommon" => 4.0, _ => 0.0 }
            } else if is_torso {
                match r.as_str() { "legendary" => 5.0, "rare" => 4.0, "uncommon" => 3.0, _ => 0.0 }
            } else {
                0.0
            }
        }
        "Ether" => {
            if is_ring {
                match r.as_str() { "legendary" => 10.0, "rare" => 8.0, "uncommon" => 6.0, "common" => 4.0, _ => 0.0 }
            } else if is_head || is_arms || is_legs || is_torso {
                match r.as_str() { "legendary" => 12.0, "rare" => 10.0, "uncommon" => 8.0, _ => 0.0 }
            } else if is_face {
                match r.as_str() { "rare" => 8.0, "uncommon" => 6.0, "common" => 4.0, _ => 0.0 }
            } else if is_earrings {
                match r.as_str() { "rare" => 8.0, "common" => 4.0, _ => 0.0 }
            } else {
                0.0
            }
        }
        "Sanity" => {
            if is_ring {
                match r.as_str() { "legendary" => 8.0, "rare" => 6.0, "uncommon" => 4.0, _ => 0.0 }
            } else if is_face {
                match r.as_str() { "rare" => 6.0, "uncommon" => 4.0, _ => 0.0 }
            } else if is_earrings {
                match r.as_str() { "rare" => 6.0, _ => 0.0 }
            } else {
                match r.as_str() { "legendary" => 8.0, "rare" => 6.0, "uncommon" => 4.0, "common" => 2.0, _ => 0.0 }
            }
        }
        "Posture" => {
            if is_ring {
                match r.as_str() { "legendary" => 2.0, "rare" => 1.0, _ => 0.0 }
            } else {
                0.0
            }
        }
        "Physical Armor" => {
            if is_head || is_arms {
                match r.as_str() { "legendary" => 4.0, "rare" => 2.0, _ => 0.0 }
            } else {
                0.0
            }
        }
        "Elemental Armor" => {
            if is_head || is_arms {
                match r.as_str() { "legendary" => 4.0, "rare" => 3.0, _ => 0.0 }
            } else {
                0.0
            }
        }
        "Anchor" => 1.0,
        _ => 0.0,
    };

    (val, default_pct)
}

fn add_stat(map: &mut BTreeMap<String, StatEntry>, raw_stat: &str, value: f32, percentage: bool) {
    let (name, norm_pct) = normalize_stat_name(raw_stat);
    if value == 0.0 || name == "Anchor" {
        return;
    }
    let entry = map.entry(name.clone()).or_insert(StatEntry {
        stat: name,
        value: 0.0,
        percentage: percentage || norm_pct,
    });
    entry.value += value;
}

pub fn summarize_build_equipment(obj: &Value) -> EquipmentSummary {
    let db = load_db();
    let mut summary = EquipmentSummary::default();
    let mut set_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut talent_set: BTreeSet<String> = BTreeSet::new();

    // Weapon & Outfit metadata
    if let Some(wpn) = obj.get("weapons").and_then(|v| v.as_str()) {
        if !wpn.trim().is_empty() && wpn != "None" {
            let stars = obj.pointer("/weaponStars/count").and_then(|v| v.as_u64()).unwrap_or(0);
            let wmod = obj.pointer("/weaponStars/mod").and_then(|v| v.as_str()).unwrap_or("");
            let ench = obj.get("enchant").and_then(|v| v.as_str()).unwrap_or("");
            let mut label = wpn.to_string();
            if stars > 0 {
                label.push_str(&format!(" ({} sao{})", stars, if wmod.is_empty() { String::new() } else { format!(" {}", wmod) }));
            }
            if !ench.is_empty() && ench != "None" {
                label.push_str(&format!(" [{}]", ench));
            }
            summary.weapon_label = label;
        }
    }
    if let Some(outfit) = obj.pointer("/stats/meta/Outfit").and_then(|v| v.as_str()) {
        if !outfit.trim().is_empty() && outfit != "None" {
            summary.outfit_label = outfit.to_string();
        }
    }

    let mut process_piece = |slot: &str, g: &Value| {
        if !g.is_object() {
            return;
        }
        let name = g.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
        if name.is_empty() || name == "None" {
            return;
        }
        if name.to_ascii_lowercase().contains("bluestone boots") {
            summary.has_bluestone_boots = true;
        }

        let stars = g.get("qualityStars").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let enchant = g.get("enchant").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();

        let db_match = db.iter().find(|d| d.name.eq_ignore_ascii_case(name));
        let mut item_stats: BTreeMap<String, StatEntry> = BTreeMap::new();
        let mut item_innate_stats: BTreeMap<String, StatEntry> = BTreeMap::new();
        let mut item_talents: Vec<String> = Vec::new();
        let mut rolled_pips: Vec<RolledPip> = Vec::new();
        let mut rarity = String::new();
        let mut set_name = String::new();
        let mut star_hp_bonus = 0i32;
        let mut drowned_bonus = false;

        if let Some(dm) = db_match {
            rarity = dm.rarity.clone();
            if !dm.set.is_empty() {
                set_name = normalize_set_name(&dm.set);
                *set_counts.entry(set_name.clone()).or_insert(0) += 1;
            }
            for st in &dm.innate_stats {
                add_stat(&mut item_innate_stats, &st.stat, st.value, st.percentage);
                add_stat(&mut item_stats, &st.stat, st.value, st.percentage);
                add_stat(&mut summary.totals, &st.stat, st.value, st.percentage);
            }
            for t in &dm.innate_talents {
                if !t.is_empty() {
                    item_talents.push(t.clone());
                    talent_set.insert(t.clone());
                }
            }
        }

        // Quality stars bonus on Head / Arms / Legs (+1 HP per star, matching deepwoken.co)
        if matches!(slot.to_ascii_lowercase().as_str(), "head" | "arms" | "legs") && stars > 0 {
            star_hp_bonus = stars as i32;
            add_stat(&mut item_stats, "Health", stars as f32, false);
            add_stat(&mut summary.totals, "Health", stars as f32, false);
        }

        // Drowned enchant bonus
        if enchant.to_ascii_lowercase().contains("drowned") {
            drowned_bonus = true;
            add_stat(&mut item_stats, "Health", 10.0, false);
            add_stat(&mut summary.totals, "Health", 10.0, false);
            add_stat(&mut item_stats, "Ether", 10.0, false);
            add_stat(&mut summary.totals, "Ether", 10.0, false);
            add_stat(&mut item_stats, "Damage vs. Monsters", 5.0, true);
            add_stat(&mut summary.totals, "Damage vs. Monsters", 5.0, true);
            add_stat(&mut item_stats, "Monster Armor", 5.0, true);
            add_stat(&mut summary.totals, "Monster Armor", 5.0, true);
        }

        // Rolled pips
        let mut pips_summary: Vec<String> = Vec::new();
        if let Some(pips) = g.get("pips").and_then(|v| v.as_array()) {
            let mut pip_groups: BTreeMap<String, (u32, f32, bool)> = BTreeMap::new();
            for p in pips {
                let pr = p.get("rarity").and_then(|v| v.as_str()).unwrap_or("Rare");
                let ps = p.get("stat").and_then(|v| v.as_str()).unwrap_or("");
                if ps.is_empty() {
                    continue;
                }
                let (val, is_pct) = pip_value(slot, pr, ps);
                let (norm_name, _) = normalize_stat_name(ps);
                rolled_pips.push(RolledPip {
                    rarity: pr.to_string(),
                    stat: norm_name.clone(),
                    value: val,
                    percentage: is_pct,
                    is_bundled_sanity: norm_name == "Sanity",
                });
                if norm_name == "Anchor" {
                    add_stat(&mut item_stats, "Health", 3.0, false);
                    add_stat(&mut summary.totals, "Health", 3.0, false);
                    add_stat(&mut item_stats, "Posture", 0.5, false);
                    add_stat(&mut summary.totals, "Posture", 0.5, false);
                    add_stat(&mut item_stats, "Knockback Resist", 10.0, true);
                    add_stat(&mut summary.totals, "Knockback Resist", 10.0, true);
                } else {
                    add_stat(&mut item_stats, &norm_name, val, is_pct);
                    add_stat(&mut summary.totals, &norm_name, val, is_pct);
                }

                let g_key = format!("{} {}", pr, norm_name);
                let entry = pip_groups.entry(g_key).or_insert((0, 0.0, is_pct));
                entry.0 += 1;
                entry.1 += val;
            }
            for (k, (cnt, val, is_pct)) in pip_groups {
                if k.ends_with("Anchor") {
                    pips_summary.push(format!("{}x {} (+3 HP, +0.5 Pos, +10% KB Res)", cnt, k));
                } else {
                    pips_summary.push(format!(
                        "{}x {} (+{}{})",
                        cnt,
                        k,
                        val.round() as i32,
                        if is_pct { "%" } else { "" }
                    ));
                }
            }
        }

        summary.items.push(EquippedItemSummary {
            slot: slot.to_string(),
            name: name.to_string(),
            rarity,
            stars,
            enchant,
            set_name,
            innate_talents: item_talents,
            pips_summary,
            stats: item_stats.into_values().collect(),
            innate_stats: item_innate_stats.into_values().collect(),
            rolled_pips,
            star_hp_bonus,
            drowned_bonus,
        });
    };

    if let Some(eq) = obj.get("equipment").and_then(|v| v.as_object()) {
        for slot in ["Head", "Arms", "Legs", "Torso", "Face", "Earrings"] {
            if let Some(g) = eq.get(slot) {
                process_piece(slot, g);
            }
        }
        if let Some(rings) = eq.get("Rings").and_then(|v| v.as_array()) {
            for (i, r) in rings.iter().enumerate() {
                process_piece(&format!("Ring {}", i + 1), r);
            }
        }
    }

    let mut sets: Vec<(String, usize)> = set_counts.into_iter().collect();
    sets.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    summary.sets = sets;
    summary.innate_talents = talent_set.into_iter().collect();

    let get_val = |k: &str| summary.totals.get(k).map(|s| s.value).unwrap_or(0.0);
    summary.total_ether = get_val("Ether").round() as i32;
    summary.total_health = get_val("Health").round() as i32;
    summary.total_posture = get_val("Posture").round() as i32;
    summary.total_sanity = get_val("Sanity").round() as i32;
    summary.total_phys = get_val("Physical Armor");
    summary.total_elem = get_val("Elemental Armor");

    summary
}

pub fn format_stat_short(s: &StatEntry) -> String {
    let short = match s.stat.as_str() {
        "Health" => "HP",
        "Ether" => "Ether",
        "Posture" => "Posture",
        "Sanity" => "Sanity",
        "Physical Armor" => "Phys",
        "Elemental Armor" => "Elem",
        "Monster Armor" => "Mob Armor",
        "Damage vs. Monsters" => "DvM",
        "Shadow Armor" => "Shadow",
        "Fire Armor" => "Fire",
        "Ice Armor" => "Ice",
        "Lightning Armor" => "Bolt",
        "Wind Armor" => "Wind",
        "Ironsing Armor" => "Iron",
        "Stealth" => "Stealth",
        "Knockback Resist" => "KB Res",
        other => other,
    };
    format!(
        "{} +{}{}",
        short,
        if (s.value - s.value.round()).abs() < 0.01 {
            format!("{}", s.value.round() as i32)
        } else {
            format!("{:.1}", s.value)
        },
        if s.percentage { "%" } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equipment_db_loads() {
        let db = load_db();
        assert!(db.len() >= 400);
        assert!(db.iter().any(|x| x.name == "Regenerative Earrings"));
    }

    #[test]
    fn u8p_like_equipment_totals_match_deepwoken_co() {
        let sample = r#"{
            "weapons": "Pale Briar",
            "weaponStars": { "count": 3, "mod": "DMG%" },
            "stats": { "meta": { "Outfit": "Ignition Deepdelver" } },
            "equipment": {
                "Head": { "name": "Necrotic Cowl", "qualityStars": 3, "pips": [
                    {"rarity":"Rare","stat":"Health"}, {"rarity":"Rare","stat":"Health"},
                    {"rarity":"Rare","stat":"Health"}, {"rarity":"Rare","stat":"Health"},
                    {"rarity":"Legendary","stat":"Physical Armor"}
                ]},
                "Arms": { "name": "Bastions of Enmity", "qualityStars": 3, "pips": [
                    {"rarity":"Legendary","stat":"Health"}, {"rarity":"Legendary","stat":"Health"},
                    {"rarity":"Legendary","stat":"Health"}, {"rarity":"Rare","stat":"Health"},
                    {"rarity":"Rare","stat":"Health"}, {"rarity":"Legendary","stat":"Physical Armor"}
                ]},
                "Legs": { "name": "Wartreads of Enmity", "qualityStars": 3, "pips": [
                    {"rarity":"Legendary","stat":"Health"}, {"rarity":"Legendary","stat":"Health"},
                    {"rarity":"Rare","stat":"Health"}, {"rarity":"Rare","stat":"Health"},
                    {"rarity":"Legendary","stat":"Ether"}
                ]},
                "Torso": { "name": "Regenerative Pendant", "qualityStars": 2, "pips": [
                    {"rarity":"Legendary","stat":"Health"}, {"rarity":"Rare","stat":"Health"},
                    {"rarity":"Rare","stat":"Ether"}
                ]},
                "Face": { "name": "Thrall of Enmity", "qualityStars": 2, "pips": [
                    {"rarity":"Rare","stat":"Ether"}, {"rarity":"Rare","stat":"Ether"},
                    {"rarity":"Rare","stat":"Sanity"}
                ]},
                "Earrings": { "name": "Regenerative Earrings", "qualityStars": 2, "pips": [
                    {"rarity":"Rare","stat":"Ether"}, {"rarity":"Rare","stat":"Ether"},
                    {"rarity":"Rare","stat":"Sanity"}
                ]},
                "Rings": [
                    { "name": "Isshin's Ring", "qualityStars": 2, "pips": [{"rarity":"Rare","stat":"Health"},{"rarity":"Rare","stat":"Health"}] },
                    { "name": "Akira's Ring", "qualityStars": 2, "pips": [{"rarity":"Legendary","stat":"Health"},{"rarity":"Rare","stat":"Health"},{"rarity":"Rare","stat":"Posture"}] },
                    { "name": "Moon Ring", "qualityStars": 2, "pips": [{"rarity":"Rare","stat":"Health"},{"rarity":"Rare","stat":"Health"},{"rarity":"Rare","stat":"Health"},{"rarity":"Rare","stat":"Posture"}] },
                    { "name": "Konga's Clutch Ring", "qualityStars": 2, "pips": [{"rarity":"Rare","stat":"Health"},{"rarity":"Rare","stat":"Health"}] }
                ]
            }
        }"#;
        let v: Value = serde_json::from_str(sample).unwrap();
        let sum = summarize_build_equipment(&v);
        assert_eq!(sum.total_ether, 59);
        // Pips: Head 16 + Arms (10+15+8) + Legs (5+10+8) + Torso (5+4) + Rings (4+24) = 109
        // + Quality stars on Head(3) + Arms(3) + Legs(3) = +9 => 118
        assert_eq!(sum.total_health, 118);
        assert_eq!(sum.total_posture, 5);
        assert_eq!(sum.total_sanity, 12);
        assert_eq!(sum.total_phys, 8.0);
        assert_eq!(sum.total_elem, 3.0);
        assert_eq!(sum.items.len(), 10);
        assert!(sum.sets.contains(&("Enmity".to_string(), 3)));
        assert!(sum.sets.contains(&("Regenerative".to_string(), 2)));
        assert!(sum.innate_talents.contains(&"Blood Convergence".to_string()));
    }
}
