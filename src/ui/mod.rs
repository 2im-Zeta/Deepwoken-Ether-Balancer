pub mod compare;
pub mod mantras;
pub mod modals;
pub mod progress;
pub mod setup;
pub mod shrine;
pub mod simulator;
pub mod summary;

use crate::theme::{gem_text_color, show_double_border_card, wiki_divider};
use crate::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    Setup,
    Mantras,
    Simulator,
    Summary,
    Shrine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WikiSelection {
    None,
    Mantra(String),
    Equipment(usize),
}

pub struct BuildMetrics {
    pub max_ether: i32,
    pub max_ether_exact: f64,
    pub max_tempo: i32,
    pub reserve: i32,
    pub combo_budget: i32,
    pub heavy_limit: usize,
    pub th_light: i32,
    pub th_heavy: i32,
    pub selected: Vec<Mantra>,
    pub all_costs: Vec<(Mantra, ItemState, model::CostResult)>,
    pub costs: Vec<(Mantra, ItemState, model::CostResult)>,
    pub combat_selected: Vec<Mantra>,
    pub combo: Vec<Mantra>,
    pub total_cost: i32,
    pub combo_cost: i32,
    pub avg_cost: i32,
    pub heavy_count: usize,
    pub ether_left: i32,
    pub pct_of_max: i32,
    pub using_fallback_combo: bool,
}

impl BuildMetrics {
    pub fn compute(app: &BalancerApp) -> Self {
        let max_ether = app.state.max_ether();
        let max_ether_exact = app.state.max_ether_exact();
        let max_tempo = app.state.max_tempo();
        let reserve = app.state.reserve();
        let combo_budget = app.state.combo_budget();
        let heavy_limit = app.state.heavy_limit();
        let th_light = (max_ether as f64 * 0.15).round() as i32;
        let th_heavy = (max_ether as f64 * 0.25).round() as i32;

        let all_costs: Vec<(Mantra, ItemState, model::CostResult)> = app
            .mantras
            .iter()
            .filter_map(|m| {
                let it = app.state.get_item(m);
                if it.selected {
                    let c = app.state.mantra_cost(m, &it);
                    Some((m.clone(), it, c))
                } else {
                    None
                }
            })
            .collect();
        let selected: Vec<Mantra> = all_costs.iter().map(|(m, _, _)| m.clone()).collect();

        let costs: Vec<(Mantra, ItemState, model::CostResult)> = all_costs
            .iter()
            .filter(|(m, _, _)| !(app.state.ignore_wisp_ether && m.mtype == "Wisp"))
            .cloned()
            .collect();
        let combat_selected: Vec<Mantra> = costs.iter().map(|(m, _, _)| m.clone()).collect();
        let combo: Vec<Mantra> = combat_selected
            .iter()
            .filter(|m| app.state.get_item(m).combo)
            .cloned()
            .collect();
        let using_fallback_combo = combo.is_empty();
        let active_combo: Vec<&Mantra> = if !combo.is_empty() {
            combo.iter().collect()
        } else {
            combat_selected.iter().take(4).collect()
        };

        let total_cost: i32 = costs.iter().map(|(_, _, c)| c.final_cost).sum();
        let combo_cost: i32 = active_combo
            .iter()
            .map(|m| app.state.mantra_cost(m, &app.state.get_item(m)).final_cost)
            .sum();
        let avg_cost = if !costs.is_empty() {
            (total_cost as f64 / costs.len() as f64).round() as i32
        } else {
            0
        };
        let heavy_count = costs.iter().filter(|(_, _, c)| c.final_cost > th_heavy).count();
        let ether_left = max_ether - combo_cost;
        let pct_of_max = if max_ether > 0 {
            ((combo_cost as f64 / max_ether as f64) * 100.0).round() as i32
        } else {
            0
        };

        Self {
            max_ether,
            max_ether_exact,
            max_tempo,
            reserve,
            combo_budget,
            heavy_limit,
            th_light,
            th_heavy,
            selected,
            all_costs,
            costs,
            combat_selected,
            combo,
            total_cost,
            combo_cost,
            avg_cost,
            heavy_count,
            ether_left,
            pct_of_max,
            using_fallback_combo,
        }
    }
}

pub fn ether_breakdown_tooltip(state: &BuildState) -> String {
    let me_exact = state.max_ether_exact();
    format!(
        "Chi tiết Max Ether (khớp deepwoken.co):\n• Base: +120\n• INT ({} × 2): +{}\n• CHA ({} × 1.5): +{:.1}\n• Erudition ({} × 25): +{}\n• Equip Ether: +{}\n• Sanity pips ({} × 1): +{}\n• Devastating Power: +{}\n→ Tổng: {:.1} E",
        state.int_stat,
        state.int_stat * 2,
        state.cha_stat,
        state.cha_stat as f64 * 1.5,
        state.erud,
        state.erud * 25,
        state.equip_ether,
        state.equip_sanity,
        state.equip_sanity,
        state.devastating_bonus(),
        me_exact
    )
}

pub fn flat_btn(label: RichText, fill: Color32, border: Color32, r: f32) -> egui::Button<'static> {
    egui::Button::new(label)
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(r))
        .min_size(Vec2::new(0.0, 26.0))
}

