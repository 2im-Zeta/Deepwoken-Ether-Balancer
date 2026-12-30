use crate::progress::planner::{
    build_next_plan, build_progress_plan, ClosestUnlock, NextPlan, NextStep, PlanCardPick,
    PowerStep, ProgressPlan, ProgressTalentRow,
};
use crate::progress::{
    estimate_power, parse_ingame_build_text, save_progress_state, ProgressTab, ProgressTalentSort,
    CANONICAL_STATS,
};
use crate::shrine::{
    self,
    comparator::{dedupe_scanned_talents, fuzzy_match_talent},
    normalize_talent_key, ocr, shrine_of_order_redistribute,
};
use crate::theme::wiki_divider;
use crate::ui::flat_btn;
use crate::*;
use std::collections::{BTreeMap, BTreeSet};

const DARK_SHEET_BG: Color32 = Color32::from_rgb(23, 28, 26); // #171C1A
const DARK_SHEET_ROW: Color32 = Color32::from_rgb(31, 38, 35);
const DARK_SHEET_BORDER: Color32 = Color32::from_rgb(66, 76, 70);
const DARK_SHEET_TEXT: Color32 = Color32::from_rgb(236, 232, 217); // #ECE8D9
const DARK_SHEET_MUTED: Color32 = Color32::from_rgb(178, 174, 160);
const DARK_SHEET_POS: Color32 = Color32::from_rgb(112, 192, 142);

const SHRINE_ANYWAY_BG: Color32 = Color32::from_rgb(126, 48, 42);
const SHRINE_ANYWAY_BORDER: Color32 = Color32::from_rgb(86, 28, 24);

fn banner_amber_bg(tp: &ThemePalette) -> Color32 {
    if tp.is_light_cards {
        Color32::from_rgb(245, 236, 208)
    } else {
        tp.bg_warn
    }
}

fn mantra_tint_bg(tp: &ThemePalette) -> Color32 {
    if tp.is_light_cards {
        Color32::from_rgb(236, 231, 245) // #ECE7F5
    } else {
        Color32::from_rgb(44, 35, 58)
    }
}

fn mantra_purple(tp: &ThemePalette) -> Color32 {
    if tp.is_light_cards {
        Color32::from_rgb(118, 70, 176)
    } else {
        Color32::from_rgb(186, 146, 242)
    }
}

fn rarity_color(rarity: &str, tp: &ThemePalette) -> Color32 {
    match rarity.trim().to_ascii_lowercase().as_str() {
        "rare" => tp.accent_neg,
        "advanced" => mantra_purple(tp),
        "mantra" => mantra_purple(tp),
        _ => tp.text_dim,
    }
}

fn odds_color(odds: f32, tp: &ThemePalette) -> Color32 {
    if odds >= 70.0 {
        tp.accent_pos
    } else if odds >= 45.0 {
        tp.accent_warn
    } else {
        tp.accent_neg
    }
}

fn short_stat_code(key: &str) -> String {
    let low = key.trim().to_ascii_lowercase();
    for (k, short) in CANONICAL_STATS {
        if *k == low {
            return (*short).to_string();
        }
    }
    low.chars()
        .take(3)
        .collect::<String>()
        .to_ascii_uppercase()
}

fn format_delta_summary(deltas: &[(String, i32)], max_items: usize) -> String {
    if deltas.is_empty() {
        return "—".to_string();
    }
    let mut parts = Vec::with_capacity(deltas.len().min(max_items + 1));
    for (k, v) in deltas.iter().take(max_items) {
        if *v > 0 {
            parts.push(format!("+{} {}", v, short_stat_code(k)));
        } else if *v < 0 {
            parts.push(format!("{} {}", v, short_stat_code(k)));
        }
    }
    if deltas.len() > max_items {
        parts.push(format!("+{} khác", deltas.len() - max_items));
    }
    if parts.is_empty() {
        "—".to_string()
    } else {
        parts.join(", ")
    }
}

fn persist_progress(app: &BalancerApp) {
    let _ = save_progress_state(&app.state.build_name, &app.progress_state);
}

fn toggle_manual_talent(
    app: &mut BalancerApp,
    norm_key: &str,
    want_taken: bool,
    shrine_dirty: &mut bool,
) {
    if norm_key.is_empty() {
        return;
    }
    if want_taken {
        if app.state.manual_acquired_talents.insert(norm_key.to_string()) {
            *shrine_dirty = true;
        }
    } else if app.state.manual_acquired_talents.remove(norm_key) {
        *shrine_dirty = true;
    }
}

fn mark_power_done(
    app: &mut BalancerApp,
    plan: &ProgressPlan,
    power: i32,
    is_shrine: bool,
    prog_dirty: &mut bool,
) -> String {
    app.progress_state.completed_powers.insert(power);
    app.progress_state.expanded_powers.remove(&power);
    if is_shrine {
        app.progress_state.shrine_done = true;
    }
    if let Some(next_step) = plan.steps.iter().find(|s| {
        !s.is_after_p20
            && s.power > power
            && !app.progress_state.completed_powers.contains(&s.power)
    }) {
        app.progress_state.expanded_powers.insert(next_step.power);
    } else if let Some(any_left) = plan.steps.iter().find(|s| {
        !s.is_after_p20 && !app.progress_state.completed_powers.contains(&s.power)
    }) {
        app.progress_state.expanded_powers.insert(any_left.power);
    }
    *prog_dirty = true;
    if is_shrine {
        format!("Đã hoàn thành Shrine of Order (P{})!", power)
    } else {
        format!("Đã xong Power {}!", power)
    }
}

fn reset_progress_run(app: &mut BalancerApp, prog_dirty: &mut bool, shrine_dirty: &mut bool) {
    app.progress_state.completed_powers.clear();
    app.progress_state.shrine_done = false;
    app.progress_state.expanded_powers.clear();
    app.progress_state.show_done_collapsed = false;
    app.progress_state.show_deck_for.clear();
    app.progress_state.stat_popover_power = None;
    if !app.state.manual_acquired_talents.is_empty() {
        app.state.manual_acquired_talents.clear();
        *shrine_dirty = true;
    }
    *prog_dirty = true;
}

// ---------------------------------------------------------------------------
// Vector icon painters (zero missing Unicode glyphs on Windows / Segoe UI)
// ---------------------------------------------------------------------------

fn paint_checklist_icon(ui: &mut egui::Ui, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let s = Stroke::new(1.3_f32, color);
    for row in 0..3 {
        let y = rect.top() + (row as f32 + 0.5) * (rect.height() / 3.0);
        let box_r = Rect::from_center_size(Pos2::new(rect.left() + 3.0, y), Vec2::splat(3.5));
        p.rect_stroke(box_r, Rounding::same(0.5), Stroke::new(1.0_f32, color));
        p.line_segment(
            [Pos2::new(rect.left() + 6.5, y), Pos2::new(rect.right() - 1.0, y)],
            s,
        );
    }
}

fn paint_chevron(ui: &mut egui::Ui, expanded: bool, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    let c = r.center();
    let pts = if expanded {
        vec![
            Pos2::new(c.x - 3.5, c.y - 2.0),
            Pos2::new(c.x + 3.5, c.y - 2.0),
            Pos2::new(c.x, c.y + 3.0),
        ]
    } else {
        vec![
            Pos2::new(c.x - 2.0, c.y - 3.5),
            Pos2::new(c.x + 3.0, c.y),
            Pos2::new(c.x - 2.0, c.y + 3.5),
        ]
    };
    ui.painter()
        .add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn paint_rarity_diamond(ui: &mut egui::Ui, rarity: &str, tp: &ThemePalette, size: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let c = r.center();
    let rad = size * 0.36;
    let pts = vec![
        Pos2::new(c.x, c.y - rad),
        Pos2::new(c.x + rad, c.y),
        Pos2::new(c.x, c.y + rad),
        Pos2::new(c.x - rad, c.y),
    ];
    let col = rarity_color(rarity, tp);
    let low = rarity.trim().to_ascii_lowercase();
    if low == "rare" || low == "advanced" || low == "mantra" {
        ui.painter()
            .add(Shape::convex_polygon(pts, col, Stroke::NONE));
    } else {
        ui.painter()
            .add(Shape::closed_line(pts, Stroke::new(1.1_f32, col)));
    }
}

fn paint_mantra_star(ui: &mut egui::Ui, size: f32, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let c = r.center();
    let outer = size * 0.44;
    let inner = size * 0.16;
    let mut pts = Vec::with_capacity(8);
    for i in 0..8 {
        let angle = (i as f32) * std::f32::consts::FRAC_PI_4 - std::f32::consts::FRAC_PI_2;
        let rad = if i % 2 == 0 { outer } else { inner };
        pts.push(Pos2::new(c.x + angle.cos() * rad, c.y + angle.sin() * rad));
    }
    ui.painter()
        .add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn paint_checkmark(ui: &mut egui::Ui, size: f32, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let pts = vec![
        Pos2::new(r.left() + size * 0.16, r.center().y + size * 0.02),
        Pos2::new(r.left() + size * 0.42, r.bottom() - size * 0.2),
        Pos2::new(r.right() - size * 0.14, r.top() + size * 0.2),
    ];
    p.add(Shape::line(pts, Stroke::new(1.6_f32, color)));
}

fn paint_spinner(ui: &mut egui::Ui, size: f32, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    let c = r.center();
    let rad = size * 0.36;
    let p = ui.painter();
    for i in 0..6 {
        let a = t * 5.2 + i as f32 * (std::f32::consts::TAU / 6.0);
        let alpha = ((i + 1) as f32 / 6.0 * 255.0) as u8;
        let dot = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
        p.circle_filled(
            Pos2::new(c.x + a.cos() * rad, c.y + a.sin() * rad),
            (size * 0.1).max(1.2),
            dot,
        );
    }
    ui.ctx().request_repaint();
}

fn small_pill(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32, border: Color32) {
    Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(2.0))
        .inner_margin(Margin::symmetric(4.0, 0.5))
        .show(ui, |ui| {
            ui.label(rt_bold(text, 8.5, fg));
        });
}

// ---------------------------------------------------------------------------
// Public Entry Point
// ---------------------------------------------------------------------------

pub fn draw_sidebar(app: &mut BalancerApp, ui: &mut egui::Ui) {
    let tp = pal();
    let db = shrine::talents_db();
    let target_mantras: Vec<String> = app
        .mantras
        .iter()
        .filter(|m| app.state.get_item(m).selected)
        .map(|m| m.name.clone())
        .collect();

    let plan = build_progress_plan(
        &app.state.imported_talents,
        &target_mantras,
        &app.state.scanned_talents,
        &app.state.manual_acquired_talents,
        db,
        app.state.has_pre_shrine,
        &app.state.pre_shrine_stats,
        &app.state.post_shrine_stats,
        &app.state.final_stats,
        app.state.shrine_power.clamp(1, 20),
        &app.progress_state,
    );

    let mut prog_dirty = false;
    let mut shrine_dirty = false;
    let mut pending_toast: Option<String> = None;

    let full_w = ui.available_width().max(260.0);
    ui.set_max_width(full_w);
    ui.spacing_mut().item_spacing.y = 0.0;

    // 1) Dark Emerald Banner: icon + "Progress" + tabs Plan | Talents | Live | Me + ×
    draw_banner(app, ui, &tp, &mut prog_dirty);

    // 2) Pale amber info strip
    Frame::none()
        .fill(banner_amber_bg(&tp))
        .stroke(Stroke::new(1.0_f32, tp.accent_warn.linear_multiply(0.45)))
        .inner_margin(Margin::symmetric(9.0, 5.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Ước tính thứ tự Power & xác suất rút thẻ — kết hợp dán ảnh OCR offline.",
                    )
                    .size(9.8)
                    .color(tp.accent_warn),
                )
                .wrap(),
            );
        });

    // 3) Summary Strip: X% pre-shrine | Y% all talents | taken/total taken | Z Aces + Reset
    draw_summary_strip(app, ui, &tp, &plan, &mut prog_dirty, &mut shrine_dirty, &mut pending_toast);

    wiki_divider(ui, &tp);

    // 4) Active Tab Body
    ui.add_space(4.0);
    let body_w = ui.available_width().max(240.0);
    ScrollArea::vertical()
        .id_salt(("progress_sidebar_scroll", app.progress_state.active_tab as u8))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(body_w);
            ui.set_max_width(body_w);
            Frame::none()
                .inner_margin(Margin::symmetric(6.0, 4.0))
                .show(ui, |ui| {
                    let inner_w = (body_w - 12.0).max(220.0);
                    ui.set_width(inner_w);
                    ui.set_max_width(inner_w);
                    ui.spacing_mut().item_spacing.y = 7.0;

                    match app.progress_state.active_tab {
                        ProgressTab::Plan => draw_plan_tab(
                            app,
                            ui,
                            &tp,
                            &plan,
                            inner_w,
                            &mut prog_dirty,
                            &mut shrine_dirty,
                            &mut pending_toast,
                        ),
                        ProgressTab::Next => {
                            let effective_owned = build_effective_owned(app, db);
                            let post_effective = if !app.state.post_shrine_stats.is_empty() {
                                &app.state.post_shrine_stats
                            } else {
                                &app.state.final_stats
                            };
                            let next_plan = build_next_plan(
                                &app.state.imported_talents,
                                &effective_owned,
                                db,
                                app.state.has_pre_shrine,
                                &app.state.pre_shrine_stats,
                                post_effective,
                                &app.progress_state.my_stats,
                                app.progress_state.shrine_done,
                                app.shrine_cfg.filter_non_power,
                            );
                            draw_next_tab(
                                app,
                                ui,
                                &tp,
                                &next_plan,
                                inner_w,
                                &mut prog_dirty,
                                &mut shrine_dirty,
                                &mut pending_toast,
                            );
                        }
                        ProgressTab::Talents => draw_talents_tab(
                            app,
                            ui,
                            &tp,
                            &plan,
                            &target_mantras,
                            inner_w,
                            &mut prog_dirty,
                            &mut shrine_dirty,
                        ),
                        ProgressTab::Live => draw_live_tab(
                            app,
                            ui,
                            &tp,
                            &plan,
                            inner_w,
                            &mut prog_dirty,
                            &mut pending_toast,
                        ),
                        ProgressTab::Me => draw_me_tab(
                            app,
                            ui,
                            &tp,
                            db,
                            inner_w,
                            &mut prog_dirty,
                            &mut shrine_dirty,
                            &mut pending_toast,
                        ),
                    }
                });
            ui.add_space(10.0);
        });

    // 5) Floating dark #171C1A Power Stat-Sheet Popover
    if let Some(pop_power) = app.progress_state.stat_popover_power {
        draw_stat_popover(app, ui.ctx(), &plan, pop_power, &mut prog_dirty);
    }

    if shrine_dirty {
        app.persist_shrine_progress();
    }
    if prog_dirty {
        persist_progress(app);
    }
    if let Some(msg) = pending_toast {
        app.show_toast(msg);
    }
}

