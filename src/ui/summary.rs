use crate::ui::{draw_equipment_card, BuildMetrics};
use crate::*;

pub fn draw(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let max_w = ui.available_width().min(1180.0);

    // Prepare materials + summary text up front
    let mut mats: BTreeMap<String, u32> = BTreeMap::new();
    for (_, it, _) in &m.all_costs {
        for (nm, &n) in &it.mods {
            if n > 0 {
                *mats.entry(nm.clone()).or_insert(0) += n;
            }
        }
        if !it.spark.is_empty() && it.spark != "None" {
            for sp in it.spark.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()) {
                *mats.entry(format!("{} Spark", sp)).or_insert(0) += 1;
            }
        }
        if !it.gem.is_empty() && it.gem != "None" {
            *mats.entry(format!("{} Gem", it.gem)).or_insert(0) += 1;
        }
    }
    let mut mat_entries: Vec<(String, u32)> = mats.into_iter().collect();
    mat_entries.sort_by(|a, b| b.1.cmp(&a.1));
    app.last_mats_clipboard = mat_entries
        .iter()
        .map(|(k, v)| format!("{}x {}", v, k))
        .collect::<Vec<_>>()
        .join(", ");

    let build_text_summary = build_share_text(app, m, &mat_entries);

    let mut open_mod_for: Option<Mantra> = None;

    ScrollArea::vertical()
        .id_salt("summary_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let pad_x = ((ui.available_width() - max_w) * 0.5).max(0.0);
            ui.horizontal(|ui| {
                if pad_x > 0.0 {
                    ui.add_space(pad_x);
                }
                ui.vertical(|ui| {
                    ui.set_width(max_w);
                    ui.spacing_mut().item_spacing.y = 14.0;

                    // Header bar for quick share/export
                    ui.horizontal_wrapped(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            let title = if app.state.build_name.trim().is_empty() {
                                "Tổng kết Build hiện tại".to_string()
                            } else {
                                format!("Tổng kết: {}", app.state.build_name.trim())
                            };
                            ui.label(rt_bold(title, 16.0, TEXT_MAIN));
                            ui.label(
                                RichText::new(format!(
                                    "{} Mantra đã chọn  •  {} chiêu Combo chính  •  Max Ether {} E  •  Combo {} / {} E",
                                    m.selected.len(),
                                    m.combo.len(),
                                    m.max_ether,
                                    m.combo_cost,
                                    m.combo_budget
                                ))
                                .size(11.5)
                                .color(TEXT_MUTED),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if ui
                                .add(
                                    egui::Button::new(rt_bold("Lưu Preset", 11.5, Color32::from_rgb(16, 19, 26)))
                                        .fill(tp.accent)
                                        .stroke(Stroke::NONE)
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
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Copy tóm tắt build").size(11.5).color(TEXT_MAIN))
                                        .fill(tp.bg_input)
                                        .stroke(Stroke::new(1.0_f32, tp.border))
                                        .rounding(Rounding::same(6.0))
                                        .min_size(Vec2::new(0.0, 28.0)),
                                )
                                .clicked()
                            {
                                ui.ctx().copy_text(build_text_summary.clone());
                                app.show_toast("Đã copy tóm tắt build để chia sẻ!");
                            }
                        });
                    });

                    if m.all_costs.is_empty() {
                        card_frame(BG_CARD, BORDER).show(ui, |ui| {
                            ui.add_space(24.0);
                            ui.vertical_centered(|ui| {
                                ui.label(rt_bold("Build chưa có Mantra nào", 14.0, TEXT_MUTED));
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("Hãy qua tab \"Danh sách Mantra\" chọn các chiêu trong build hoặc bấm \"Import .json\".")
                                        .size(12.0)
                                        .color(TEXT_DIM),
                                );
                                ui.add_space(12.0);
                                if ui
                                    .add(
                                        egui::Button::new(rt_bold("Mở Danh sách Mantra", 12.0, Color32::from_rgb(16, 19, 26)))
                                            .fill(tp.accent)
                                            .rounding(Rounding::same(6.0)),
                                    )
                                    .clicked()
                                {
                                    app.active_tab = crate::ui::AppTab::Mantras;
                                }
                            });
                            ui.add_space(24.0);
                        });
                        return;
                    }

                    // Split strictly into Combo chính vs Mantra còn lại (zero unused clutter!)
                    let combo_rows: Vec<_> = m
                        .all_costs
                        .iter()
                        .filter(|(_, it, _)| it.combo)
                        .collect();
                    let other_rows: Vec<_> = m
                        .all_costs
                        .iter()
                        .filter(|(_, it, _)| !it.combo)
                        .collect();

                    if !combo_rows.is_empty() {
                        card_frame(BG_CARD, ACCENT_AMBER.linear_multiply(0.45)).show(ui, |ui| {
                            ui.set_width((ui.available_width()).max(240.0));
                            ui.spacing_mut().item_spacing.y = 6.0;
                            ui.horizontal(|ui| {
                                ui.label(rt_bold(format!("Combo chính ({} chiêu)", combo_rows.len()), 13.0, ACCENT_AMBER));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(rt_bold(format!("Tổng: {} / {} E", m.combo_cost, m.combo_budget), 12.0, TEXT_MAIN));
                                });
                            });
                            let row_w = ui.available_width();
                            for &(mm, it, c) in &combo_rows {
                                if draw_summary_row(app, ui, mm, it, c, m.max_ether, row_w) {
                                    open_mod_for = Some(mm.clone());
                                }
                            }
                        });
                    }

                    if !other_rows.is_empty() {
                        card_frame(BG_CARD, BORDER).show(ui, |ui| {
                            ui.set_width((ui.available_width()).max(240.0));
                            ui.spacing_mut().item_spacing.y = 6.0;
                            ui.label(rt_bold(format!("Mantra còn lại trong Build ({} chiêu)", other_rows.len()), 13.0, TEXT_MAIN));
                            let row_w = ui.available_width();
                            for &(mm, it, c) in &other_rows {
                                if draw_summary_row(app, ui, mm, it, c, m.max_ether, row_w) {
                                    open_mod_for = Some(mm.clone());
                                }
                            }
                        });
                    }

                    // Bottom 2-col cards: Gem Distribution & Materials Shopping List
                    let two_col = max_w >= 760.0;
                    let gap = 14.0;
                    let col_w = if two_col { (max_w - gap) * 0.5 } else { max_w };

                    if two_col {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                draw_gem_dist_card(ui, m);
                            });
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                draw_materials_card(app, ui, &mat_entries);
                            });
                        });
                    } else {
                        draw_gem_dist_card(ui, m);
                        draw_materials_card(app, ui, &mat_entries);
                    }

                    if app.state.equipment_summary.is_some() {
                        draw_equipment_card(app, ui);
                    }

                    ui.add_space(28.0);
                });
            });
        });

    if let Some(mm) = open_mod_for {
        app.open_mod_modal(&mm);
    }
}

