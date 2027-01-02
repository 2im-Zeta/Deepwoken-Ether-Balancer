use crate::theme::{gem_text_color, show_double_border_card, wiki_divider};
use crate::ui::{draw_equipment_card, flat_btn, BuildMetrics};
use crate::*;

pub fn draw(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let max_w = (ui.available_width() - 12.0).clamp(280.0, 1180.0);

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

    let def = app.state.defensive_breakdown();
    let build_text_summary = build_share_text(app, m, &def, &mat_entries);
    let mut open_mod_for: Option<Mantra> = None;
    let mut inspect_id: Option<String> = None;
    let mut hover_id: Option<String> = None;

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
                    ui.set_max_width(max_w);
                    ui.spacing_mut().item_spacing.y = 12.0;

                    let two_col = max_w >= 740.0;
                    let gap = 12.0;
                    let col_w = if two_col { (max_w - gap) * 0.5 } else { max_w };

                    // 1) NOTES & SUMMARY HEADER (full-width parchment box)
                    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
                        ui.set_width(ui.available_width().max(220.0));
                        ui.spacing_mut().item_spacing.y = 7.0;

                        let header_avail = ui.available_width();
                        let wide_hdr = header_avail >= 700.0;
                        let draw_title = |app: &BalancerApp, ui: &mut egui::Ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                let title = if app.state.build_name.trim().is_empty() {
                                    "Tổng kết Build".to_string()
                                } else {
                                    app.state.build_name.trim().to_string()
                                };
                                ui.label(rt_bold(title, 16.5, tp.text_main));
                                ui.label(
                                    RichText::new(format!(
                                        "{} Mantra đã chọn  •  {} Combo chính  •  Power {}  •  Outfit: {}",
                                        m.selected.len(),
                                        m.combo.len(),
                                        app.state.power.clamp(1, 20),
                                        if app.state.outfit_name.is_empty() {
                                            "Chưa rõ"
                                        } else {
                                            app.state.outfit_name.as_str()
                                        }
                                    ))
                                    .size(11.0)
                                    .color(tp.text_muted),
                                );
                            });
                        };
                        let draw_copy = |app: &mut BalancerApp, ui: &mut egui::Ui| {
                            if ui
                                .add(flat_btn(
                                    RichText::new("Copy text").size(11.0).color(tp.text_main),
                                    tp.bg_input,
                                    tp.border_inner,
                                    tp.rounding,
                                ))
                                .clicked()
                            {
                                ui.ctx().copy_text(build_text_summary.clone());
                                app.show_toast("Đã copy tóm tắt build để chia sẻ!");
                            }
                        };
                        let draw_compare = |app: &mut BalancerApp, ui: &mut egui::Ui| {
                            if ui
                                .add(flat_btn(
                                    RichText::new("So sánh A vs B").size(11.0).color(tp.text_main),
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
                                app.compare_a_idx = 0;
                                app.compare_b_idx = if !app.presets.is_empty() { 1 } else { 0 };
                                app.show_compare_modal = true;
                            }
                        };
                        let draw_png = |app: &mut BalancerApp, ui: &mut egui::Ui| {
                            let mut chosen_theme: Option<crate::card_export::ExportTheme> = None;
                            ui.menu_button(
                                rt_bold("Xuất ảnh PNG ▾", 11.0, tp.accent_pos),
                                |ui| {
                                    ui.set_min_width(175.0);
                                    if ui.button("Parchment (giấy da — khớp app)").clicked() {
                                        chosen_theme = Some(crate::card_export::ExportTheme::Parchment);
                                        ui.close_menu();
                                    }
                                    if ui.button("Dark (tối — cổ điển)").clicked() {
                                        chosen_theme = Some(crate::card_export::ExportTheme::Dark);
                                        ui.close_menu();
                                    }
                                },
                            )
                            .response
                            .on_hover_text("Lưu thẻ ảnh Tổng kết Build (1200×760 PNG) theo theme Parchment hoặc Dark");

                            if let Some(exp_theme) = chosen_theme {
                                let slug: String = if app.state.build_name.trim().is_empty() {
                                    "deepwoken_build".to_string()
                                } else {
                                    app.state
                                        .build_name
                                        .trim()
                                        .chars()
                                        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                                        .collect()
                                };
                                let suffix = match exp_theme {
                                    crate::card_export::ExportTheme::Parchment => "parchment",
                                    crate::card_export::ExportTheme::Dark => "dark",
                                };
                                if let Some(save_path) = rfd::FileDialog::new()
                                    .set_title("Xuất thẻ ảnh Tổng kết Build (PNG)")
                                    .set_file_name(format!("{}_summary_{}.png", slug, suffix))
                                    .add_filter("PNG Image", &["png"])
                                    .save_file()
                                {
                                    match crate::card_export::save_summary_card_png(
                                        &save_path,
                                        &app.state,
                                        m,
                                        &def,
                                        APP_VERSION,
                                        exp_theme,
                                    ) {
                                        Ok(()) => app.show_toast(format!(
                                            "Đã xuất ảnh: {}",
                                            save_path.file_name().unwrap_or_default().to_string_lossy()
                                        )),
                                        Err(e) => app.show_toast(e),
                                    }
                                }
                            }
                        };
                        let draw_save = |app: &mut BalancerApp, ui: &mut egui::Ui| {
                            if ui
                                .add(flat_btn(
                                    rt_bold("Lưu Preset", 11.0, tp.header_text),
                                    tp.header_bg,
                                    tp.border_outer,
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

                        if wide_hdr {
                            ui.horizontal(|ui| {
                                draw_title(app, ui);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    draw_save(app, ui);
                                    draw_png(app, ui);
                                    draw_compare(app, ui);
                                    draw_copy(app, ui);
                                });
                            });
                        } else {
                            draw_title(app, ui);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                draw_copy(app, ui);
                                draw_compare(app, ui);
                                draw_png(app, ui);
                                draw_save(app, ui);
                            });
                        }

                        wiki_divider(ui, &tp);
                        ui.label(rt_bold("NOTES", 9.5, tp.text_dim));
                        ui.add_sized(
                            [ui.available_width(), 54.0],
                            TextEdit::multiline(&mut app.state.notes)
                                .desired_rows(2)
                                .hint_text("Ghi chú về build, chuỗi combo, lưu ý khi gank/PvP... (tự lưu cùng Preset)")
                                .margin(Margin::symmetric(8.0, 6.0)),
                        );
                    });

                    // 2) DEFENSIVE (External cream uppercase label on dark canvas!)
                    section_heading(ui, "DEFENSIVE", &tp);
                    if two_col {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                draw_health_card(app, ui, &def);
                            });
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                draw_posture_card(app, ui, &def);
                            });
                        });
                    } else {
                        draw_health_card(app, ui, &def);
                        draw_posture_card(app, ui, &def);
                    }

                    // 3) DAMAGE REDUCTION
                    section_heading(ui, "DAMAGE REDUCTION", &tp);
                    if two_col {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                draw_phys_dr_card(app, ui, &def);
                            });
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                draw_elem_dr_card(app, ui, &def);
                            });
                        });
                    } else {
                        draw_phys_dr_card(app, ui, &def);
                        draw_elem_dr_card(app, ui, &def);
                    }

                    // 4) ETHER & TEMPO
                    section_heading(ui, "ETHER & TEMPO", &tp);
                    if two_col {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                draw_ether_pool_card(app, ui, m);
                            });
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                let (mm, iid, hid) = draw_tempo_combo_card(app, ui, m);
                                if mm.is_some() { open_mod_for = mm; }
                                if iid.is_some() { inspect_id = iid; }
                                if hid.is_some() { hover_id = hid; }
                            });
                        });
                    } else {
                        draw_ether_pool_card(app, ui, m);
                        let (mm, iid, hid) = draw_tempo_combo_card(app, ui, m);
                        if mm.is_some() { open_mod_for = mm; }
                        if iid.is_some() { inspect_id = iid; }
                        if hid.is_some() { hover_id = hid; }
                    }

                    // 5) ĐÁNH GIÁ BUILD
                    section_heading(ui, "ĐÁNH GIÁ BUILD", &tp);
                    draw_build_evaluation_card(app, ui, m, &def);

                    // 6) Deep Gems, Materials & Equipment
                    section_heading(ui, "TÀI NGUYÊN & TRANG BỊ", &tp);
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

    if let Some(id) = inspect_id {
        app.select_wiki_mantra(&id);
    } else if let Some(hid) = hover_id {
        app.note_wiki_hover(WikiSelection::Mantra(hid));
    }
    if let Some(mm) = open_mod_for {
        app.open_mod_modal(&mm);
    }
}

