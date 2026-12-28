use crate::*;

pub fn draw(app: &mut BalancerApp, ui: &mut egui::Ui) {
    let tp = pal();
    let max_ether = app.state.max_ether();
    let count_all = app.mantras.len();
    let count_sel = app
        .mantras
        .iter()
        .filter(|m| app.state.get_item(m).selected)
        .count();
    let count_combo = app
        .mantras
        .iter()
        .filter(|m| {
            let it = app.state.get_item(m);
            it.selected && it.combo
        })
        .count();

    // Compact Filter Header Card
    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);

            // Search box with vector magnifying glass
            let (sr, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            paint_icon(ui.painter(), sr, IconKind::Search, TEXT_DIM);
            let search_w = (ui.available_width() * 0.28).clamp(170.0, 290.0);
            let search_edit = TextEdit::singleline(&mut app.search)
                .hint_text("Tìm Mantra, Mod, Gem... (Ctrl+F)")
                .margin(Margin::symmetric(10.0, 6.0))
                .desired_width(search_w);
            let sresp = ui.add(search_edit);
            if app.focus_search {
                sresp.request_focus();
                app.focus_search = false;
            }

            // Type dropdown
            ComboBox::from_id_salt("type_filter_tab2")
                .width(126.0)
                .selected_text(match app.type_filter.as_str() {
                    "ALL" => "Mọi loại",
                    other => other,
                })
                .show_ui(ui, |ui| {
                    for (val, lbl) in [
                        ("ALL", "Mọi loại"),
                        ("Combat", "Combat"),
                        ("Mobility", "Mobility"),
                        ("Support", "Support"),
                        ("Wisp", "Wisp"),
                    ] {
                        ui.selectable_value(&mut app.type_filter, val.to_string(), lbl);
                    }
                });

            // View sub-filters
            view_tab(ui, &mut app.view, ViewMode::All, format!("Tất cả ({})", count_all));
            view_tab(ui, &mut app.view, ViewMode::Selected, format!("Trong Build ({})", count_sel));
            view_tab(ui, &mut app.view, ViewMode::Combo, format!("Combo chính ({})", count_combo));

            // Collapsible Category pills toggle (ASCII +/- avoids tofu box in Segoe UI)
            let cat_btn_lbl = if app.show_cat_pills { "Hệ (-)" } else { "Hệ (+)" };
            let cat_active = app.category != "ALL";
            if ui
                .add(
                    egui::Button::new(rt_bold(
                        if cat_active {
                            format!("{} ({})", app.category, if app.show_cat_pills { "-" } else { "+" })
                        } else {
                            cat_btn_lbl.to_string()
                        },
                        11.5,
                        if cat_active { tp.accent } else { TEXT_MUTED },
                    ))
                    .fill(if cat_active { tp.accent_soft } else { tp.bg_input })
                    .stroke(Stroke::new(1.0_f32, if cat_active { tp.accent.linear_multiply(0.5) } else { tp.border }))
                    .rounding(Rounding::same(6.0))
                    .min_size(Vec2::new(0.0, 28.0)),
                )
                .clicked()
            {
                app.show_cat_pills = !app.show_cat_pills;
            }

            // Clear filter button when active
            let has_filter =
                !app.search.trim().is_empty() || app.category != "ALL" || app.type_filter != "ALL";
            if has_filter {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Xóa lọc").size(11.5).color(ACCENT_ROSE))
                            .fill(BG_ROSE)
                            .stroke(Stroke::new(1.0_f32, ACCENT_ROSE.linear_multiply(0.45)))
                            .rounding(Rounding::same(6.0))
                            .min_size(Vec2::new(0.0, 28.0)),
                    )
                    .clicked()
                {
                    app.search.clear();
                    app.category = "ALL".to_string();
                    app.type_filter = "ALL".to_string();
                }
            }
        });

        // Collapsible smooth horizontal category pill bar
        if app.show_cat_pills {
            ScrollArea::horizontal()
                .id_salt("cat_pills_tab2")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for c in &app.categories {
                            let active = &app.category == c;
                            let label = if c == "ALL" { "Tất cả hệ" } else { c.as_str() };
                            let btn = egui::Button::new(if active {
                                rt_bold(label, 11.0, Color32::from_rgb(16, 19, 26))
                            } else {
                                RichText::new(label).size(11.0).color(TEXT_MUTED)
                            })
                            .fill(if active { tp.accent } else { tp.bg_input })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active { tp.accent } else { tp.border },
                            ))
                            .rounding(Rounding::same(12.0));
                            if ui.add(btn).clicked() {
                                app.category = c.clone();
                            }
                        }
                    });
                });
        }
    });

    ui.add_space(10.0);

    // Filter rows
    let q = app.search.trim().to_ascii_lowercase();
    let filtered_indices: Vec<usize> = app
        .mantras
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            let it = app.state.get_item(m);
            match app.view {
                ViewMode::Selected => {
                    if !it.selected {
                        return false;
                    }
                }
                ViewMode::Combo => {
                    if !it.selected || !it.combo {
                        return false;
                    }
                }
                ViewMode::All => {}
            }
            if app.category != "ALL" && m.category != app.category {
                return false;
            }
            if app.type_filter != "ALL" && m.mtype != app.type_filter {
                return false;
            }
            if !q.is_empty() {
                let hay = format!(
                    "{} {} {} {} {} {}",
                    m.name, m.category, m.mtype, m.recommended_gems, it.gem, m.note
                )
                .to_ascii_lowercase();
                let mod_hit = it
                    .mods
                    .iter()
                    .any(|(k, &v)| v > 0 && k.to_ascii_lowercase().contains(&q));
                if !hay.contains(&q) && !mod_hit && !it.spark.to_ascii_lowercase().contains(&q) {
                    return false;
                }
            }
            true
        })
        .map(|(i, _)| i)
        .collect();

    // Responsive column geometry (full-width workspace!)
    let total_w = ui.available_width();
    let name_w = (total_w * 0.22).clamp(190.0, 270.0);
    let col_sel = 38.0;
    let col_combo = 48.0;
    let col_base = 64.0;
    let col_gem = 132.0;
    let col_cost = 98.0;
    let spacing_sum = 6.0 * 8.0 + 24.0;
    let mod_w = (total_w - col_sel - col_combo - name_w - col_base - col_gem - col_cost - spacing_sum).max(160.0);

    // Column Header
    Frame::none()
        .fill(tp.bg_card)
        .stroke(Stroke::new(1.0_f32, tp.border))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                col_hdr(ui, col_sel, "Chọn");
                col_hdr(ui, col_combo, "Combo");
                col_hdr(ui, name_w, "Mantra");
                col_hdr(ui, col_base, "Gốc");
                col_hdr(ui, mod_w, "Modifiers & Spark");
                col_hdr(ui, col_gem, "Deep Gem");
                col_hdr(ui, col_cost, "Chi phí");
            });
        });

    ui.add_space(6.0);

    if filtered_indices.is_empty() {
        ui.add_space(56.0);
        ui.vertical_centered(|ui| {
            ui.label(rt_bold("Không tìm thấy Mantra phù hợp", 14.0, TEXT_MUTED));
            ui.add_space(6.0);
            ui.label(
                RichText::new("Thử xóa bộ lọc hoặc chuyển về tab \"Tất cả\".")
                    .size(12.0)
                    .color(TEXT_DIM),
            );
        });
        return;
    }

    let mut modal_open_idx: Option<usize> = None;
    let row_h = 62.0;

    ScrollArea::vertical()
        .id_salt("mantra_scroll_tab2")
        .auto_shrink([false, false])
        .show_rows(ui, row_h, filtered_indices.len(), |ui, range| {
            for pos in range {
                let idx = filtered_indices[pos];
                let m = app.mantras[idx].clone();
                let mut it = app.state.get_item(&m);
                let mut changed = false;

                let cost = app.state.calc_cost(&it);
                let (lvl, lvl_label, pct) = CostLevel::classify(cost.final_cost, max_ether);

                let row_bg = if it.selected && it.combo {
                    tp.bg_row_combo
                } else if it.selected {
                    tp.bg_row_sel
                } else if pos % 2 == 1 {
                    tp.bg_row_alt
                } else {
                    tp.bg_panel
                };
                let row_stroke = if it.selected && it.combo {
                    Stroke::new(1.0_f32, ACCENT_AMBER.linear_multiply(0.45))
                } else if it.selected {
                    Stroke::new(1.0_f32, tp.accent.linear_multiply(0.4))
                } else {
                    Stroke::new(0.5_f32, tp.border.linear_multiply(0.8))
                };

                let frame_resp = Frame::none()
                    .fill(row_bg)
                    .stroke(row_stroke)
                    .rounding(Rounding::same(7.0))
                    .inner_margin(Margin::symmetric(12.0, 6.0))
                    .show(ui, |ui| {
                        ui.set_height(row_h - 14.0);
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;

                            // 1) Select
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_sel, 36.0),
                                Layout::centered_and_justified(egui::Direction::LeftToRight),
                                |ui| {
                                    if ui.checkbox(&mut it.selected, "").changed() {
                                        if !it.selected {
                                            it.combo = false;
                                        }
                                        changed = true;
                                    }
                                },
                            );

                            // 2) Combo toggle
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_combo, 30.0),
                                Layout::centered_and_justified(egui::Direction::LeftToRight),
                                |ui| {
                                    let on = it.selected && it.combo;
                                    let cbtn = egui::Button::new(rt_bold(
                                        if on { "ON" } else { "OFF" },
                                        10.0,
                                        if on { Color32::from_rgb(16, 19, 26) } else { TEXT_DIM },
                                    ))
                                    .fill(if on { ACCENT_AMBER } else { tp.bg_input })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if on { ACCENT_AMBER } else { tp.border },
                                    ))
                                    .rounding(Rounding::same(5.0))
                                    .min_size(Vec2::new(40.0, 26.0));
                                    if ui
                                        .add(cbtn)
                                        .on_hover_text("Đưa vào vòng Combo chính")
                                        .clicked()
                                    {
                                        it.selected = true;
                                        it.combo = !it.combo;
                                        changed = true;
                                    }
                                },
                            );

                            // 3) Mantra Name + Meta
                            ui.allocate_ui_with_layout(
                                Vec2::new(name_w, 42.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_width(name_w);
                                    ui.set_max_width(name_w);
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    let name_resp = ui.add(
                                        egui::Label::new(rt_bold(
                                            &m.name,
                                            13.0,
                                            if it.selected { TEXT_MAIN } else { TEXT_MUTED },
                                        ))
                                        .truncate(),
                                    );
                                    let meta = if m.note.is_empty() {
                                        format!("{}  •  {}", m.category, m.mtype)
                                    } else {
                                        format!("{}  •  {}  •  {}", m.category, m.mtype, m.note)
                                    };
                                    let meta_resp = ui.add(
                                        egui::Label::new(RichText::new(&meta).size(10.5).color(TEXT_DIM))
                                            .truncate(),
                                    );
                                    let tip_text = format!(
                                        "{}\nHệ: {} ({})\nGem gợi ý Sheet: {}{}",
                                        m.name,
                                        m.category,
                                        m.mtype,
                                        if m.recommended_gems.is_empty() {
                                            "—"
                                        } else {
                                            &m.recommended_gems
                                        },
                                        if m.note.is_empty() {
                                            String::new()
                                        } else {
                                            format!("\nGhi chú: {}", m.note)
                                        }
                                    );
                                    name_resp.on_hover_text(&tip_text);
                                    meta_resp.on_hover_text(&tip_text);
                                },
                            );

                            // 4) Base Ether
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_base, 28.0),
                                Layout::centered_and_justified(egui::Direction::LeftToRight),
                                |ui| {
                                    if ui
                                        .add(DragValue::new(&mut it.base_ether).range(0..=200).speed(1))
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                },
                            );

                            // 5) Modifiers & Spark button
                            ui.allocate_ui_with_layout(
                                Vec2::new(mod_w, 34.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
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
                                    let has_mods = !parts.is_empty();
                                    let btn_txt = if !has_mods {
                                        "+ Mod / Spark".to_string()
                                    } else {
                                        parts.join("  •  ")
                                    };
                                    let mbtn = egui::Button::new(
                                        RichText::new(btn_txt)
                                            .size(11.0)
                                            .color(if has_mods { TEXT_MAIN } else { TEXT_DIM }),
                                    )
                                    .fill(if has_mods { tp.accent_soft } else { tp.bg_input })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if has_mods { tp.border_strong } else { tp.border },
                                    ))
                                    .rounding(Rounding::same(6.0))
                                    .truncate();
                                    if ui
                                        .add_sized([mod_w, 30.0], mbtn)
                                        .on_hover_text(if has_mods {
                                            parts.join("\n")
                                        } else {
                                            "Bấm để thêm Modifiers & Spark".to_string()
                                        })
                                        .clicked()
                                    {
                                        modal_open_idx = Some(idx);
                                    }
                                },
                            );

                            // 6) Deep Gem
                            let gd = gem_def(&it.gem);
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_gem, 30.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    let (gr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                                    paint_icon(ui.painter(), gr, IconKind::Diamond, rgb(gd.color));
                                    let gem_resp = ComboBox::from_id_salt(("gem_tab2", &m.id))
                                        .width(col_gem - 22.0)
                                        .selected_text(rt_bold(
                                            if it.gem == "None" { "— Gem —" } else { &it.gem },
                                            11.0,
                                            rgb(gd.fg),
                                        ))
                                        .show_ui(ui, |ui| {
                                            for g in GEMS {
                                                let lbl = if g.name == "None" { "— Không Gem —" } else { g.name };
                                                if ui
                                                    .selectable_value(
                                                        &mut it.gem,
                                                        g.name.to_string(),
                                                        RichText::new(lbl).color(rgb(g.fg)),
                                                    )
                                                    .changed()
                                                {
                                                    changed = true;
                                                }
                                            }
                                        });
                                    if let Some(be) = app.state.bloodless_estimate(&m, &it) {
                                        let tip = if be.no_on_hit_wiki {
                                            "Wiki: Chiêu này KHÔNG proc Deep Gem on-hit (nên dùng Blue Gem)".to_string()
                                        } else if !be.can_proc {
                                            "Chiêu hỗ trợ/di chuyển — nên ưu tiên Blue Gem".to_string()
                                        } else {
                                            format!(
                                                "Bloodless ước tính (Lv.5, 80 stat{}): ~{:.1}/{:.0} HP (-20% dmg)\nBlue tiết kiệm: {} E → {:.2} HP/E{}",
                                                if app.state.bloodless_gank { ", Gank 2+" } else { "" },
                                                be.heal_hp,
                                                be.heal_cap,
                                                be.blue_save,
                                                be.hp_per_ether,
                                                if be.multi { "\n(Multi-hit/AoE: thực tế dễ chạm cap hơn)" } else { "" }
                                            )
                                        };
                                        gem_resp.response.on_hover_text(tip);
                                    }
                                },
                            );

                            // 7) Cost Badge
                            let is_wisp_ignored = app.state.ignore_wisp_ether && m.mtype == "Wisp";
                            let (fg, bg) = if is_wisp_ignored {
                                (TEXT_MUTED, tp.bg_input)
                            } else {
                                match lvl {
                                    CostLevel::Light => (ACCENT_GREEN, BG_GREEN),
                                    CostLevel::Mid => (ACCENT_AMBER, BG_AMBER),
                                    CostLevel::Heavy => (ACCENT_ROSE, BG_ROSE),
                                }
                            };
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_cost, 38.0),
                                Layout::centered_and_justified(egui::Direction::TopDown),
                                |ui| {
                                    let badge_resp = Frame::none()
                                        .fill(bg)
                                        .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.45)))
                                        .rounding(Rounding::same(6.0))
                                        .inner_margin(Margin::symmetric(6.0, 4.0))
                                        .show(ui, |ui| {
                                            ui.vertical_centered(|ui| {
                                                ui.spacing_mut().item_spacing.y = 1.0;
                                                ui.label(rt_bold(format!("{} E", cost.final_cost), 12.5, fg));
                                                if is_wisp_ignored {
                                                    ui.label(RichText::new("Wisp • ngoài").size(9.5).color(TEXT_DIM));
                                                } else {
                                                    ui.label(
                                                        RichText::new(format!("{} • {}%", lvl_label, (pct * 100.0).round() as i32))
                                                            .size(9.5)
                                                            .color(fg),
                                                    );
                                                }
                                            });
                                        });
                                    if is_wisp_ignored {
                                        badge_resp.response.on_hover_text(
                                            "Wisp chỉ dùng 1 lần ngoài combat rồi hồi Ether ngay nên không tính vào Combo / Chiêu nặng / Auto-Tune. Tắt \"Bỏ qua Wisp\" trong tab Build & Chỉ số nếu muốn tính.",
                                        );
                                    }
                                },
                            );
                        });
                    });

                // Subtle 3px left accent strip for selected / combo rows
                if it.selected {
                    let r = frame_resp.response.rect;
                    let bar_color = if it.combo { ACCENT_AMBER } else { tp.accent };
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            Pos2::new(r.left() + 1.0, r.top() + 7.0),
                            Pos2::new(r.left() + 4.0, r.bottom() - 7.0),
                        ),
                        Rounding::same(2.0),
                        bar_color,
                    );
                }

                if changed {
                    app.state.items.insert(m.id.clone(), it);
                }
            }
        });

    if let Some(idx) = modal_open_idx {
        let m = app.mantras[idx].clone();
        app.open_mod_modal(&m);
    }
}