fn draw_summary_row(
    app: &BalancerApp,
    ui: &mut egui::Ui,
    mm: &Mantra,
    it: &ItemState,
    c: &model::CostResult,
    max_ether: i32,
    row_w: f32,
) -> bool {
    let tp = pal();
    let (lvl, lvl_label, pct) = CostLevel::classify(c.final_cost, max_ether);
    let is_wisp_ignored = app.state.ignore_wisp_ether && mm.mtype == "Wisp";
    let (fg, bg) = if is_wisp_ignored {
        (TEXT_MUTED, tp.bg_input)
    } else {
        match lvl {
            CostLevel::Light => (ACCENT_GREEN, BG_GREEN),
            CostLevel::Mid => (ACCENT_AMBER, BG_AMBER),
            CostLevel::Heavy => (ACCENT_ROSE, BG_ROSE),
        }
    };

    let mut parts: Vec<String> = Vec::new();
    for (mn, &cnt) in &it.mods {
        if cnt > 0 {
            let tag = if modifier_tier(mn) == Some(2) { "T2" } else { "T1" };
            parts.push(format!("{} {} ({})", cnt, short_mod_name(mn), tag));
        }
    }
    if !it.spark.is_empty() && it.spark != "None" {
        parts.push(format!("Spark: {}", it.spark));
    }
    let mods_text = if parts.is_empty() { "Không mod".to_string() } else { parts.join(" • ") };
    let gd = gem_def(&it.gem);

    // Deterministic column math so EVERY row aligns strictly within row_w with zero clipping!
    let inner_pad = 12.0;
    let inner_w = (row_w - inner_pad * 2.0 - 2.0).max(460.0);
    let gap = 10.0;
    let col_name = (inner_w * 0.24).clamp(160.0, 230.0);
    let col_gem = 96.0;
    let col_cost = 122.0;
    let col_edit = 44.0;
    let col_mod = (inner_w - col_name - col_gem - col_cost - col_edit - gap * 4.0).max(90.0);

    let mut clicked_edit = false;
    Frame::none()
        .fill(tp.bg_input)
        .stroke(Stroke::new(1.0_f32, tp.border))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(inner_pad, 8.0))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // 1) Name + category
                ui.allocate_ui_with_layout(
                    Vec2::new(col_name, 34.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(col_name);
                        ui.set_max_width(col_name);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add(egui::Label::new(rt_bold(&mm.name, 12.5, TEXT_MAIN)).truncate());
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{} • {} • Gốc {} E", mm.category, mm.mtype, it.base_ether))
                                    .size(10.0)
                                    .color(TEXT_DIM),
                            )
                            .truncate(),
                        );
                    },
                );

                // 2) Mods summary (strictly bounded)
                ui.allocate_ui_with_layout(
                    Vec2::new(col_mod, 30.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_width(col_mod);
                        ui.set_max_width(col_mod);
                        ui.add(
                            egui::Label::new(RichText::new(&mods_text).size(11.0).color(TEXT_MUTED))
                                .truncate(),
                        )
                        .on_hover_text(&mods_text);
                    },
                );

                // 3) Gem badge (fixed width)
                ui.allocate_ui_with_layout(
                    Vec2::new(col_gem, 28.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_width(col_gem);
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                        paint_icon(ui.painter(), dr, IconKind::Diamond, rgb(gd.color));
                        ui.add(
                            egui::Label::new(rt_bold(
                                if it.gem == "None" { "—" } else { &it.gem },
                                11.0,
                                rgb(gd.fg),
                            ))
                            .truncate(),
                        );
                    },
                );

                // 4) Cost badge (fixed width so right edge never jumps)
                ui.allocate_ui_with_layout(
                    Vec2::new(col_cost, 28.0),
                    Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        Frame::none()
                            .fill(bg)
                            .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.45)))
                            .rounding(Rounding::same(5.0))
                            .inner_margin(Margin::symmetric(6.0, 4.0))
                            .show(ui, |ui| {
                                let txt = if is_wisp_ignored {
                                    format!("{} E • Wisp", c.final_cost)
                                } else {
                                    format!("{} E • {} {}%", c.final_cost, lvl_label, (pct * 100.0).round() as i32)
                                };
                                ui.label(rt_bold(txt, 10.5, fg));
                            });
                    },
                );

                // 5) Quick edit mods button (fixed width)
                ui.allocate_ui_with_layout(
                    Vec2::new(col_edit, 28.0),
                    Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        if ui
                            .add_sized(
                                [col_edit, 24.0],
                                egui::Button::new(RichText::new("Sửa").size(10.5).color(tp.accent))
                                    .fill(tp.bg_card)
                                    .stroke(Stroke::new(1.0_f32, tp.border_strong))
                                    .rounding(Rounding::same(5.0)),
                            )
                            .clicked()
                        {
                            clicked_edit = true;
                        }
                    },
                );
            });
        });

    clicked_edit
}