/// External uppercase section heading rendered directly on the dark emerald canvas.
fn section_heading(ui: &mut egui::Ui, label: &str, tp: &theme::ThemePalette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(rt_bold(label, 11.0, tp.canvas_text));
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(10.0), 1.0), Sense::hover());
        ui.painter().rect_filled(r, Rounding::ZERO, tp.canvas_text_muted.linear_multiply(0.35));
    });
}

fn breakdown_line(
    ui: &mut egui::Ui,
    tp: &theme::ThemePalette,
    label: impl Into<String>,
    value: impl Into<String>,
    val_color: Color32,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label.into()).size(11.0).color(tp.text_main));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(rt_bold(value.into(), 11.0, val_color));
        });
    });
    wiki_divider(ui, tp);
}

fn draw_health_card(app: &BalancerApp, ui: &mut egui::Ui, def: &model::DefensiveBreakdown) {
    let tp = pal();
    let has_talents_data = !app.state.imported_talents.is_empty()
        || app
            .state
            .equipment_summary
            .as_ref()
            .map(|e| !e.innate_talents.is_empty())
            .unwrap_or(false);

    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            ui.label(rt_bold("Health", 13.5, tp.text_main));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(format!("{}", def.total_hp), 22.0, tp.text_main));
            });
        });
        wiki_divider(ui, &tp);

        breakdown_line(ui, &tp, "Base HP", format!("+{}", def.base_hp), tp.accent_pos);
        breakdown_line(
            ui,
            &tp,
            format!("Power ({} × 4)", app.state.power.clamp(1, 20)),
            format!("+{}", def.power_hp),
            tp.accent_pos,
        );
        breakdown_line(
            ui,
            &tp,
            format!("Fortitude ({})", app.state.ftd_stat.max(0)),
            format!("+{}", fmt_f64(def.ftd_hp)),
            if def.ftd_hp > 0.0 { tp.accent_pos } else { tp.text_dim },
        );
        breakdown_line(
            ui,
            &tp,
            format!("Vitality ({} × 10)", app.state.vitality.clamp(0, 6)),
            format!("+{}", def.vit_hp),
            if def.vit_hp > 0 { tp.accent_pos } else { tp.text_dim },
        );

        if def.talent_hp_items.is_empty() {
            breakdown_line(
                ui,
                &tp,
                "Talents",
                if has_talents_data { "+0" } else { "Chưa có dữ liệu" },
                tp.text_dim,
            );
        } else {
            breakdown_line(
                ui,
                &tp,
                format!("Talents ({} mục)", def.talent_hp_items.len()),
                fmt_signed_f64(def.talent_hp_total, false),
                tp.accent_pos,
            );
            for (tname, val) in &def.talent_hp_items {
                let col = if *val >= 0.0 { tp.accent_pos } else { tp.accent_neg };
                breakdown_line(
                    ui,
                    &tp,
                    format!("  · {}", tname),
                    fmt_signed_f64(*val, false),
                    col,
                );
            }
        }

        breakdown_line(
            ui,
            &tp,
            "Equipment",
            if app.state.equipment_summary.is_some() {
                format!("+{}", def.eq_hp)
            } else {
                "Chưa có dữ liệu".to_string()
            },
            if def.eq_hp > 0 { tp.accent_pos } else { tp.text_dim },
        );
    });
}