pub fn draw_header(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    show_double_border_card(ui, &tp, tp.bg_panel, Margin::symmetric(14.0, 10.0), |ui| {
        ui.set_width(ui.available_width().max(260.0));
        ui.spacing_mut().item_spacing.y = 8.0;

        // ROW 1: Large Build Name + "Builder" badge + Version + Flat Action Strip
        // Avoid nesting right_to_left inside horizontal_wrapped (causes egui overflow).
        let wide_hdr = ui.available_width() >= 980.0;
        let draw_brand = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, Rounding::same(tp.rounding), tp.header_bg);
            p.rect_stroke(rect, Rounding::same(tp.rounding), Stroke::new(1.0_f32, tp.border_outer));
            paint_icon(p, rect.shrink(5.0), IconKind::Diamond, tp.header_text);

            let name_w = if wide_hdr { 210.0 } else { (ui.available_width() - 165.0).clamp(150.0, 290.0) };
            ui.add_sized(
                [name_w, 30.0],
                TextEdit::singleline(&mut app.state.build_name)
                    .font(bold_font(16.5))
                    .hint_text("Tên build...")
                    .margin(Margin::symmetric(8.0, 4.0)),
            );

            Frame::none()
                .fill(tp.header_bg)
                .stroke(Stroke::new(1.0_f32, tp.border_outer))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::symmetric(7.0, 3.0))
                .show(ui, |ui| {
                    ui.label(rt_bold("Builder", 10.0, tp.header_text));
                });

            let has_update = matches!(app.update_state, UpdateUiState::Available(_));
            let upd_label = match &app.update_state {
                UpdateUiState::Available(info) => format!("● v{} mới", info.version),
                UpdateUiState::Downloading { .. } => "Đang tải...".to_string(),
                _ => format!("v{}", APP_VERSION),
            };
            if ui
                .add(flat_btn(
                    rt_bold(
                        upd_label,
                        10.0,
                        if has_update { tp.text_on_accent } else { tp.text_muted },
                    ),
                    if has_update { tp.accent_pos } else { tp.bg_input },
                    if has_update { tp.accent_pos } else { tp.border_inner },
                    tp.rounding,
                ))
                .on_hover_text("Kiểm tra cập nhật từ GitHub Releases")
                .clicked()
            {
                app.show_update_modal = true;
                if matches!(
                    app.update_state,
                    UpdateUiState::Idle | UpdateUiState::UpToDate(_) | UpdateUiState::Error(_)
                ) {
                    app.start_manual_update_check();
                }
            }
        };

        let btn_link = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            if ui
                .add(flat_btn(
                    rt_bold("Link Builder", 11.0, tp.accent_pos),
                    tp.bg_pos,
                    tp.accent_pos.linear_multiply(0.65),
                    tp.rounding,
                ))
                .on_hover_text("Nhập build trực tiếp từ link https://deepwoken.co/builder?id=...")
                .clicked()
            {
                app.url_error = None;
                app.show_url_modal = true;
            }
        };
        let btn_import = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            if ui
                .add(flat_btn(
                    RichText::new("Import .json").size(11.0).color(tp.text_main),
                    tp.bg_input,
                    tp.border_inner,
                    tp.rounding,
                ))
                .on_hover_text("Mở file .json xuất từ Deepwoken Builder")
                .clicked()
            {
                app.open_import_dialog();
            }
        };
        let btn_autotune = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            if ui
                .add(flat_btn(
                    rt_bold("Auto-Tune", 11.0, tp.header_text),
                    tp.header_bg,
                    tp.border_outer,
                    tp.rounding,
                ))
                .on_hover_text("Tối ưu Mod & Gem theo Max Ether (giữ Warped Blue khi bơi & ưu tiên Bloodless hồi HP cao)")
                .clicked()
            {
                match app.state.auto_tune(&app.mantras) {
                    Ok(rep) => {
                        let delta = format!(
                            "đổi {} gem, cắt {} mod",
                            rep.gems_changed, rep.mods_trimmed
                        );
                        if rep.reached_target {
                            if rep.protected_bloodless > 0 {
                                app.show_toast(format!(
                                    "Đã Auto-Tune đạt mục tiêu! ({} / {} E • {} • giữ {} Bloodless)",
                                    rep.combo_cost, rep.combo_budget, delta, rep.protected_bloodless
                                ));
                            } else {
                                app.show_toast(format!(
                                    "Đã Auto-Tune đạt mục tiêu! (Combo {} / {} E • {})",
                                    rep.combo_cost, rep.combo_budget, delta
                                ));
                            }
                        } else {
                            app.show_toast(format!(
                                "Chưa đạt mục tiêu: Combo {} / {} E, {}/{} chiêu nặng ({} — đã hết mod/gem để hạ).",
                                rep.combo_cost, rep.combo_budget, rep.heavy_count, rep.heavy_limit, delta
                            ));
                        }
                    }
                    Err(msg) => app.show_toast(msg),
                }
            }
        };
        let btn_presets = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            if ui
                .add(flat_btn(
                    RichText::new("Presets").size(11.0).color(tp.text_main),
                    tp.bg_input,
                    tp.border_inner,
                    tp.rounding,
                ))
                .clicked()
            {
                let (list, warn) = load_presets_checked();
                app.presets = list;
                if warn.is_some() {
                    app.presets_warning = warn;
                }
                app.preset_name_input = app.state.build_name.clone();
                app.show_presets = true;
            }
        };
        let btn_theme = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            if ui
                .add(flat_btn(
                    RichText::new("Theme").size(11.0).color(tp.text_main),
                    tp.bg_input,
                    tp.border_inner,
                    tp.rounding,
                ))
                .on_hover_text("Tùy chỉnh màu sắc, hình nền, GIF hoặc Video")
                .clicked()
            {
                app.bg_player.ffmpeg_available = bg_media::find_ffmpeg().is_some();
                app.show_theme_modal = true;
            }
        };
        let btn_wiki = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            let wiki_on = app.show_wiki_sidebar;
            if ui
                .add(flat_btn(
                    rt_bold("Wiki", 11.0, if wiki_on { tp.header_text } else { tp.text_main }),
                    if wiki_on { tp.header_bg } else { tp.bg_input },
                    tp.border_outer,
                    tp.rounding,
                ))
                .on_hover_text("Ẩn / hiện khung Wiki Inspector bên phải")
                .clicked()
            {
                app.show_wiki_sidebar = !app.show_wiki_sidebar;
                if app.show_wiki_sidebar {
                    app.show_progress_sidebar = false;
                }
            }
        };
        let btn_progress = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            let prog_on = app.show_progress_sidebar;
            if ui
                .add(flat_btn(
                    rt_bold("Progress", 11.0, if prog_on { tp.header_text } else { tp.text_main }),
                    if prog_on { tp.header_bg } else { tp.bg_input },
                    tp.border_outer,
                    tp.rounding,
                ))
                .on_hover_text("Ẩn / hiện khung Progress (Power-by-Power) bên phải")
                .clicked()
            {
                app.show_progress_sidebar = !app.show_progress_sidebar;
                if app.show_progress_sidebar {
                    app.show_wiki_sidebar = false;
                }
            }
        };
        let btn_reset = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            if ui
                .add(flat_btn(
                    RichText::new("Reset").size(11.0).color(tp.accent_neg),
                    tp.bg_input,
                    tp.border_inner,
                    tp.rounding,
                ))
                .on_hover_text("Xóa chọn tất cả Mantra và đưa Modifier về mặc định")
                .clicked()
            {
                app.show_reset_confirm = true;
            }
        };
        let btn_more = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            ui.menu_button(
                RichText::new("Thêm...").size(11.0).color(tp.text_muted),
                |ui| {
                    ui.set_min_width(190.0);
                    if ui.button("Kiểm tra cập nhật GitHub").clicked() {
                        app.show_update_modal = true;
                        if matches!(
                            app.update_state,
                            UpdateUiState::Idle
                                | UpdateUiState::UpToDate(_)
                                | UpdateUiState::Error(_)
                        ) {
                            app.start_manual_update_check();
                        }
                        ui.close_menu();
                    }
                    if app.state.equipment_summary.is_some() {
                        ui.separator();
                        if ui.button("Mở Equipment Inspector").clicked() {
                            app.show_equip_modal = true;
                            ui.close_menu();
                        }
                    }
                },
            );
        };

        if wide_hdr {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                draw_brand(app, ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    btn_more(app, ui);
                    btn_reset(app, ui);
                    btn_progress(app, ui);
                    btn_wiki(app, ui);
                    btn_theme(app, ui);
                    btn_presets(app, ui);
                    btn_autotune(app, ui);
                    btn_import(app, ui);
                    btn_link(app, ui);
                });
            });
        } else {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                draw_brand(app, ui);
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                btn_link(app, ui);
                btn_import(app, ui);
                btn_autotune(app, ui);
                btn_presets(app, ui);
                btn_theme(app, ui);
                btn_wiki(app, ui);
                btn_progress(app, ui);
                btn_reset(app, ui);
                btn_more(app, ui);
            });
        }

        wiki_divider(ui, &tp);

        // ROW 2: Slim Quick Status Strip (Max Ether | Max Tempo | Ngân sách Combo | Ether dự phòng)
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(12.0, 4.0);

            let me_txt = if !app.state.manual_ether
                && (m.max_ether_exact - m.max_ether_exact.round()).abs() > 0.01
            {
                format!("{:.1} E", m.max_ether_exact)
            } else {
                format!("{} E", m.max_ether)
            };
            status_kv(ui, "Max Ether", &me_txt, tp.accent_pos)
                .on_hover_text(ether_breakdown_tooltip(&app.state));
            thin_sep(ui, tp.divider);

            status_kv(ui, "Max Tempo", &format!("{}", m.max_tempo), tp.text_main);
            thin_sep(ui, tp.divider);

            let combo_color = if m.combo_cost > m.combo_budget {
                tp.accent_neg
            } else if m.combo_cost as f32 > m.combo_budget as f32 * 0.85 {
                tp.accent_warn
            } else {
                tp.text_main
            };
            status_kv(
                ui,
                "Ngân sách Combo",
                &format!("{} / {} E", m.combo_cost, m.combo_budget),
                combo_color,
            );
            thin_sep(ui, tp.divider);

            let left_color = if m.ether_left < m.reserve {
                tp.accent_neg
            } else {
                tp.accent_pos
            };
            status_kv(
                ui,
                "Ether dự phòng",
                &format!("{} E (mốc {} E)", m.ether_left, m.reserve),
                left_color,
            );
            thin_sep(ui, tp.divider);
            ui.label(
                RichText::new(format!("{}  •  By Zeta", app.state.tier_label()))
                    .size(10.5)
                    .color(tp.text_dim),
            );
            draw_over_cap_pill(app, ui);
        });
    });
}