fn draw_gem_dist_card(ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let mut gem_counts: BTreeMap<String, usize> = BTreeMap::new();
    for (_, it, _) in &m.all_costs {
        let g = if it.gem.is_empty() { "None" } else { it.gem.as_str() };
        *gem_counts.entry(g.to_string()).or_insert(0) += 1;
    }
    let mut gem_entries: Vec<(String, usize)> = gem_counts.into_iter().collect();
    gem_entries.sort_by(|a, b| b.1.cmp(&a.1));

    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Gem, tp.accent, "Phân bổ Deep Gems");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{} chiêu", m.selected.len())).size(11.0).color(TEXT_DIM));
            });
        });
        for (gname, cnt) in gem_entries {
            let gd = gem_def(&gname);
            let frac = cnt as f32 / m.selected.len().max(1) as f32;
            ui.horizontal(|ui| {
                let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                paint_icon(ui.painter(), dr, IconKind::Diamond, rgb(gd.color));
                ui.add_sized(
                    [88.0, 16.0],
                    egui::Label::new(rt_bold(if gname == "None" { "Chưa gắn" } else { &gname }, 11.0, rgb(gd.fg))),
                );
                let bw = (ui.available_width() - 32.0).max(70.0);
                let (br, _) = ui.allocate_exact_size(Vec2::new(bw, 10.0), Sense::hover());
                ui.painter().rect_filled(br, Rounding::same(5.0), tp.bg_input);
                ui.painter().rect_filled(
                    Rect::from_min_size(br.min, Vec2::new(br.width() * frac, br.height())),
                    Rounding::same(5.0),
                    rgb(gd.color),
                );
                ui.label(rt_bold(format!("{}", cnt), 11.0, TEXT_MAIN));
            });
        }
    });
}

