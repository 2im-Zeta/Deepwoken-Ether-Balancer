pub mod mantras;
pub mod setup;
pub mod simulator;
pub mod summary;

use crate::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    Setup,
    Mantras,
    Simulator,
    Summary,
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
                    let c = app.state.calc_cost(&it);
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
            .map(|m| app.state.calc_cost(&app.state.get_item(m)).final_cost)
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

pub fn draw_header(app: &mut BalancerApp, ui: &mut egui::Ui) {
    let tp = pal();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        // Compact brand emblem
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, Rounding::same(8.0), tp.accent_soft);
        p.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, tp.accent.linear_multiply(0.55)));
        paint_icon(p, rect.shrink(5.0), IconKind::Diamond, tp.accent);

        ui.label(rt_bold("Ether Balancer", 15.0, TEXT_MAIN));

        // Version / Auto-update pill (highlights subtly when new release is available)
        let has_update = matches!(app.update_state, UpdateUiState::Available(_));
        let upd_label = match &app.update_state {
            UpdateUiState::Available(info) => format!("● v{} mới", info.version),
            UpdateUiState::Downloading { .. } => "Đang tải...".to_string(),
            _ => format!("v{}", APP_VERSION),
        };
        let upd_btn = egui::Button::new(rt_bold(
            upd_label,
            10.5,
            if has_update { Color32::from_rgb(16, 20, 24) } else { TEXT_MUTED },
        ))
        .fill(if has_update { ACCENT_GREEN } else { tp.bg_input })
        .stroke(Stroke::new(1.0_f32, if has_update { ACCENT_GREEN } else { tp.border }))
        .rounding(Rounding::same(10.0))
        .min_size(Vec2::new(0.0, 22.0));
        if ui
            .add(upd_btn)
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

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            // Secondary menu popover ("Khác ▾") for Link Builder & updates
            ui.menu_button(RichText::new("Khác ▾").size(11.5).color(TEXT_MUTED), |ui| {
                ui.set_min_width(210.0);
                if ui.button("🔗  Nhập từ Link Builder (deepwoken.co)").clicked() {
                    app.url_error = None;
                    app.show_url_modal = true;
                    ui.close_menu();
                }
                if ui.button("⟳  Kiểm tra cập nhật GitHub").clicked() {
                    app.show_update_modal = true;
                    if matches!(
                        app.update_state,
                        UpdateUiState::Idle | UpdateUiState::UpToDate(_) | UpdateUiState::Error(_)
                    ) {
                        app.start_manual_update_check();
                    }
                    ui.close_menu();
                }
                if app.state.equipment_summary.is_some() {
                    ui.separator();
                    if ui.button("🛡  Xem chi tiết Equipment").clicked() {
                        app.show_equip_modal = true;
                        ui.close_menu();
                    }
                }
            });

            // Reset (subtle ghost button)
            let reset_btn = egui::Button::new(RichText::new("Reset").size(11.5).color(TEXT_MUTED))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::new(1.0_f32, tp.border))
                .rounding(Rounding::same(6.0))
                .min_size(Vec2::new(0.0, 28.0));
            if ui
                .add(reset_btn)
                .on_hover_text("Xóa chọn tất cả Mantra và đưa Modifier về mặc định")
                .clicked()
            {
                app.show_reset_confirm = true;
            }

            // Theme
            if ui
                .add(
                    egui::Button::new(RichText::new("Theme").size(11.5).color(TEXT_MAIN))
                        .fill(tp.bg_input)
                        .stroke(Stroke::new(1.0_f32, tp.border))
                        .rounding(Rounding::same(6.0))
                        .min_size(Vec2::new(0.0, 28.0)),
                )
                .on_hover_text("Tùy chỉnh màu sắc, hình nền, GIF hoặc Video")
                .clicked()
            {
                app.bg_player.ffmpeg_available = bg_media::find_ffmpeg().is_some();
                app.show_theme_modal = true;
            }

            // Presets
            if ui
                .add(
                    egui::Button::new(RichText::new("Presets").size(11.5).color(TEXT_MAIN))
                        .fill(tp.bg_input)
                        .stroke(Stroke::new(1.0_f32, tp.border))
                        .rounding(Rounding::same(6.0))
                        .min_size(Vec2::new(0.0, 28.0)),
                )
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

            // Primary CTA: Auto-Tune (soft desaturated blue)
            let auto_btn = egui::Button::new(rt_bold("Auto-Tune", 11.5, Color32::from_rgb(16, 19, 26)))
                .fill(tp.accent)
                .stroke(Stroke::NONE)
                .rounding(Rounding::same(6.0))
                .min_size(Vec2::new(0.0, 28.0));
            if ui
                .add(auto_btn)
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

            // Import .json
            if ui
                .add(
                    egui::Button::new(RichText::new("Import .json").size(11.5).color(TEXT_MAIN))
                        .fill(tp.bg_input)
                        .stroke(Stroke::new(1.0_f32, tp.border))
                        .rounding(Rounding::same(6.0))
                        .min_size(Vec2::new(0.0, 28.0)),
                )
                .on_hover_text("Mở file .json xuất từ Deepwoken Builder")
                .clicked()
            {
                app.open_import_dialog();
            }

            // Build name input (clamps neatly on narrower windows)
            let name_w = (ui.available_width() - 12.0).clamp(110.0, 200.0);
            ui.add_sized(
                [name_w, 28.0],
                TextEdit::singleline(&mut app.state.build_name)
                    .hint_text("Tên build...")
                    .margin(Margin::symmetric(8.0, 5.0)),
            );
        });
    });
}