fn draw_posture_card(app: &BalancerApp, ui: &mut egui::Ui, def: &model::DefensiveBreakdown) {
    let tp = pal();
    let has_talents_data = !app.state.imported_talents.is_empty()
        || app
            .state
            .equipment_summary
            .as_ref()
            .map(|e| !e.innate_talents.is_empty())
            .unwrap_or(false);

    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            ui.label(rt_bold("Posture", 13.5, tp.text_main));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(fmt_f64(def.total_posture), 22.0, tp.text_main));
            });
        });
        wiki_divider(ui, &tp);

        breakdown_line(ui, &tp, "Base", format!("+{}", fmt_f64(def.base_posture)), tp.accent_pos);

        if def.talent_posture_items.is_empty() {
            breakdown_line(
                ui,
                &tp,
                "Talents",
                if has_talents_data { "+0" } else { "Chưa có dữ liệu" },
                tp.text_dim,
            );
        } else {
            breakdown_line(
                ui,
                &tp,
                format!("Talents ({} mục)", def.talent_posture_items.len()),
                fmt_signed_f64(def.talent_posture_total, false),
                tp.accent_pos,
            );
            for (tname, val) in &def.talent_posture_items {
                let col = if *val >= 0.0 { tp.accent_pos } else { tp.accent_neg };
                breakdown_line(
                    ui,
                    &tp,
                    format!("  · {}", tname),
                    fmt_signed_f64(*val, false),
                    col,
                );
            }
        }

        breakdown_line(
            ui,
            &tp,
            "Equipment",
            if app.state.equipment_summary.is_some() {
                fmt_signed_f64(def.eq_posture, false)
            } else {
                "Chưa có dữ liệu".to_string()
            },
            if def.eq_posture > 0.0 {
                tp.accent_pos
            } else if def.eq_posture < 0.0 {
                tp.accent_neg
            } else {
                tp.text_dim
            },
        );
    });
}

fn draw_phys_dr_card(app: &BalancerApp, ui: &mut egui::Ui, def: &model::DefensiveBreakdown) {
    let tp = pal();
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            ui.label(rt_bold("vs Physical", 13.5, tp.text_main));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(format!("{:.1}%", def.phys_dr_pct), 22.0, tp.text_main));
            });
        });
        ui.label(
            RichText::new(format!(
                "{} EHP  •  {} HP  •  avg over 2 physical types",
                def.phys_ehp, def.total_hp
            ))
            .size(10.0)
            .color(tp.text_muted),
        );
        wiki_divider(ui, &tp);

        let outfit_lbl = if app.state.outfit_name.is_empty() {
            "Outfit (chưa rõ)".to_string()
        } else {
            format!("Outfit · {}", app.state.outfit_name)
        };
        breakdown_line(
            ui,
            &tp,
            outfit_lbl,
            if def.phys_outfit_pct > 0.0 {
                format!("×(1 − {:.1}%)", def.phys_outfit_pct)
            } else {
                "0%".to_string()
            },
            if def.phys_outfit_pct > 0.0 { tp.accent_pos } else { tp.text_dim },
        );
        breakdown_line(
            ui,
            &tp,
            "Equipment (additive)",
            if def.phys_eq_pct > 0.0 {
                format!("×(1 − {:.0}%)", def.phys_eq_pct)
            } else if app.state.equipment_summary.is_some() {
                "0%".to_string()
            } else {
                "Chưa có dữ liệu".to_string()
            },
            if def.phys_eq_pct > 0.0 { tp.accent_pos } else { tp.text_dim },
        );
        if def.phys_exo_pct > 0.0 {
            breakdown_line(
                ui,
                &tp,
                "Exoskeleton (talent)",
                format!("×(1 − {:.2}%)", def.phys_exo_pct),
                tp.accent_pos,
            );
        } else {
            breakdown_line(ui, &tp, "Talents (Exoskeleton)", "Không có", tp.text_dim);
        }
        if def.has_padded_armor {
            breakdown_line(
                ui,
                &tp,
                "Padded Armor · vs Blunt",
                "×(1 − 3%)".to_string(),
                tp.accent_pos,
            );
        }
        if def.has_steel_scales {
            breakdown_line(
                ui,
                &tp,
                "Steel Scales · vs Slash",
                "×(1 − 3%)".to_string(),
                tp.accent_pos,
            );
        }
        if def.phys_talent_pct != 0.0 {
            breakdown_line(
                ui,
                &tp,
                "Talents khác",
                format!("×(1 − {:.1}%)", def.phys_talent_pct),
                tp.accent_pos,
            );
        }
    });
}