// ---------------------------------------------------------------------------
// Shell: Banner + Summary Strip
// ---------------------------------------------------------------------------

fn draw_banner(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    prog_dirty: &mut bool,
) {
    Frame::none()
        .fill(DARK_SHEET_BG)
        .stroke(Stroke::new(1.0_f32, tp.border_outer))
        .inner_margin(Margin::symmetric(8.0, 6.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 5.0;

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                paint_checklist_icon(ui, 14.0, DARK_SHEET_TEXT);
                ui.label(rt_bold("Progress", 12.5, DARK_SHEET_TEXT));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if ui
                        .add(
                            egui::Button::new(rt_bold("×", 13.0, DARK_SHEET_MUTED))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::splat(20.0)),
                        )
                        .on_hover_text("Ẩn khung Progress")
                        .clicked()
                    {
                        app.show_progress_sidebar = false;
                    }
                });
            });

            // Horizontal tab strip: Plan | Next | Talents | Live | Me
            let tabs = [
                (ProgressTab::Plan, "Plan"),
                (ProgressTab::Next, "Next"),
                (ProgressTab::Talents, "Talents"),
                (ProgressTab::Live, "Live"),
                (ProgressTab::Me, "Me"),
            ];
            let avail = ui.available_width().max(200.0);
            let gap = 3.0;
            let btn_w = ((avail - gap * (tabs.len() as f32 - 1.0)) / tabs.len() as f32).max(40.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (tab, label) in tabs {
                    let active = app.progress_state.active_tab == tab;
                    let fill = if active {
                        tp.accent_pos
                    } else {
                        DARK_SHEET_ROW
                    };
                    let fg = if active {
                        DARK_SHEET_TEXT
                    } else {
                        DARK_SHEET_MUTED
                    };
                    let border = if active {
                        DARK_SHEET_POS
                    } else {
                        DARK_SHEET_BORDER
                    };
                    if ui
                        .add_sized(
                            [btn_w, 22.0],
                            egui::Button::new(rt_bold(label, 9.8, fg))
                                .fill(fill)
                                .stroke(Stroke::new(1.0_f32, border))
                                .rounding(Rounding::same(tp.rounding)),
                        )
                        .clicked()
                        && app.progress_state.active_tab != tab
                    {
                        app.progress_state.active_tab = tab;
                        *prog_dirty = true;
                    }
                }
            });
        });
}

fn draw_summary_strip(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    plan: &ProgressPlan,
    prog_dirty: &mut bool,
    shrine_dirty: &mut bool,
    pending_toast: &mut Option<String>,
) {
    Frame::none()
        .fill(tp.bg_input)
        .inner_margin(Margin::symmetric(8.0, 5.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let left_w = (ui.available_width() - 48.0).max(160.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, 0.0),
                    Layout::left_to_right(Align::Center).with_main_wrap(true),
                    |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(7.0, 2.0);
                        ui.label(rt_bold(
                            format!("{:.0}% pre-shrine", plan.pre_shrine_pct.clamp(0.0, 100.0)),
                            9.8,
                            odds_color(plan.pre_shrine_pct, tp),
                        ));
                        ui.label(RichText::new("|").size(9.5).color(tp.divider));
                        ui.label(rt_bold(
                            format!("{:.0}% all talents", plan.all_talents_pct.clamp(0.0, 100.0)),
                            9.8,
                            odds_color(plan.all_talents_pct, tp),
                        ));
                        ui.label(RichText::new("|").size(9.5).color(tp.divider));
                        ui.label(
                            RichText::new(format!(
                                "{}/{} taken",
                                plan.taken_count, plan.total_card_talents
                            ))
                            .size(9.8)
                            .color(tp.text_main),
                        );
                        ui.label(RichText::new("|").size(9.5).color(tp.divider));
                        ui.label(rt_bold(
                            format!("{} Aces", plan.aces),
                            9.8,
                            tp.accent_warn,
                        ));
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(rt_bold("Reset", 9.0, tp.accent_neg))
                                .fill(tp.bg_card)
                                .stroke(Stroke::new(1.0_f32, tp.border_inner))
                                .rounding(Rounding::same(tp.rounding))
                                .min_size(Vec2::new(38.0, 19.0)),
                        )
                        .on_hover_text("Đặt lại các Power đã hoàn thành, Shrine done và tick tay")
                        .clicked()
                    {
                        reset_progress_run(app, prog_dirty, shrine_dirty);
                        *pending_toast = Some("Đã đặt lại tiến độ Progress!".to_string());
                    }
                });
            });
        });
}