pub fn draw_tab_bar(app: &mut BalancerApp, ui: &mut egui::Ui, sel_count: usize) {
    let tp = pal();
    let tabs: [(AppTab, String); 4] = [
        (AppTab::Setup, "Build & Chỉ số".to_string()),
        (AppTab::Mantras, format!("Danh sách Mantra ({})", sel_count)),
        (AppTab::Simulator, "Mô phỏng & Phân tích".to_string()),
        (AppTab::Summary, format!("Tổng kết Build ({})", sel_count)),
    ];

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
        for (tab, label) in tabs {
            let active = app.active_tab == tab;
            let text = if active {
                rt_bold(label, 12.0, tp.accent)
            } else {
                RichText::new(label).size(12.0).color(TEXT_MUTED)
            };
            let btn = egui::Button::new(text)
                .fill(if active { tp.accent_soft } else { Color32::TRANSPARENT })
                .stroke(Stroke::new(
                    1.0_f32,
                    if active { tp.accent.linear_multiply(0.55) } else { Color32::TRANSPARENT },
                ))
                .rounding(Rounding::same(6.0))
                .min_size(Vec2::new(0.0, 30.0));
            let resp = ui.add(btn);
            if active {
                let r = resp.rect;
                ui.painter().rect_filled(
                    Rect::from_min_max(
                        Pos2::new(r.left() + 10.0, r.bottom() - 2.0),
                        Pos2::new(r.right() - 10.0, r.bottom()),
                    ),
                    Rounding::same(1.0),
                    tp.accent,
                );
            }
            if resp.clicked() {
                app.active_tab = tab;
            }
        }
    });
}

pub fn draw_bottom_status_bar(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;

        let me_txt = if !app.state.manual_ether && (m.max_ether_exact - m.max_ether_exact.round()).abs() > 0.01 {
            format!("{:.1} E", m.max_ether_exact)
        } else {
            format!("{} E", m.max_ether)
        };
        status_kv(ui, "Max Ether", &me_txt, tp.accent)
            .on_hover_text(ether_breakdown_tooltip(&app.state));
        thin_sep(ui, tp.border);

        status_kv(ui, "Max Tempo", &format!("{}", m.max_tempo), TEXT_MAIN);
        thin_sep(ui, tp.border);

        let combo_color = if m.combo_cost > m.combo_budget {
            ACCENT_ROSE
        } else if m.combo_cost as f32 > m.combo_budget as f32 * 0.85 {
            ACCENT_AMBER
        } else {
            TEXT_MAIN
        };
        status_kv(
            ui,
            "Ngân sách Combo",
            &format!("{} / {} E", m.combo_cost, m.combo_budget),
            combo_color,
        );
        thin_sep(ui, tp.border);

        let left_color = if m.ether_left < m.reserve {
            ACCENT_ROSE
        } else {
            ACCENT_GREEN
        };
        status_kv(
            ui,
            "Dự phòng còn",
            &format!("{} E (mốc {} E)", m.ether_left, m.reserve),
            left_color,
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            draw_over_cap_pill(app, ui);
        });
    });
}