fn draw_elem_dr_card(app: &BalancerApp, ui: &mut egui::Ui, def: &model::DefensiveBreakdown) {
    let tp = pal();
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            ui.label(rt_bold("vs Attunement", 13.5, tp.text_main));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(format!("{:.1}%", def.elem_dr_pct), 22.0, tp.text_main));
            });
        });
        ui.label(
            RichText::new(format!(
                "{} EHP  •  {} HP  •  avg over 7 attunements",
                def.elem_ehp, def.total_hp
            ))
            .size(10.0)
            .color(tp.text_muted),
        );
        wiki_divider(ui, &tp);

        let outfit_lbl = if app.state.outfit_name.is_empty() {
            "Outfit (chưa rõ)".to_string()
        } else {
            format!("Outfit · {}", app.state.outfit_name)
        };
        breakdown_line(
            ui,
            &tp,
            outfit_lbl,
            if def.elem_outfit_pct > 0.0 {
                format!("×(1 − {:.1}%)", def.elem_outfit_pct)
            } else {
                "0%".to_string()
            },
            if def.elem_outfit_pct > 0.0 { tp.accent_pos } else { tp.text_dim },
        );
        breakdown_line(
            ui,
            &tp,
            "Equipment (additive)",
            if def.elem_eq_pct > 0.0 {
                format!("×(1 − {:.1}%)", def.elem_eq_pct)
            } else if app.state.equipment_summary.is_some() {
                "0%".to_string()
            } else {
                "Chưa có dữ liệu".to_string()
            },
            if def.elem_eq_pct > 0.0 { tp.accent_pos } else { tp.text_dim },
        );
        breakdown_line(
            ui,
            &tp,
            "Talents",
            if def.elem_talent_pct != 0.0 {
                format!("×(1 − {:.1}%)", def.elem_talent_pct)
            } else {
                "Không có".to_string()
            },
            if def.elem_talent_pct > 0.0 { tp.accent_pos } else { tp.text_dim },
        );
    });
}

