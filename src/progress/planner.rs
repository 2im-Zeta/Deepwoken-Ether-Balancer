use super::{ProgressState, ProgressTalentSort, CANONICAL_STATS};
use crate::shrine::{
    canonical_stat_key, comparator::fuzzy_match_talent, is_non_power_talent_entry,
    normalize_talent_key, TalentDef,
};
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_FUZZY_THRESHOLD: f64 = 0.78;
const BASE_ACES: i32 = 12;

#[derive(Debug, Clone)]
pub struct PlanCardPick {
    pub name: String,
    pub norm_key: String,
    pub rarity: String,
    pub category: String,
    pub is_pre: bool,
    pub is_top: bool,
    pub odds_pct: Option<f32>,
    pub knowledge_cost: i32,
    pub req_summary: String,
    pub desc: String,
    pub taken: bool,
}

#[derive(Debug, Clone)]
pub struct PlanMantraRow {
    pub name: String,
    pub is_pre: bool,
    pub draw_power: Option<i32>,
}

#[derive(Debug, Clone)]
pub struct PowerStep {
    pub power: i32,
    pub is_shrine: bool,
    pub is_after_p20: bool,
    pub done: bool,
    pub is_next: bool,
    pub stat_deltas: Vec<(String, i32)>,
    pub total_stats: BTreeMap<String, i32>,
    pub points_total: i32,
    pub mantras: Vec<PlanMantraRow>,
    pub picks: Vec<PlanCardPick>,
    pub chance_picks: Vec<PlanCardPick>,
    pub deck_cards: Vec<(String, String)>,
    pub foretell: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ProgressTalentRow {
    pub name: String,
    pub norm_key: String,
    pub rarity: String,
    pub category: String,
    pub is_mantra: bool,
    pub is_pre: bool,
    pub unlock_min: i32,
    pub unlock_max: i32,
    pub hands: i32,
    pub odds_pct: f32,
    pub knowledge_cost: i32,
    pub no_draw: bool,
    pub req_summary: String,
    pub desc: String,
    pub taken: bool,
    pub from_scan: bool,
    pub from_manual: bool,
}

#[derive(Debug, Clone)]
pub struct ProgressPlan {
    pub pre_shrine_pct: f32,
    pub all_talents_pct: f32,
    pub taken_count: usize,
    pub total_card_talents: usize,
    pub aces: i32,
    pub current_power: i32,
    pub shrine_power: i32,
    pub has_pre_shrine: bool,
    pub steps: Vec<PowerStep>,
    pub missing_before_shrine: Vec<PlanCardPick>,
    pub before_shrine_talents: Vec<ProgressTalentRow>,
    pub before_shrine_knowledge: i32,
    pub after_shrine_talents: Vec<ProgressTalentRow>,
    pub after_shrine_knowledge: i32,
    pub have_talents: Vec<ProgressTalentRow>,
    pub after_p20_names: Vec<String>,
    pub after_p20_knowledge: i32,
    pub not_from_cards: Vec<String>,
}

fn normalize_stat_map(raw: &BTreeMap<String, i32>) -> BTreeMap<String, i32> {
    let mut out: BTreeMap<String, i32> = BTreeMap::new();
    for (k, &v) in raw {
        if v <= 0 {
            continue;
        }
        out.entry(canonical_stat_key(k))
            .and_modify(|cur| *cur = (*cur).max(v))
            .or_insert(v);
    }
    out
}

fn short_stat_label(ck: &str) -> String {
    CANONICAL_STATS
        .iter()
        .find(|(k, _)| *k == ck)
        .map(|(_, short)| (*short).to_string())
        .unwrap_or_else(|| ck.to_ascii_uppercase())
}

fn format_reqs(reqs: &BTreeMap<String, i32>) -> String {
    if reqs.is_empty() {
        return String::new();
    }
    reqs.iter()
        .map(|(k, &v)| format!("{} {}", v, short_stat_label(&canonical_stat_key(k))))
        .collect::<Vec<_>>()
        .join(", ")
}

fn knowledge_cost_for_rarity(rarity: &str) -> i32 {
    match rarity.trim().to_ascii_lowercase().as_str() {
        "rare" | "advanced" => 10,
        _ => 5,
    }
}

fn rarity_rank(rarity: &str) -> i32 {
    match rarity.trim().to_ascii_lowercase().as_str() {
        "advanced" => 0,
        "rare" => 1,
        "common" => 2,
        _ => 3,
    }
}

fn is_deck_eligible_rarity(rarity: &str) -> bool {
    matches!(
        rarity.trim().to_ascii_lowercase().as_str(),
        "common" | "rare" | "advanced"
    )
}

fn is_not_from_card(name: &str, category: &str, rarity: &str) -> bool {
    if is_non_power_talent_entry(name, category, rarity) {
        return true;
    }
    let rar = rarity.trim().to_ascii_lowercase();
    let cat = category.trim().to_ascii_lowercase();
    rar == "unbounded" || cat == "unbounded" || normalize_talent_key(name) == "unbounded"
}

fn reqs_satisfied(reqs: &BTreeMap<String, i32>, stats: &BTreeMap<String, i32>) -> bool {
    reqs.iter().all(|(rk, &rv)| {
        if rv <= 0 {
            return true;
        }
        stats.get(&canonical_stat_key(rk)).copied().unwrap_or(0) >= rv
    })
}

fn budget_at_power(power: i32) -> i32 {
    (45 + (power - 1).max(0) * 15).min(330)
}

fn compute_odds_pct(deck_size: usize, hands: i32, taken: bool) -> f32 {
    if taken {
        return 100.0;
    }
    if hands <= 0 {
        return 0.0;
    }
    if deck_size == 0 {
        return 100.0;
    }
    let p_hand = (3.0_f64 / deck_size as f64).min(1.0);
    let miss_prob = (1.0_f64 - p_hand).powi(hands);
    ((1.0_f64 - miss_prob) * 100.0).clamp(1.0, 99.0) as f32
}

fn is_pre_shrine_talent(
    def: Option<&TalentDef>,
    has_pre_shrine: bool,
    pre_norm: &BTreeMap<String, i32>,
    post_norm: &BTreeMap<String, i32>,
) -> bool {
    if !has_pre_shrine {
        return false;
    }
    let Some(d) = def else {
        return false;
    };
    let dropped = d.reqs.iter().any(|(rk, &rv)| {
        if rv <= 0 {
            return false;
        }
        let ck = canonical_stat_key(rk);
        let pre_v = pre_norm.get(&ck).copied().unwrap_or(0);
        let post_v = post_norm.get(&ck).copied().unwrap_or(0);
        pre_v >= rv && post_v < rv
    });
    if dropped {
        return true;
    }
    if d.is_pre_shrine_hint {
        let sat_pre = d.reqs.is_empty() || reqs_satisfied(&d.reqs, pre_norm);
        let sat_post = !d.reqs.is_empty() && reqs_satisfied(&d.reqs, post_norm);
        return sat_pre && !sat_post;
    }
    false
}

/// Distributes positive stat deltas from `start_stats` toward `target_stats` across `start_power..=end_power`,
/// prioritizing stats needed by talents in `priority_defs`.
fn distribute_stats(
    start_stats: &BTreeMap<String, i32>,
    target_stats: &BTreeMap<String, i32>,
    start_power: i32,
    end_power: i32,
    priority_defs: &[&TalentDef],
) -> Vec<(i32, Vec<(String, i32)>, BTreeMap<String, i32>)> {
    let mut out = Vec::new();
    if start_power > end_power {
        return out;
    }

    let mut priority_score: BTreeMap<String, i32> = BTreeMap::new();
    for d in priority_defs {
        let bonus = if rarity_rank(&d.rarity) <= 1 { 50 } else { 0 };
        for (rk, &rv) in &d.reqs {
            if rv > 0 {
                *priority_score.entry(canonical_stat_key(rk)).or_insert(0) += 100 + bonus;
            }
        }
    }

    let mut cur = start_stats.clone();
    let mut rem: BTreeMap<String, i32> = BTreeMap::new();
    for (k, &tv) in target_stats {
        let cv = cur.get(k).copied().unwrap_or(0);
        if tv > cv {
            rem.insert(k.clone(), tv - cv);
        }
    }

    for p in start_power..=end_power {
        let rem_total: i32 = rem.values().copied().sum();
        let rem_steps = (end_power - p + 1).max(1);
        let mut step_deltas_map: BTreeMap<String, i32> = BTreeMap::new();

        if p == end_power {
            for (k, &dv) in &rem {
                if dv > 0 {
                    *cur.entry(k.clone()).or_insert(0) += dv;
                    step_deltas_map.insert(k.clone(), dv);
                }
            }
            rem.clear();
        } else if rem_total > 0 {
            let cur_sum: i32 = cur.values().copied().sum();
            let base_cap = (budget_at_power(p) - cur_sum).max(0);
            let even_cap = (rem_total + rem_steps - 1) / rem_steps;
            let mut cap = base_cap.max(even_cap);

            while cap > 0 {
                let next_key = rem
                    .iter()
                    .filter(|(_, &dv)| dv > 0)
                    .max_by(|(ak, av), (bk, bv)| {
                        let ap = priority_score.get(*ak).copied().unwrap_or(0);
                        let bp = priority_score.get(*bk).copied().unwrap_or(0);
                        ap.cmp(&bp)
                            .then_with(|| target_stats.get(*ak).copied().unwrap_or(0).cmp(&target_stats.get(*bk).copied().unwrap_or(0)))
                            .then_with(|| av.cmp(bv))
                            .then_with(|| bk.cmp(ak))
                    })
                    .map(|(k, _)| k.clone());

                let Some(k) = next_key else {
                    break;
                };
                let left = rem.get(&k).copied().unwrap_or(0);
                let take = left.min(cap);
                if take <= 0 {
                    break;
                }
                *cur.entry(k.clone()).or_insert(0) += take;
                *step_deltas_map.entry(k.clone()).or_insert(0) += take;
                let new_left = left - take;
                if new_left <= 0 {
                    rem.remove(&k);
                } else {
                    rem.insert(k, new_left);
                }
                cap -= take;
            }
        }

        let mut deltas: Vec<(String, i32)> = step_deltas_map.into_iter().collect();
        deltas.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out.push((p, deltas, cur.clone()));
    }

    out
}

#[allow(clippy::too_many_arguments)]
pub fn build_progress_plan(
    target_talents: &[String],
    target_mantras: &[String],
    scanned_talents: &[String],
    manual_acquired: &BTreeSet<String>,
    db: &[TalentDef],
    has_pre_shrine: bool,
    pre_stats: &BTreeMap<String, i32>,
    post_stats: &BTreeMap<String, i32>,
    final_stats: &BTreeMap<String, i32>,
    shrine_power: i32,
    prog: &ProgressState,
) -> ProgressPlan {
    let pre_norm = normalize_stat_map(pre_stats);
    let post_norm = normalize_stat_map(post_stats);
    let final_norm = normalize_stat_map(final_stats);

    let effective_shrine_power = if has_pre_shrine {
        shrine_power.clamp(2, 20)
    } else {
        shrine_power.clamp(1, 20)
    };
    let effective_has_pre = has_pre_shrine && !pre_norm.is_empty();

    let db_map: BTreeMap<String, &TalentDef> = db
        .iter()
        .map(|d| (normalize_talent_key(&d.name), d))
        .collect();

    // Normalize scanned + manual talent sets (fuzzy match scanned names just like comparator).
    let mut scanned_norm = BTreeSet::new();
    for raw in scanned_talents {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let rk = normalize_talent_key(trimmed);
        if !rk.is_empty() {
            scanned_norm.insert(rk);
        }
        if let Some((canon, _)) = fuzzy_match_talent(trimmed, db, target_talents, DEFAULT_FUZZY_THRESHOLD) {
            let ck = normalize_talent_key(&canon);
            if !ck.is_empty() {
                scanned_norm.insert(ck);
            }
        }
    }
    let manual_norm: BTreeSet<String> = manual_acquired
        .iter()
        .map(|s| normalize_talent_key(s))
        .filter(|s| !s.is_empty())
        .collect();

    // Pre-pass: gather unique target talents and classify pre-shrine vs post-shrine for stat prioritization.
    let mut seen_targets = BTreeSet::new();
    let mut unique_targets: Vec<(String, String, Option<&TalentDef>, bool)> = Vec::new();
    let mut not_from_cards = Vec::new();
    let mut pre_defs: Vec<&TalentDef> = Vec::new();
    let mut post_defs: Vec<&TalentDef> = Vec::new();

    for tname in target_talents {
        let nk = normalize_talent_key(tname);
        if nk.is_empty() || !seen_targets.insert(nk.clone()) {
            continue;
        }
        let def = db_map.get(&nk).copied();
        let cat = def.map(|d| d.category.as_str()).unwrap_or("");
        let rar = def.map(|d| d.rarity.as_str()).unwrap_or("");
        if is_not_from_card(tname, cat, rar) {
            not_from_cards.push(tname.clone());
            continue;
        }
        let is_pre = is_pre_shrine_talent(def, effective_has_pre, &pre_norm, &post_norm);
        if let Some(d) = def {
            if is_pre {
                pre_defs.push(d);
            } else {
                post_defs.push(d);
            }
        }
        unique_targets.push((tname.clone(), nk, def, is_pre));
    }

    // Build PowerStep timeline (P1..=P20 + After P20).
    let mut steps: Vec<PowerStep> = Vec::with_capacity(21);
    let target_final = if !final_norm.is_empty() {
        &final_norm
    } else if !post_norm.is_empty() {
        &post_norm
    } else {
        &pre_norm
    };

    if effective_has_pre {
        let pre_steps = distribute_stats(
            &BTreeMap::new(),
            &pre_norm,
            1,
            effective_shrine_power - 1,
            &pre_defs,
        );
        for (p, deltas, totals) in pre_steps {
            let points_total = totals.values().copied().sum();
            steps.push(PowerStep {
                power: p,
                is_shrine: false,
                is_after_p20: false,
                done: false,
                is_next: false,
                stat_deltas: deltas,
                total_stats: totals,
                points_total,
                mantras: Vec::new(),
                picks: Vec::new(),
                chance_picks: Vec::new(),
                deck_cards: Vec::new(),
                foretell: Vec::new(),
            });
        }

        let shrine_totals = if !post_norm.is_empty() {
            post_norm.clone()
        } else {
            pre_norm.clone()
        };
        let mut all_keys: BTreeSet<String> = BTreeSet::new();
        for k in pre_norm.keys().chain(shrine_totals.keys()) {
            all_keys.insert(k.clone());
        }
        let mut shrine_deltas: Vec<(String, i32)> = all_keys
            .into_iter()
            .filter_map(|k| {
                let d = shrine_totals.get(&k).copied().unwrap_or(0)
                    - pre_norm.get(&k).copied().unwrap_or(0);
                (d != 0).then_some((k, d))
            })
            .collect();
        shrine_deltas.sort_by(|a, b| b.1.abs().cmp(&a.1.abs()).then_with(|| a.0.cmp(&b.0)));
        let shrine_pts = shrine_totals.values().copied().sum();
        steps.push(PowerStep {
            power: effective_shrine_power,
            is_shrine: true,
            is_after_p20: false,
            done: false,
            is_next: false,
            stat_deltas: shrine_deltas,
            total_stats: shrine_totals.clone(),
            points_total: shrine_pts,
            mantras: Vec::new(),
            picks: Vec::new(),
            chance_picks: Vec::new(),
            deck_cards: Vec::new(),
            foretell: Vec::new(),
        });

        if effective_shrine_power < 20 {
            let post_steps = distribute_stats(
                &shrine_totals,
                target_final,
                effective_shrine_power + 1,
                20,
                &post_defs,
            );
            for (p, deltas, totals) in post_steps {
                let points_total = totals.values().copied().sum();
                steps.push(PowerStep {
                    power: p,
                    is_shrine: false,
                    is_after_p20: false,
                    done: false,
                    is_next: false,
                    stat_deltas: deltas,
                    total_stats: totals,
                    points_total,
                    mantras: Vec::new(),
                    picks: Vec::new(),
                    chance_picks: Vec::new(),
                    deck_cards: Vec::new(),
                    foretell: Vec::new(),
                });
            }
        }
    } else {
        let mut all_defs = pre_defs;
        all_defs.extend(post_defs);
        let linear_steps = distribute_stats(&BTreeMap::new(), target_final, 1, 20, &all_defs);
        for (p, deltas, totals) in linear_steps {
            let points_total = totals.values().copied().sum();
            steps.push(PowerStep {
                power: p,
                is_shrine: false,
                is_after_p20: false,
                done: false,
                is_next: false,
                stat_deltas: deltas,
                total_stats: totals,
                points_total,
                mantras: Vec::new(),
                picks: Vec::new(),
                chance_picks: Vec::new(),
                deck_cards: Vec::new(),
                foretell: Vec::new(),
            });
        }
    }

    // Build real deck_cards pool for every P1..=P20 step.
    let eligible_db: Vec<&TalentDef> = db
        .iter()
        .filter(|d| is_deck_eligible_rarity(&d.rarity))
        .collect();
    for step in &mut steps {
        if step.is_shrine {
            continue;
        }
        let mut deck: Vec<(String, String)> = eligible_db
            .iter()
            .filter(|d| reqs_satisfied(&d.reqs, &step.total_stats))
            .map(|d| (d.name.clone(), d.rarity.clone()))
            .collect();
        deck.sort_by(|a, b| rarity_rank(&a.1).cmp(&rarity_rank(&b.1)).then_with(|| a.0.cmp(&b.0)));
        step.deck_cards = deck;
    }

    let post_start_power = if effective_has_pre {
        (effective_shrine_power + 1).min(20)
    } else {
        1
    };

    // Helper closure to find earliest power where reqs are met in a range.
    let find_unlock = |reqs: &BTreeMap<String, i32>, min_p: i32, max_p: i32| -> Option<i32> {
        steps
            .iter()
            .filter(|s| !s.is_shrine && !s.is_after_p20 && s.power >= min_p && s.power <= max_p)
            .find(|s| reqs.is_empty() || reqs_satisfied(reqs, &s.total_stats))
            .map(|s| s.power)
    };

    let avg_deck_size = |min_p: i32, max_p: i32| -> usize {
        let mut sum = 0usize;
        let mut cnt = 0usize;
        for s in &steps {
            if !s.is_shrine && !s.is_after_p20 && s.power >= min_p && s.power <= max_p {
                sum += s.deck_cards.len();
                cnt += 1;
            }
        }
        if cnt == 0 {
            0
        } else {
            (sum / cnt).max(1)
        }
    };

    // Classify card talents.
    let mut before_shrine_talents = Vec::new();
    let mut after_shrine_talents = Vec::new();
    let mut have_talents = Vec::new();
    let mut after_p20_names = Vec::new();
    let mut after_p20_picks: Vec<PlanCardPick> = Vec::new();
    let mut before_shrine_knowledge = 0i32;
    let mut after_shrine_knowledge = 0i32;
    let mut after_p20_knowledge = 0i32;
    let mut pre_total = 0usize;
    let mut pre_taken = 0usize;
    let mut total_card_talents = 0usize;
    let mut taken_count = 0usize;

    for (tname, nk, def, is_pre) in unique_targets {
        let rarity = def.map(|d| d.rarity.clone()).unwrap_or_default();
        let category = def.map(|d| d.category.clone()).unwrap_or_default();
        let desc = def.map(|d| d.desc.clone()).unwrap_or_default();
        let reqs = def.map(|d| &d.reqs);
        let req_summary = reqs.map(format_reqs).unwrap_or_default();
        let knowledge_cost = knowledge_cost_for_rarity(&rarity);

        let from_scan = scanned_norm.contains(&nk);
        let from_manual = manual_norm.contains(&nk);
        let taken = from_scan || from_manual;

        total_card_talents += 1;
        if taken {
            taken_count += 1;
        }
        if is_pre {
            pre_total += 1;
            if taken {
                pre_taken += 1;
            }
        }

        let (unlock_min, unlock_max) = if is_pre {
            let max_p = (effective_shrine_power - 1).max(1);
            let min_p = reqs
                .and_then(|r| find_unlock(r, 1, max_p))
                .unwrap_or(max_p);
            (min_p, max_p)
        } else if let Some(r) = reqs {
            if let Some(p) = find_unlock(r, post_start_power, 20) {
                (p, 20)
            } else if let Some(p) = find_unlock(r, 1, 20) {
                (p, 20)
            } else {
                (21, 21)
            }
        } else {
            (post_start_power, 20)
        };

        let no_draw = unlock_min > 20 && !taken;
        let hands = if unlock_min > 20 {
            0
        } else {
            (unlock_max - unlock_min + 1).max(1)
        };
        let deck_sz = if unlock_min > 20 {
            0
        } else {
            avg_deck_size(unlock_min, unlock_max)
        };
        let odds_pct = compute_odds_pct(deck_sz, hands, taken);

        let row = ProgressTalentRow {
            name: tname.clone(),
            norm_key: nk.clone(),
            rarity: rarity.clone(),
            category: category.clone(),
            is_mantra: false,
            is_pre,
            unlock_min,
            unlock_max,
            hands,
            odds_pct,
            knowledge_cost,
            no_draw,
            req_summary: req_summary.clone(),
            desc: desc.clone(),
            taken,
            from_scan,
            from_manual,
        };

        if taken {
            have_talents.push(row);
        } else if unlock_min > 20 {
            after_p20_knowledge += knowledge_cost;
            after_p20_names.push(tname.clone());
            after_p20_picks.push(PlanCardPick {
                name: tname,
                norm_key: nk,
                rarity,
                category,
                is_pre,
                is_top: false,
                odds_pct: Some(0.0),
                knowledge_cost,
                req_summary,
                desc,
                taken: false,
            });
        } else if is_pre {
            before_shrine_knowledge += knowledge_cost;
            before_shrine_talents.push(row);
        } else {
            after_shrine_knowledge += knowledge_cost;
            after_shrine_talents.push(row);
        }
    }

    // Add target mantras as non-card-count mantra rows + schedule them into Post-Shrine/early steps.
    let obtained_mantras_norm: BTreeSet<String> = prog
        .obtained_mantras
        .iter()
        .map(|s| normalize_talent_key(s))
        .filter(|s| !s.is_empty())
        .collect();
    let mut seen_mantras = BTreeSet::new();
    let mut scheduled_mantras: Vec<(String, i32)> = Vec::new();
    for mname in target_mantras {
        let nk = normalize_talent_key(mname);
        if nk.is_empty() || seen_targets.contains(&nk) || !seen_mantras.insert(nk.clone()) {
            continue;
        }
        let from_scan = scanned_norm.contains(&nk);
        let from_manual = manual_norm.contains(&nk) || obtained_mantras_norm.contains(&nk);
        let taken = from_scan || from_manual;
        let draw_p = post_start_power.min(20);
        let hands = (20 - draw_p + 1).max(1);
        let row = ProgressTalentRow {
            name: mname.clone(),
            norm_key: nk,
            rarity: "Mantra".to_string(),
            category: "Mantra".to_string(),
            is_mantra: true,
            is_pre: false,
            unlock_min: draw_p,
            unlock_max: 20,
            hands,
            odds_pct: if taken { 100.0 } else { 75.0 },
            knowledge_cost: 0,
            no_draw: false,
            req_summary: String::new(),
            desc: String::new(),
            taken,
            from_scan,
            from_manual,
        };
        if taken {
            have_talents.push(row);
        } else {
            after_shrine_talents.push(row);
        }
        scheduled_mantras.push((mname.clone(), draw_p));
    }

    // Assign mantras evenly starting from post_start_power.
    let mantra_span = (20 - post_start_power + 1).max(1);
    for (idx, (mname, _)) in scheduled_mantras.into_iter().enumerate() {
        let target_p = (post_start_power + (idx as i32) % mantra_span).min(20);
        if let Some(step) = steps.iter_mut().find(|s| !s.is_shrine && !s.is_after_p20 && s.power == target_p) {
            step.mantras.push(PlanMantraRow {
                name: mname,
                is_pre: false,
                draw_power: Some(target_p),
            });
        }
    }

    // Sort talent lists according to user preference.
    let sort_rows = |rows: &mut Vec<ProgressTalentRow>| match prog.talents_sort {
        ProgressTalentSort::Riskiest => {
            rows.sort_by(|a, b| {
                a.odds_pct
                    .total_cmp(&b.odds_pct)
                    .then_with(|| a.unlock_max.cmp(&b.unlock_max))
                    .then_with(|| a.name.cmp(&b.name))
            });
        }
        ProgressTalentSort::Unlock => {
            rows.sort_by(|a, b| {
                a.unlock_min
                    .cmp(&b.unlock_min)
                    .then_with(|| a.unlock_max.cmp(&b.unlock_max))
                    .then_with(|| a.name.cmp(&b.name))
            });
        }
    };
    sort_rows(&mut before_shrine_talents);
    sort_rows(&mut after_shrine_talents);
    have_talents.sort_by(|a, b| a.name.cmp(&b.name));
    after_p20_names.sort();
    not_from_cards.sort();

    // Missing before shrine picks.
    let missing_before_shrine: Vec<PlanCardPick> = before_shrine_talents
        .iter()
        .filter(|r| !r.is_mantra && !r.taken)
        .map(|r| PlanCardPick {
            name: r.name.clone(),
            norm_key: r.norm_key.clone(),
            rarity: r.rarity.clone(),
            category: r.category.clone(),
            is_pre: true,
            is_top: true,
            odds_pct: Some(r.odds_pct),
            knowledge_cost: r.knowledge_cost,
            req_summary: r.req_summary.clone(),
            desc: r.desc.clone(),
            taken: false,
        })
        .collect();

    // Populate picks, chance_picks, and foretell on every step.
    let untaken_cards: Vec<&ProgressTalentRow> = before_shrine_talents
        .iter()
        .chain(after_shrine_talents.iter())
        .filter(|r| !r.is_mantra && !r.taken)
        .collect();

    for step in &mut steps {
        if step.is_shrine {
            let mut foretell: Vec<String> = missing_before_shrine
                .iter()
                .take(3)
                .map(|p| p.name.clone())
                .collect();
            if foretell.len() < 3 {
                for r in &after_shrine_talents {
                    if !r.is_mantra && !r.taken && !foretell.contains(&r.name) {
                        foretell.push(r.name.clone());
                        if foretell.len() >= 3 {
                            break;
                        }
                    }
                }
            }
            step.foretell = foretell;
            continue;
        }

        let mut eligible: Vec<&&ProgressTalentRow> = untaken_cards
            .iter()
            .filter(|r| r.unlock_min <= step.power && step.power <= r.unlock_max)
            .collect();
        eligible.sort_by(|a, b| {
            let a_urgent_pre = a.is_pre && step.power < effective_shrine_power;
            let b_urgent_pre = b.is_pre && step.power < effective_shrine_power;
            b_urgent_pre
                .cmp(&a_urgent_pre)
                .then_with(|| (a.unlock_max == step.power).cmp(&(b.unlock_max == step.power)).reverse())
                .then_with(|| a.odds_pct.total_cmp(&b.odds_pct))
                .then_with(|| rarity_rank(&a.rarity).cmp(&rarity_rank(&b.rarity)))
                .then_with(|| a.name.cmp(&b.name))
        });

        for (i, r) in eligible.iter().take(6).enumerate() {
            step.picks.push(PlanCardPick {
                name: r.name.clone(),
                norm_key: r.norm_key.clone(),
                rarity: r.rarity.clone(),
                category: r.category.clone(),
                is_pre: r.is_pre,
                is_top: i < 2 || (r.is_pre && r.unlock_max == step.power),
                odds_pct: Some(r.odds_pct),
                knowledge_cost: r.knowledge_cost,
                req_summary: r.req_summary.clone(),
                desc: r.desc.clone(),
                taken: false,
            });
        }

        let chance_window = (effective_has_pre && step.power >= (effective_shrine_power - 2))
            || step.power >= 12;
        if chance_window {
            for r in eligible
                .iter()
                .filter(|r| r.odds_pct < 55.0 && rarity_rank(&r.rarity) <= 1)
                .take(3)
            {
                step.chance_picks.push(PlanCardPick {
                    name: r.name.clone(),
                    norm_key: r.norm_key.clone(),
                    rarity: r.rarity.clone(),
                    category: r.category.clone(),
                    is_pre: r.is_pre,
                    is_top: false,
                    odds_pct: Some(r.odds_pct),
                    knowledge_cost: r.knowledge_cost,
                    req_summary: r.req_summary.clone(),
                    desc: r.desc.clone(),
                    taken: false,
                });
            }
        }
    }

    // Append After P20 step (power = 21).
    let after_p20_done = prog.completed_powers.contains(&21);
    steps.push(PowerStep {
        power: 21,
        is_shrine: false,
        is_after_p20: true,
        done: after_p20_done,
        is_next: false,
        stat_deltas: Vec::new(),
        total_stats: target_final.clone(),
        points_total: target_final.values().copied().sum(),
        mantras: Vec::new(),
        picks: Vec::new(),
        chance_picks: after_p20_picks,
        deck_cards: Vec::new(),
        foretell: Vec::new(),
    });

    // Mark done & next power.
    let mut marked_next = false;
    let mut next_power_num = None;
    for step in &mut steps {
        step.done = prog.completed_powers.contains(&step.power)
            || (step.is_shrine && prog.shrine_done);
        if !step.done && !step.is_after_p20 && !marked_next {
            step.is_next = true;
            marked_next = true;
            next_power_num = Some(step.power);
        }
    }

    let pre_shrine_pct = if pre_total > 0 {
        (pre_taken as f32 / pre_total as f32 * 100.0).clamp(0.0, 100.0)
    } else {
        100.0
    };
    let all_talents_pct = if total_card_talents > 0 {
        (taken_count as f32 / total_card_talents as f32 * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let aces = BASE_ACES + prog.extra_aces.max(0);
    let my_power = super::estimate_power(&prog.my_stats);
    let current_power = if my_power > 0 {
        my_power
    } else {
        next_power_num.unwrap_or(20)
    };

    ProgressPlan {
        pre_shrine_pct,
        all_talents_pct,
        taken_count,
        total_card_talents,
        aces,
        current_power,
        shrine_power: effective_shrine_power,
        has_pre_shrine: effective_has_pre,
        steps,
        missing_before_shrine,
        before_shrine_talents,
        before_shrine_knowledge,
        after_shrine_talents,
        after_shrine_knowledge,
        have_talents,
        after_p20_names,
        after_p20_knowledge,
        not_from_cards,
    }
}

#[derive(Debug, Clone)]
pub struct StatIncrement {
    pub stat: String,
    pub short: &'static str,
    pub from: i32,
    pub to: i32,
}

#[derive(Debug, Clone)]
pub struct NextStep {
    pub increments: Vec<StatIncrement>,
    pub point_cost: i32,
    pub unlocked_talents: Vec<String>,
    pub is_pre_shrine: bool,
}

#[derive(Debug, Clone)]
pub struct ClosestUnlock {
    pub name: String,
    #[allow(dead_code)]
    pub norm_key: String,
    pub rarity: String,
    pub missing_pts: i32,
    pub missing_summary: String,
    pub missing_prereqs: Vec<String>,
    #[allow(dead_code)]
    pub is_pre_shrine: bool,
    pub feasible_in_build: bool,
}

#[derive(Debug, Clone, Default)]
pub struct NextPlan {
    pub pre_shrine_steps: Vec<NextStep>,
    pub post_shrine_steps: Vec<NextStep>,
    pub closest_pre: Vec<ClosestUnlock>,
    pub closest_post: Vec<ClosestUnlock>,
    pub ready_now: Vec<String>,
}

fn short_stat_static(ck: &str) -> &'static str {
    CANONICAL_STATS
        .iter()
        .find(|(k, _)| *k == ck)
        .map(|(_, short)| *short)
        .unwrap_or("STAT")
}

struct NextCandidate {
    name: String,
    norm_key: String,
    rarity: String,
    reqs: BTreeMap<String, i32>,
    prereqs: Vec<(String, String)>,
    is_pre: bool,
}

fn missing_prereq_names(c: &NextCandidate, have_norm: &BTreeSet<String>) -> Vec<String> {
    c.prereqs
        .iter()
        .filter(|(_, pk)| !have_norm.contains(pk))
        .map(|(display, _)| display.clone())
        .collect()
}

fn compute_increments(reqs: &BTreeMap<String, i32>, cur: &BTreeMap<String, i32>) -> (Vec<StatIncrement>, i32) {
    let mut incs = Vec::new();
    let mut cost = 0i32;
    for (rk, &rv) in reqs {
        if rv <= 0 {
            continue;
        }
        let ck = canonical_stat_key(rk);
        let from = cur.get(&ck).copied().unwrap_or(0);
        if rv > from {
            cost += rv - from;
            incs.push(StatIncrement {
                stat: ck.clone(),
                short: short_stat_static(&ck),
                from,
                to: rv,
            });
        }
    }
    incs.sort_by(|a, b| a.short.cmp(b.short));
    (incs, cost)
}

fn absorb_zero_cost(
    candidates: &[NextCandidate],
    sim_stats: &BTreeMap<String, i32>,
    sim_have: &mut BTreeSet<String>,
) -> Vec<String> {
    let mut unlocked = Vec::new();
    loop {
        let mut added_any = false;
        for c in candidates {
            if sim_have.contains(&c.norm_key) {
                continue;
            }
            if reqs_satisfied(&c.reqs, sim_stats) && missing_prereq_names(c, sim_have).is_empty() {
                sim_have.insert(c.norm_key.clone());
                unlocked.push(c.name.clone());
                added_any = true;
            }
        }
        if !added_any {
            break;
        }
    }
    unlocked
}

fn simulate_next_phase(
    candidates: &[NextCandidate],
    cap_stats: &BTreeMap<String, i32>,
    sim_stats: &mut BTreeMap<String, i32>,
    sim_have: &mut BTreeSet<String>,
    is_pre_phase: bool,
    max_steps: usize,
) -> Vec<NextStep> {
    let mut steps = Vec::new();
    // Absorb already-unlocked zero-cost prereqs silently so dependent steps stay unblocked.
    let _ = absorb_zero_cost(candidates, sim_stats, sim_have);

    while steps.len() < max_steps {
        let mut best: Option<(i32, usize, i32, &NextCandidate, Vec<StatIncrement>)> = None;

        for c in candidates {
            if sim_have.contains(&c.norm_key) {
                continue;
            }
            if !missing_prereq_names(c, sim_have).is_empty() {
                continue;
            }
            if !cap_stats.is_empty() && !reqs_satisfied(&c.reqs, cap_stats) {
                continue;
            }
            let (incs, cost) = compute_increments(&c.reqs, sim_stats);
            if cost <= 0 {
                continue;
            }

            let mut trial_stats = sim_stats.clone();
            for inc in &incs {
                trial_stats.insert(inc.stat.clone(), inc.to);
            }
            let mut trial_have = sim_have.clone();
            let cascade_unlocked = absorb_zero_cost(candidates, &trial_stats, &mut trial_have);
            let cascade_count = cascade_unlocked.len();
            let r_rank = rarity_rank(&c.rarity);

            let is_better = match &best {
                None => true,
                Some((bc, bk, br, bcand, _)) => {
                    cost.cmp(bc)
                        .then_with(|| bk.cmp(&cascade_count))
                        .then_with(|| r_rank.cmp(br))
                        .then_with(|| c.name.cmp(&bcand.name))
                        .is_lt()
                }
            };
            if is_better {
                best = Some((cost, cascade_count, r_rank, c, incs));
            }
        }

        let Some((point_cost, _, _, _chosen, increments)) = best else {
            break;
        };

        for inc in &increments {
            sim_stats.insert(inc.stat.clone(), inc.to);
        }
        let unlocked_talents = absorb_zero_cost(candidates, sim_stats, sim_have);
        steps.push(NextStep {
            increments,
            point_cost,
            unlocked_talents,
            is_pre_shrine: is_pre_phase,
        });
    }

    steps
}

#[allow(clippy::too_many_arguments)]
pub fn build_next_plan(
    target_talents: &[String],
    obtained_norm: &BTreeSet<String>,
    db: &[TalentDef],
    has_pre_shrine: bool,
    pre_stats: &BTreeMap<String, i32>,
    post_stats: &BTreeMap<String, i32>,
    current_stats: &BTreeMap<String, i32>,
    shrine_done: bool,
    filter_non_power: bool,
) -> NextPlan {
    let pre_norm = normalize_stat_map(pre_stats);
    let post_norm = normalize_stat_map(post_stats);
    let cur_norm = normalize_stat_map(current_stats);
    let effective_has_pre = has_pre_shrine && !pre_norm.is_empty();
    let final_cap = if !post_norm.is_empty() {
        &post_norm
    } else {
        &pre_norm
    };

    let db_map: BTreeMap<String, &TalentDef> = db
        .iter()
        .map(|d| (normalize_talent_key(&d.name), d))
        .collect();
    let initial_have: BTreeSet<String> = obtained_norm
        .iter()
        .map(|s| normalize_talent_key(s))
        .filter(|s| !s.is_empty())
        .collect();

    let mut seen_targets = BTreeSet::new();
    let mut candidates: Vec<NextCandidate> = Vec::new();
    for tname in target_talents {
        let nk = normalize_talent_key(tname);
        if nk.is_empty() || !seen_targets.insert(nk.clone()) {
            continue;
        }
        let def = db_map.get(&nk).copied();
        let cat = def.map(|d| d.category.as_str()).unwrap_or("");
        let rar = def.map(|d| d.rarity.as_str()).unwrap_or("");
        if filter_non_power && is_not_from_card(tname, cat, rar) {
            continue;
        }
        let reqs = def.map(|d| d.reqs.clone()).unwrap_or_default();
        let prereqs = def
            .map(|d| {
                d.prereqs
                    .iter()
                    .filter_map(|p| {
                        let pk = normalize_talent_key(p);
                        (!pk.is_empty()).then(|| (p.clone(), pk))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let is_pre = is_pre_shrine_talent(def, effective_has_pre, &pre_norm, &post_norm);
        candidates.push(NextCandidate {
            name: tname.clone(),
            norm_key: nk,
            rarity: rar.to_string(),
            reqs,
            prereqs,
            is_pre,
        });
    }

    // Immediate ready_now against current_stats + obtained_norm.
    let mut ready_candidates: Vec<&NextCandidate> = candidates
        .iter()
        .filter(|c| {
            !initial_have.contains(&c.norm_key)
                && reqs_satisfied(&c.reqs, &cur_norm)
                && missing_prereq_names(c, &initial_have).is_empty()
        })
        .collect();
    ready_candidates.sort_by(|a, b| {
        b.is_pre
            .cmp(&a.is_pre)
            .then_with(|| rarity_rank(&a.rarity).cmp(&rarity_rank(&b.rarity)))
            .then_with(|| a.name.cmp(&b.name))
    });
    let ready_now: Vec<String> = ready_candidates.iter().map(|c| c.name.clone()).collect();
    let ready_set: BTreeSet<String> = ready_candidates.iter().map(|c| c.norm_key.clone()).collect();

    // Closest unlocks split into Pre-Shrine and Post-Shrine (up to 12 each).
    let mut closest_pre = Vec::new();
    let mut closest_post = Vec::new();
    for c in &candidates {
        if initial_have.contains(&c.norm_key) || ready_set.contains(&c.norm_key) {
            continue;
        }
        let cap_map = if c.is_pre { &pre_norm } else { final_cap };
        let (incs, missing_pts) = compute_increments(&c.reqs, &cur_norm);
        let missing_summary = incs
            .iter()
            .map(|i| format!("+{} {}", i.to - i.from, i.short))
            .collect::<Vec<_>>()
            .join(", ");
        let missing_prereqs = missing_prereq_names(c, &initial_have);
        let feasible_in_build = cap_map.is_empty() || reqs_satisfied(&c.reqs, cap_map);

        let entry = ClosestUnlock {
            name: c.name.clone(),
            norm_key: c.norm_key.clone(),
            rarity: c.rarity.clone(),
            missing_pts,
            missing_summary,
            missing_prereqs,
            is_pre_shrine: c.is_pre,
            feasible_in_build,
        };
        if c.is_pre {
            closest_pre.push(entry);
        } else {
            closest_post.push(entry);
        }
    }
    let sort_closest = |list: &mut Vec<ClosestUnlock>| {
        list.sort_by(|a, b| {
            a.missing_pts
                .cmp(&b.missing_pts)
                .then_with(|| a.missing_prereqs.len().cmp(&b.missing_prereqs.len()))
                .then_with(|| rarity_rank(&a.rarity).cmp(&rarity_rank(&b.rarity)))
                .then_with(|| a.name.cmp(&b.name))
        });
        list.truncate(12);
    };
    sort_closest(&mut closest_pre);
    sort_closest(&mut closest_post);

    // Greedy optimal leveling simulation (capped at 60 steps total).
    let mut sim_have = initial_have;
    let pre_shrine_steps = if effective_has_pre && !shrine_done {
        let pre_cands: Vec<NextCandidate> = candidates
            .into_iter()
            .filter(|c| c.is_pre)
            .collect();
        let mut pre_sim_stats = cur_norm.clone();
        let steps = simulate_next_phase(&pre_cands, &pre_norm, &mut pre_sim_stats, &mut sim_have, true, 60);
        // Re-collect post candidates from target_talents cleanly below.
        let mut post_cands = Vec::new();
        let mut seen_post = BTreeSet::new();
        for tname in target_talents {
            let nk = normalize_talent_key(tname);
            if nk.is_empty() || !seen_post.insert(nk.clone()) {
                continue;
            }
            let def = db_map.get(&nk).copied();
            let cat = def.map(|d| d.category.as_str()).unwrap_or("");
            let rar = def.map(|d| d.rarity.as_str()).unwrap_or("");
            if filter_non_power && is_not_from_card(tname, cat, rar) {
                continue;
            }
            let is_pre = is_pre_shrine_talent(def, effective_has_pre, &pre_norm, &post_norm);
            if is_pre {
                continue;
            }
            let reqs = def.map(|d| d.reqs.clone()).unwrap_or_default();
            let prereqs = def
                .map(|d| {
                    d.prereqs
                        .iter()
                        .filter_map(|p| {
                            let pk = normalize_talent_key(p);
                            (!pk.is_empty()).then(|| (p.clone(), pk))
                        })
                        .collect()
                })
                .unwrap_or_default();
            post_cands.push(NextCandidate {
                name: tname.clone(),
                norm_key: nk,
                rarity: rar.to_string(),
                reqs,
                prereqs,
                is_pre: false,
            });
        }
        let max_post = 60usize.saturating_sub(steps.len());
        let mut post_sim_stats = cur_norm;
        let post_steps = simulate_next_phase(&post_cands, final_cap, &mut post_sim_stats, &mut sim_have, false, max_post);
        return NextPlan {
            pre_shrine_steps: steps,
            post_shrine_steps: post_steps,
            closest_pre,
            closest_post,
            ready_now,
        };
    } else {
        Vec::new()
    };

    let post_cands: Vec<NextCandidate> = candidates
        .into_iter()
        .filter(|c| !c.is_pre || shrine_done)
        .collect();
    let max_post = 60usize.saturating_sub(pre_shrine_steps.len());
    let mut post_sim_stats = cur_norm;
    let post_shrine_steps = simulate_next_phase(&post_cands, final_cap, &mut post_sim_stats, &mut sim_have, false, max_post);

    NextPlan {
        pre_shrine_steps,
        post_shrine_steps,
        closest_pre,
        closest_post,
        ready_now,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_fixture() -> (
        Vec<TalentDef>,
        BTreeMap<String, i32>,
        BTreeMap<String, i32>,
        BTreeMap<String, i32>,
    ) {
        let db = vec![
            TalentDef {
                name: "Reinforced Armor".into(),
                rarity: "Advanced".into(),
                category: "Bastion".into(),
                reqs: [("fortitude".into(), 90), ("willpower".into(), 30)]
                    .into_iter()
                    .collect(),
                is_pre_shrine_hint: true,
                desc: "Reduces incoming PEN.".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Ghost".into(),
                rarity: "Advanced".into(),
                category: "Agility".into(),
                reqs: [("agility".into(), 40)].into_iter().collect(),
                is_pre_shrine_hint: true,
                desc: "Phase out during dodge.".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Exoskeleton".into(),
                rarity: "Rare".into(),
                category: "Bastion".into(),
                reqs: [("fortitude".into(), 40)].into_iter().collect(),
                is_pre_shrine_hint: false,
                desc: "Grants natural armor.".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Warrior's Respite".into(),
                rarity: "Common".into(),
                category: "Survival".into(),
                reqs: BTreeMap::new(),
                is_pre_shrine_hint: false,
                desc: "Regen faster out of combat.".into(),
                ..Default::default()
            },
            TalentDef {
                name: "Deepbound".into(),
                rarity: "Origin".into(),
                category: "Origin".into(),
                reqs: BTreeMap::new(),
                is_pre_shrine_hint: false,
                desc: String::new(),
                ..Default::default()
            },
            TalentDef {
                name: "Oath: Arcwarder".into(),
                rarity: "Oath".into(),
                category: "Arcwarder".into(),
                reqs: BTreeMap::new(),
                is_pre_shrine_hint: false,
                desc: String::new(),
                ..Default::default()
            },
            TalentDef {
                name: "Unbounded".into(),
                rarity: "Unbounded".into(),
                category: "Unbounded".into(),
                reqs: BTreeMap::new(),
                is_pre_shrine_hint: false,
                desc: String::new(),
                ..Default::default()
            },
        ];
        let pre: BTreeMap<String, i32> = [
            ("fortitude".into(), 90),
            ("agility".into(), 40),
            ("willpower".into(), 30),
        ]
        .into_iter()
        .collect();
        let post: BTreeMap<String, i32> = [
            ("fortitude".into(), 65),
            ("agility".into(), 25),
            ("willpower".into(), 15),
        ]
        .into_iter()
        .collect();
        let final_stats: BTreeMap<String, i32> = [
            ("fortitude".into(), 65),
            ("agility".into(), 25),
            ("willpower".into(), 15),
            ("strength".into(), 80),
            ("heavy".into(), 100),
            ("charisma".into(), 45),
        ]
        .into_iter()
        .collect();
        (db, pre, post, final_stats)
    }

    #[test]
    fn progress_plan_pre_shrine_steps_aces_missing_deck_and_not_from_cards() {
        let (db, pre, post, final_stats) = sample_fixture();
        let targets = vec![
            "Reinforced Armor".into(),
            "Ghost".into(),
            "Exoskeleton".into(),
            "Warrior's Respite".into(),
            "Deepbound".into(),
            "Oath: Arcwarder".into(),
            "Unbounded".into(),
        ];
        let mantras = vec!["Strong Left".into()];
        let mut prog = ProgressState::default();
        prog.extra_aces = 3;

        let p0 = build_progress_plan(
            &targets,
            &mantras,
            &[],
            &BTreeSet::new(),
            &db,
            true,
            &pre,
            &post,
            &final_stats,
            9,
            &prog,
        );
        // P1..=P8 (8) + P9 Shrine (1) + P10..=P20 (11) + After P20 (1) = 21
        assert_eq!(p0.steps.len(), 21);
        assert!(p0.steps[8].is_shrine && p0.steps[8].power == 9);
        assert!(p0.steps[20].is_after_p20 && p0.steps[20].power == 21);
        assert!(p0.steps[0].is_next && p0.steps[0].power == 1);
        assert_eq!(p0.aces, 15);
        assert_eq!(p0.missing_before_shrine.len(), 2);
        assert_eq!(p0.total_card_talents, 4);
        assert_eq!(p0.taken_count, 0);
        assert_eq!(p0.not_from_cards, vec!["Deepbound", "Oath: Arcwarder", "Unbounded"]);
        assert!(!p0.steps[7].deck_cards.is_empty());
        assert!(!p0.steps[19].deck_cards.is_empty());
        assert_eq!(p0.steps[7].total_stats, pre);
        assert_eq!(p0.steps[8].total_stats, post);
        assert_eq!(p0.steps[19].total_stats, final_stats);

        for r in p0
            .before_shrine_talents
            .iter()
            .chain(p0.after_shrine_talents.iter())
        {
            assert!((0.0..=100.0).contains(&r.odds_pct));
        }
        assert!(p0.after_shrine_talents.iter().any(|r| r.is_mantra && r.name == "Strong Left"));

        // Tick one Pre-Shrine talent manually -> missing shrinks, percentages increase, moves to have_talents.
        let manual: BTreeSet<String> = [normalize_talent_key("Ghost")].into_iter().collect();
        let p1 = build_progress_plan(
            &targets,
            &mantras,
            &[],
            &manual,
            &db,
            true,
            &pre,
            &post,
            &final_stats,
            9,
            &prog,
        );
        assert_eq!(p1.missing_before_shrine.len(), 1);
        assert_eq!(p1.missing_before_shrine[0].name, "Reinforced Armor");
        assert_eq!(p1.pre_shrine_pct, 50.0);
        assert_eq!(p1.all_talents_pct, 25.0);
        assert_eq!(p1.have_talents.len(), 1);
        assert_eq!(p1.have_talents[0].name, "Ghost");
    }

    #[test]
    fn progress_plan_non_shrine_and_shrine_done_advances_next() {
        let (db, pre, post, final_stats) = sample_fixture();
        let targets = vec!["Exoskeleton".into(), "Warrior's Respite".into()];
        let mut prog = ProgressState::default();
        prog.talents_sort = ProgressTalentSort::Unlock;

        let linear = build_progress_plan(
            &targets,
            &[],
            &[],
            &BTreeSet::new(),
            &db,
            false,
            &BTreeMap::new(),
            &BTreeMap::new(),
            &final_stats,
            8,
            &prog,
        );
        assert_eq!(linear.steps.len(), 21);
        assert!(linear.steps.iter().all(|s| !s.is_shrine));
        assert!(linear.missing_before_shrine.is_empty());
        assert_eq!(linear.pre_shrine_pct, 100.0);

        for p in 1..=8 {
            prog.completed_powers.insert(p);
        }
        prog.shrine_done = true;
        let after_shrine = build_progress_plan(
            &targets,
            &[],
            &[],
            &BTreeSet::new(),
            &db,
            true,
            &pre,
            &post,
            &final_stats,
            9,
            &prog,
        );
        assert!(after_shrine.steps[8].done);
        assert!(after_shrine.steps[9].is_next && after_shrine.steps[9].power == 10);

        // Obtained mantra tracking reflects into have_talents.
        prog.obtained_mantras.insert("Strong Left".into());
        let with_mantra = build_progress_plan(
            &targets,
            &["Strong Left".into()],
            &[],
            &BTreeSet::new(),
            &db,
            true,
            &pre,
            &post,
            &final_stats,
            9,
            &prog,
        );
        assert!(with_mantra.have_talents.iter().any(|r| r.is_mantra && r.name == "Strong Left" && r.taken));
    }

    #[test]
    fn build_next_plan_respects_prereqs_cheapest_first_cascade_and_closest() {
        let db = vec![
            TalentDef {
                name: "Ready Card".into(),
                rarity: "Common".into(),
                reqs: [("fortitude".into(), 10)].into_iter().collect(),
                ..Default::default()
            },
            TalentDef {
                name: "Cheap Prereq".into(),
                rarity: "Common".into(),
                reqs: [("fortitude".into(), 25)].into_iter().collect(),
                ..Default::default()
            },
            TalentDef {
                name: "Dependent Card".into(),
                rarity: "Rare".into(),
                reqs: [("fortitude".into(), 25)].into_iter().collect(),
                prereqs: vec!["Cheap Prereq".into()],
                ..Default::default()
            },
            TalentDef {
                name: "Expensive Card".into(),
                rarity: "Advanced".into(),
                reqs: [("fortitude".into(), 50)].into_iter().collect(),
                ..Default::default()
            },
            TalentDef {
                name: "Blocked Card".into(),
                rarity: "Rare".into(),
                reqs: [("agility".into(), 30)].into_iter().collect(),
                prereqs: vec!["Missing External Prereq".into()],
                ..Default::default()
            },
            TalentDef {
                name: "Pre Card".into(),
                rarity: "Advanced".into(),
                reqs: [("fortitude".into(), 90)].into_iter().collect(),
                is_pre_shrine_hint: true,
                ..Default::default()
            },
        ];
        let targets: Vec<String> = db.iter().map(|d| d.name.clone()).collect();
        let pre: BTreeMap<String, i32> = [("fortitude".into(), 90)].into_iter().collect();
        let post: BTreeMap<String, i32> = [("fortitude".into(), 65), ("agility".into(), 30)]
            .into_iter()
            .collect();
        let cur: BTreeMap<String, i32> = [("fortitude".into(), 20)].into_iter().collect();

        let np = build_next_plan(
            &targets,
            &BTreeSet::new(),
            &db,
            true,
            &pre,
            &post,
            &cur,
            false,
            true,
        );
        assert_eq!(np.ready_now, vec!["Ready Card"]);
        assert_eq!(np.pre_shrine_steps.len(), 1);
        assert_eq!(np.pre_shrine_steps[0].point_cost, 70);
        assert_eq!(np.pre_shrine_steps[0].unlocked_talents, vec!["Pre Card"]);
        assert!(np.pre_shrine_steps[0].is_pre_shrine);

        // Cheapest step first (20->25 FTD = +5 pts) absorbs Cheap Prereq + cascading Dependent Card!
        assert_eq!(np.post_shrine_steps.len(), 2);
        assert_eq!(np.post_shrine_steps[0].point_cost, 5);
        assert_eq!(
            np.post_shrine_steps[0].unlocked_talents,
            vec!["Cheap Prereq", "Dependent Card"]
        );
        assert_eq!(np.post_shrine_steps[1].point_cost, 25);
        assert_eq!(np.post_shrine_steps[1].unlocked_talents, vec!["Expensive Card"]);

        assert!(np.closest_pre.iter().any(|c| c.name == "Pre Card" && c.missing_pts == 70));
        let blocked = np
            .closest_post
            .iter()
            .find(|c| c.name == "Blocked Card")
            .expect("blocked card in closest_post");
        assert_eq!(blocked.missing_prereqs, vec!["Missing External Prereq"]);
        assert!(blocked.feasible_in_build);

        let after = build_next_plan(
            &targets,
            &BTreeSet::new(),
            &db,
            true,
            &pre,
            &post,
            &cur,
            true,
            true,
        );
        assert!(after.pre_shrine_steps.is_empty());
    }
}