/// Full-width connected horizontal tab bar modeled directly after deepwoken.co's builder tabs.
pub fn draw_tab_bar(app: &mut BalancerApp, ui: &mut egui::Ui, sel_count: usize) {
    let tp = pal();
    let tabs: [(AppTab, String, &'static str); 5] = [
        (AppTab::Setup, "Setup".to_string(), "Build & Chỉ số nhân vật"),
        (AppTab::Shrine, "Talents".to_string(), "Shrine of Order Talent Checker & Checklist"),
        (
            AppTab::Mantras,
            if sel_count > 0 { format!("Mantras ({})", sel_count) } else { "Mantras".to_string() },
            "Danh sách Mantra, Modifiers & Deep Gems",
        ),
        (AppTab::Simulator, "Simulator".to_string(), "Mô phỏng Combo, Tempo, Feint & Bloodless"),
        (AppTab::Summary, "Summary".to_string(), "Tổng kết Build kiểu Deepwoken Builder"),
    ];

    let total_w = ui.available_width().max(240.0);
    let tab_count = tabs.len();
    let tab_w = total_w / tab_count as f32;
    let tab_h = 34.0;

    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, tab_h), Sense::hover());
    let painter = ui.painter();

    // Base hairline along the bottom behind inactive tabs
    painter.line_segment(
        [
            Pos2::new(bar_rect.left(), bar_rect.bottom() - 0.5),
            Pos2::new(bar_rect.right(), bar_rect.bottom() - 0.5),
        ],
        Stroke::new(1.0_f32, tp.border_outer),
    );

    for (i, (tab, label, tip)) in tabs.into_iter().enumerate() {
        let active = app.active_tab == tab;
        let x0 = bar_rect.left() + i as f32 * tab_w;
        let x1 = if i + 1 == tab_count { bar_rect.right() } else { x0 + tab_w };
        let trect = Rect::from_min_max(Pos2::new(x0, bar_rect.top()), Pos2::new(x1, bar_rect.bottom()));

        let resp = ui
            .interact(trect, ui.id().with(("top_tab", i)), Sense::click())
            .on_hover_text(tip);

        let bg = if active {
            tp.bg_card
        } else if resp.hovered() {
            Color32::from_rgb(
                tp.header_bg.r().saturating_add(16),
                tp.header_bg.g().saturating_add(18),
                tp.header_bg.b().saturating_add(16),
            )
        } else {
            tp.header_bg
        };
        let fg = if active { tp.text_main } else { tp.header_text_muted };

        painter.rect_filled(trect, Rounding::same(if active { 1.5 } else { 0.0 }), bg);

        if active {
            // Left, top, right dark borders; NO bottom border so active tab connects seamlessly
            painter.line_segment([trect.left_bottom(), trect.left_top()], Stroke::new(1.0_f32, tp.border_outer));
            painter.line_segment([trect.left_top(), trect.right_top()], Stroke::new(1.0_f32, tp.border_outer));
            painter.line_segment([trect.right_top(), trect.right_bottom()], Stroke::new(1.0_f32, tp.border_outer));
            // Subtle inner top highlight line
            painter.line_segment(
                [Pos2::new(trect.left() + 3.0, trect.top() + 2.5), Pos2::new(trect.right() - 3.0, trect.top() + 2.5)],
                Stroke::new(1.0_f32, tp.border_inner),
            );
        } else {
            painter.line_segment([trect.left_top(), trect.right_top()], Stroke::new(1.0_f32, tp.border_outer));
            painter.line_segment([trect.right_top(), trect.right_bottom()], Stroke::new(1.0_f32, Color32::from_rgb(44, 52, 48)));
            if i == 0 {
                painter.line_segment([trect.left_top(), trect.left_bottom()], Stroke::new(1.0_f32, tp.border_outer));
            }
            painter.line_segment([trect.left_bottom(), trect.right_bottom()], Stroke::new(1.0_f32, tp.border_outer));
        }

        let galley = painter.layout_no_wrap(label, bold_font(12.5), fg);
        let gpos = trect.center() - galley.size() * 0.5;
        painter.galley(gpos, galley, fg);

        if resp.clicked() {
            app.active_tab = tab;
        }
    }
}

fn status_kv(ui: &mut egui::Ui, label: &str, value: &str, color: Color32) -> egui::Response {
    let tp = pal();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(RichText::new(label).size(10.5).color(tp.text_muted));
        ui.label(rt_bold(value, 11.5, color))
    })
    .response
}

fn thin_sep(ui: &mut egui::Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(1.0, 14.0), Sense::hover());
    ui.painter().rect_filled(r, Rounding::ZERO, color);
}

pub fn draw_over_cap_pill(app: &mut BalancerApp, ui: &mut egui::Ui) {
    let tp = pal();
    let over_caps = app.state.over_cap_modifiers(&app.mantras);
    if over_caps.is_empty() {
        return;
    }
    let clamp_btn = egui::Button::new(rt_bold(
        format!("{} vượt cap • Cắt về 3", over_caps.len()),
        10.0,
        tp.accent_neg,
    ))
    .fill(tp.bg_neg)
    .stroke(Stroke::new(1.0_f32, tp.accent_neg.linear_multiply(0.65)))
    .rounding(Rounding::same(tp.rounding))
    .min_size(Vec2::new(0.0, 21.0));
    let names: String = over_caps
        .iter()
        .map(|(_, n, c)| format!("• {} ({} viên)", n, c))
        .collect::<Vec<_>>()
        .join("\n");
    if ui
        .add(clamp_btn)
        .on_hover_text(format!("Chiêu đang vượt giới hạn modifier:\n{}", names))
        .clicked()
    {
        let trimmed = app.state.clamp_modifiers_to_cap();
        app.show_toast(format!("Đã cắt {} viên modifier vượt giới hạn về 3!", trimmed));
    }
}