// ---------------------------------------------------------------------------
// Tab 1: Plan
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn draw_plan_tab(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    plan: &ProgressPlan,
    inner_w: f32,
    prog_dirty: &mut bool,
    shrine_dirty: &mut bool,
    pending_toast: &mut Option<String>,
) {
    // Sub-header: From Power X + Load stats / Edit link -> Me tab
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(rt_bold(
            format!("From Power {}", plan.current_power.clamp(0, 20)),
            11.0,
            tp.text_main,
        ));
        if app.progress_state.shrine_done {
            small_pill(ui, "Shrine done", tp.bg_pos, tp.accent_pos, tp.accent_pos);
        } else if plan.has_pre_shrine {
            small_pill(
                ui,
                &format!("Shrine P{}", plan.shrine_power),
                tp.bg_warn,
                tp.accent_warn,
                tp.accent_warn.linear_multiply(0.6),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let link_txt = if app.progress_state.my_stats.is_empty() {
                "Load stats"
            } else {
                "Edit"
            };
            if ui
                .add(
                    egui::Button::new(rt_bold(link_txt, 10.0, tp.accent_info))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(0.0, 18.0)),
                )
                .on_hover_text("Mở tab Me để nhập hoặc dán chỉ số hiện tại")
                .clicked()
            {
                app.progress_state.active_tab = ProgressTab::Me;
                *prog_dirty = true;
            }
        });
    });

    if plan.steps.is_empty() {
        Frame::none()
            .fill(tp.bg_input)
            .stroke(Stroke::new(1.0_f32, tp.border_inner))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Chưa có lộ trình Power. Hãy import build từ link hoặc .json để xem kế hoạch từng Power.",
                        )
                        .size(10.5)
                        .color(tp.text_muted),
                    )
                    .wrap(),
                );
            });
        return;
    }

    // Track whether we auto-expanded `is_next` this session (so collapsing it sticks).
    let auto_flag_id = ui.id().with(("progress_auto_done_key", &app.state.build_name));
    let auto_already_seeded = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(auto_flag_id).unwrap_or(false));
    if !auto_already_seeded && app.progress_state.expanded_powers.is_empty() {
        if let Some(next_step) = plan.steps.iter().find(|s| s.is_next) {
            app.progress_state.expanded_powers.insert(next_step.power);
        }
        ui.ctx()
            .data_mut(|d| d.insert_temp(auto_flag_id, true));
    }

    let done_steps: Vec<&PowerStep> = plan
        .steps
        .iter()
        .filter(|s| s.done && !s.is_after_p20)
        .collect();
    let active_steps: Vec<&PowerStep> = plan
        .steps
        .iter()
        .filter(|s| !s.done || s.is_after_p20)
        .collect();

    // Collapsed done group: > N done
    if !done_steps.is_empty() {
        let expanded_done = app.progress_state.show_done_collapsed;
        Frame::none()
            .fill(tp.bg_input)
            .stroke(Stroke::new(1.0_f32, tp.divider))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::symmetric(8.0, 5.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let resp = ui
                    .horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        paint_chevron(ui, expanded_done, tp.text_muted);
                        paint_checkmark(ui, 11.0, tp.accent_pos);
                        ui.label(rt_bold(
                            format!("{} done", done_steps.len()),
                            10.2,
                            tp.text_muted,
                        ));
                    })
                    .response
                    .interact(Sense::click());
                if resp.clicked() {
                    app.progress_state.show_done_collapsed = !expanded_done;
                    *prog_dirty = true;
                }
                if expanded_done {
                    ui.add_space(4.0);
                    wiki_divider(ui, tp);
                    ui.add_space(3.0);
                    for s in &done_steps {
                        let is_open = app.progress_state.expanded_powers.contains(&s.power);
                        draw_done_step_row(
                            app,
                            ui,
                            tp,
                            plan,
                            s,
                            is_open,
                            inner_w - 18.0,
                            prog_dirty,
                            shrine_dirty,
                            pending_toast,
                        );
                    }
                }
            });
    }

    // Active / upcoming power rows (P1..=P20 + After P20)
    for step in active_steps {
        let is_open = app.progress_state.expanded_powers.contains(&step.power);
        draw_power_step_card(
            app,
            ui,
            tp,
            plan,
            step,
            is_open,
            inner_w,
            prog_dirty,
            shrine_dirty,
            pending_toast,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_done_step_row(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    plan: &ProgressPlan,
    step: &PowerStep,
    is_open: bool,
    row_w: f32,
    prog_dirty: &mut bool,
    shrine_dirty: &mut bool,
    pending_toast: &mut Option<String>,
) {
    let delta_txt = format_delta_summary(&step.stat_deltas, 3);
    let hdr_resp = ui
        .horizontal(|ui| {
            ui.set_max_width(row_w);
            ui.spacing_mut().item_spacing.x = 5.0;
            paint_chevron(ui, is_open, tp.text_dim);
            paint_checkmark(ui, 11.0, tp.accent_pos);
            ui.label(rt_bold(format!("P{}", step.power), 10.2, tp.accent_pos));
            if step.is_shrine {
                small_pill(ui, "Shrine", tp.bg_warn, tp.accent_warn, tp.divider);
            }
            ui.add(
                egui::Label::new(RichText::new(delta_txt).size(9.5).color(tp.text_dim)).truncate(),
            );
        })
        .response
        .interact(Sense::click());
    if hdr_resp.clicked() {
        if is_open {
            app.progress_state.expanded_powers.remove(&step.power);
        } else {
            app.progress_state.expanded_powers.insert(step.power);
        }
        *prog_dirty = true;
    }
    if is_open {
        Frame::none()
            .fill(tp.bg_card)
            .stroke(Stroke::new(1.0_f32, tp.divider))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::same(6.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                draw_step_body(
                    app,
                    ui,
                    tp,
                    plan,
                    step,
                    (row_w - 14.0).max(180.0),
                    prog_dirty,
                    shrine_dirty,
                    pending_toast,
                );
            });
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_power_step_card(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    plan: &ProgressPlan,
    step: &PowerStep,
    is_open: bool,
    card_w: f32,
    prog_dirty: &mut bool,
    shrine_dirty: &mut bool,
    pending_toast: &mut Option<String>,
) {
    let border_col = if step.is_next {
        tp.accent_pos
    } else if step.is_shrine {
        tp.accent_warn
    } else {
        tp.border_inner
    };
    let hdr_bg = if step.is_next {
        tp.bg_pos
    } else if step.is_shrine {
        banner_amber_bg(tp)
    } else {
        tp.bg_input
    };
    let fill = if is_open { tp.bg_card } else { hdr_bg };
    let title = if step.is_after_p20 {
        "After P20".to_string()
    } else if step.is_shrine {
        format!("P{} · Shrine of Order", step.power)
    } else {
        format!("P{}", step.power)
    };
    let delta_preview = if step.is_after_p20 {
        format!("{} thẻ / {} mantra", step.picks.len(), step.mantras.len())
    } else {
        format_delta_summary(&step.stat_deltas, 3)
    };

    Frame::none()
        .fill(fill)
        .stroke(Stroke::new(if step.is_next { 1.4_f32 } else { 1.0_f32 }, border_col))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(0.0, 0.0))
        .show(ui, |ui| {
            ui.set_width(card_w);
            ui.spacing_mut().item_spacing.y = 0.0;

            // Clickable header strip
            Frame::none()
                .fill(hdr_bg)
                .inner_margin(Margin::symmetric(8.0, 6.0))
                .show(ui, |ui| {
                    ui.set_width((card_w - 16.0).max(180.0));
                    let resp = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            paint_chevron(ui, is_open, if step.is_next { tp.accent_pos } else { tp.text_muted });
                            ui.label(rt_bold(
                                title,
                                10.8,
                                if step.is_next {
                                    tp.accent_pos
                                } else if step.is_shrine {
                                    tp.accent_warn
                                } else {
                                    tp.text_main
                                },
                            ));
                            if step.is_next {
                                small_pill(ui, "NEXT", tp.header_bg, DARK_SHEET_TEXT, tp.border_outer);
                            }
                            let right_reserve = if step.is_after_p20 { 10.0 } else { 52.0 };
                            let avail_delta = (ui.available_width() - right_reserve).max(40.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(avail_delta, 14.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(delta_preview)
                                                .size(9.5)
                                                .color(tp.text_muted),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                            if !step.is_after_p20 && !step.picks.is_empty() {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!("{} thẻ", step.picks.len()))
                                            .size(9.2)
                                            .color(tp.text_dim),
                                    );
                                });
                            }
                        })
                        .response
                        .interact(Sense::click());
                    if resp.clicked() {
                        if is_open {
                            app.progress_state.expanded_powers.remove(&step.power);
                        } else {
                            app.progress_state.expanded_powers.insert(step.power);
                        }
                        *prog_dirty = true;
                    }
                });

            if is_open {
                wiki_divider(ui, tp);
                Frame::none()
                    .fill(tp.bg_card)
                    .inner_margin(Margin::symmetric(8.0, 7.0))
                    .show(ui, |ui| {
                        let body_w = (card_w - 16.0).max(180.0);
                        ui.set_width(body_w);
                        ui.set_max_width(body_w);
                        ui.spacing_mut().item_spacing.y = 6.0;
                        draw_step_body(
                            app,
                            ui,
                            tp,
                            plan,
                            step,
                            body_w,
                            prog_dirty,
                            shrine_dirty,
                            pending_toast,
                        );
                    });
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn draw_step_body(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    plan: &ProgressPlan,
    step: &PowerStep,
    body_w: f32,
    prog_dirty: &mut bool,
    shrine_dirty: &mut bool,
    pending_toast: &mut Option<String>,
) {
    // 1) Stats row + Stats popover button
    if !step.is_after_p20 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(rt_bold("Stats", 9.8, tp.text_muted));
            let stat_line = format_delta_summary(&step.stat_deltas, 6);
            let txt_w = (ui.available_width() - 56.0).max(70.0);
            ui.allocate_ui_with_layout(
                Vec2::new(txt_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_max_width(txt_w);
                    ui.add(
                        egui::Label::new(RichText::new(stat_line).size(10.0).color(tp.text_main))
                            .wrap(),
                    );
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let pop_open = app.progress_state.stat_popover_power == Some(step.power);
                if ui
                    .add(flat_btn(
                        rt_bold(
                            "Stats",
                            9.3,
                            if pop_open {
                                DARK_SHEET_TEXT
                            } else {
                                tp.text_main
                            },
                        ),
                        if pop_open { DARK_SHEET_BG } else { tp.bg_input },
                        tp.border_outer,
                        tp.rounding,
                    ))
                    .on_hover_text("Mở bảng chỉ số chi tiết (BODY / MIND / WEAPONS / ELEMENTS)")
                    .clicked()
                {
                    app.progress_state.stat_popover_power = if pop_open {
                        None
                    } else {
                        Some(step.power)
                    };
                    *prog_dirty = true;
                }
            });
        });
    }

    // 2) Mantra rows (soft lavender tint #ECE7F5, purple 4-point star, optional pre pill)
    if !step.mantras.is_empty() {
        let m_bg = mantra_tint_bg(tp);
        let m_purple = mantra_purple(tp);
        for m in &step.mantras {
            Frame::none()
                .fill(m_bg)
                .stroke(Stroke::new(1.0_f32, m_purple.linear_multiply(0.35)))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::symmetric(7.0, 4.0))
                .show(ui, |ui| {
                    ui.set_width((body_w - 14.0).max(160.0));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        paint_mantra_star(ui, 12.0, m_purple);
                        ui.label(rt_bold("Mantra", 9.0, m_purple));
                        ui.add(
                            egui::Label::new(rt_bold(&m.name, 10.0, tp.text_main)).truncate(),
                        );
                        if m.is_pre {
                            small_pill(
                                ui,
                                "pre",
                                tp.bg_warn,
                                tp.accent_warn,
                                tp.accent_warn.linear_multiply(0.55),
                            );
                        }
                        if let Some(dp) = m.draw_power {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("P{}", dp))
                                        .size(9.0)
                                        .color(tp.text_muted),
                                );
                            });
                        }
                    });
                });
        }
    }

    // 3) Pick priority list (bordered box for top picks, fallback picks below)
    if !step.picks.is_empty() {
        ui.label(rt_bold("Pick", 9.8, tp.text_muted));
        let top_picks: Vec<&PlanCardPick> = step.picks.iter().filter(|p| p.is_top).collect();
        let fallback_picks: Vec<&PlanCardPick> = step.picks.iter().filter(|p| !p.is_top).collect();

        if !top_picks.is_empty() {
            Frame::none()
                .fill(tp.bg_input)
                .stroke(Stroke::new(1.0_f32, tp.border_outer.linear_multiply(0.65)))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::symmetric(6.0, 5.0))
                .show(ui, |ui| {
                    ui.set_width((body_w - 14.0).max(160.0));
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for pick in top_picks {
                        draw_pick_row(app, ui, tp, pick, true, body_w - 18.0, shrine_dirty);
                    }
                });
        }

        if !fallback_picks.is_empty() {
            ui.spacing_mut().item_spacing.y = 3.0;
            for pick in fallback_picks {
                draw_pick_row(app, ui, tp, pick, false, body_w - 4.0, shrine_dirty);
            }
        }
    }

    // 4) Foretell row (at Shrine step)
    if step.is_shrine && !step.foretell.is_empty() {
        Frame::none()
            .fill(banner_amber_bg(tp))
            .stroke(Stroke::new(1.0_f32, tp.accent_warn.linear_multiply(0.5)))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::symmetric(7.0, 5.0))
            .show(ui, |ui| {
                ui.set_width((body_w - 14.0).max(160.0));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 2.0);
                    ui.label(rt_bold("Foretell:", 9.5, tp.accent_warn));
                    ui.label(
                        RichText::new(step.foretell.join(", "))
                            .size(9.8)
                            .color(tp.text_main),
                    );
                });
            });
    }

    // 5) Chance reroll rows
    if !step.chance_picks.is_empty() {
        ui.label(rt_bold("Chance", 9.8, tp.text_muted));
        for pick in &step.chance_picks {
            let mut checked = pick.taken;
            let row_resp = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if ui.checkbox(&mut checked, "").changed() {
                    toggle_manual_talent(app, &pick.norm_key, checked, shrine_dirty);
                }
                paint_rarity_diamond(ui, &pick.rarity, tp, 10.0);
                let txt_w = (ui.available_width() - 78.0).max(60.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(txt_w, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_max_width(txt_w);
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{} for a reroll pick", pick.name))
                                    .size(9.6)
                                    .color(if pick.taken { tp.text_dim } else { tp.text_main }),
                            )
                            .wrap(),
                        );
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let kc = if pick.knowledge_cost > 0 {
                        pick.knowledge_cost
                    } else if pick.rarity.eq_ignore_ascii_case("rare")
                        || pick.rarity.eq_ignore_ascii_case("advanced")
                    {
                        10
                    } else {
                        5
                    };
                    ui.label(rt_bold(format!("{} Knowledge", kc), 8.8, tp.accent_warn));
                });
            });
            attach_pick_tooltip(row_resp.response, pick);
        }
    }

    // 6) Deck expandable row: > Deck N cards
    if !step.deck_cards.is_empty() {
        let deck_open = app.progress_state.show_deck_for.contains(&step.power);
        let deck_hdr = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                paint_chevron(ui, deck_open, tp.text_muted);
                ui.label(rt_bold("Deck", 9.6, tp.text_muted));
                ui.label(
                    RichText::new(format!("{} cards", step.deck_cards.len()))
                        .size(9.3)
                        .color(tp.text_dim),
                );
            })
            .response
            .interact(Sense::click());
        if deck_hdr.clicked() {
            if deck_open {
                app.progress_state.show_deck_for.remove(&step.power);
            } else {
                app.progress_state.show_deck_for.insert(step.power);
            }
            *prog_dirty = true;
        }
        if deck_open {
            Frame::none()
                .fill(tp.bg_input)
                .stroke(Stroke::new(1.0_f32, tp.divider))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::symmetric(6.0, 4.0))
                .show(ui, |ui| {
                    ui.set_width((body_w - 14.0).max(160.0));
                    ScrollArea::vertical()
                        .id_salt(("progress_deck", step.power))
                        .max_height(150.0)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for (name, rarity) in &step.deck_cards {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    paint_rarity_diamond(ui, rarity, tp, 9.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(name)
                                                .size(9.3)
                                                .color(tp.text_main),
                                        )
                                        .truncate(),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(rarity)
                                                .size(8.4)
                                                .color(rarity_color(rarity, tp)),
                                        );
                                    });
                                });
                            }
                        });
                });
        }
    }

    // 7) Missing before shrine checklist + Shrine anyway (N missing) button
    if step.is_shrine && !plan.missing_before_shrine.is_empty() {
        Frame::none()
            .fill(tp.bg_neg)
            .stroke(Stroke::new(1.0_f32, tp.accent_neg.linear_multiply(0.6)))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::symmetric(7.0, 6.0))
            .show(ui, |ui| {
                ui.set_width((body_w - 14.0).max(160.0));
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(rt_bold(
                    format!(
                        "Missing before shrine ({})",
                        plan.missing_before_shrine.len()
                    ),
                    9.8,
                    tp.accent_neg,
                ));
                for pick in &plan.missing_before_shrine {
                    let mut checked = pick.taken;
                    let resp = ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if ui.checkbox(&mut checked, "").changed() {
                            toggle_manual_talent(app, &pick.norm_key, checked, shrine_dirty);
                        }
                        paint_rarity_diamond(ui, &pick.rarity, tp, 10.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&pick.name).size(9.6).color(tp.text_main),
                            )
                            .truncate(),
                        );
                    });
                    attach_pick_tooltip(resp.response, pick);
                }

                if !app.progress_state.shrine_done {
                    ui.add_space(3.0);
                    if ui
                        .add_sized(
                            [ui.available_width(), 24.0],
                            egui::Button::new(rt_bold(
                                format!(
                                    "Shrine anyway ({} missing)",
                                    plan.missing_before_shrine.len()
                                ),
                                10.0,
                                DARK_SHEET_TEXT,
                            ))
                            .fill(SHRINE_ANYWAY_BG)
                            .stroke(Stroke::new(1.0_f32, SHRINE_ANYWAY_BORDER))
                            .rounding(Rounding::same(tp.rounding)),
                        )
                        .on_hover_text("Đánh dấu đã qua Shrine of Order dù còn thiếu thẻ pre-shrine")
                        .clicked()
                    {
                        app.progress_state.shrine_done = true;
                        let msg = mark_power_done(app, plan, step.power, true, prog_dirty);
                        *pending_toast = Some(msg);
                    }
                }
            });
    }

    // 8) Done with P<N> / Undo P<N> button
    if !step.is_after_p20 {
        if !step.done {
            if ui
                .add_sized(
                    [body_w, 25.0],
                    egui::Button::new(rt_bold(
                        format!("Done with P{}", step.power),
                        10.2,
                        DARK_SHEET_TEXT,
                    ))
                    .fill(DARK_SHEET_BG)
                    .stroke(Stroke::new(1.0_f32, tp.border_outer))
                    .rounding(Rounding::same(tp.rounding)),
                )
                .clicked()
            {
                let msg = mark_power_done(app, plan, step.power, step.is_shrine, prog_dirty);
                *pending_toast = Some(msg);
            }
        } else {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(flat_btn(
                            RichText::new(format!("Undo P{}", step.power))
                                .size(9.3)
                                .color(tp.text_muted),
                            tp.bg_input,
                            tp.border_inner,
                            tp.rounding,
                        ))
                        .clicked()
                    {
                        app.progress_state.completed_powers.remove(&step.power);
                        if step.is_shrine {
                            app.progress_state.shrine_done = false;
                        }
                        *prog_dirty = true;
                    }
                });
            });
        }
    }
}