fn draw_ether_pool_card(app: &BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let me_txt = if !app.state.manual_ether && (m.max_ether_exact - m.max_ether_exact.round()).abs() > 0.01 {
        format!("{:.1}", m.max_ether_exact)
    } else {
        format!("{}", m.max_ether)
    };

    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            ui.label(rt_bold("Ether Pool & Budget", 13.5, tp.text_main));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(format!("{} E", me_txt), 22.0, tp.accent_pos));
            });
        });
        wiki_divider(ui, &tp);

        if app.state.manual_ether {
            breakdown_line(ui, &tp, "Chế độ tự nhập Max Ether", format!("{} E", app.state.manual_max_ether), tp.accent_pos);
        } else {
            breakdown_line(ui, &tp, "Base", "+120", tp.accent_pos);
            breakdown_line(
                ui,
                &tp,
                format!("INT ({} × 2)", app.state.int_stat),
                format!("+{}", app.state.int_stat * 2),
                if app.state.int_stat > 0 { tp.accent_pos } else { tp.text_dim },
            );
            breakdown_line(
                ui,
                &tp,
                format!("CHA ({} × 1.5)", app.state.cha_stat),
                format!("+{}", fmt_f64(app.state.cha_stat as f64 * 1.5)),
                if app.state.cha_stat > 0 { tp.accent_pos } else { tp.text_dim },
            );
            breakdown_line(
                ui,
                &tp,
                format!("Erudition ({} × 25)", app.state.erud),
                format!("+{}", app.state.erud * 25),
                if app.state.erud > 0 { tp.accent_pos } else { tp.text_dim },
            );
            breakdown_line(
                ui,
                &tp,
                "Equipment (Equip E)",
                format!("+{}", app.state.equip_ether),
                if app.state.equip_ether > 0 { tp.accent_pos } else { tp.text_dim },
            );
            breakdown_line(
                ui,
                &tp,
                format!("Sanity → E ({} × 1)", app.state.equip_sanity),
                format!("+{}", app.state.equip_sanity),
                if app.state.equip_sanity > 0 { tp.accent_pos } else { tp.text_dim },
            );
            if app.state.devastating_power {
                breakdown_line(
                    ui,
                    &tp,
                    "Devastating Power",
                    format!("+{}", app.state.devastating_bonus()),
                    tp.accent_pos,
                );
            }
        }
        breakdown_line(
            ui,
            &tp,
            "Outfit Regen",
            format!("+{}%", app.state.outfit_regen),
            if app.state.outfit_regen > 0 { tp.accent_pos } else { tp.text_dim },
        );
        if app.state.deficient {
            breakdown_line(ui, &tp, "Flaw · Deficient", "-20% regen", tp.accent_neg);
        }

        let mut active_mods: Vec<(&str, &str)> = Vec::new();
        if app.state.neuro { active_mods.push(("Neuroplasticity", "Giảm 10% Ether cộng thêm từ Modifier.")); }
        if app.state.im_blue { active_mods.push(("Bluestone Boots", "Blue Gem giảm 45% Ether.")); }
        if app.state.swimming { active_mods.push(("Đang bơi", "Warped Blue Gem giảm 50% Ether.")); }
        if app.state.overload { active_mods.push(("Neural Overload", "Cho phép 4 modifier cùng loại.")); }
        if app.state.magical_resolve { active_mods.push(("Magical Resolve", "Hồi thêm Ether theo WLP khi bị đánh trúng.")); }
        if app.state.keen_recovery { active_mods.push(("Keen Recovery", "Hoàn 100% E (200% nếu INT ≥ 55) khi M1 trúng sau feint.")); }
        if app.state.cryonis_on_ice { active_mods.push(("Cryonis (băng)", "Giảm 40% Ether cho mantra Frostdraw khi đứng trên băng.")); }
        if app.state.ignore_wisp_ether { active_mods.push(("Bỏ qua Wisp", "Không tính Wisp vào Combo / Chiêu nặng.")); }
        for (nm, tip) in app.state.active_special_talents() {
            if nm == "Cryonis" && app.state.cryonis_on_ice {
                continue;
            }
            active_mods.push((nm, tip));
        }

        if !active_mods.is_empty() {
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for (tag, tip) in active_mods {
                    Frame::none()
                        .fill(tp.header_bg)
                        .stroke(Stroke::new(1.0_f32, tp.border_outer))
                        .rounding(Rounding::same(tp.rounding))
                        .inner_margin(Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            ui.label(rt_bold(tag, 9.0, tp.header_text));
                        })
                        .response
                        .on_hover_text(tip);
                }
            });
            ui.add_space(2.0);
        }

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Ngân sách Combo:").size(10.5).color(tp.text_muted));
            ui.label(rt_bold(format!("{} E", m.combo_budget), 11.0, tp.text_main));
            ui.label(RichText::new("|").color(tp.text_dim));
            ui.label(RichText::new("Dự phòng còn:").size(10.5).color(tp.text_muted));
            ui.label(rt_bold(
                format!("{} E (mốc {} E)", m.ether_left, m.reserve),
                11.0,
                if m.ether_left < m.reserve { tp.accent_neg } else { tp.accent_pos },
            ));
        });
    });
}