/// Optional Right Vertical Quick Wiki Inspector Sidebar modeled after deepwoken.co's Wiki drawer.
pub fn draw_wiki_sidebar(app: &mut BalancerApp, ui: &mut egui::Ui) {
    let tp = pal();
    let mut open_mod_for: Option<Mantra> = None;

    let active_wiki = app.active_wiki_selection();
    let is_previewing = app.wiki_is_previewing();

    // Dark emerald top header strip ("WIKI" + preview badge + Pin/Unpin + close)
    Frame::none()
        .fill(tp.header_bg)
        .stroke(Stroke::new(1.0_f32, tp.border_outer))
        .inner_margin(Margin::symmetric(10.0, 7.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                paint_icon(ui.painter(), ir, IconKind::Box, tp.header_text);
                ui.label(rt_bold("WIKI", 12.0, tp.header_text));
                if is_previewing {
                    Frame::none()
                        .fill(tp.accent_soft)
                        .stroke(Stroke::new(1.0_f32, tp.accent_pos.linear_multiply(0.7)))
                        .rounding(Rounding::same(tp.rounding))
                        .inner_margin(Margin::symmetric(5.0, 1.0))
                        .show(ui, |ui| {
                            ui.label(rt_bold("XEM TRƯỚC", 8.5, tp.accent_pos));
                        });
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if ui
                        .add(
                            egui::Button::new(rt_bold("×", 13.0, tp.header_text_muted))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::splat(20.0)),
                        )
                        .on_hover_text("Ẩn khung Wiki")
                        .clicked()
                    {
                        app.show_wiki_sidebar = false;
                    }
                    let pin_bg = if app.wiki_locked {
                        tp.accent_warn
                    } else if is_previewing {
                        tp.bg_pos
                    } else {
                        Color32::TRANSPARENT
                    };
                    let pin_fg = if app.wiki_locked {
                        tp.text_on_accent
                    } else if is_previewing {
                        tp.accent_pos
                    } else {
                        tp.header_text_muted
                    };
                    let pin_border = if app.wiki_locked {
                        tp.accent_warn
                    } else if is_previewing {
                        tp.accent_pos.linear_multiply(0.7)
                    } else {
                        Color32::from_rgb(76, 84, 78)
                    };
                    let pin_lbl = if app.wiki_locked { "Bỏ ghim" } else { "Ghim" };
                    let pin_tip = if app.wiki_locked {
                        "Đang khóa cố định — bấm để bỏ ghim và cho phép di chuột xem trước"
                    } else if is_previewing {
                        "Bấm để ghim cố định mục đang xem trước"
                    } else {
                        "Khóa cố định mục hiện tại (di chuột dòng khác sẽ không đổi nội dung)"
                    };
                    let has_item = active_wiki != WikiSelection::None;
                    if ui
                        .add_enabled(
                            has_item,
                            egui::Button::new(rt_bold(pin_lbl, 9.5, pin_fg))
                                .fill(pin_bg)
                                .stroke(Stroke::new(1.0_f32, pin_border))
                                .rounding(Rounding::same(tp.rounding))
                                .min_size(Vec2::new(0.0, 20.0)),
                        )
                        .on_hover_text(pin_tip)
                        .clicked()
                    {
                        app.toggle_wiki_lock();
                    }
                });
            });
        });

    ui.add_space(8.0);

    // Search inside Wiki drawer
    let prev_q = app.wiki_search.clone();
    ui.horizontal(|ui| {
        let (sr, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
        paint_icon(ui.painter(), sr, IconKind::Search, tp.text_dim);
        ui.add_sized(
            [(ui.available_width() - 4.0).max(120.0), 26.0],
            TextEdit::singleline(&mut app.wiki_search)
                .hint_text("Tra Mantra, Equipment...")
                .margin(Margin::symmetric(7.0, 4.0)),
        );
    });
    let _ = prev_q;

    let wq = app.wiki_search.trim().to_ascii_lowercase();
    if !wq.is_empty() {
        let m_hits: Vec<Mantra> = app
            .mantras
            .iter()
            .filter(|m| m.name.to_ascii_lowercase().contains(&wq))
            .take(5)
            .cloned()
            .collect();
        let e_hits: Vec<(usize, String)> = app
            .state
            .equipment_summary
            .as_ref()
            .map(|eq| {
                eq.items
                    .iter()
                    .enumerate()
                    .filter(|(_, it)| it.name.to_ascii_lowercase().contains(&wq))
                    .take(5)
                    .map(|(i, it)| (i, it.name.clone()))
                    .collect()
            })
            .unwrap_or_default();

        if !m_hits.is_empty() || !e_hits.is_empty() {
            ui.add_space(4.0);
            Frame::none()
                .fill(tp.bg_input)
                .stroke(Stroke::new(1.0_f32, tp.border_inner))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::same(6.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 3.0;
                    for hm in m_hits {
                        if ui
                            .add(
                                egui::Button::new(RichText::new(format!("Mantra · {}", hm.name)).size(10.5).color(tp.text_main))
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE),
                            )
                            .clicked()
                        {
                            app.select_wiki_mantra(&hm.id);
                            app.wiki_search.clear();
                        }
                    }
                    for (ei, en) in e_hits {
                        if ui
                            .add(
                                egui::Button::new(RichText::new(format!("Gear · {}", en)).size(10.5).color(tp.text_main))
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE),
                            )
                            .clicked()
                        {
                            app.select_wiki_equipment(ei);
                            app.wiki_search.clear();
                        }
                    }
                });
        }
    }

    // RECENT quick chips
    if !app.wiki_recent.is_empty() {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            ui.label(rt_bold("RECENT", 9.0, tp.text_dim));
            let recents = app.wiki_recent.clone();
            for sel in recents {
                let lbl = match &sel {
                    WikiSelection::Mantra(id) => app
                        .mantras
                        .iter()
                        .find(|m| &m.id == id)
                        .map(|m| m.name.clone())
                        .unwrap_or_default(),
                    WikiSelection::Equipment(i) => app
                        .state
                        .equipment_summary
                        .as_ref()
                        .and_then(|e| e.items.get(*i))
                        .map(|it| it.name.clone())
                        .unwrap_or_default(),
                    WikiSelection::None => String::new(),
                };
                if lbl.is_empty() {
                    continue;
                }
                let active = active_wiki == sel;
                if ui
                    .add(
                        egui::Button::new(RichText::new(lbl).size(9.5).color(if active { tp.header_text } else { tp.text_main }))
                            .fill(if active { tp.header_bg } else { tp.bg_input })
                            .stroke(Stroke::new(1.0_f32, if active { tp.border_outer } else { tp.border_inner }))
                            .rounding(Rounding::same(tp.rounding))
                            .truncate(),
                    )
                    .clicked()
                {
                    app.wiki_selection = sel;
                    app.wiki_preview = None;
                    app.wiki_hover_candidate = None;
                }
            }
        });
    }

    ui.add_space(8.0);
    wiki_divider(ui, &tp);
    ui.add_space(8.0);

    ScrollArea::vertical()
        .id_salt("wiki_sidebar_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let inner_w = ui.available_width().max(180.0);
            match active_wiki.clone() {
                WikiSelection::Mantra(mid) => {
                    if let Some(m) = app.mantras.iter().find(|x| x.id == mid).cloned() {
                        if draw_wiki_mantra_inspector(app, ui, &m, inner_w) {
                            open_mod_for = Some(m);
                        }
                    } else {
                        draw_wiki_overview_cheatsheet(app, ui);
                    }
                }
                WikiSelection::Equipment(idx) => {
                    if let Some(eq_sum) = app.state.equipment_summary.clone() {
                        if let Some(item) = eq_sum.items.get(idx) {
                            draw_wiki_item_inspector(ui, item, inner_w);
                        } else {
                            draw_wiki_overview_cheatsheet(app, ui);
                        }
                    } else {
                        draw_wiki_overview_cheatsheet(app, ui);
                    }
                }
                WikiSelection::None => {
                    draw_wiki_overview_cheatsheet(app, ui);
                }
            }
            ui.add_space(12.0);
        });

    if let Some(mm) = open_mod_for {
        app.open_mod_modal(&mm);
    }
}