fn draw_pick_row(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    pick: &PlanCardPick,
    emphasized: bool,
    row_w: f32,
    shrine_dirty: &mut bool,
) {
    let mut checked = pick.taken;
    let resp = ui.horizontal(|ui| {
        ui.set_max_width(row_w);
        ui.spacing_mut().item_spacing.x = 5.0;
        if ui.checkbox(&mut checked, "").changed() {
            toggle_manual_talent(app, &pick.norm_key, checked, shrine_dirty);
        }
        paint_rarity_diamond(ui, &pick.rarity, tp, 10.5);
        let right_reserve = 46.0;
        let name_w = (ui.available_width() - right_reserve).max(60.0);
        ui.allocate_ui_with_layout(
            Vec2::new(name_w, 0.0),
            Layout::left_to_right(Align::Center).with_main_wrap(false),
            |ui| {
                let mut rt = if emphasized {
                    rt_bold(&pick.name, 9.9, if pick.taken { tp.text_dim } else { tp.text_main })
                } else {
                    RichText::new(&pick.name)
                        .size(9.5)
                        .color(if pick.taken { tp.text_dim } else { tp.text_muted })
                };
                if pick.taken {
                    rt = rt.strikethrough();
                }
                ui.add(egui::Label::new(rt).truncate());
                if pick.is_pre {
                    small_pill(
                        ui,
                        "pre",
                        tp.bg_warn,
                        tp.accent_warn,
                        tp.accent_warn.linear_multiply(0.5),
                    );
                }
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(odds) = pick.odds_pct {
                let col = if pick.taken {
                    tp.accent_pos
                } else {
                    odds_color(odds, tp)
                };
                ui.label(rt_bold(format!("{:.0}%", odds.clamp(0.0, 100.0)), 9.3, col));
            }
        });
    });
    attach_pick_tooltip(resp.response, pick);
}

fn attach_pick_tooltip(resp: egui::Response, pick: &PlanCardPick) {
    resp.on_hover_ui(|ui| {
        ui.set_max_width(280.0);
        ui.label(rt_bold(&pick.name, 11.0, pal().text_main));
        let mut meta = Vec::new();
        if !pick.rarity.is_empty() {
            meta.push(pick.rarity.clone());
        }
        if !pick.category.is_empty() {
            meta.push(pick.category.clone());
        }
        if pick.is_pre {
            meta.push("Pre-Shrine".to_string());
        }
        if !meta.is_empty() {
            ui.label(RichText::new(meta.join(" · ")).size(9.5).color(pal().text_muted));
        }
        if !pick.req_summary.is_empty() {
            ui.label(RichText::new(format!("Req: {}", pick.req_summary)).size(9.5).color(pal().accent_info));
        }
        if let Some(odds) = pick.odds_pct {
            ui.label(
                RichText::new(format!("Xác suất rút ước tính: {:.0}%", odds))
                    .size(9.5)
                    .color(odds_color(odds, &pal())),
            );
        }
        if pick.knowledge_cost > 0 {
            ui.label(
                RichText::new(format!("Shrine of Chance: {} Knowledge", pick.knowledge_cost))
                    .size(9.5)
                    .color(pal().accent_warn),
            );
        }
        if !pick.desc.trim().is_empty() {
            ui.add_space(3.0);
            ui.add(egui::Label::new(RichText::new(&pick.desc).size(9.6).color(pal().text_main)).wrap());
        }
    });
}

// ---------------------------------------------------------------------------
// Dark #171C1A Power Stat-Sheet Popover
// ---------------------------------------------------------------------------

fn draw_stat_popover(
    app: &mut BalancerApp,
    ctx: &egui::Context,
    plan: &ProgressPlan,
    power: i32,
    prog_dirty: &mut bool,
) {
    let Some(step) = plan.steps.iter().find(|s| s.power == power) else {
        app.progress_state.stat_popover_power = None;
        *prog_dirty = true;
        return;
    };

    let delta_map: BTreeMap<String, i32> = step
        .stat_deltas
        .iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), *v))
        .collect();

    let mut close_it = false;
    let screen = ctx.screen_rect();
    let default_x = (screen.right() - 722.0).max(16.0);
    let default_y = (screen.center().y - 185.0).max(40.0);
    Window::new(format!("Power {} Stats", power))
        .id(egui::Id::new("progress_stat_sheet_popover"))
        .order(Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .movable(true)
        .constrain(true)
        .title_bar(false)
        .default_width(308.0)
        .default_pos(Pos2::new(default_x, default_y))
        .frame(
            Frame::none()
                .fill(DARK_SHEET_BG)
                .stroke(Stroke::new(1.5_f32, DARK_SHEET_BORDER))
                .rounding(Rounding::same(3.0))
                .inner_margin(Margin::same(10.0)),
        )
        .show(ctx, |ui| {
            ui.set_width(290.0);
            ui.spacing_mut().item_spacing.y = 7.0;

            ui.horizontal(|ui| {
                ui.label(rt_bold(
                    if step.is_after_p20 {
                        "Final Stats".to_string()
                    } else {
                        format!("Power {} Stat Sheet", step.power)
                    },
                    12.0,
                    DARK_SHEET_TEXT,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(rt_bold("×", 13.0, DARK_SHEET_MUTED))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::splat(20.0)),
                        )
                        .clicked()
                    {
                        close_it = true;
                    }
                    ui.label(
                        RichText::new(format!("{} / 330 pts", step.points_total))
                            .size(9.8)
                            .color(DARK_SHEET_POS),
                    );
                });
            });

            let line_r = ui.available_width().max(200.0);
            let (sep, _) = ui.allocate_exact_size(Vec2::new(line_r, 1.0), Sense::hover());
            ui.painter().rect_filled(sep, Rounding::ZERO, DARK_SHEET_BORDER);

            ui.columns(2, |cols| {
                draw_stat_sheet_group(
                    &mut cols[0],
                    "BODY",
                    &[("STR", "strength"), ("FTD", "fortitude"), ("AGI", "agility")],
                    &step.total_stats,
                    &delta_map,
                );
                cols[0].add_space(6.0);
                draw_stat_sheet_group(
                    &mut cols[0],
                    "MIND",
                    &[
                        ("INT", "intelligence"),
                        ("WLP", "willpower"),
                        ("CHA", "charisma"),
                    ],
                    &step.total_stats,
                    &delta_map,
                );

                draw_stat_sheet_group(
                    &mut cols[1],
                    "WEAPONS",
                    &[("LHT", "light"), ("MED", "medium"), ("HVY", "heavy")],
                    &step.total_stats,
                    &delta_map,
                );
                cols[1].add_space(6.0);
                draw_stat_sheet_group(
                    &mut cols[1],
                    "ELEMENTS",
                    &[
                        ("FLM", "flamecharm"),
                        ("FRO", "frostdraw"),
                        ("THD", "thundercall"),
                        ("GAL", "galebreathe"),
                        ("SHD", "shadowcast"),
                        ("IRN", "ironsing"),
                        ("BLD", "bloodrend"),
                    ],
                    &step.total_stats,
                    &delta_map,
                );
            });

            ui.label(
                RichText::new("Nhấn Esc hoặc × để đóng")
                    .size(8.8)
                    .color(DARK_SHEET_MUTED),
            );
        });

    if close_it {
        app.progress_state.stat_popover_power = None;
        *prog_dirty = true;
    }
}

fn draw_stat_sheet_group(
    ui: &mut egui::Ui,
    heading: &str,
    items: &[(&str, &str)],
    totals: &BTreeMap<String, i32>,
    deltas: &BTreeMap<String, i32>,
) {
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.label(rt_bold(heading, 9.2, DARK_SHEET_MUTED));
    for (short, key) in items {
        let cur = totals.get(*key).copied().unwrap_or(0);
        let d = deltas.get(*key).copied().unwrap_or(0);
        Frame::none()
            .fill(DARK_SHEET_ROW)
            .stroke(Stroke::new(1.0_f32, DARK_SHEET_BORDER.linear_multiply(0.75)))
            .rounding(Rounding::same(2.0))
            .inner_margin(Margin::symmetric(6.0, 2.5))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(rt_bold(*short, 9.5, DARK_SHEET_MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if d > 0 {
                            ui.label(rt_bold(format!("+{}", d), 9.2, DARK_SHEET_POS));
                        } else if d < 0 {
                            ui.label(rt_bold(format!("{}", d), 9.2, Color32::from_rgb(230, 128, 120)));
                        }
                        ui.label(rt_bold(format!("{}", cur), 9.8, DARK_SHEET_TEXT));
                    });
                });
            });
    }
}

// ---------------------------------------------------------------------------
// Tab 2: Next (Optimal Stat Increment Planner)
// ---------------------------------------------------------------------------

fn build_effective_owned(app: &BalancerApp, db: &[shrine::TalentDef]) -> BTreeSet<String> {
    let mut owned = BTreeSet::new();
    for raw in &app.state.manual_acquired_talents {
        let nk = normalize_talent_key(raw);
        if !nk.is_empty() {
            owned.insert(nk);
        }
    }
    for raw in &app.state.scanned_talents {
        let nk = normalize_talent_key(raw);
        if !nk.is_empty() {
            owned.insert(nk);
        }
        if let Some((matched, _)) = fuzzy_match_talent(
            raw,
            db,
            &app.state.imported_talents,
            app.shrine_cfg.fuzzy_threshold,
        ) {
            let mk = normalize_talent_key(&matched);
            if !mk.is_empty() {
                owned.insert(mk);
            }
        }
    }
    owned
}

