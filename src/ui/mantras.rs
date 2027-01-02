use crate::theme::{gem_text_color, show_double_border_card, wiki_divider};
use crate::ui::{flat_btn, WikiSelection};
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

    // Compact Filter Bar (Parchment double-border frame)
    show_double_border_card(ui, &tp, tp.bg_card, Margin::symmetric(12.0, 9.0), |ui| {
        ui.set_width(ui.available_width().max(240.0));
        ui.spacing_mut().item_spacing.y = 7.0;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);

            let (sr, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
            paint_icon(ui.painter(), sr, IconKind::Search, tp.text_dim);
            let search_w = (ui.available_width() * 0.27).clamp(150.0, 260.0);
            let search_edit = TextEdit::singleline(&mut app.search)
                .hint_text("Tìm Mantra, Mod, Gem... (Ctrl+F)")
                .margin(Margin::symmetric(8.0, 5.0))
                .desired_width(search_w);
            let sresp = ui.add(search_edit);
            if app.focus_search {
                sresp.request_focus();
                app.focus_search = false;
            }

            ComboBox::from_id_salt("type_filter_tab2")
                .width(114.0)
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

            view_tab(ui, &mut app.view, ViewMode::All, format!("Tất cả ({})", count_all));
            view_tab(ui, &mut app.view, ViewMode::Selected, format!("Trong Build ({})", count_sel));
            view_tab(ui, &mut app.view, ViewMode::Combo, format!("Combo ({})", count_combo));

            let cat_btn_lbl = if app.show_cat_pills { "Hệ (-)" } else { "Hệ (+)" };
            let cat_active = app.category != "ALL";
            if ui
                .add(flat_btn(
                    rt_bold(
                        if cat_active {
                            format!("{} ({})", app.category, if app.show_cat_pills { "-" } else { "+" })
                        } else {
                            cat_btn_lbl.to_string()
                        },
                        11.0,
                        if cat_active { tp.header_text } else { tp.text_main },
                    ),
                    if cat_active { tp.header_bg } else { tp.bg_input },
                    if cat_active { tp.border_outer } else { tp.border_inner },
                    tp.rounding,
                ))
                .clicked()
            {
                app.show_cat_pills = !app.show_cat_pills;
            }

            let has_filter =
                !app.search.trim().is_empty() || app.category != "ALL" || app.type_filter != "ALL";
            if has_filter {
                if ui
                    .add(flat_btn(
                        rt_bold("Xóa lọc", 11.0, tp.accent_neg),
                        tp.bg_neg,
                        tp.accent_neg.linear_multiply(0.6),
                        tp.rounding,
                    ))
                    .clicked()
                {
                    app.search.clear();
                    app.category = "ALL".to_string();
                    app.type_filter = "ALL".to_string();
                }
            }
        });

        if app.show_cat_pills {
            wiki_divider(ui, &tp);
            ScrollArea::horizontal()
                .id_salt("cat_pills_tab2")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        for c in &app.categories {
                            let active = &app.category == c;
                            let label = if c == "ALL" { "Tất cả hệ" } else { c.as_str() };
                            let btn = flat_btn(
                                if active {
                                    rt_bold(label, 10.5, tp.header_text)
                                } else {
                                    RichText::new(label).size(10.5).color(tp.text_main)
                                },
                                if active { tp.header_bg } else { tp.bg_input },
                                if active { tp.border_outer } else { tp.border_inner },
                                tp.rounding,
                            );
                            if ui.add(btn).clicked() {
                                app.category = c.clone();
                            }
                        }
                    });
                });
        }
    });

    ui.add_space(8.0);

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

    // Responsive columns (fits cleanly inside 1280x720 even with Wiki sidebar open!)
    let total_w = ui.available_width();
    let name_w = (total_w * 0.22).clamp(145.0, 240.0);
    let col_sel = 34.0;
    let col_combo = 44.0;
    let col_base = 52.0;
    let col_gem = 118.0;
    let col_cost = 86.0;
    let spacing_sum = 6.0 * 6.0 + 20.0;
    let mod_w = (total_w - col_sel - col_combo - name_w - col_base - col_gem - col_cost - spacing_sum).max(110.0);

    // Dark Emerald Table Header Bar
    Frame::none()
        .fill(tp.header_bg)
        .stroke(Stroke::new(1.0_f32, tp.border_outer))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(10.0, 7.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                hdr_cell(ui, col_sel, "CHỌN", tp.header_text_muted);
                hdr_cell(ui, col_combo, "COMBO", tp.header_text_muted);
                hdr_cell(ui, name_w, "MANTRA", tp.header_text);
                hdr_cell(ui, col_base, "GỐC", tp.header_text_muted);
                hdr_cell(ui, mod_w, "MODIFIERS & SPARK", tp.header_text_muted);
                hdr_cell(ui, col_gem, "DEEP GEM", tp.header_text_muted);
                hdr_cell(ui, col_cost, "CHI PHÍ", tp.header_text);
            });
        });

    if filtered_indices.is_empty() {
        ui.add_space(48.0);
        ui.vertical_centered(|ui| {
            ui.label(rt_bold("Không tìm thấy Mantra phù hợp", 14.0, tp.canvas_text));
            ui.add_space(5.0);
            ui.label(
                RichText::new("Thử xóa bộ lọc hoặc chuyển về \"Tất cả\".")
                    .size(11.5)
                    .color(tp.canvas_text_muted),
            );
        });
        return;
    }

    let mut modal_open_idx: Option<usize> = None;
    let mut inspect_id: Option<String> = None;
    let mut hover_id: Option<String> = None;
    let active_wiki = app.active_wiki_selection();
    let row_h = 56.0;

    ScrollArea::vertical()
        .id_salt("mantra_scroll_tab2")
        .auto_shrink([false, false])
        .show_rows(ui, row_h, filtered_indices.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for pos in range {
                let idx = filtered_indices[pos];
                let m = app.mantras[idx].clone();
                let mut it = app.state.get_item(&m);
                let mut changed = false;

                let cost = app.state.mantra_cost(&m, &it);
                let (lvl, lvl_label, pct) = CostLevel::classify(cost.final_cost, max_ether);
                let is_inspected = matches!(&active_wiki, WikiSelection::Mantra(id) if id == &m.id);
                let pred_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(total_w, row_h));
                let row_hovered = ui.rect_contains_pointer(pred_rect);
                if row_hovered {
                    hover_id = Some(m.id.clone());
                }

                let row_bg = if it.selected && it.combo {
                    tp.bg_row_combo
                } else if it.selected {
                    tp.bg_row_sel
                } else if pos % 2 == 1 {
                    tp.bg_row_alt
                } else {
                    tp.bg_card
                };
                let row_stroke = if is_inspected {
                    Stroke::new(1.5_f32, tp.border_outer)
                } else if row_hovered && app.show_wiki_sidebar {
                    Stroke::new(1.1_f32, tp.accent_pos.linear_multiply(0.75))
                } else {
                    Stroke::new(0.8_f32, tp.divider)
                };

                let frame_resp = Frame::none()
                    .fill(row_bg)
                    .stroke(row_stroke)
                    .rounding(Rounding::ZERO)
                    .inner_margin(Margin::symmetric(10.0, 5.0))
                    .show(ui, |ui| {
                        ui.set_height(row_h - 11.0);
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            // 1) Select
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_sel, 32.0),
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
                                Vec2::new(col_combo, 26.0),
                                Layout::centered_and_justified(egui::Direction::LeftToRight),
                                |ui| {
                                    let on = it.selected && it.combo;
                                    let cbtn = egui::Button::new(rt_bold(
                                        if on { "ON" } else { "OFF" },
                                        9.5,
                                        if on { tp.text_on_accent } else { tp.text_dim },
                                    ))
                                    .fill(if on { tp.accent_warn } else { tp.bg_input })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if on { tp.accent_warn } else { tp.border_inner },
                                    ))
                                    .rounding(Rounding::same(tp.rounding))
                                    .min_size(Vec2::new(38.0, 24.0));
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

                            // 3) Mantra Name + Meta (clickable -> opens Quick Wiki Sidebar!)
                            ui.allocate_ui_with_layout(
                                Vec2::new(name_w, 40.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_width(name_w);
                                    ui.set_max_width(name_w);
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    let name_col = if row_hovered && app.show_wiki_sidebar {
                                        tp.accent_pos
                                    } else if it.selected || is_inspected {
                                        tp.text_main
                                    } else {
                                        tp.text_muted
                                    };
                                    let mut name_rt = rt_bold(&m.name, 12.5, name_col);
                                    if row_hovered && app.show_wiki_sidebar {
                                        name_rt = name_rt.underline();
                                    }
                                    let nresp = ui
                                        .add(
                                            egui::Label::new(name_rt)
                                                .truncate()
                                                .sense(Sense::click()),
                                        )
                                        .on_hover_text("Di chuột để xem trước Wiki • Bấm để ghim vào Wiki Inspector");
                                    if nresp.clicked() {
                                        inspect_id = Some(m.id.clone());
                                    }
                                    let meta = if m.note.is_empty() {
                                        format!("{}  •  {}", m.category, m.mtype)
                                    } else {
                                        format!("{}  •  {}  •  {}", m.category, m.mtype, m.note)
                                    };
                                    let mresp = ui
                                        .add(
                                            egui::Label::new(RichText::new(&meta).size(9.5).color(tp.text_dim))
                                                .truncate()
                                                .sense(Sense::click()),
                                        );
                                    if mresp.clicked() {
                                        inspect_id = Some(m.id.clone());
                                    }
                                },
                            );

                            // 4) Base Ether
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_base, 26.0),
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
                                Vec2::new(mod_w, 30.0),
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
                                            .size(10.5)
                                            .color(if has_mods { tp.text_main } else { tp.text_dim }),
                                    )
                                    .fill(if has_mods { tp.bg_warn } else { tp.bg_input })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if has_mods { tp.accent_warn.linear_multiply(0.55) } else { tp.border_inner },
                                    ))
                                    .rounding(Rounding::same(tp.rounding))
                                    .truncate();
                                    let mod_tip = if has_mods {
                                        let delta = model::compute_mod_stat_delta(&it.mods, app.state.neuro);
                                        let mut lines = parts.join("\n");
                                        lines.push_str(&format!("\n→ {}", model::format_mod_delta_summary(&delta)));
                                        if let Some(eff) = model::spark_effect_match(&m.name, &it.spark) {
                                            lines.push_str(&format!("\nSpark: {}", eff.effect_vi));
                                        } else if model::check_spark_compatibility(&m.name, &it.spark) == Some(false) {
                                            lines.push_str("\n[Lưu ý] Spark không có trong danh sách tương thích Wiki.");
                                        }
                                        lines
                                    } else {
                                        "Bấm để thêm Modifiers & Spark".to_string()
                                    };
                                    if ui
                                        .add_sized([mod_w, 26.0], mbtn)
                                        .on_hover_text(mod_tip)
                                        .clicked()
                                    {
                                        modal_open_idx = Some(idx);
                                    }
                                },
                            );

                            // 6) Deep Gem
                            let gd = gem_def(&it.gem);
                            let gtxt = gem_text_color(gd.fg, &tp);
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_gem, 28.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let (gr, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                                    paint_icon(ui.painter(), gr, IconKind::Diamond, rgb(gd.color));
                                    let gem_resp = ComboBox::from_id_salt(("gem_tab2", &m.id))
                                        .width((col_gem - 20.0).max(80.0))
                                        .selected_text(rt_bold(
                                            if it.gem == "None" { "— Gem —" } else { &it.gem },
                                            10.5,
                                            gtxt,
                                        ))
                                        .show_ui(ui, |ui| {
                                            for g in GEMS {
                                                let lbl = if g.name == "None" { "— Không Gem —" } else { g.name };
                                                let gc = gem_text_color(g.fg, &tp);
                                                if ui
                                                    .selectable_value(
                                                        &mut it.gem,
                                                        g.name.to_string(),
                                                        RichText::new(lbl).color(gc),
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
                                                "Bloodless ước tính (Lv.5, {} stat, SC {}{}): ~{:.1}/{:.0} HP (-20% dmg)\nBlue tiết kiệm: {} E → {:.2} HP/E{}",
                                                app.state.bloodless_stat,
                                                app.state.songchant,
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
                                (tp.text_muted, tp.bg_input)
                            } else {
                                match lvl {
                                    CostLevel::Light => (tp.accent_pos, tp.bg_pos),
                                    CostLevel::Mid => (tp.accent_warn, tp.bg_warn),
                                    CostLevel::Heavy => (tp.accent_neg, tp.bg_neg),
                                }
                            };
                            ui.allocate_ui_with_layout(
                                Vec2::new(col_cost, 34.0),
                                Layout::centered_and_justified(egui::Direction::TopDown),
                                |ui| {
                                    let badge_resp = Frame::none()
                                        .fill(bg)
                                        .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.55)))
                                        .rounding(Rounding::same(tp.rounding))
                                        .inner_margin(Margin::symmetric(5.0, 3.0))
                                        .show(ui, |ui| {
                                            ui.vertical_centered(|ui| {
                                                ui.spacing_mut().item_spacing.y = 0.5;
                                                ui.label(rt_bold(format!("{} E", cost.final_cost), 11.5, fg));
                                                if is_wisp_ignored {
                                                    ui.label(RichText::new("Wisp").size(9.0).color(tp.text_dim));
                                                } else {
                                                    ui.label(
                                                        RichText::new(format!("{} • {}%", lvl_label, (pct * 100.0).round() as i32))
                                                            .size(8.5)
                                                            .color(fg),
                                                    );
                                                }
                                            });
                                        });
                                    if is_wisp_ignored {
                                        badge_resp.response.on_hover_text(
                                            "Wisp chỉ dùng 1 lần ngoài combat rồi hồi Ether ngay nên không tính vào Combo / Chiêu nặng / Auto-Tune.",
                                        );
                                    }
                                },
                            );
                        });
                    });

                // Left accent strip (3px): Combo = Amber, Selected = Moss Emerald
                if it.selected || is_inspected {
                    let r = frame_resp.response.rect;
                    let bar_color = if it.selected && it.combo {
                        tp.accent_warn
                    } else if it.selected {
                        tp.accent_pos
                    } else {
                        tp.border_outer
                    };
                    ui.painter().rect_filled(
                        Rect::from_min_max(r.left_top(), Pos2::new(r.left() + 3.0, r.bottom())),
                        Rounding::ZERO,
                        bar_color,
                    );
                }

                if changed {
                    app.state.items.insert(m.id.clone(), it);
                }
            }
        });

    if let Some(id) = inspect_id {
        app.select_wiki_mantra(&id);
    } else if let Some(hid) = hover_id {
        app.note_wiki_hover(WikiSelection::Mantra(hid));
    }
    if let Some(idx) = modal_open_idx {
        let m = app.mantras[idx].clone();
        app.select_wiki_mantra(&m.id);
        app.open_mod_modal(&m);
    }
}

fn hdr_cell(ui: &mut egui::Ui, w: f32, text: &str, color: Color32) {
    ui.add_sized([w, 16.0], egui::Label::new(rt_bold(text, 9.5, color)));
}