fn draw_wiki_mantra_inspector(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    m: &Mantra,
    width: f32,
) -> bool {
    let tp = pal();
    let mut it = app.state.get_item(m);
    let cost = app.state.mantra_cost(m, &it);
    let (lvl, lvl_label, pct) = CostLevel::classify(cost.final_cost, app.state.max_ether());
    let gd = gem_def(&it.gem);
    let mut open_mod = false;
    let mut changed = false;

    let (cost_fg, cost_bg) = match lvl {
        CostLevel::Light => (tp.accent_pos, tp.bg_pos),
        CostLevel::Mid => (tp.accent_warn, tp.bg_warn),
        CostLevel::Heavy => (tp.accent_neg, tp.bg_neg),
    };

    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(11.0), |ui| {
        ui.set_width((width - 24.0).max(160.0));
        ui.spacing_mut().item_spacing.y = 7.0;

        ui.add(egui::Label::new(rt_bold(&m.name, 14.5, tp.text_main)).wrap());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
            wiki_pill(ui, "MANTRA", tp.header_text, tp.header_bg, tp.border_outer);
            wiki_pill(ui, &m.category.to_ascii_uppercase(), tp.text_main, tp.bg_input, tp.border_inner);
            wiki_pill(ui, &m.mtype.to_ascii_uppercase(), tp.text_muted, tp.bg_input, tp.divider);
        });

        // Quick action toggles
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
            if ui
                .add(flat_btn(
                    rt_bold(
                        if it.selected { "✓ Đã chọn" } else { "+ Chọn" },
                        10.0,
                        if it.selected { tp.header_text } else { tp.text_main },
                    ),
                    if it.selected { tp.header_bg } else { tp.bg_input },
                    tp.border_outer,
                    tp.rounding,
                ))
                .clicked()
            {
                it.selected = !it.selected;
                if !it.selected {
                    it.combo = false;
                }
                changed = true;
            }
            if ui
                .add(flat_btn(
                    rt_bold(
                        if it.combo { "★ Combo" } else { "Combo" },
                        10.0,
                        if it.combo { tp.text_on_accent } else { tp.text_main },
                    ),
                    if it.combo { tp.accent_warn } else { tp.bg_input },
                    if it.combo { tp.accent_warn } else { tp.border_inner },
                    tp.rounding,
                ))
                .clicked()
            {
                it.selected = true;
                it.combo = !it.combo;
                changed = true;
            }
            if ui
                .add(flat_btn(
                    rt_bold("Sửa Mod", 10.0, tp.accent_pos),
                    tp.bg_pos,
                    tp.accent_pos.linear_multiply(0.6),
                    tp.rounding,
                ))
                .clicked()
            {
                open_mod = true;
            }
        });

        wiki_divider(ui, &tp);

        // Ether cost summary rows
        ui.label(rt_bold("ETHER COST", 9.5, tp.text_dim));
        wiki_stat_row(ui, "Base Ether", format!("{} E", it.base_ether), tp.text_main);
        let mod_raw = (cost.t1 * 10 + cost.t2 * 20) as f64;
        let mod_eff = if app.state.neuro { mod_raw * 0.8 } else { mod_raw };
        wiki_stat_row(
            ui,
            format!("Modifiers ({}/18)", cost.total_mods),
            format!("+{:.0} E", mod_eff),
            if mod_eff > 0.0 { tp.accent_warn } else { tp.text_dim },
        );
        wiki_stat_row(
            ui,
            "Deep Gem",
            if it.gem == "None" { "—".to_string() } else { format!("{} (×{:.2})", it.gem, cost.gem_mult) },
            gem_text_color(gd.fg, &tp),
        );
        if app.state.cryonis_on_ice && m.category == "Frostdraw" {
            wiki_stat_row(ui, "Cryonis (trên băng)", "×0.60 (−40% E)", tp.accent_info);
        }
        wiki_divider(ui, &tp);
        Frame::none()
            .fill(cost_bg)
            .stroke(Stroke::new(1.0_f32, cost_fg.linear_multiply(0.55)))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::symmetric(8.0, 5.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(rt_bold("Chi phí cuối", 11.0, tp.text_main));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(rt_bold(
                            format!("{} E ({} • {}%)", cost.final_cost, lvl_label, (pct * 100.0).round() as i32),
                            11.5,
                            cost_fg,
                        ));
                    });
                });
            });

        // Active Modifiers & Effects
        wiki_divider(ui, &tp);
        ui.label(rt_bold("MODIFIERS & SPARK", 9.5, tp.text_dim));
        let mut any_mod = false;
        for (mn, &cnt) in &it.mods {
            if cnt > 0 {
                any_mod = true;
                let eff = MODIFIERS
                    .iter()
                    .find(|x| x.name == mn)
                    .map(|x| x.eff)
                    .unwrap_or("");
                let tier = modifier_tier(mn).unwrap_or(1);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    wiki_stat_row(ui, format!("{}x {}", cnt, mn), format!("T{}", tier), tp.accent_warn);
                    if !eff.is_empty() {
                        ui.label(RichText::new(eff).size(9.5).color(tp.text_muted));
                    }
                });
            }
        }
        if !it.spark.is_empty() && it.spark != "None" {
            any_mod = true;
            wiki_stat_row(ui, "Spark", it.spark.clone(), tp.accent_pos);
        }
        if !any_mod {
            ui.label(RichText::new("Chưa gắn modifier / spark.").size(10.5).color(tp.text_dim));
        } else {
            let delta = model::compute_mod_stat_delta(&it.mods, app.state.neuro);
            ui.add(
                egui::Label::new(
                    RichText::new(model::format_mod_delta_summary(&delta))
                        .size(9.5)
                        .color(tp.text_muted),
                )
                .wrap(),
            );
        }

        // Spark & Modifier Effect Preview (with cached on-demand Wiki GIFs)
        let spark_effects = model::spark_effects_for_mantra(&m.name);
        if !spark_effects.is_empty() {
            wiki_divider(ui, &tp);
            ui.horizontal(|ui| {
                ui.label(rt_bold("XEM TRƯỚC SPARK / MOD", 9.5, tp.text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.checkbox(
                        &mut app.wiki_auto_load_gif,
                        RichText::new("Tự tải GIF").size(9.0).color(tp.text_muted),
                    );
                });
            });

            let chosen_spark = app
                .wiki_preview_spark
                .as_ref()
                .filter(|(mid, _)| mid == &m.id)
                .map(|(_, sp)| sp.clone())
                .filter(|sp| spark_effects.iter().any(|e| &e.spark == sp))
                .or_else(|| {
                    model::spark_effect_match(&m.name, &it.spark).map(|e| e.spark.clone())
                })
                .unwrap_or_else(|| spark_effects[0].spark.clone());

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for eff in &spark_effects {
                    let active = eff.spark == chosen_spark;
                    let is_eq = model::spark_effect_match(&m.name, &it.spark)
                        .is_some_and(|x| x.spark == eff.spark);
                    let lbl = if is_eq {
                        format!("{} (Đang dùng)", eff.spark)
                    } else {
                        eff.spark.clone()
                    };
                    if ui
                        .add(flat_btn(
                            if active {
                                rt_bold(lbl, 9.2, tp.header_text)
                            } else {
                                RichText::new(lbl).size(9.2).color(tp.text_main)
                            },
                            if active { tp.header_bg } else { tp.bg_input },
                            if active { tp.border_outer } else { tp.border_inner },
                            tp.rounding,
                        ))
                        .clicked()
                    {
                        app.wiki_preview_spark = Some((m.id.clone(), eff.spark.clone()));
                    }
                }
            });

            if let Some(eff) = spark_effects.iter().find(|e| e.spark == chosen_spark) {
                if eff.ether_mult > 1.0 {
                    let est = (cost.final_cost as f64 * eff.ether_mult).round() as i32;
                    ui.label(rt_bold(
                        format!("Cảnh báo: ×{:.0} Ether thực tế (~{} E)", eff.ether_mult, est),
                        9.8,
                        tp.accent_neg,
                    ));
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(&eff.effect_vi)
                            .size(10.0)
                            .color(tp.text_main),
                    )
                    .wrap(),
                );
                if eff.original_gif_url.is_some() || eff.modified_gif_url.is_some() {
                    let gif_ctx = ui.ctx().clone();
                    let slot_w = ((ui.available_width() - 6.0) * 0.5).clamp(88.0, 165.0);
                    let slot_h = 92.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        app.wiki_gif_cache.draw_slot(
                            ui,
                            &gif_ctx,
                            eff.original_gif_url.as_deref(),
                            "Gốc (Original)",
                            slot_w,
                            slot_h,
                            app.wiki_auto_load_gif,
                            &tp,
                        );
                        app.wiki_gif_cache.draw_slot(
                            ui,
                            &gif_ctx,
                            eff.modified_gif_url.as_deref(),
                            "Sau khi gắn",
                            slot_w,
                            slot_h,
                            app.wiki_auto_load_gif,
                            &tp,
                        );
                    });
                }
            }
        }

        // Bloodless vs Blue insight
        if let Some(be) = app.state.bloodless_estimate(m, &it) {
            wiki_divider(ui, &tp);
            ui.label(rt_bold("BLOODLESS VS BLUE", 9.5, tp.text_dim));
            if be.no_on_hit_wiki {
                ui.label(RichText::new("Wiki: Không proc gem on-hit (nên dùng Blue).").size(10.5).color(tp.accent_neg));
            } else if !be.can_proc {
                ui.label(RichText::new("Chiêu hỗ trợ/di chuyển — ưu tiên Blue Gem.").size(10.5).color(tp.text_muted));
            } else {
                wiki_stat_row(
                    ui,
                    format!("Bloodless (Lv.5, {} stat)", app.state.bloodless_stat),
                    format!("{:.1} / {:.0} HP", be.heal_hp, be.heal_cap),
                    tp.accent_pos,
                );
                wiki_stat_row(ui, "Blue tiết kiệm", format!("-{} E", be.blue_save), tp.accent_info);
                wiki_stat_row(
                    ui,
                    "Hiệu suất",
                    format!("{:.2} HP/E", be.hp_per_ether),
                    if be.high_value { tp.accent_pos } else { tp.text_muted },
                );
            }
        }

        // Sheet Recommendations & Note
        if !m.recommended_gems.is_empty() || !m.note.is_empty() {
            wiki_divider(ui, &tp);
            if !m.recommended_gems.is_empty() {
                ui.label(rt_bold("GEM GỢI Ý (SHEET)", 9.5, tp.text_dim));
                ui.add(egui::Label::new(RichText::new(&m.recommended_gems).size(10.5).color(tp.text_main)).wrap());
            }
            if !m.note.is_empty() {
                ui.label(rt_bold("GHI CHÚ", 9.5, tp.text_dim));
                ui.add(egui::Label::new(RichText::new(&m.note).size(10.5).color(tp.text_muted)).wrap());
            }
        }
    });

    if changed {
        app.state.items.insert(m.id.clone(), it);
    }
    open_mod
}