#[allow(clippy::too_many_arguments)]
fn draw_next_tab(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    next_plan: &NextPlan,
    inner_w: f32,
    prog_dirty: &mut bool,
    shrine_dirty: &mut bool,
    pending_toast: &mut Option<String>,
) {
    let est_power = estimate_power(&app.progress_state.my_stats);
    let stats_sum: i32 = app.progress_state.my_stats.values().copied().sum();

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(rt_bold(
            format!("From Power {}", est_power),
            10.8,
            tp.text_main,
        ));
        ui.label(
            RichText::new(format!("({} pts)", stats_sum))
                .size(9.2)
                .color(tp.text_dim),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(rt_bold("Edit stats", 9.6, tp.accent_info))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(0.0, 18.0)),
                )
                .on_hover_text("Mở tab Me để chỉnh chỉ số hiện tại")
                .clicked()
            {
                app.progress_state.active_tab = ProgressTab::Me;
                *prog_dirty = true;
            }
        });
    });

    // 1) Ready now chips
    if !next_plan.ready_now.is_empty() {
        Frame::none()
            .fill(tp.bg_pos)
            .stroke(Stroke::new(1.0_f32, tp.accent_pos.linear_multiply(0.75)))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::symmetric(8.0, 6.0))
            .show(ui, |ui| {
                let cw = (inner_w - 16.0).max(160.0);
                ui.set_width(cw);
                ui.spacing_mut().item_spacing.y = 5.0;
                ui.label(rt_bold(
                    format!("Sẵn sàng lấy ngay ({})", next_plan.ready_now.len()),
                    10.2,
                    tp.accent_pos,
                ));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for name in &next_plan.ready_now {
                        let resp = ui
                            .add(
                                egui::Button::new(rt_bold(name, 9.2, tp.accent_pos))
                                    .fill(tp.bg_card)
                                    .stroke(Stroke::new(1.0_f32, tp.accent_pos.linear_multiply(0.65)))
                                    .rounding(Rounding::same(2.0))
                                    .min_size(Vec2::new(0.0, 20.0)),
                            )
                            .on_hover_text("Đủ chỉ số và talent điều kiện — bấm để đánh dấu đã lấy");
                        if resp.clicked() {
                            let nk = normalize_talent_key(name);
                            toggle_manual_talent(app, &nk, true, shrine_dirty);
                            *pending_toast = Some(format!("Đã đánh dấu lấy: {}", name));
                        }
                    }
                });
            });
    }

    // 2) Pre-Shrine optimal steps
    let show_pre = app.state.has_pre_shrine && !app.progress_state.shrine_done;
    if show_pre && !next_plan.pre_shrine_steps.is_empty() {
        draw_next_steps_section(
            app,
            ui,
            tp,
            "Lộ trình Pre-Shrine",
            &next_plan.pre_shrine_steps,
            true,
            inner_w,
            prog_dirty,
            pending_toast,
        );
    }

    // 3) Post-Shrine optimal steps
    if !next_plan.post_shrine_steps.is_empty() {
        draw_next_steps_section(
            app,
            ui,
            tp,
            "Lộ trình Post-Shrine",
            &next_plan.post_shrine_steps,
            false,
            inner_w,
            prog_dirty,
            pending_toast,
        );
    }

    // 4) Closest unlocks
    if show_pre && !next_plan.closest_pre.is_empty() {
        draw_closest_section(ui, tp, "Sắp mở khóa nhất (Pre-Shrine)", &next_plan.closest_pre, inner_w);
    }
    if !next_plan.closest_post.is_empty() {
        draw_closest_section(ui, tp, "Sắp mở khóa nhất (Post-Shrine)", &next_plan.closest_post, inner_w);
    }

    if next_plan.ready_now.is_empty()
        && (!show_pre || next_plan.pre_shrine_steps.is_empty())
        && next_plan.post_shrine_steps.is_empty()
        && (!show_pre || next_plan.closest_pre.is_empty())
        && next_plan.closest_post.is_empty()
    {
        Frame::none()
            .fill(tp.bg_input)
            .stroke(Stroke::new(1.0_f32, tp.border_inner))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width((inner_w - 20.0).max(160.0));
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Không còn bước tăng chỉ số cần thiết — đã mở hết talent khả thi hoặc chưa import build.",
                        )
                        .size(10.0)
                        .color(tp.text_muted),
                    )
                    .wrap(),
                );
            });
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_next_steps_section(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    heading: &str,
    steps: &[NextStep],
    is_pre: bool,
    inner_w: f32,
    prog_dirty: &mut bool,
    pending_toast: &mut Option<String>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(rt_bold(
            format!("{} ({})", heading, steps.len()),
            10.2,
            if is_pre { tp.accent_warn } else { tp.text_main },
        ));
    });

    for (idx, step) in steps.iter().enumerate() {
        let is_first = idx == 0;
        let inc_parts: Vec<String> = step
            .increments
            .iter()
            .map(|inc| {
                let delta = (inc.to - inc.from).max(0);
                format!("+{} {} ({}→{})", delta, inc.short, inc.from, inc.to)
            })
            .collect();
        let inc_summary = if inc_parts.is_empty() {
            "0 pts (đủ stat)".to_string()
        } else {
            inc_parts.join(" · ")
        };

        let border_col = if is_first && is_pre {
            tp.accent_warn
        } else if is_first {
            tp.accent_pos
        } else {
            tp.border_inner
        };

        Frame::none()
            .fill(tp.bg_card)
            .stroke(Stroke::new(if is_first { 1.3_f32 } else { 1.0_f32 }, border_col))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::symmetric(8.0, 6.0))
            .show(ui, |ui| {
                let cw = (inner_w - 16.0).max(160.0);
                ui.set_width(cw);
                ui.spacing_mut().item_spacing.y = 4.0;

                ui.horizontal(|ui| {
                    let left_w = (cw - 62.0).max(80.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_max_width(left_w);
                            ui.add(
                                egui::Label::new(rt_bold(
                                    &inc_summary,
                                    9.8,
                                    if step.is_pre_shrine {
                                        tp.accent_warn
                                    } else {
                                        tp.text_main
                                    },
                                ))
                                .wrap(),
                            );
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        small_pill(
                            ui,
                            &format!("+{} pts", step.point_cost),
                            if step.point_cost == 0 {
                                tp.bg_pos
                            } else {
                                tp.bg_input
                            },
                            if step.point_cost == 0 {
                                tp.accent_pos
                            } else {
                                tp.text_main
                            },
                            tp.border_inner,
                        );
                    });
                });

                if !step.unlocked_talents.is_empty() {
                    for (ti, tname) in step.unlocked_talents.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            paint_rarity_diamond(
                                ui,
                                if ti == 0 { "Rare" } else { "Common" },
                                tp,
                                9.5,
                            );
                            ui.add(
                                egui::Label::new(
                                    if ti == 0 {
                                        rt_bold(tname, 9.6, tp.text_main)
                                    } else {
                                        RichText::new(tname).size(9.4).color(tp.accent_pos)
                                    },
                                )
                                .wrap(),
                            );
                            if ti > 0 {
                                small_pill(
                                    ui,
                                    "free",
                                    tp.bg_pos,
                                    tp.accent_pos,
                                    tp.accent_pos.linear_multiply(0.55),
                                );
                            }
                        });
                    }
                }

                if ui
                    .add_sized(
                        [cw, 22.0],
                        egui::Button::new(rt_bold("Áp dụng bước này", 9.6, DARK_SHEET_TEXT))
                            .fill(if is_first { DARK_SHEET_BG } else { tp.accent_pos })
                            .stroke(Stroke::new(1.0_f32, tp.border_outer))
                            .rounding(Rounding::same(tp.rounding)),
                    )
                    .on_hover_text("Ghi các chỉ số của bước này vào tab Me và lưu cục bộ")
                    .clicked()
                {
                    for inc in &step.increments {
                        app.progress_state
                            .my_stats
                            .insert(inc.stat.clone(), inc.to.clamp(0, 100));
                    }
                    *prog_dirty = true;
                    *pending_toast = Some(format!("Đã áp dụng bước: {}", inc_summary));
                }
            });
    }
}

fn draw_closest_section(
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    heading: &str,
    items: &[ClosestUnlock],
    inner_w: f32,
) {
    Frame::none()
        .fill(tp.bg_card)
        .stroke(Stroke::new(1.0_f32, tp.border_inner))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(0.0, 0.0))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.spacing_mut().item_spacing.y = 0.0;

            Frame::none()
                .fill(tp.bg_input)
                .inner_margin(Margin::symmetric(8.0, 5.0))
                .show(ui, |ui| {
                    ui.set_width((inner_w - 16.0).max(160.0));
                    ui.label(rt_bold(
                        format!("{} ({})", heading, items.len()),
                        10.0,
                        tp.text_main,
                    ));
                });

            wiki_divider(ui, tp);

            Frame::none()
                .inner_margin(Margin::symmetric(7.0, 5.0))
                .show(ui, |ui| {
                    let row_w = (inner_w - 14.0).max(160.0);
                    ui.set_width(row_w);
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (idx, item) in items.iter().enumerate() {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.5;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                paint_rarity_diamond(ui, &item.rarity, tp, 10.0);
                                let name_w = (row_w - 92.0).max(70.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(name_w, 0.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(rt_bold(
                                                &item.name,
                                                9.6,
                                                if item.feasible_in_build {
                                                    tp.text_main
                                                } else {
                                                    tp.text_dim
                                                },
                                            ))
                                            .truncate(),
                                        );
                                    },
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if !item.missing_summary.is_empty() {
                                        ui.label(rt_bold(
                                            &item.missing_summary,
                                            9.0,
                                            if item.feasible_in_build {
                                                tp.accent_warn
                                            } else {
                                                tp.accent_neg
                                            },
                                        ));
                                    } else {
                                        ui.label(rt_bold(
                                            format!("+{} pts", item.missing_pts),
                                            9.0,
                                            tp.accent_warn,
                                        ));
                                    }
                                });
                            });
                            if !item.missing_prereqs.is_empty() || !item.feasible_in_build {
                                ui.horizontal_wrapped(|ui| {
                                    ui.add_space(15.0);
                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 2.0);
                                    if !item.missing_prereqs.is_empty() {
                                        ui.label(
                                            RichText::new(format!(
                                                "Cần: {}",
                                                item.missing_prereqs.join(", ")
                                            ))
                                            .size(8.8)
                                            .color(tp.accent_warn),
                                        );
                                    }
                                    if !item.feasible_in_build {
                                        ui.label(
                                            RichText::new("Vượt cap build")
                                                .size(8.6)
                                                .color(tp.accent_neg),
                                        );
                                    }
                                });
                            }
                        });
                        if idx + 1 < items.len() {
                            wiki_divider(ui, tp);
                        }
                    }
                });
        });
}