fn draw_tempo_combo_card(
    app: &BalancerApp,
    ui: &mut egui::Ui,
    m: &BuildMetrics,
) -> (Option<Mantra>, Option<String>, Option<String>) {
    let tp = pal();
    let regen = app.state.regen_per_sec();
    let light_cnt = m.costs.iter().filter(|(_, _, c)| c.final_cost < m.th_light).count();
    let mid_cnt = m
        .costs
        .iter()
        .filter(|(_, _, c)| c.final_cost >= m.th_light && c.final_cost <= m.th_heavy)
        .count();
    let mut open_mod_for: Option<Mantra> = None;
    let mut inspect_id: Option<String> = None;
    let mut hover_id: Option<String> = None;

    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            ui.label(rt_bold("Tempo & Mantra Combo", 13.5, tp.text_main));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(format!("{}", m.max_tempo), 22.0, tp.text_main));
            });
        });
        wiki_divider(ui, &tp);

        breakdown_line(
            ui,
            &tp,
            format!("Erudition ({}) / Tempo Gain", app.state.erud),
            format!("+{}%", app.state.tempo_gain_pct()),
            if app.state.erud > 0 { tp.accent_pos } else { tp.text_dim },
        );
        breakdown_line(ui, &tp, "Tốc độ hồi ước tính", format!("~{:.1} E/s", regen), tp.text_main);
        breakdown_line(
            ui,
            &tp,
            "Tổng 1 lượt Combo",
            format!("{} / {} E", m.combo_cost, m.combo_budget),
            if m.combo_cost > m.combo_budget { tp.accent_neg } else { tp.accent_pos },
        );
        breakdown_line(
            ui,
            &tp,
            "Nặng / Vừa / Nhẹ",
            format!("{} / {} / {}", m.heavy_count, mid_cnt, light_cnt),
            if m.heavy_count > m.heavy_limit { tp.accent_warn } else { tp.text_main },
        );

        ui.add_space(2.0);
        ui.label(rt_bold(format!("MANTRA TRONG BUILD ({})", m.all_costs.len()), 9.0, tp.text_dim));

        if m.all_costs.is_empty() {
            ui.label(RichText::new("Chưa chọn Mantra nào.").size(10.5).color(tp.text_dim));
        } else {
            let row_w = ui.available_width();
            for (mm, it, c) in &m.all_costs {
                let gd = gem_def(&it.gem);
                let gtxt = gem_text_color(gd.fg, &tp);
                let is_wisp_ign = app.state.ignore_wisp_ether && mm.mtype == "Wisp";
                let (lvl, _, _) = CostLevel::classify(c.final_cost, m.max_ether);
                let fg = if is_wisp_ign {
                    tp.text_dim
                } else {
                    match lvl {
                        CostLevel::Light => tp.accent_pos,
                        CostLevel::Mid => tp.accent_warn,
                        CostLevel::Heavy => tp.accent_neg,
                    }
                };

                let inner_w = (row_w - 14.0).max(160.0);
                let col_cost = 56.0;
                let col_edit = 34.0;
                let col_gem = 62.0;
                let col_name = (inner_w - col_cost - col_edit - col_gem - 18.0).max(65.0);

                let pred_row = Rect::from_min_size(ui.cursor().min, Vec2::new(row_w, 26.0));
                let row_hovered = ui.rect_contains_pointer(pred_row);
                if row_hovered {
                    hover_id = Some(mm.id.clone());
                }
                let row_stroke = if row_hovered && app.show_wiki_sidebar {
                    Stroke::new(1.1_f32, tp.accent_pos.linear_multiply(0.8))
                } else if it.combo {
                    Stroke::new(1.0_f32, tp.accent_warn.linear_multiply(0.55))
                } else {
                    Stroke::new(1.0_f32, tp.divider)
                };

                Frame::none()
                    .fill(if it.combo { tp.bg_warn } else { tp.bg_input })
                    .stroke(row_stroke)
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::symmetric(7.0, 4.0))
                    .show(ui, |ui| {
                        ui.set_width(inner_w);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.allocate_ui_with_layout(Vec2::new(col_name, 17.0), Layout::left_to_right(Align::Center), |ui| {
                                ui.set_width(col_name);
                                let nm_lbl = if it.combo { format!("★ {}", mm.name) } else { mm.name.clone() };
                                let mut nm_rt = rt_bold(
                                    nm_lbl,
                                    10.5,
                                    if row_hovered && app.show_wiki_sidebar {
                                        tp.accent_pos
                                    } else {
                                        tp.text_main
                                    },
                                );
                                if row_hovered && app.show_wiki_sidebar {
                                    nm_rt = nm_rt.underline();
                                }
                                if ui
                                    .add(
                                        egui::Label::new(nm_rt)
                                            .truncate()
                                            .sense(Sense::click()),
                                    )
                                    .on_hover_text("Di chuột để xem trước Wiki • Bấm để ghim")
                                    .clicked()
                                {
                                    inspect_id = Some(mm.id.clone());
                                }
                            });
                            ui.allocate_ui_with_layout(Vec2::new(col_gem, 17.0), Layout::left_to_right(Align::Center), |ui| {
                                ui.set_width(col_gem);
                                ui.spacing_mut().item_spacing.x = 3.0;
                                let (dr, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                                paint_icon(ui.painter(), dr, IconKind::Diamond, rgb(gd.color));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(if it.gem == "None" { "—" } else { &it.gem })
                                            .size(9.5)
                                            .color(gtxt),
                                    )
                                    .truncate(),
                                );
                            });
                            ui.allocate_ui_with_layout(Vec2::new(col_cost, 17.0), Layout::right_to_left(Align::Center), |ui| {
                                let txt = if is_wisp_ign { format!("{}E*", c.final_cost) } else { format!("{} E", c.final_cost) };
                                ui.label(rt_bold(txt, 10.0, fg));
                            });
                            if ui
                                .add_sized(
                                    [col_edit, 18.0],
                                    egui::Button::new(RichText::new("Sửa").size(9.0).color(tp.header_text))
                                        .fill(tp.header_bg)
                                        .stroke(Stroke::NONE)
                                        .rounding(Rounding::same(tp.rounding)),
                                )
                                .clicked()
                            {
                                open_mod_for = Some(mm.clone());
                            }
                        });
                    });
            }
        }
    });

    (open_mod_for, inspect_id, hover_id)
}