fn draw_wiki_overview_cheatsheet(app: &mut BalancerApp, ui: &mut egui::Ui) {
    let tp = pal();
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(11.0), |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(rt_bold("Hướng dẫn nhanh", 13.0, tp.text_main));
        ui.add(
            egui::Label::new(
                RichText::new("Bấm vào tên một Mantra (tab Mantras / Summary) hoặc một món Equipment để xem chi tiết ngay tại đây.")
                    .size(10.5)
                    .color(tp.text_muted),
            )
            .wrap(),
        );
        wiki_divider(ui, &tp);
        ui.label(rt_bold("MODIFIER TIER", 9.5, tp.text_dim));
        wiki_stat_row(ui, "Tier 1 (Cloud, Drift, ...)", "+10 E (+8 Neuro)", tp.accent_warn);
        wiki_stat_row(ui, "Tier 2 (Stratus, Rush, ...)", "+20 E (+16 Neuro)", tp.accent_neg);
        wiki_stat_row(ui, "Giới hạn", "18 tổng / 3 mỗi loại", tp.text_main);
        wiki_divider(ui, &tp);
        ui.label(rt_bold("DEEP GEMS CHÍNH", 9.5, tp.text_dim));
        wiki_stat_row(ui, "Blue Gem", "−25% (−45% boots)", tp.accent_info);
        wiki_stat_row(ui, "Warped Blue", "−50% khi bơi", tp.accent_info);
        wiki_stat_row(ui, "Bloodless Gem", "Hồi HP (−20% dmg)", tp.accent_neg);

        if app.state.equipment_summary.is_some() {
            wiki_divider(ui, &tp);
            if ui
                .add(flat_btn(
                    rt_bold("Xem món Equipment đầu tiên", 10.5, tp.header_text),
                    tp.header_bg,
                    tp.border_outer,
                    tp.rounding,
                ))
                .clicked()
            {
                app.select_wiki_equipment(0);
            }
        }
    });
}

fn wiki_stat_row(ui: &mut egui::Ui, label: impl Into<String>, value: impl Into<String>, color: Color32) {
    let tp = pal();
    ui.horizontal(|ui| {
        ui.label(RichText::new(label.into()).size(10.5).color(tp.text_muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(rt_bold(value.into(), 10.5, color));
        });
    });
}

fn rarity_colors(rarity: &str, tp: &ThemePalette) -> (Color32, Color32) {
    match rarity.trim().to_ascii_lowercase().as_str() {
        "common" => (tp.text_muted, tp.bg_input),
        "uncommon" => (tp.accent_pos, tp.bg_pos),
        "rare" => (tp.accent_neg, tp.bg_neg),
        "legendary" => (tp.accent_warn, tp.bg_warn),
        "mythical" | "unique" | "relic" => (tp.accent_info, tp.accent_soft),
        _ => (tp.text_muted, tp.bg_input),
    }
}

pub fn draw_equipment_card(app: &mut BalancerApp, ui: &mut egui::Ui) {
    let Some(eq_sum) = app.state.equipment_summary.clone() else {
        return;
    };
    let tp = pal();
    let prev_sel = app.selected_equip_idx;
    let mut hovered_eq: Option<usize> = None;
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(12.0), |ui| {
        ui.set_width(ui.available_width().max(240.0));
        ui.spacing_mut().item_spacing.y = 8.0;

        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Diamond, tp.accent_pos, "Equipment (Wiki)");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(flat_btn(
                        rt_bold("Mở Inspector lớn", 10.5, tp.header_text),
                        tp.header_bg,
                        tp.border_outer,
                        tp.rounding,
                    ))
                    .clicked()
                {
                    app.show_equip_modal = true;
                }
            });
        });
        if !eq_sum.weapon_label.is_empty() || !eq_sum.outfit_label.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                if !eq_sum.weapon_label.is_empty() {
                    ui.label(RichText::new(&eq_sum.weapon_label).size(10.5).color(tp.text_muted));
                }
                if !eq_sum.weapon_label.is_empty() && !eq_sum.outfit_label.is_empty() {
                    ui.label(RichText::new("•").color(tp.text_dim));
                }
                if !eq_sum.outfit_label.is_empty() {
                    ui.label(RichText::new(&eq_sum.outfit_label).size(10.5).color(tp.text_muted));
                }
            });
        }

        let mut stat_chips: Vec<(String, String)> = eq_sum
            .totals
            .values()
            .map(|s| {
                let label = equipment::format_stat_short(s);
                let mut parts = label.splitn(2, " +");
                let k = parts.next().unwrap_or("").to_string();
                let v = format!("+{}", parts.next().unwrap_or(""));
                (v, k)
            })
            .collect();
        stat_chips.sort_by(|a, b| a.1.cmp(&b.1));
        if !stat_chips.is_empty() {
            draw_wrapped_kv_chips(ui, &stat_chips);
        }
        if !eq_sum.sets.is_empty() {
            let set_str = eq_sum
                .sets
                .iter()
                .map(|(n, c)| format!("{} ({})", n, c))
                .collect::<Vec<_>>()
                .join("  •  ");
            ui.label(RichText::new(format!("Set: {}", set_str)).size(10.5).color(tp.accent_warn));
        }

        wiki_divider(ui, &tp);
        hovered_eq = draw_equipment_wiki_browser(ui, &eq_sum, &mut app.selected_equip_idx, "inline");
    });

    if app.selected_equip_idx != prev_sel {
        app.select_wiki_equipment(app.selected_equip_idx);
    } else if let Some(hi) = hovered_eq {
        app.note_wiki_hover(WikiSelection::Equipment(hi));
    }
}