fn status_kv(ui: &mut egui::Ui, label: &str, value: &str, color: Color32) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(RichText::new(label).size(11.0).color(TEXT_DIM));
        ui.label(rt_bold(value, 11.5, color))
    })
    .response
}

fn thin_sep(ui: &mut egui::Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(1.0, 14.0), Sense::hover());
    ui.painter().rect_filled(r, Rounding::ZERO, color);
}

pub fn draw_over_cap_pill(app: &mut BalancerApp, ui: &mut egui::Ui) {
    let over_caps = app.state.over_cap_modifiers(&app.mantras);
    if over_caps.is_empty() {
        return;
    }
    let clamp_btn = egui::Button::new(rt_bold(
        format!("{} vượt cap • Cắt về 3", over_caps.len()),
        10.5,
        ACCENT_ROSE,
    ))
    .fill(BG_ROSE)
    .stroke(Stroke::new(1.0_f32, ACCENT_ROSE.linear_multiply(0.55)))
    .rounding(Rounding::same(12.0))
    .min_size(Vec2::new(0.0, 22.0));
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

pub fn draw_equipment_card(app: &mut BalancerApp, ui: &mut egui::Ui) {
    let Some(eq_sum) = app.state.equipment_summary.clone() else {
        return;
    };
    let tp = pal();
    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Diamond, tp.accent, "Chỉ số Equipment");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(rt_bold("Chi tiết", 11.0, tp.accent))
                            .fill(tp.accent_soft)
                            .stroke(Stroke::new(1.0_f32, tp.accent.linear_multiply(0.45)))
                            .rounding(Rounding::same(6.0)),
                    )
                    .clicked()
                {
                    app.show_equip_modal = true;
                }
            });
        });

        if !eq_sum.weapon_label.is_empty() || !eq_sum.outfit_label.is_empty() {
            ui.add_space(6.0);
            if !eq_sum.weapon_label.is_empty() {
                ui.label(
                    RichText::new(format!("Vũ khí: {}", eq_sum.weapon_label))
                        .size(11.5)
                        .color(TEXT_MAIN),
                );
            }
            if !eq_sum.outfit_label.is_empty() {
                ui.label(
                    RichText::new(format!("Outfit: {}", eq_sum.outfit_label))
                        .size(11.5)
                        .color(TEXT_MUTED),
                );
            }
        }

        ui.add_space(8.0);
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
        if stat_chips.is_empty() {
            ui.label(RichText::new("Chưa có dữ liệu equipment.").size(11.0).color(TEXT_DIM));
        } else {
            draw_wrapped_kv_chips(ui, &stat_chips);
        }

        if !eq_sum.sets.is_empty() {
            ui.add_space(8.0);
            let set_str = eq_sum
                .sets
                .iter()
                .map(|(n, c)| format!("{} ({})", n, c))
                .collect::<Vec<_>>()
                .join("  •  ");
            ui.label(
                RichText::new(format!("Set: {}", set_str))
                    .size(11.0)
                    .color(ACCENT_AMBER),
            );
        }
        if !eq_sum.innate_talents.is_empty() {
            ui.add_space(3.0);
            ui.label(
                RichText::new(format!("Talent từ đồ: {}", eq_sum.innate_talents.join(", ")))
                    .size(11.0)
                    .color(TEXT_MUTED),
            );
        }
    });
}