// ---------------------------------------------------------------------------
// Tab 3: Talents
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn draw_talents_tab(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    plan: &ProgressPlan,
    target_mantras: &[String],
    inner_w: f32,
    prog_dirty: &mut bool,
    shrine_dirty: &mut bool,
) {
    let mantra_total = target_mantras.len();
    let mantra_done = target_mantras
        .iter()
        .filter(|m| {
            app.progress_state
                .obtained_mantras
                .contains(&normalize_talent_key(m))
        })
        .count();

    // Top sort toggles: Riskiest | Unlock + Mantra X/Y badge
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new("Sắp xếp:").size(9.8).color(tp.text_muted));
        if mantra_total > 0 {
            small_pill(
                ui,
                &format!("Mantra {}/{}", mantra_done, mantra_total),
                mantra_tint_bg(tp),
                mantra_purple(tp),
                mantra_purple(tp).linear_multiply(0.45),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (mode, label) in [
                (ProgressTalentSort::Unlock, "Unlock"),
                (ProgressTalentSort::Riskiest, "Riskiest"),
            ] {
                let active = app.progress_state.talents_sort == mode;
                if ui
                    .add(flat_btn(
                        rt_bold(
                            label,
                            9.6,
                            if active { DARK_SHEET_TEXT } else { tp.text_main },
                        ),
                        if active { DARK_SHEET_BG } else { tp.bg_input },
                        if active { tp.border_outer } else { tp.border_inner },
                        tp.rounding,
                    ))
                    .clicked()
                    && app.progress_state.talents_sort != mode
                {
                    app.progress_state.talents_sort = mode;
                    *prog_dirty = true;
                }
            }
        });
    });

    let sort_mode = app.progress_state.talents_sort;

    let mut before_rows = plan.before_shrine_talents.clone();
    sort_talent_rows(&mut before_rows, sort_mode);
    if !before_rows.is_empty() {
        draw_talent_section(
            app,
            ui,
            tp,
            "Before shrine",
            &before_rows,
            plan.before_shrine_knowledge,
            inner_w,
            false,
            prog_dirty,
            shrine_dirty,
        );
    }

    let mut after_rows = plan.after_shrine_talents.clone();
    sort_talent_rows(&mut after_rows, sort_mode);
    if !after_rows.is_empty() {
        draw_talent_section(
            app,
            ui,
            tp,
            "After shrine",
            &after_rows,
            plan.after_shrine_knowledge,
            inner_w,
            false,
            prog_dirty,
            shrine_dirty,
        );
    }

    let mut have_rows = plan.have_talents.clone();
    sort_talent_rows(&mut have_rows, ProgressTalentSort::Unlock);
    if !have_rows.is_empty() {
        draw_talent_section(
            app,
            ui,
            tp,
            "Have",
            &have_rows,
            0,
            inner_w,
            true,
            prog_dirty,
            shrine_dirty,
        );
    }

    if !plan.after_p20_names.is_empty() {
        Frame::none()
            .fill(tp.bg_input)
            .stroke(Stroke::new(1.0_f32, tp.border_inner))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::symmetric(8.0, 6.0))
            .show(ui, |ui| {
                ui.set_width((inner_w - 16.0).max(160.0));
                ui.horizontal(|ui| {
                    ui.label(rt_bold(
                        format!("After P20  {}", plan.after_p20_names.len()),
                        10.2,
                        tp.text_main,
                    ));
                    if plan.after_p20_knowledge > 0 {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(rt_bold(
                                format!("{} Knowledge", plan.after_p20_knowledge),
                                9.2,
                                tp.accent_warn,
                            ));
                        });
                    }
                });
                ui.add_space(3.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(plan.after_p20_names.join(", "))
                            .size(9.5)
                            .color(tp.text_muted),
                    )
                    .wrap(),
                );
            });
    }

    if !plan.not_from_cards.is_empty() {
        Frame::none()
            .fill(tp.bg_input)
            .stroke(Stroke::new(1.0_f32, tp.divider))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::symmetric(8.0, 6.0))
            .show(ui, |ui| {
                ui.set_width((inner_w - 16.0).max(160.0));
                ui.label(rt_bold(
                    format!("Not from cards  {}", plan.not_from_cards.len()),
                    10.2,
                    tp.text_muted,
                ));
                ui.add_space(3.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(plan.not_from_cards.join(", "))
                            .size(9.4)
                            .color(tp.text_dim),
                    )
                    .wrap(),
                );
            });
    }

    if before_rows.is_empty()
        && after_rows.is_empty()
        && have_rows.is_empty()
        && plan.after_p20_names.is_empty()
        && plan.not_from_cards.is_empty()
    {
        ui.label(
            RichText::new("Chưa có talent/mantra nào trong build hiện tại.")
                .size(10.5)
                .color(tp.text_muted),
        );
    }
}

fn sort_talent_rows(rows: &mut [ProgressTalentRow], mode: ProgressTalentSort) {
    match mode {
        ProgressTalentSort::Riskiest => {
            rows.sort_by(|a, b| {
                b.no_draw
                    .cmp(&a.no_draw)
                    .then_with(|| a.odds_pct.total_cmp(&b.odds_pct))
                    .then_with(|| a.unlock_min.cmp(&b.unlock_min))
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
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_talent_section(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    title: &str,
    rows: &[ProgressTalentRow],
    knowledge_total: i32,
    inner_w: f32,
    is_have: bool,
    prog_dirty: &mut bool,
    shrine_dirty: &mut bool,
) {
    Frame::none()
        .fill(tp.bg_card)
        .stroke(Stroke::new(1.0_f32, tp.border_inner))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(0.0, 0.0))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.spacing_mut().item_spacing.y = 0.0;

            Frame::none()
                .fill(if is_have { tp.bg_pos } else { tp.bg_input })
                .inner_margin(Margin::symmetric(8.0, 5.0))
                .show(ui, |ui| {
                    ui.set_width((inner_w - 16.0).max(160.0));
                    ui.horizontal(|ui| {
                        ui.label(rt_bold(
                            format!("{}  {}", title, rows.len()),
                            10.4,
                            if is_have { tp.accent_pos } else { tp.text_main },
                        ));
                        if knowledge_total > 0 {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(rt_bold(
                                    format!("{} Knowledge", knowledge_total),
                                    9.2,
                                    tp.accent_warn,
                                ));
                            });
                        }
                    });
                });

            wiki_divider(ui, tp);

            Frame::none()
                .inner_margin(Margin::symmetric(7.0, 5.0))
                .show(ui, |ui| {
                    let row_w = (inner_w - 14.0).max(160.0);
                    ui.set_width(row_w);
                    ui.spacing_mut().item_spacing.y = 5.0;
                    for (idx, row) in rows.iter().enumerate() {
                        draw_talent_row(app, ui, tp, row, row_w, is_have, prog_dirty, shrine_dirty);
                        if idx + 1 < rows.len() {
                            wiki_divider(ui, tp);
                        }
                    }
                });
        });
}

#[allow(clippy::too_many_arguments)]
fn draw_talent_row(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    row: &ProgressTalentRow,
    row_w: f32,
    is_have: bool,
    prog_dirty: &mut bool,
    shrine_dirty: &mut bool,
) {
    let mantra_obtained = row.is_mantra
        && app
            .progress_state
            .obtained_mantras
            .contains(&row.norm_key);
    let mut checked = if row.is_mantra {
        mantra_obtained
    } else {
        row.taken
    };
    let strike_done = is_have || mantra_obtained;
    let resp = ui.vertical(|ui| {
        ui.set_max_width(row_w);
        ui.spacing_mut().item_spacing.y = 2.0;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let cb_resp = ui.checkbox(&mut checked, "");
            if cb_resp.changed() {
                if row.is_mantra {
                    if !row.norm_key.is_empty() {
                        if checked {
                            if app
                                .progress_state
                                .obtained_mantras
                                .insert(row.norm_key.clone())
                            {
                                *prog_dirty = true;
                            }
                        } else if app.progress_state.obtained_mantras.remove(&row.norm_key) {
                            *prog_dirty = true;
                        }
                    }
                } else if row.from_scan && !row.from_manual && !checked {
                    // OCR-scanned entry: cannot uncheck scan from manual set directly.
                } else {
                    toggle_manual_talent(app, &row.norm_key, checked, shrine_dirty);
                }
            }
            if !row.is_mantra && row.from_scan && !row.from_manual {
                cb_resp.on_hover_text("Đã khớp từ danh sách quét OCR (xóa trong tab Talents chính nếu cần)");
            } else if row.is_mantra {
                cb_resp.on_hover_text("Đánh dấu Mantra đã lấy (lưu riêng trong progress_state.json)");
            }

            if row.is_mantra {
                paint_mantra_star(ui, 11.0, mantra_purple(tp));
            } else {
                paint_rarity_diamond(ui, &row.rarity, tp, 10.5);
            }

            let right_reserve = if row.is_mantra { 88.0 } else { 42.0 };
            let name_w = (ui.available_width() - right_reserve).max(70.0);
            ui.allocate_ui_with_layout(
                Vec2::new(name_w, 0.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let mut name_rt = rt_bold(
                        &row.name,
                        9.9,
                        if strike_done { tp.text_muted } else { tp.text_main },
                    );
                    if strike_done {
                        name_rt = name_rt.strikethrough();
                    }
                    ui.add(egui::Label::new(name_rt).truncate());
                },
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if row.is_mantra {
                    if row.no_draw {
                        ui.label(rt_bold("No draw", 9.0, tp.accent_neg));
                    } else {
                        ui.label(rt_bold(
                            format!("Mantra · P{}", row.unlock_min),
                            9.0,
                            mantra_purple(tp),
                        ));
                    }
                } else {
                    let pct = row.odds_pct.clamp(0.0, 100.0);
                    ui.label(rt_bold(
                        format!("{:.0}%", pct),
                        9.4,
                        if is_have { tp.accent_pos } else { odds_color(pct, tp) },
                    ));
                }
            });
        });

        // Sub-line for talent rows: unlock window + Chance Knowledge note + horizontal bar
        if !row.is_mantra {
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                let window_txt = if row.unlock_min == row.unlock_max {
                    format!("P{}", row.unlock_min)
                } else {
                    format!("P{} to P{}", row.unlock_min, row.unlock_max)
                };
                ui.label(RichText::new(window_txt).size(8.8).color(tp.text_dim));
                if row.knowledge_cost > 0 && !is_have {
                    ui.label(
                        RichText::new(format!("· {} Knowledge", row.knowledge_cost))
                            .size(8.8)
                            .color(tp.accent_warn),
                    );
                }
                if row.from_scan {
                    small_pill(ui, "OCR", tp.bg_pos, tp.accent_pos, tp.divider);
                }
                let bar_w = (ui.available_width() - 4.0).clamp(38.0, 110.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (bar_r, _) =
                        ui.allocate_exact_size(Vec2::new(bar_w, 5.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(bar_r, Rounding::same(2.0), tp.divider);
                    let pct = (row.odds_pct / 100.0).clamp(0.0, 1.0);
                    if pct > 0.01 {
                        let fill_r = Rect::from_min_max(
                            bar_r.min,
                            Pos2::new(bar_r.left() + bar_r.width() * pct, bar_r.bottom()),
                        );
                        let bc = if is_have {
                            tp.accent_pos
                        } else {
                            odds_color(row.odds_pct, tp)
                        };
                        p.rect_filled(fill_r, Rounding::same(2.0), bc);
                    }
                });
            });
        }
    });

    resp.response.on_hover_ui(|ui| {
        ui.set_max_width(290.0);
        ui.label(rt_bold(&row.name, 11.0, tp.text_main));
        let mut meta = vec![row.rarity.clone()];
        if !row.category.is_empty() {
            meta.push(row.category.clone());
        }
        meta.push(if row.is_pre {
            "Pre-Shrine".to_string()
        } else {
            "Post-Shrine".to_string()
        });
        ui.label(RichText::new(meta.join(" · ")).size(9.4).color(tp.text_muted));
        if !row.req_summary.is_empty() {
            ui.label(
                RichText::new(format!("Req: {}", row.req_summary))
                    .size(9.4)
                    .color(tp.accent_info),
            );
        }
        if !row.is_mantra {
            ui.label(
                RichText::new(format!(
                    "Cửa sổ: P{}–P{} · {} hand(s) · {:.0}%",
                    row.unlock_min, row.unlock_max, row.hands, row.odds_pct
                ))
                .size(9.4)
                .color(odds_color(row.odds_pct, tp)),
            );
        } else if row.no_draw {
            ui.label(
                RichText::new("Không tìm thấy slot rút mantra phù hợp.")
                    .size(9.4)
                    .color(tp.accent_neg),
            );
        }
        if !row.desc.trim().is_empty() {
            ui.add_space(3.0);
            ui.add(egui::Label::new(RichText::new(&row.desc).size(9.5).color(tp.text_main)).wrap());
        }
    });
}

// ---------------------------------------------------------------------------
// Tab 4: Live (Native Screen Scan & TAKE Overlay + Offline Image OCR)
// ---------------------------------------------------------------------------