/// Master-detail Wiki-style Equipment browser modeled directly after deepwoken.co's Wiki drawer.
/// Returns the currently hovered equipment index (if any) so callers can drive live Wiki hover preview.
pub fn draw_equipment_wiki_browser(
    ui: &mut egui::Ui,
    eq_sum: &equipment::EquipmentSummary,
    selected_idx: &mut usize,
    id_prefix: &str,
) -> Option<usize> {
    let tp = pal();
    if eq_sum.items.is_empty() {
        ui.label(RichText::new("Chưa có dữ liệu equipment.").size(11.5).color(tp.text_dim));
        return None;
    }
    if *selected_idx >= eq_sum.items.len() {
        *selected_idx = 0;
    }

    let total_w = ui.available_width();
    let two_pane = total_w >= 650.0;
    let gap = 12.0;
    let left_w = if two_pane { (total_w * 0.56).clamp(300.0, 620.0) } else { total_w };
    let right_w = if two_pane { (total_w - left_w - gap).max(250.0) } else { total_w };
    let mut hovered_idx = None;

    if two_pane {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(left_w);
                hovered_idx = draw_equipment_slot_grid(ui, eq_sum, selected_idx, left_w, id_prefix);
            });
            ui.vertical(|ui| {
                ui.set_width(right_w);
                let show_idx = hovered_idx.unwrap_or(*selected_idx);
                draw_wiki_item_inspector(ui, &eq_sum.items[show_idx], right_w);
            });
        });
    } else {
        hovered_idx = draw_equipment_slot_grid(ui, eq_sum, selected_idx, left_w, id_prefix);
        ui.add_space(10.0);
        let show_idx = hovered_idx.unwrap_or(*selected_idx);
        draw_wiki_item_inspector(ui, &eq_sum.items[show_idx], right_w);
    }
    hovered_idx
}