fn draw_build_evaluation_card(
    app: &BalancerApp,
    ui: &mut egui::Ui,
    m: &BuildMetrics,
    def: &model::DefensiveBreakdown,
) {
    let tp = pal();

    let mut surv_score = 0i32;
    if def.total_hp >= 520 { surv_score += 2; } else if def.total_hp >= 460 { surv_score += 1; }
    if def.total_posture >= 26.0 { surv_score += 1; }
    if def.phys_dr_pct >= 45.0 { surv_score += 2; } else if def.phys_dr_pct >= 35.0 { surv_score += 1; }
    if def.elem_dr_pct >= 28.0 { surv_score += 1; }

    let (surv_lbl, surv_fg, surv_bg) = if surv_score >= 5 {
        ("Trâu bò", tp.accent_pos, tp.bg_pos)
    } else if surv_score >= 3 {
        ("Cân bằng", tp.accent_warn, tp.bg_warn)
    } else {
        ("Mỏng (Glass Cannon)", tp.accent_neg, tp.bg_neg)
    };

    let ratio = if m.combo_budget > 0 {
        m.combo_cost as f64 / m.combo_budget as f64
    } else {
        0.0
    };
    let (eth_lbl, eth_fg, eth_bg) = if m.combat_selected.is_empty() {
        ("Chưa đủ dữ liệu", tp.text_muted, tp.bg_input)
    } else if ratio <= 0.85 && m.ether_left >= m.reserve {
        ("Dư dả", tp.accent_pos, tp.bg_pos)
    } else if ratio <= 1.0 && m.ether_left >= m.reserve {
        ("Vừa đủ", tp.accent_warn, tp.bg_warn)
    } else {
        ("Dễ cạn Ether", tp.accent_neg, tp.bg_neg)
    };

    let mut warnings: Vec<(bool, String)> = Vec::new();
    if def.total_hp < 450 {
        warnings.push((true, format!("Máu hơi thấp ({} HP) — cân nhắc tăng Vitality / Fortitude hoặc thêm Equipment HP.", def.total_hp)));
    }
    if def.total_posture < 24.0 {
        warnings.push((false, format!("Posture thấp ({}) — dễ bị guard break trong gank; cân nhắc Ring Posture hoặc Unwavering Resolve.", fmt_f64(def.total_posture))));
    }
    if def.phys_dr_pct < 35.0 {
        warnings.push((true, format!("Kháng vật lý yếu ({:.1}%) — kiểm tra Outfit, Physical Armor pip hoặc lấy Exoskeleton.", def.phys_dr_pct)));
    }
    if def.elem_dr_pct < 20.0 {
        warnings.push((false, format!("Kháng nguyên tố thấp ({:.1}%) — cân nhắc nâng Outfit hoặc thêm Elemental Armor pip.", def.elem_dr_pct)));
    }
    if !m.combat_selected.is_empty() && m.ether_left < m.reserve {
        warnings.push((true, format!("Dự phòng Ether sau combo chỉ còn {} E (dưới mốc {} E) — dễ kẹt sau khi Vent.", m.ether_left, m.reserve)));
    }
    if m.heavy_count > m.heavy_limit {
        warnings.push((false, format!("Có {}/{} chiêu nặng (>{} E) — cân nhắc đổi chiêu ít HP/E sang Blue Gem hoặc bấm Auto-Tune.", m.heavy_count, m.heavy_limit, m.th_heavy)));
    }
    if !app.state.neuro && m.costs.iter().any(|(_, _, c)| c.total_mods > 0) {
        warnings.push((false, "Chưa bật Neuroplasticity — lấy talent này giúp giảm 10% Ether cộng thêm từ Modifier.".to_string()));
    }
    if warnings.is_empty() {
        warnings.push((false, "Chỉ số phòng thủ và kinh tế Ether đều ổn định — không phát hiện điểm yếu lớn!".to_string()));
    }

    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        let inner_w = ui.available_width().max(220.0);
        ui.set_width(inner_w);
        ui.spacing_mut().item_spacing.y = 8.0;

        let gap = 12.0;
        let two_boxes = inner_w >= 540.0;
        let box_w = if two_boxes { (inner_w - gap) * 0.5 } else { inner_w };

        if two_boxes {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                eval_pill_box(
                    ui,
                    box_w,
                    "Sống sót (Survivability)",
                    surv_lbl,
                    format!("{} HP  •  {} Posture  •  {:.1}% Phys  •  {:.1}% Elem", def.total_hp, fmt_f64(def.total_posture), def.phys_dr_pct, def.elem_dr_pct),
                    surv_fg,
                    surv_bg,
                );
                eval_pill_box(
                    ui,
                    box_w,
                    "Kinh tế Ether (Economy)",
                    eth_lbl,
                    format!("Combo {} / {} E ({:.0}%)  •  Dự phòng còn {} E", m.combo_cost, m.combo_budget, ratio * 100.0, m.ether_left),
                    eth_fg,
                    eth_bg,
                );
            });
        } else {
            eval_pill_box(
                ui,
                box_w,
                "Sống sót (Survivability)",
                surv_lbl,
                format!("{} HP  •  {} Posture  •  {:.1}% Phys  •  {:.1}% Elem", def.total_hp, fmt_f64(def.total_posture), def.phys_dr_pct, def.elem_dr_pct),
                surv_fg,
                surv_bg,
            );
            eval_pill_box(
                ui,
                box_w,
                "Kinh tế Ether (Economy)",
                eth_lbl,
                format!("Combo {} / {} E ({:.0}%)  •  Dự phòng còn {} E", m.combo_cost, m.combo_budget, ratio * 100.0, m.ether_left),
                eth_fg,
                eth_bg,
            );
        }

        wiki_divider(ui, &tp);
        ui.label(rt_bold("GỢI Ý TỐI ƯU & CẢNH BÁO", 9.5, tp.text_dim));
        for (severe, msg) in warnings {
            let dot_col = if severe { tp.accent_neg } else { tp.accent_warn };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dr, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                ui.painter().rect_filled(dr.shrink(2.0), Rounding::same(0.5), dot_col);
                ui.add(egui::Label::new(RichText::new(msg).size(11.0).color(tp.text_main)).wrap());
            });
        }
    });
}