fn draw_live_tab(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    plan: &ProgressPlan,
    inner_w: f32,
    prog_dirty: &mut bool,
    pending_toast: &mut Option<String>,
) {
    let has_imgs = !app.shrine_ui.pending_images.is_empty();
    let busy_ocr = app.shrine_ui.ocr_loading || app.shrine_ui.img_loading;
    let has_monitors = !app.available_monitors.is_empty();

    // Native Screen Scan & TAKE Overlay card
    Frame::none()
        .fill(tp.bg_card)
        .stroke(Stroke::new(1.0_f32, tp.border_outer))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::same(8.0))
        .show(ui, |ui| {
            let cw = (inner_w - 16.0).max(160.0);
            ui.set_width(cw);
            ui.spacing_mut().item_spacing.y = 6.0;

            ui.label(rt_bold("Screen Scan & TAKE Overlay", 10.4, tp.text_main));

            // Monitor selector + Refresh button
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let selected_idx = if has_monitors {
                    app.progress_state
                        .selected_monitor
                        .min(app.available_monitors.len() - 1)
                } else {
                    0
                };
                let selected_label = if let Some(m) = app.available_monitors.get(selected_idx) {
                    format!(
                        "#{} · {} ({}x{}){}",
                        m.index + 1,
                        m.name,
                        m.width,
                        m.height,
                        if m.is_primary { " [chính]" } else { "" }
                    )
                } else {
                    "Không tìm thấy màn hình".to_string()
                };
                let combo_w = (cw - 66.0).max(100.0);
                egui::ComboBox::from_id_salt("progress_monitor_combo")
                    .width(combo_w)
                    .selected_text(RichText::new(selected_label).size(9.4).color(tp.text_main))
                    .show_ui(ui, |ui| {
                        for (i, m) in app.available_monitors.iter().enumerate() {
                            let lbl = format!(
                                "#{} · {} ({}x{}){}",
                                m.index + 1,
                                m.name,
                                m.width,
                                m.height,
                                if m.is_primary { " [chính]" } else { "" }
                            );
                            if ui
                                .selectable_label(app.progress_state.selected_monitor == i, lbl)
                                .clicked()
                                && app.progress_state.selected_monitor != i
                            {
                                app.progress_state.selected_monitor = i;
                                *prog_dirty = true;
                            }
                        }
                    });
                if ui
                    .add(flat_btn(
                        RichText::new("Làm mới").size(9.3).color(tp.text_main),
                        tp.bg_input,
                        tp.border_inner,
                        tp.rounding,
                    ))
                    .on_hover_text("Cập nhật lại danh sách màn hình")
                    .clicked()
                {
                    let before = app.progress_state.selected_monitor;
                    app.refresh_monitors();
                    if app.progress_state.selected_monitor != before {
                        *prog_dirty = true;
                    }
                }
            });

            // Prominent dark emerald Scan button
            if ui
                .add_enabled(
                    !app.screen_scan_loading && has_monitors,
                    egui::Button::new(rt_bold(
                        if app.screen_scan_loading {
                            "Đang quét màn hình..."
                        } else {
                            "Quét màn hình (Scan)"
                        },
                        10.2,
                        DARK_SHEET_TEXT,
                    ))
                    .fill(DARK_SHEET_BG)
                    .stroke(Stroke::new(1.0_f32, tp.border_outer))
                    .rounding(Rounding::same(tp.rounding))
                    .min_size(Vec2::new(cw, 27.0)),
                )
                .on_hover_text("Chụp màn hình đã chọn và chạy WinRT OCR native để vẽ khung TAKE")
                .clicked()
            {
                app.start_screen_scan();
            }

            if app.screen_scan_loading {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    paint_spinner(ui, 13.0, tp.accent_pos);
                    ui.label(
                        RichText::new("Đang chụp màn hình & chạy WinRT OCR native...")
                            .size(9.4)
                            .color(tp.text_main),
                    );
                });
            }

            if let Some(err) = app.screen_scan_error.clone() {
                if draw_dismissible_error(ui, tp, &err, cw) {
                    app.screen_scan_error = None;
                }
            }

            // Overlay checkbox
            if ui
                .checkbox(
                    &mut app.progress_state.overlay_enabled,
                    rt_bold("Hiện khung TAKE đè lên game", 9.8, tp.text_main),
                )
                .changed()
            {
                *prog_dirty = true;
                if !app.progress_state.overlay_enabled {
                    app.overlay.hide();
                } else if !app.last_scan_matches.is_empty() {
                    if let Some(mon) = app
                        .available_monitors
                        .get(app.progress_state.selected_monitor)
                        .or_else(|| app.available_monitors.first())
                    {
                        app.overlay
                            .show_markers(mon.clone(), app.last_scan_matches.clone());
                    }
                }
            }

            // Compact overlay controls
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                if ui
                    .add(flat_btn(
                        rt_bold("Ẩn/hiện (Ctrl+E)", 9.4, tp.text_main),
                        tp.bg_input,
                        tp.border_inner,
                        tp.rounding,
                    ))
                    .on_hover_text("Bật/tắt hiển thị các khung TAKE hiện tại")
                    .clicked()
                {
                    app.overlay.toggle_visible();
                }
                if ui
                    .add(flat_btn(
                        RichText::new("Xóa khung").size(9.4).color(tp.accent_neg),
                        tp.bg_input,
                        tp.border_inner,
                        tp.rounding,
                    ))
                    .on_hover_text("Xóa toàn bộ khung TAKE đang vẽ trên màn hình")
                    .clicked()
                {
                    app.overlay.clear();
                    app.last_scan_matches.clear();
                }
            });

            // Status line: matched marker count + visible state + optional hotkey error
            let ov_vis = app.overlay.is_visible();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 2.0);
                let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                ui.painter().circle_filled(
                    dot_r.center(),
                    3.2,
                    if ov_vis { tp.accent_pos } else { tp.text_dim },
                );
                ui.label(
                    RichText::new(format!(
                        "Khớp: {} khung · Overlay: {}",
                        app.last_scan_matches.len(),
                        if ov_vis { "Đang hiện" } else { "Đang ẩn" }
                    ))
                    .size(9.2)
                    .color(tp.text_muted),
                );
            });

            if let Some(hk_err) = app.overlay.hotkey_status() {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("Phím tắt Ctrl+E lỗi: {}", hk_err))
                            .size(9.0)
                            .color(tp.accent_neg),
                    )
                    .wrap(),
                );
            }
        });

    // Honest Roblox display mode note
    Frame::none()
        .fill(banner_amber_bg(tp))
        .stroke(Stroke::new(1.0_f32, tp.accent_warn.linear_multiply(0.45)))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(8.0, 5.0))
        .show(ui, |ui| {
            ui.set_width((inner_w - 16.0).max(160.0));
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Để overlay hiện trên game, hãy để Roblox ở chế độ Windowed hoặc Borderless Fullscreen. Vẫn hỗ trợ Ctrl+V / kéo thả ảnh như cũ.",
                    )
                    .size(9.3)
                    .color(tp.accent_warn),
                )
                .wrap(),
            );
        });

    // Secondary Action Strip (Ctrl+V clipboard / image OCR / Pop out)
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);

        if ui
            .add_enabled(
                !app.shrine_ui.img_loading,
                flat_btn(
                    rt_bold("Dán ảnh (Ctrl+V)", 9.6, DARK_SHEET_TEXT),
                    DARK_SHEET_BG,
                    tp.border_outer,
                    tp.rounding,
                ),
            )
            .on_hover_text("Dán ảnh chụp từ clipboard (Win+Shift+S rồi Ctrl+V)")
            .clicked()
        {
            app.shrine_ui.start_clipboard_paste();
        }

        if ui
            .add_enabled(
                !app.progress_read_stats_loading && has_imgs,
                flat_btn(
                    rt_bold(
                        "Đọc Stats (OCR)",
                        9.6,
                        if has_imgs { tp.accent_pos } else { tp.text_dim },
                    ),
                    if has_imgs { tp.bg_pos } else { tp.bg_input },
                    if has_imgs {
                        tp.accent_pos.linear_multiply(0.7)
                    } else {
                        tp.border_inner
                    },
                    tp.rounding,
                ),
            )
            .on_hover_text("Chạy WinRT OCR native trên ảnh đang chờ để đọc chỉ số vào tab Me")
            .on_disabled_hover_text("Hãy dán ảnh bảng chỉ số (Ctrl+V) trước khi đọc Stats")
            .clicked()
        {
            app.start_progress_read_stats();
        }

        if ui
            .add_enabled(
                !busy_ocr && has_imgs,
                flat_btn(
                    rt_bold(
                        "Quét hand (OCR)",
                        9.6,
                        if has_imgs { tp.text_main } else { tp.text_dim },
                    ),
                    tp.bg_input,
                    tp.border_inner,
                    tp.rounding,
                ),
            )
            .on_hover_text("Quét tên các thẻ Talent trong ảnh bằng WinRT OCR native")
            .on_disabled_hover_text("Hãy dán ảnh thẻ Talent (Ctrl+V) trước khi quét hand")
            .clicked()
        {
            let imgs: Vec<Vec<u8>> = app
                .shrine_ui
                .pending_images
                .iter()
                .map(|p| p.full_png.clone())
                .collect();
            app.shrine_ui.ocr_loading = true;
            app.shrine_ui.ocr_error = None;
            app.shrine_ui.ocr_rx = Some(ocr::spawn_local_ocr_thread(imgs));
        }

        let pinned = app.progress_state.popout_on_top;
        if ui
            .add(flat_btn(
                rt_bold(
                    if pinned { "Pop out: ON" } else { "Pop out" },
                    9.6,
                    if pinned { DARK_SHEET_TEXT } else { tp.text_main },
                ),
                if pinned { tp.accent_pos } else { tp.bg_input },
                if pinned { tp.accent_pos } else { tp.border_inner },
                tp.rounding,
            ))
            .on_hover_text("Ghim cửa sổ luôn nổi trên Roblox")
            .clicked()
        {
            app.progress_state.popout_on_top = !pinned;
            *prog_dirty = true;
        }
    });

    // Loading spinner
    if app.shrine_ui.img_loading
        || app.shrine_ui.ocr_loading
        || app.progress_read_stats_loading
    {
        let label = if app.progress_read_stats_loading {
            "Đang đọc Stats bằng WinRT OCR..."
        } else if app.shrine_ui.ocr_loading {
            "Đang quét hand thẻ bằng WinRT OCR..."
        } else {
            "Đang tải ảnh từ clipboard..."
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            paint_spinner(ui, 14.0, tp.accent_pos);
            ui.label(RichText::new(label).size(9.8).color(tp.text_main));
        });
    }

    // Dismissible errors
    if let Some(err) = app.progress_read_stats_error.clone() {
        if draw_dismissible_error(ui, tp, &err, inner_w) {
            app.progress_read_stats_error = None;
        }
    }
    if let Some(err) = app.shrine_ui.ocr_error.clone() {
        if draw_dismissible_error(ui, tp, &err, inner_w) {
            app.shrine_ui.ocr_error = None;
        }
    }

    // Thumbnail previews
    if has_imgs {
        Frame::none()
            .fill(tp.bg_input)
            .stroke(Stroke::new(1.0_f32, tp.border_inner))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::symmetric(8.0, 6.0))
            .show(ui, |ui| {
                ui.set_width((inner_w - 16.0).max(160.0));
                ui.horizontal(|ui| {
                    ui.label(rt_bold(
                        format!("Ảnh đang chờ ({})", app.shrine_ui.pending_images.len()),
                        9.8,
                        tp.text_main,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(flat_btn(
                                RichText::new("Xóa ảnh").size(9.0).color(tp.accent_neg),
                                tp.bg_card,
                                tp.border_inner,
                                tp.rounding,
                            ))
                            .clicked()
                        {
                            app.shrine_ui.pending_images.clear();
                            app.shrine_ui.zoom_image_idx = None;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for pimg in &app.shrine_ui.pending_images {
                        Frame::none()
                            .fill(tp.bg_card)
                            .stroke(Stroke::new(1.0_f32, tp.divider))
                            .rounding(Rounding::same(2.0))
                            .inner_margin(Margin::same(3.0))
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    if let Some(tex) = &pimg.thumb {
                                        let [ow, oh] = pimg.orig_size;
                                        let (tw, th) = fit_thumb(ow as f32, oh as f32, 112.0, 72.0);
                                        ui.add(egui::Image::new((tex.id(), Vec2::new(tw, th))));
                                    }
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!(
                                                "{} ({}x{})",
                                                pimg.label, pimg.orig_size[0], pimg.orig_size[1]
                                            ))
                                            .size(8.4)
                                            .color(tp.text_dim),
                                        )
                                        .truncate(),
                                    );
                                });
                            });
                    }
                });
            });
    }

    // Dark #171C1A Active Power Card
    let active_step = plan
        .steps
        .iter()
        .find(|s| s.is_next)
        .or_else(|| plan.steps.iter().find(|s| !s.done && !s.is_after_p20));

    Frame::none()
        .fill(DARK_SHEET_BG)
        .stroke(Stroke::new(1.2_f32, DARK_SHEET_BORDER))
        .rounding(Rounding::same(tp.rounding + 1.0))
        .inner_margin(Margin::same(10.0))
        .show(ui, |ui| {
            ui.set_width((inner_w - 20.0).max(160.0));
            ui.spacing_mut().item_spacing.y = 6.0;

            if let Some(step) = active_step {
                ui.horizontal(|ui| {
                    ui.label(rt_bold(
                        format!("Power {}", step.power),
                        14.0,
                        DARK_SHEET_TEXT,
                    ));
                    if step.is_shrine {
                        small_pill(
                            ui,
                            "SHRINE",
                            Color32::from_rgb(84, 60, 22),
                            Color32::from_rgb(244, 206, 128),
                            Color32::from_rgb(168, 124, 52),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} / 330 pts", step.points_total))
                                .size(9.4)
                                .color(DARK_SHEET_MUTED),
                        );
                    });
                });

                ui.add(
                    egui::Label::new(
                        rt_bold(
                            format!("Stats {}", format_delta_summary(&step.stat_deltas, 6)),
                            10.2,
                            DARK_SHEET_POS,
                        ),
                    )
                    .wrap(),
                );

                if !step.picks.is_empty() {
                    let preview_names: Vec<&str> = step
                        .picks
                        .iter()
                        .take(3)
                        .map(|p| p.name.as_str())
                        .collect();
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Ưu tiên: {}", preview_names.join(" · ")))
                                .size(9.4)
                                .color(DARK_SHEET_MUTED),
                        )
                        .wrap(),
                    );
                }

                if ui
                    .add_sized(
                        [ui.available_width(), 26.0],
                        egui::Button::new(rt_bold(
                            format!("Done with P{}", step.power),
                            10.5,
                            DARK_SHEET_TEXT,
                        ))
                        .fill(tp.accent_pos)
                        .stroke(Stroke::new(1.0_f32, DARK_SHEET_POS))
                        .rounding(Rounding::same(tp.rounding)),
                    )
                    .clicked()
                {
                    let msg = mark_power_done(app, plan, step.power, step.is_shrine, prog_dirty);
                    *pending_toast = Some(msg);
                }
            } else {
                ui.label(rt_bold("Hoàn thành P1–P20!", 13.0, DARK_SHEET_POS));
                ui.label(
                    RichText::new("Tất cả Power đã được đánh dấu hoàn thành.")
                        .size(9.6)
                        .color(DARK_SHEET_MUTED),
                );
            }
        });
}