fn draw_equipment_slot_grid(
    ui: &mut egui::Ui,
    eq_sum: &equipment::EquipmentSummary,
    selected_idx: &mut usize,
    width: f32,
    id_prefix: &str,
) -> Option<usize> {
    let tp = pal();
    let cols = if width >= 430.0 { 3 } else if width >= 280.0 { 2 } else { 1 };
    let gap = 6.0;
    let cell_w = ((width - gap * (cols - 1) as f32) / cols as f32).max(100.0);
    let mut hovered_idx: Option<usize> = None;

    egui::Grid::new(("eq_wiki_grid", id_prefix))
        .num_columns(cols)
        .spacing([gap, gap])
        .min_col_width(cell_w)
        .max_col_width(cell_w)
        .show(ui, |ui| {
            for (i, item) in eq_sum.items.iter().enumerate() {
                let active = *selected_idx == i;
                let (rar_fg, _) = rarity_colors(&item.rarity, &tp);
                let pred_tile = Rect::from_min_size(ui.cursor().min, Vec2::new(cell_w, 78.0));
                let is_hovered = ui.rect_contains_pointer(pred_tile);
                let fill = if active { tp.header_bg } else { tp.bg_input };
                let stroke = if active {
                    Stroke::new(1.5_f32, tp.border_outer)
                } else if is_hovered {
                    Stroke::new(1.25_f32, tp.accent_pos)
                } else {
                    Stroke::new(1.0_f32, tp.border_inner)
                };

                let inner_w = (cell_w - 16.0).max(74.0);
                let name_rt = {
                    let base = rt_bold(
                        &item.name,
                        11.0,
                        if active {
                            tp.header_text
                        } else if is_hovered {
                            tp.accent_pos
                        } else {
                            tp.text_main
                        },
                    );
                    if is_hovered && !active {
                        base.underline()
                    } else {
                        base
                    }
                };
                let resp = Frame::none()
                    .fill(fill)
                    .stroke(stroke)
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::symmetric(8.0, 9.0))
                    .show(ui, |ui| {
                        ui.set_width(inner_w);
                        ui.set_height(60.0);
                        ui.vertical_centered(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(
                                RichText::new(item.slot.to_ascii_uppercase())
                                    .size(9.0)
                                    .color(if active { tp.header_text_muted } else { tp.text_dim }),
                            );
                            ui.add(egui::Label::new(name_rt).truncate());
                            if !item.rolled_pips.is_empty() {
                                ui.horizontal(|ui| {
                                    let n = item.rolled_pips.len();
                                    let dots_w = n as f32 * 9.0 - 2.0;
                                    let lead = ((ui.available_width() - dots_w) * 0.5).max(0.0);
                                    if lead > 0.0 {
                                        ui.add_space(lead);
                                    }
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    for p in &item.rolled_pips {
                                        let (pfg, _) = rarity_colors(&p.rarity, &tp);
                                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                                        ui.painter().circle_filled(dr.center(), 3.0, pfg);
                                    }
                                });
                            } else {
                                ui.label(RichText::new(&item.rarity).size(9.0).color(if active { tp.header_text_muted } else { rar_fg }));
                            }
                        });
                    })
                    .response
                    .interact(Sense::click())
                    .on_hover_text("Di chuột để xem trước Wiki • Bấm để ghim");

                if resp.hovered() || is_hovered {
                    hovered_idx = Some(i);
                }
                if resp.clicked() {
                    *selected_idx = i;
                }
                if (i + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
    hovered_idx
}

pub fn draw_wiki_item_inspector(ui: &mut egui::Ui, item: &equipment::EquippedItemSummary, width: f32) {
    let tp = pal();
    let (rar_fg, rar_bg) = rarity_colors(&item.rarity, &tp);
    let inner_w = (width - 24.0).max(160.0);

    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(11.0), |ui| {
        ui.set_width(inner_w);
        ui.set_max_width(inner_w);
        ui.spacing_mut().item_spacing.y = 6.0;

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add(egui::Label::new(rt_bold(&item.name, 14.0, tp.text_main)).wrap());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 3.0);
                wiki_pill(ui, "EQUIPMENT", tp.header_text, tp.header_bg, tp.border_outer);
                if !item.rarity.is_empty() {
                    wiki_pill(ui, &item.rarity.to_ascii_uppercase(), rar_fg, rar_bg, rar_fg.linear_multiply(0.55));
                }
                if item.stars > 0 {
                    wiki_pill(ui, &format!("{} ★", item.stars), tp.accent_warn, tp.bg_warn, tp.accent_warn.linear_multiply(0.55));
                }
                if !item.enchant.is_empty() && item.enchant != "None" {
                    wiki_pill(ui, &item.enchant.to_ascii_uppercase(), tp.accent_pos, tp.bg_pos, tp.accent_pos.linear_multiply(0.55));
                }
            });
        });

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new("SLOT").size(9.0).color(tp.text_dim));
                ui.label(rt_bold(&item.slot, 10.5, tp.text_main));
            });
            if !item.set_name.is_empty() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(RichText::new("SET").size(9.0).color(tp.text_dim));
                    ui.label(rt_bold(&item.set_name, 10.5, tp.accent_warn));
                });
            }
        });

        wiki_divider(ui, &tp);

        if !item.rolled_pips.is_empty() {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(RichText::new("PIP SLOTS").size(9.0).color(tp.text_dim));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for p in &item.rolled_pips {
                        let (pfg, _) = rarity_colors(&p.rarity, &tp);
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 3.8, pfg);
                    }
                });
            });
        }

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new("INNATE STATS").size(9.0).color(tp.text_dim));
            if item.innate_stats.is_empty() && item.star_hp_bonus == 0 && !item.drowned_bonus {
                ui.label(RichText::new("Không có innate stat").size(10.0).color(tp.text_dim));
            } else {
                for st in &item.innate_stats {
                    wiki_stat_row(
                        ui,
                        &st.stat,
                        fmt_signed(st.value, st.percentage),
                        if st.value >= 0.0 { tp.accent_pos } else { tp.accent_neg },
                    );
                }
                if item.star_hp_bonus > 0 {
                    wiki_stat_row(ui, "Quality Stars", format!("+{} HP", item.star_hp_bonus), tp.accent_warn);
                }
                if item.drowned_bonus {
                    wiki_stat_row(ui, "Drowned Enchant", "+10 HP/+10 E/+5% DvM", tp.accent_pos);
                }
            }
        });

        if !item.rolled_pips.is_empty() {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(RichText::new("ROLLED PIPS").size(9.0).color(tp.text_dim));
                for p in &item.rolled_pips {
                    let (pfg, pbg) = rarity_colors(&p.rarity, &tp);
                    ui.horizontal(|ui| {
                        wiki_pill(ui, &p.rarity.to_ascii_uppercase(), pfg, pbg, pfg.linear_multiply(0.45));
                        ui.label(RichText::new(&p.stat).size(10.5).color(tp.text_main));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let txt = if p.is_bundled_sanity {
                                format!("+{} (+{} E)", fmt_num(p.value), fmt_num(p.value))
                            } else {
                                fmt_signed(p.value, p.percentage)
                            };
                            ui.label(rt_bold(txt, 10.5, tp.accent_pos));
                        });
                    });
                }
            });
        } else if !item.pips_summary.is_empty() {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("PIPS").size(9.0).color(tp.text_dim));
                for line in &item.pips_summary {
                    ui.label(RichText::new(line).size(10.0).color(tp.text_muted));
                }
            });
        }

        // Breakdown Table: STAT | INNATE | PIPS | TOTAL
        let mut tbl: BTreeMap<String, (f32, f32, bool)> = BTreeMap::new();
        for st in &item.innate_stats {
            let e = tbl.entry(st.stat.clone()).or_insert((0.0, 0.0, st.percentage));
            e.0 += st.value;
        }
        if item.star_hp_bonus > 0 {
            let e = tbl.entry("Health".to_string()).or_insert((0.0, 0.0, false));
            e.0 += item.star_hp_bonus as f32;
        }
        if item.drowned_bonus {
            tbl.entry("Health".into()).or_insert((0.0, 0.0, false)).0 += 10.0;
            tbl.entry("Ether".into()).or_insert((0.0, 0.0, false)).0 += 10.0;
            tbl.entry("Damage vs. Monsters".into()).or_insert((0.0, 0.0, true)).0 += 5.0;
            tbl.entry("Monster Armor".into()).or_insert((0.0, 0.0, true)).0 += 5.0;
        }
        for p in &item.rolled_pips {
            if p.stat == "Anchor" {
                tbl.entry("Health".into()).or_insert((0.0, 0.0, false)).1 += 3.0;
                tbl.entry("Posture".into()).or_insert((0.0, 0.0, false)).1 += 0.5;
                tbl.entry("Knockback Resist".into()).or_insert((0.0, 0.0, true)).1 += 10.0;
            } else {
                let e = tbl.entry(p.stat.clone()).or_insert((0.0, 0.0, p.percentage));
                e.1 += p.value;
                if p.is_bundled_sanity {
                    tbl.entry("Ether".into()).or_insert((0.0, 0.0, false)).1 += p.value;
                }
            }
        }

        if !tbl.is_empty() {
            wiki_divider(ui, &tp);
            let c_in = 46.0;
            let c_pip = 42.0;
            let c_tot = 48.0;
            let c_stat = (inner_w - c_in - c_pip - c_tot - 18.0).max(60.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_sized([c_stat, 14.0], egui::Label::new(RichText::new("STAT").size(9.0).color(tp.text_dim)));
                ui.add_sized([c_in, 14.0], egui::Label::new(RichText::new("INNATE").size(9.0).color(tp.text_dim)));
                ui.add_sized([c_pip, 14.0], egui::Label::new(RichText::new("PIPS").size(9.0).color(tp.text_dim)));
                ui.add_sized([c_tot, 14.0], egui::Label::new(RichText::new("TOTAL").size(9.0).color(tp.text_dim)));
            });
            for (sname, (inv, pipv, is_pct)) in tbl {
                let tot = inv + pipv;
                if tot == 0.0 {
                    continue;
                }
                wiki_divider(ui, &tp);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.add_sized(
                        [c_stat, 16.0],
                        egui::Label::new(RichText::new(&sname).size(10.0).color(tp.text_main)).truncate(),
                    );
                    ui.add_sized(
                        [c_in, 16.0],
                        egui::Label::new(
                            RichText::new(if inv == 0.0 { "—".to_string() } else { fmt_signed_short(inv, is_pct) })
                                .size(10.0)
                                .color(tp.text_muted),
                        ),
                    );
                    ui.add_sized(
                        [c_pip, 16.0],
                        egui::Label::new(
                            RichText::new(if pipv == 0.0 { "—".to_string() } else { fmt_signed_short(pipv, is_pct) })
                                .size(10.0)
                                .color(tp.accent_pos),
                        ),
                    );
                    ui.add_sized(
                        [c_tot, 16.0],
                        egui::Label::new(rt_bold(fmt_signed_short(tot, is_pct), 10.0, tp.text_main)),
                    );
                });
            }
        }

        if !item.innate_talents.is_empty() {
            wiki_divider(ui, &tp);
            ui.label(RichText::new("TALENTS").size(9.0).color(tp.text_dim));
            ui.horizontal_wrapped(|ui| {
                for t in &item.innate_talents {
                    wiki_pill(ui, t, tp.accent_pos, tp.bg_pos, tp.accent_pos.linear_multiply(0.45));
                }
            });
        }
    });
}

fn wiki_pill(ui: &mut egui::Ui, label: &str, fg: Color32, bg: Color32, stroke: Color32) {
    let tp = pal();
    Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, stroke))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(5.0, 2.0))
        .show(ui, |ui| {
            ui.label(rt_bold(label, 9.0, fg));
        });
}

fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{}", v.round() as i32)
    } else {
        format!("{:.1}", v)
    }
}

fn fmt_signed(v: f32, pct: bool) -> String {
    let sfx = if pct { "%" } else { "" };
    if v >= 0.0 {
        format!("+{}{}", fmt_num(v), sfx)
    } else {
        format!("{}{}", fmt_num(v), sfx)
    }
}

fn fmt_signed_short(v: f32, pct: bool) -> String {
    let sfx = if pct { "%" } else { "" };
    format!("{}{}", fmt_num(v), sfx)
}