fn eval_pill_box(
    ui: &mut egui::Ui,
    box_w: f32,
    label: &str,
    verdict: &str,
    detail: String,
    fg: Color32,
    bg: Color32,
) {
    let tp = pal();
    let content_w = (box_w - 24.0).max(160.0);
    Frame::none()
        .fill(tp.bg_input)
        .stroke(Stroke::new(1.0_f32, tp.border_inner))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(11.0, 8.0))
        .show(ui, |ui| {
            ui.set_width(content_w);
            ui.set_max_width(content_w);
            ui.vertical(|ui| {
                ui.set_width(content_w);
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(label).size(10.0).color(tp.text_muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Frame::none()
                            .fill(bg)
                            .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.6)))
                            .rounding(Rounding::same(tp.rounding))
                            .inner_margin(Margin::symmetric(6.0, 2.0))
                            .show(ui, |ui| {
                                ui.label(rt_bold(verdict, 10.0, fg));
                            });
                    });
                });
                ui.add(egui::Label::new(RichText::new(detail).size(10.5).color(tp.text_main)).wrap());
            });
        });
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

    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Gem, tp.accent_info, "Phân bổ Deep Gems");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{} chiêu", m.selected.len())).size(10.5).color(tp.text_dim));
            });
        });
        wiki_divider(ui, &tp);

        if gem_entries.is_empty() {
            ui.label(RichText::new("Chưa có Mantra nào trong build.").size(10.5).color(tp.text_dim));
        } else {
            for (gname, cnt) in gem_entries {
                let gd = gem_def(&gname);
                let gtxt = gem_text_color(gd.fg, &tp);
                let frac = cnt as f32 / m.selected.len().max(1) as f32;
                ui.horizontal(|ui| {
                    let (dr, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                    paint_icon(ui.painter(), dr, IconKind::Diamond, rgb(gd.color));
                    ui.add_sized(
                        [82.0, 16.0],
                        egui::Label::new(rt_bold(if gname == "None" { "Chưa gắn" } else { &gname }, 10.5, gtxt)),
                    );
                    let bw = (ui.available_width() - 28.0).max(60.0);
                    let (br, _) = ui.allocate_exact_size(Vec2::new(bw, 10.0), Sense::hover());
                    ui.painter().rect_filled(br, Rounding::same(tp.rounding), tp.bg_input);
                    ui.painter().rect_stroke(br, Rounding::same(tp.rounding), Stroke::new(1.0_f32, tp.border_inner));
                    ui.painter().rect_filled(
                        Rect::from_min_size(br.min, Vec2::new(br.width() * frac, br.height())),
                        Rounding::ZERO,
                        rgb(gd.color),
                    );
                    ui.label(rt_bold(format!("{}", cnt), 10.5, tp.text_main));
                });
            }
        }
    });
}

fn draw_materials_card(app: &mut BalancerApp, ui: &mut egui::Ui, mat_entries: &[(String, u32)]) {
    let tp = pal();
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Box, tp.accent_pos, "Nguyên liệu cần gom");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(flat_btn(
                        rt_bold("Copy", 10.0, tp.header_text),
                        tp.header_bg,
                        tp.border_outer,
                        tp.rounding,
                    ))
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
        wiki_divider(ui, &tp);
        if mat_entries.is_empty() {
            ui.label(RichText::new("Chưa cần nguyên liệu nào.").size(10.5).color(tp.text_dim));
        } else {
            draw_wrapped_mat_chips(ui, mat_entries);
        }
    });
}

fn fmt_f64(v: f64) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{}", v.round() as i64)
    } else {
        format!("{:.1}", v)
    }
}

fn fmt_signed_f64(v: f64, pct: bool) -> String {
    let sfx = if pct { "%" } else { "" };
    if v >= 0.0 {
        format!("+{}{}", fmt_f64(v), sfx)
    } else {
        format!("{}{}", fmt_f64(v), sfx)
    }
}

fn build_share_text(
    app: &BalancerApp,
    m: &BuildMetrics,
    def: &model::DefensiveBreakdown,
    mats: &[(String, u32)],
) -> String {
    let name = if app.state.build_name.trim().is_empty() {
        "Deepwoken Build"
    } else {
        app.state.build_name.trim()
    };
    let mut out = format!(
        "=== {} ===\nHP: {} ({} EHP Phys / {} EHP Elem) | Posture: {} | vs Phys: {:.1}% | vs Elem: {:.1}%\nMax Ether: {} E | Max Tempo: {} | Combo: {}/{} E | Dự phòng: {} E\n",
        name,
        def.total_hp,
        def.phys_ehp,
        def.elem_ehp,
        fmt_f64(def.total_posture),
        def.phys_dr_pct,
        def.elem_dr_pct,
        m.max_ether,
        m.max_tempo,
        m.combo_cost,
        m.combo_budget,
        m.ether_left
    );
    if !app.state.notes.trim().is_empty() {
        out.push_str(&format!("Notes: {}\n", app.state.notes.trim()));
    }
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