fn draw_materials_card(app: &mut BalancerApp, ui: &mut egui::Ui, mat_entries: &[(String, u32)]) {
    let tp = pal();
    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Box, ACCENT_GREEN, "Nguyên liệu cần gom");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(rt_bold("Copy", 10.5, TEXT_MAIN))
                            .fill(tp.bg_input)
                            .stroke(Stroke::new(1.0_f32, tp.border_strong))
                            .rounding(Rounding::same(5.0)),
                    )
                    .clicked()
                {
                    if app.last_mats_clipboard.is_empty() {
                        app.show_toast("Chưa có nguyên liệu để copy.");
                    } else {
                        ui.ctx().copy_text(app.last_mats_clipboard.clone());
                        app.show_toast("Đã copy danh sách nguyên liệu!");
                    }
                }
            });
        });
        if mat_entries.is_empty() {
            ui.label(RichText::new("Chưa cần nguyên liệu nào.").size(11.5).color(TEXT_DIM));
        } else {
            draw_wrapped_mat_chips(ui, mat_entries);
        }
    });
}

fn build_share_text(app: &BalancerApp, m: &BuildMetrics, mats: &[(String, u32)]) -> String {
    let name = if app.state.build_name.trim().is_empty() {
        "Deepwoken Build"
    } else {
        app.state.build_name.trim()
    };
    let mut out = format!(
        "=== {} ===\nMax Ether: {} E | Max Tempo: {} | Combo: {}/{} E | Dự phòng: {} E\n",
        name, m.max_ether, m.max_tempo, m.combo_cost, m.combo_budget, m.ether_left
    );
    for (mm, it, c) in &m.all_costs {
        let mut mods: Vec<String> = it
            .mods
            .iter()
            .filter(|(_, &cnt)| cnt > 0)
            .map(|(k, cnt)| format!("{}x {}", cnt, short_mod_name(k)))
            .collect();
        if !it.spark.is_empty() && it.spark != "None" {
            mods.push(format!("{} Spark", it.spark));
        }
        let tag = if it.combo { "[COMBO] " } else { "" };
        out.push_str(&format!(
            "- {}{} ({} E) | Gem: {} | {}\n",
            tag,
            mm.name,
            c.final_cost,
            it.gem,
            if mods.is_empty() { "No mod".to_string() } else { mods.join(", ") }
        ));
    }
    if !mats.is_empty() {
        let ml: Vec<String> = mats.iter().map(|(k, v)| format!("{}x {}", v, k)).collect();
        out.push_str(&format!("Nguyên liệu: {}\n", ml.join(", ")));
    }
    out
}