fn draw_dismissible_error(
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    err: &str,
    inner_w: f32,
) -> bool {
    let mut dismissed = false;
    Frame::none()
        .fill(tp.bg_neg)
        .stroke(Stroke::new(1.0_f32, tp.accent_neg))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(8.0, 5.0))
        .show(ui, |ui| {
            ui.set_width((inner_w - 16.0).max(160.0));
            ui.horizontal_top(|ui| {
                let msg_w = (ui.available_width() - 24.0).max(80.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(msg_w, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_max_width(msg_w);
                        ui.add(
                            egui::Label::new(
                                RichText::new(err).size(9.6).color(tp.accent_neg),
                            )
                            .wrap(),
                        );
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(rt_bold("×", 11.0, tp.accent_neg))
                                .fill(tp.bg_card)
                                .stroke(Stroke::new(1.0_f32, tp.accent_neg.linear_multiply(0.5)))
                                .min_size(Vec2::splat(18.0)),
                        )
                        .clicked()
                    {
                        dismissed = true;
                    }
                });
            });
        });
    dismissed
}

fn fit_thumb(w: f32, h: f32, max_w: f32, max_h: f32) -> (f32, f32) {
    if w <= 0.0 || h <= 0.0 {
        return (max_w, max_h);
    }
    let scale = (max_w / w).min(max_h / h).min(1.0);
    ((w * scale).max(16.0), (h * scale).max(16.0))
}

// ---------------------------------------------------------------------------
// Tab 4: Me
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn draw_me_tab(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    db: &[shrine::TalentDef],
    inner_w: f32,
    prog_dirty: &mut bool,
    shrine_dirty: &mut bool,
    pending_toast: &mut Option<String>,
) {
    // 1) Paste from game card
    Frame::none()
        .fill(tp.bg_card)
        .stroke(Stroke::new(1.0_f32, tp.border_inner))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::same(8.0))
        .show(ui, |ui| {
            let cw = (inner_w - 16.0).max(160.0);
            ui.set_width(cw);
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.horizontal(|ui| {
                ui.label(rt_bold("Paste from game", 10.6, tp.text_main));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("Saved locally")
                            .size(8.8)
                            .color(tp.text_dim),
                    );
                });
            });
            if ui
                .add_sized(
                    [cw, 76.0],
                    TextEdit::multiline(&mut app.progress_state.in_game_paste_text)
                        .desired_rows(4)
                        .hint_text("Dán stat/talent từ game..."),
                )
                .changed()
            {
                *prog_dirty = true;
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui
                    .add(flat_btn(
                        rt_bold("Load", 10.0, DARK_SHEET_TEXT),
                        DARK_SHEET_BG,
                        tp.border_outer,
                        tp.rounding,
                    ))
                    .clicked()
                {
                    let (parsed_stats, parsed_talents) =
                        parse_ingame_build_text(&app.progress_state.in_game_paste_text);
                    let stat_cnt = parsed_stats.len();
                    for (k, v) in parsed_stats {
                        app.progress_state.my_stats.insert(k, v.clamp(0, 100));
                    }
                    let mut added_talents = 0usize;
                    if !parsed_talents.is_empty() {
                        let (merged, added) = dedupe_scanned_talents(
                            &app.state.scanned_talents,
                            &parsed_talents,
                            db,
                            &app.state.imported_talents,
                            app.shrine_cfg.fuzzy_threshold,
                        );
                        app.state.scanned_talents = merged;
                        added_talents = added;
                        *shrine_dirty = true;
                    }
                    *prog_dirty = true;
                    *pending_toast = Some(format!(
                        "Đã nạp {} chỉ số, {} talent mới!",
                        stat_cnt, added_talents
                    ));
                }
                if ui
                    .add_enabled(
                        !app.progress_state.in_game_paste_text.is_empty(),
                        flat_btn(
                            RichText::new("Xóa ô").size(9.5).color(tp.text_muted),
                            tp.bg_input,
                            tp.border_inner,
                            tp.rounding,
                        ),
                    )
                    .clicked()
                {
                    app.progress_state.in_game_paste_text.clear();
                    *prog_dirty = true;
                }
            });
        });

    // 2) My stats card (Power X right-aligned, compact 2-col grid)
    let est_power = estimate_power(&app.progress_state.my_stats);
    let stats_sum: i32 = app.progress_state.my_stats.values().copied().sum();
    Frame::none()
        .fill(tp.bg_card)
        .stroke(Stroke::new(1.0_f32, tp.border_inner))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::same(8.0))
        .show(ui, |ui| {
            let cw = (inner_w - 16.0).max(160.0);
            ui.set_width(cw);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.label(rt_bold("My stats", 10.6, tp.text_main));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(rt_bold(
                        format!("Power {}", est_power),
                        10.2,
                        tp.accent_pos,
                    ));
                    ui.label(
                        RichText::new(format!("({} pts)", stats_sum))
                            .size(8.8)
                            .color(tp.text_dim),
                    );
                });
            });

            // 2-col compact grid covering all 16 canonical stats
            ui.columns(2, |cols| {
                let half = (CANONICAL_STATS.len() + 1) / 2;
                for (col_idx, slice) in [
                    &CANONICAL_STATS[..half],
                    &CANONICAL_STATS[half..],
                ]
                .iter()
                .enumerate()
                {
                    let col_ui = &mut cols[col_idx];
                    col_ui.spacing_mut().item_spacing.y = 3.5;
                    for (key, short_lbl) in *slice {
                        let mut val = app
                            .progress_state
                            .my_stats
                            .get(*key)
                            .copied()
                            .unwrap_or(0);
                        col_ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.allocate_ui_with_layout(
                                Vec2::new(34.0, 20.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.label(rt_bold(*short_lbl, 9.4, tp.text_muted));
                                },
                            );
                            let dv = ui.add_sized(
                                [(ui.available_width() - 4.0).max(48.0), 20.0],
                                DragValue::new(&mut val).range(0..=100).speed(0.5),
                            );
                            if dv.changed() {
                                if val <= 0 {
                                    app.progress_state.my_stats.remove(*key);
                                } else {
                                    app.progress_state
                                        .my_stats
                                        .insert((*key).to_string(), val);
                                }
                                *prog_dirty = true;
                            }
                        });
                    }
                }
            });

            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            !app.progress_state.my_stats.is_empty(),
                            flat_btn(
                                RichText::new("Đặt lại 0").size(9.0).color(tp.text_muted),
                                tp.bg_input,
                                tp.border_inner,
                                tp.rounding,
                            ),
                        )
                        .clicked()
                    {
                        app.progress_state.my_stats.clear();
                        *prog_dirty = true;
                    }
                });
            });
        });

    // 3) Shrine of Order done + Extra Aces
    Frame::none()
        .fill(tp.bg_card)
        .stroke(Stroke::new(1.0_f32, tp.border_inner))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::same(8.0))
        .show(ui, |ui| {
            let cw = (inner_w - 16.0).max(160.0);
            ui.set_width(cw);
            ui.spacing_mut().item_spacing.y = 6.0;
            if ui
                .checkbox(
                    &mut app.progress_state.shrine_done,
                    rt_bold("Shrine of Order done", 10.2, tp.text_main),
                )
                .changed()
            {
                *prog_dirty = true;
            }
            if app.state.has_pre_shrine && !app.progress_state.shrine_done {
                if ui
                    .add_sized(
                        [cw, 24.0],
                        egui::Button::new(rt_bold(
                            "Áp dụng Shrine of Order",
                            9.8,
                            DARK_SHEET_TEXT,
                        ))
                        .fill(DARK_SHEET_BG)
                        .stroke(Stroke::new(1.0_f32, tp.accent_warn))
                        .rounding(Rounding::same(tp.rounding)),
                    )
                    .on_hover_text(
                        "Phân phối lại chỉ số theo đúng công thức Deepwoken (base/weapon tối đa -25, attunement không giới hạn -25) và đánh dấu Shrine done",
                    )
                    .clicked()
                {
                    let src = if app.progress_state.my_stats.values().any(|&v| v > 0) {
                        &app.progress_state.my_stats
                    } else {
                        &app.state.pre_shrine_stats
                    };
                    if src.values().any(|&v| v > 0) {
                        let redistributed = shrine_of_order_redistribute(src);
                        let cnt = redistributed.len();
                        app.progress_state.my_stats = redistributed;
                        app.progress_state.shrine_done = true;
                        *prog_dirty = true;
                        *pending_toast = Some(format!(
                            "Đã áp dụng Shrine of Order ({} chỉ số)!",
                            cnt
                        ));
                    } else {
                        *pending_toast = Some(
                            "Chưa có chỉ số Pre-Shrine để chia lại!".to_string(),
                        );
                    }
                }
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("Extra Aces").size(10.0).color(tp.text_main));
                if ui
                    .add_sized(
                        [56.0, 20.0],
                        DragValue::new(&mut app.progress_state.extra_aces).range(0..=20),
                    )
                    .changed()
                {
                    *prog_dirty = true;
                }
                ui.label(
                    RichText::new(format!(
                        "(Tổng: {} Aces)",
                        12 + app.progress_state.extra_aces.max(0)
                    ))
                    .size(9.2)
                    .color(tp.accent_warn),
                );
            });
        });

    // 4) Start over button
    if ui
        .add_sized(
            [inner_w, 26.0],
            egui::Button::new(rt_bold("Start over", 10.2, tp.accent_neg))
                .fill(tp.bg_neg)
                .stroke(Stroke::new(1.0_f32, tp.accent_neg.linear_multiply(0.7)))
                .rounding(Rounding::same(tp.rounding)),
        )
        .on_hover_text("Xóa completed powers, bỏ Shrine done và xóa các tick tay")
        .clicked()
    {
        reset_progress_run(app, prog_dirty, shrine_dirty);
        *pending_toast = Some("Đã reset tiến độ Progress!".to_string());
    }
}
