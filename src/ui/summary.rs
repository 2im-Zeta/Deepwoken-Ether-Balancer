use crate::ui::{draw_equipment_card, BuildMetrics};
use crate::*;

pub fn draw(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let max_w = ui.available_width().min(1220.0);

    // Precompute materials + share text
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
                    ui.spacing_mut().item_spacing.y = 14.0;

                    let two_col = max_w >= 780.0;
                    let gap = 14.0;
                    let col_w = if two_col { (max_w - gap) * 0.5 } else { max_w };

                    // 1) HEADER & NOTES
                    card_frame(BG_CARD, BORDER).show(ui, |ui| {
                        ui.set_width(ui.available_width().max(240.0));
                        ui.spacing_mut().item_spacing.y = 8.0;

                        ui.horizontal_wrapped(|ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                let title = if app.state.build_name.trim().is_empty() {
                                    "Tổng kết Build".to_string()
                                } else {
                                    app.state.build_name.trim().to_string()
                                };
                                ui.label(rt_bold(title, 17.0, TEXT_MAIN));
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
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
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
                                        egui::Button::new(rt_bold("Xuất ảnh PNG", 11.5, tp.accent))
                                            .fill(tp.accent_soft)
                                            .stroke(Stroke::new(1.0_f32, tp.accent.linear_multiply(0.5)))
                                            .rounding(Rounding::same(6.0))
                                            .min_size(Vec2::new(0.0, 28.0)),
                                    )
                                    .on_hover_text("Lưu thẻ ảnh Tổng kết Build (1200×760 PNG) để gửi lên Discord")
                                    .clicked()
                                {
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
                                    if let Some(save_path) = rfd::FileDialog::new()
                                        .set_title("Xuất thẻ ảnh Tổng kết Build (PNG)")
                                        .set_file_name(format!("{}_summary.png", slug))
                                        .add_filter("PNG Image", &["png"])
                                        .save_file()
                                    {
                                        match crate::card_export::save_summary_card_png(
                                            &save_path,
                                            &app.state,
                                            m,
                                            &def,
                                            APP_VERSION,
                                        ) {
                                            Ok(()) => app.show_toast(format!(
                                                "Đã xuất ảnh: {}",
                                                save_path.file_name().unwrap_or_default().to_string_lossy()
                                            )),
                                            Err(e) => app.show_toast(e),
                                        }
                                    }
                                }
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("So sánh A vs B").size(11.5).color(TEXT_MAIN))
                                            .fill(tp.bg_input)
                                            .stroke(Stroke::new(1.0_f32, tp.border))
                                            .rounding(Rounding::same(6.0))
                                            .min_size(Vec2::new(0.0, 28.0)),
                                    )
                                    .on_hover_text("So sánh chỉ số & Mantra giữa 2 build / preset")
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
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new("Copy text").size(11.5).color(TEXT_MAIN))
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

                        ui.label(RichText::new("NOTES").size(9.5).color(TEXT_DIM));
                        ui.add_sized(
                            [ui.available_width(), 54.0],
                            TextEdit::multiline(&mut app.state.notes)
                                .desired_rows(2)
                                .hint_text("Ghi chú về build, chuỗi combo, lưu ý khi gank/PvP... (tự lưu cùng Preset)")
                                .margin(Margin::symmetric(10.0, 7.0)),
                        );
                    });

                    // 2) DEFENSIVE (Health + Posture)
                    section_heading(ui, "DEFENSIVE");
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

                    // 3) DAMAGE REDUCTION (vs Physical + vs Attunement)
                    section_heading(ui, "DAMAGE REDUCTION");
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
                    section_heading(ui, "ETHER & TEMPO");
                    if two_col {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                draw_ether_pool_card(app, ui, m);
                            });
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                if let Some(mm) = draw_tempo_combo_card(app, ui, m) {
                                    open_mod_for = Some(mm);
                                }
                            });
                        });
                    } else {
                        draw_ether_pool_card(app, ui, m);
                        if let Some(mm) = draw_tempo_combo_card(app, ui, m) {
                            open_mod_for = Some(mm);
                        }
                    }

                    // 5) ĐÁNH GIÁ BUILD (full-width)
                    section_heading(ui, "ĐÁNH GIÁ BUILD");
                    draw_build_evaluation_card(app, ui, m, &def);

                    // 6) Deep Gems, Materials & Wiki Equipment Inspector
                    section_heading(ui, "TÀI NGUYÊN & TRANG BỊ");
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

fn section_heading(ui: &mut egui::Ui, label: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(rt_bold(label, 10.5, TEXT_DIM));
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(10.0), 1.0), Sense::hover());
        ui.painter().rect_filled(r, Rounding::ZERO, pal().border);
    });
}

fn breakdown_line(ui: &mut egui::Ui, label: impl Into<String>, value: impl Into<String>, val_color: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label.into()).size(11.0).color(TEXT_MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(rt_bold(value.into(), 11.0, val_color));
        });
    });
}

fn draw_health_card(app: &BalancerApp, ui: &mut egui::Ui, def: &model::DefensiveBreakdown) {
    let has_talents_data = !app.state.imported_talents.is_empty()
        || app
            .state
            .equipment_summary
            .as_ref()
            .map(|e| !e.innate_talents.is_empty())
            .unwrap_or(false);

    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.set_width(ui.available_width().max(220.0));
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.horizontal(|ui| {
            ui.label(rt_bold("Health", 13.0, TEXT_MAIN));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(format!("{}", def.total_hp), 20.0, TEXT_MAIN));
            });
        });
        ui.separator();

        breakdown_line(ui, "Base HP", format!("+{}", def.base_hp), ACCENT_GREEN);
        breakdown_line(
            ui,
            format!("Power ({} × 4)", app.state.power.clamp(1, 20)),
            format!("+{}", def.power_hp),
            ACCENT_GREEN,
        );
        breakdown_line(
            ui,
            format!("Fortitude ({})", app.state.ftd_stat.max(0)),
            format!("+{}", fmt_f64(def.ftd_hp)),
            if def.ftd_hp > 0.0 { ACCENT_GREEN } else { TEXT_DIM },
        );
        breakdown_line(
            ui,
            format!("Vitality ({} × 10)", app.state.vitality.clamp(0, 6)),
            format!("+{}", def.vit_hp),
            if def.vit_hp > 0 { ACCENT_GREEN } else { TEXT_DIM },
        );

        if def.talent_hp_items.is_empty() {
            breakdown_line(
                ui,
                "Talents",
                if has_talents_data { "+0" } else { "Chưa có dữ liệu" },
                TEXT_DIM,
            );
        } else {
            breakdown_line(
                ui,
                format!("Talents ({} mục)", def.talent_hp_items.len()),
                fmt_signed_f64(def.talent_hp_total, false),
                ACCENT_GREEN,
            );
            for (tname, val) in &def.talent_hp_items {
                let col = if *val >= 0.0 { ACCENT_GREEN } else { ACCENT_ROSE };
                breakdown_line(
                    ui,
                    format!("  · {}", tname),
                    fmt_signed_f64(*val, false),
                    col,
                );
            }
        }

        breakdown_line(
            ui,
            "Equipment",
            if app.state.equipment_summary.is_some() {
                format!("+{}", def.eq_hp)
            } else {
                "Chưa có dữ liệu".to_string()
            },
            if def.eq_hp > 0 { ACCENT_GREEN } else { TEXT_DIM },
        );
    });
}

fn draw_posture_card(app: &BalancerApp, ui: &mut egui::Ui, def: &model::DefensiveBreakdown) {
    let has_talents_data = !app.state.imported_talents.is_empty()
        || app
            .state
            .equipment_summary
            .as_ref()
            .map(|e| !e.innate_talents.is_empty())
            .unwrap_or(false);

    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.set_width(ui.available_width().max(220.0));
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.horizontal(|ui| {
            ui.label(rt_bold("Posture", 13.0, TEXT_MAIN));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(fmt_f64(def.total_posture), 20.0, TEXT_MAIN));
            });
        });
        ui.separator();

        breakdown_line(ui, "Base", format!("+{}", fmt_f64(def.base_posture)), ACCENT_GREEN);

        if def.talent_posture_items.is_empty() {
            breakdown_line(
                ui,
                "Talents",
                if has_talents_data { "+0" } else { "Chưa có dữ liệu" },
                TEXT_DIM,
            );
        } else {
            breakdown_line(
                ui,
                format!("Talents ({} mục)", def.talent_posture_items.len()),
                fmt_signed_f64(def.talent_posture_total, false),
                ACCENT_GREEN,
            );
            for (tname, val) in &def.talent_posture_items {
                let col = if *val >= 0.0 { ACCENT_GREEN } else { ACCENT_ROSE };
                breakdown_line(
                    ui,
                    format!("  · {}", tname),
                    fmt_signed_f64(*val, false),
                    col,
                );
            }
        }

        breakdown_line(
            ui,
            "Equipment",
            if app.state.equipment_summary.is_some() {
                fmt_signed_f64(def.eq_posture, false)
            } else {
                "Chưa có dữ liệu".to_string()
            },
            if def.eq_posture > 0.0 {
                ACCENT_GREEN
            } else if def.eq_posture < 0.0 {
                ACCENT_ROSE
            } else {
                TEXT_DIM
            },
        );
    });
}

fn draw_phys_dr_card(app: &BalancerApp, ui: &mut egui::Ui, def: &model::DefensiveBreakdown) {
    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.set_width(ui.available_width().max(220.0));
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.horizontal(|ui| {
            ui.label(rt_bold("vs Physical", 13.0, TEXT_MAIN));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(format!("{:.1}%", def.phys_dr_pct), 20.0, TEXT_MAIN));
            });
        });
        ui.label(
            RichText::new(format!(
                "{} EHP  •  {} HP  •  avg over 2 physical types",
                def.phys_ehp, def.total_hp
            ))
            .size(10.5)
            .color(TEXT_DIM),
        );
        ui.separator();

        let outfit_lbl = if app.state.outfit_name.is_empty() {
            "Outfit (chưa rõ)".to_string()
        } else {
            format!("Outfit · {}", app.state.outfit_name)
        };
        breakdown_line(
            ui,
            outfit_lbl,
            if def.phys_outfit_pct > 0.0 {
                format!("×(1 − {:.1}%)", def.phys_outfit_pct)
            } else {
                "0%".to_string()
            },
            if def.phys_outfit_pct > 0.0 { ACCENT_GREEN } else { TEXT_DIM },
        );
        breakdown_line(
            ui,
            "Equipment (additive)",
            if def.phys_eq_pct > 0.0 {
                format!("×(1 − {:.0}%)", def.phys_eq_pct)
            } else if app.state.equipment_summary.is_some() {
                "0%".to_string()
            } else {
                "Chưa có dữ liệu".to_string()
            },
            if def.phys_eq_pct > 0.0 { ACCENT_GREEN } else { TEXT_DIM },
        );
        if def.phys_exo_pct > 0.0 {
            breakdown_line(
                ui,
                "Exoskeleton (talent)",
                format!("×(1 − {:.2}%)", def.phys_exo_pct),
                ACCENT_GREEN,
            );
        } else {
            breakdown_line(ui, "Talents (Exoskeleton)", "Không có", TEXT_DIM);
        }
        if def.phys_talent_pct != 0.0 {
            breakdown_line(
                ui,
                "Talents khác",
                format!("×(1 − {:.1}%)", def.phys_talent_pct),
                ACCENT_GREEN,
            );
        }
    });
}

fn draw_elem_dr_card(app: &BalancerApp, ui: &mut egui::Ui, def: &model::DefensiveBreakdown) {
    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.set_width(ui.available_width().max(220.0));
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.horizontal(|ui| {
            ui.label(rt_bold("vs Attunement", 13.0, TEXT_MAIN));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(format!("{:.1}%", def.elem_dr_pct), 20.0, TEXT_MAIN));
            });
        });
        ui.label(
            RichText::new(format!(
                "{} EHP  •  {} HP  •  avg over 7 attunements",
                def.elem_ehp, def.total_hp
            ))
            .size(10.5)
            .color(TEXT_DIM),
        );
        ui.separator();

        let outfit_lbl = if app.state.outfit_name.is_empty() {
            "Outfit (chưa rõ)".to_string()
        } else {
            format!("Outfit · {}", app.state.outfit_name)
        };
        breakdown_line(
            ui,
            outfit_lbl,
            if def.elem_outfit_pct > 0.0 {
                format!("×(1 − {:.1}%)", def.elem_outfit_pct)
            } else {
                "0%".to_string()
            },
            if def.elem_outfit_pct > 0.0 { ACCENT_GREEN } else { TEXT_DIM },
        );
        breakdown_line(
            ui,
            "Equipment (additive)",
            if def.elem_eq_pct > 0.0 {
                format!("×(1 − {:.1}%)", def.elem_eq_pct)
            } else if app.state.equipment_summary.is_some() {
                "0%".to_string()
            } else {
                "Chưa có dữ liệu".to_string()
            },
            if def.elem_eq_pct > 0.0 { ACCENT_GREEN } else { TEXT_DIM },
        );
        breakdown_line(
            ui,
            "Talents",
            if def.elem_talent_pct != 0.0 {
                format!("×(1 − {:.1}%)", def.elem_talent_pct)
            } else {
                "Không có".to_string()
            },
            if def.elem_talent_pct > 0.0 { ACCENT_GREEN } else { TEXT_DIM },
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

    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.set_width(ui.available_width().max(220.0));
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.horizontal(|ui| {
            ui.label(rt_bold("Ether Pool & Budget", 13.0, TEXT_MAIN));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(format!("{} E", me_txt), 20.0, tp.accent));
            });
        });
        ui.separator();

        if app.state.manual_ether {
            breakdown_line(ui, "Chế độ tự nhập Max Ether", format!("{} E", app.state.manual_max_ether), tp.accent);
        } else {
            breakdown_line(ui, "Base", "+120", ACCENT_GREEN);
            breakdown_line(
                ui,
                format!("INT ({} × 2)", app.state.int_stat),
                format!("+{}", app.state.int_stat * 2),
                if app.state.int_stat > 0 { ACCENT_GREEN } else { TEXT_DIM },
            );
            breakdown_line(
                ui,
                format!("CHA ({} × 1.5)", app.state.cha_stat),
                format!("+{}", fmt_f64(app.state.cha_stat as f64 * 1.5)),
                if app.state.cha_stat > 0 { ACCENT_GREEN } else { TEXT_DIM },
            );
            breakdown_line(
                ui,
                format!("Erudition ({} × 25)", app.state.erud),
                format!("+{}", app.state.erud * 25),
                if app.state.erud > 0 { ACCENT_GREEN } else { TEXT_DIM },
            );
            breakdown_line(
                ui,
                "Equipment (Equip E)",
                format!("+{}", app.state.equip_ether),
                if app.state.equip_ether > 0 { ACCENT_GREEN } else { TEXT_DIM },
            );
            breakdown_line(
                ui,
                format!("Sanity → E ({} × 1)", app.state.equip_sanity),
                format!("+{}", app.state.equip_sanity),
                if app.state.equip_sanity > 0 { ACCENT_GREEN } else { TEXT_DIM },
            );
            if app.state.devastating_power {
                breakdown_line(
                    ui,
                    "Devastating Power",
                    format!("+{}", app.state.devastating_bonus()),
                    ACCENT_GREEN,
                );
            }
        }
        breakdown_line(
            ui,
            "Outfit Regen",
            format!("+{}%", app.state.outfit_regen),
            if app.state.outfit_regen > 0 { ACCENT_GREEN } else { TEXT_DIM },
        );
        if app.state.deficient {
            breakdown_line(ui, "Flaw · Deficient", "-20% regen", ACCENT_ROSE);
        }

        // Active condition chips
        let mut active_mods: Vec<&str> = Vec::new();
        if app.state.neuro { active_mods.push("Neuroplasticity"); }
        if app.state.im_blue { active_mods.push("Bluestone Boots"); }
        if app.state.swimming { active_mods.push("Đang bơi"); }
        if app.state.overload { active_mods.push("Neural Overload"); }
        if app.state.magical_resolve { active_mods.push("Magical Resolve"); }
        if app.state.keen_recovery { active_mods.push("Keen Recovery"); }
        if app.state.ignore_wisp_ether { active_mods.push("Bỏ qua Wisp"); }

        if !active_mods.is_empty() {
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                for tag in active_mods {
                    Frame::none()
                        .fill(tp.accent_soft)
                        .stroke(Stroke::new(1.0_f32, tp.accent.linear_multiply(0.35)))
                        .rounding(Rounding::same(4.0))
                        .inner_margin(Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            ui.label(rt_bold(tag, 9.5, tp.accent));
                        });
                }
            });
        }

        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Ngân sách Combo:").size(11.0).color(TEXT_DIM));
            ui.label(rt_bold(format!("{} E", m.combo_budget), 11.5, tp.accent));
            ui.label(RichText::new("|").color(TEXT_DIM));
            ui.label(RichText::new("Dự phòng còn:").size(11.0).color(TEXT_DIM));
            ui.label(rt_bold(
                format!("{} E (mốc {} E)", m.ether_left, m.reserve),
                11.5,
                if m.ether_left < m.reserve { ACCENT_ROSE } else { ACCENT_GREEN },
            ));
        });
    });
}

fn draw_tempo_combo_card(app: &BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) -> Option<Mantra> {
    let tp = pal();
    let regen = app.state.regen_per_sec();
    let light_cnt = m.costs.iter().filter(|(_, _, c)| c.final_cost < m.th_light).count();
    let mid_cnt = m
        .costs
        .iter()
        .filter(|(_, _, c)| c.final_cost >= m.th_light && c.final_cost <= m.th_heavy)
        .count();
    let mut open_mod_for: Option<Mantra> = None;

    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.set_width(ui.available_width().max(220.0));
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.horizontal(|ui| {
            ui.label(rt_bold("Tempo & Mantra Combo", 13.0, TEXT_MAIN));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(format!("{}", m.max_tempo), 20.0, TEXT_MAIN));
            });
        });
        ui.separator();

        breakdown_line(
            ui,
            format!("Erudition ({}) / Tempo Gain", app.state.erud),
            format!("+{}%", app.state.tempo_gain_pct()),
            if app.state.erud > 0 { ACCENT_GREEN } else { TEXT_DIM },
        );
        breakdown_line(ui, "Tốc độ hồi ước tính", format!("~{:.1} E/s", regen), TEXT_MAIN);
        breakdown_line(
            ui,
            "Tổng 1 lượt Combo",
            format!("{} / {} E", m.combo_cost, m.combo_budget),
            if m.combo_cost > m.combo_budget { ACCENT_ROSE } else { tp.accent },
        );
        breakdown_line(
            ui,
            "Nặng / Vừa / Nhẹ",
            format!("{} / {} / {}", m.heavy_count, mid_cnt, light_cnt),
            if m.heavy_count > m.heavy_limit { ACCENT_AMBER } else { TEXT_MAIN },
        );

        ui.separator();
        ui.label(RichText::new(format!("MANTRA TRONG BUILD ({})", m.all_costs.len())).size(9.5).color(TEXT_DIM));

        if m.all_costs.is_empty() {
            ui.label(RichText::new("Chưa chọn Mantra nào.").size(11.0).color(TEXT_DIM));
        } else {
            let row_w = ui.available_width();
            for (mm, it, c) in &m.all_costs {
                let gd = gem_def(&it.gem);
                let is_wisp_ign = app.state.ignore_wisp_ether && mm.mtype == "Wisp";
                let (lvl, _, _) = CostLevel::classify(c.final_cost, m.max_ether);
                let fg = if is_wisp_ign {
                    TEXT_DIM
                } else {
                    match lvl {
                        CostLevel::Light => ACCENT_GREEN,
                        CostLevel::Mid => ACCENT_AMBER,
                        CostLevel::Heavy => ACCENT_ROSE,
                    }
                };

                let inner_w = (row_w - 16.0).max(180.0);
                let col_cost = 64.0;
                let col_edit = 34.0;
                let col_gem = 68.0;
                let col_name = (inner_w - col_cost - col_edit - col_gem - 18.0).max(80.0);

                Frame::none()
                    .fill(tp.bg_input)
                    .stroke(Stroke::new(1.0_f32, if it.combo { ACCENT_AMBER.linear_multiply(0.35) } else { tp.border }))
                    .rounding(Rounding::same(5.0))
                    .inner_margin(Margin::symmetric(8.0, 4.0))
                    .show(ui, |ui| {
                        ui.set_width(inner_w);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.allocate_ui_with_layout(Vec2::new(col_name, 18.0), Layout::left_to_right(Align::Center), |ui| {
                                ui.set_width(col_name);
                                let nm_lbl = if it.combo {
                                    format!("★ {}", mm.name)
                                } else {
                                    mm.name.clone()
                                };
                                ui.add(
                                    egui::Label::new(rt_bold(nm_lbl, 11.0, if it.combo { ACCENT_AMBER } else { TEXT_MAIN }))
                                        .truncate(),
                                )
                                .on_hover_text(format!("{} • {} • Gốc {} E", mm.category, mm.mtype, it.base_ether));
                            });
                            ui.allocate_ui_with_layout(Vec2::new(col_gem, 18.0), Layout::left_to_right(Align::Center), |ui| {
                                ui.set_width(col_gem);
                                ui.spacing_mut().item_spacing.x = 3.0;
                                let (dr, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                                paint_icon(ui.painter(), dr, IconKind::Diamond, rgb(gd.color));
                                ui.add(egui::Label::new(RichText::new(if it.gem == "None" { "—" } else { &it.gem }).size(10.0).color(rgb(gd.fg))).truncate());
                            });
                            ui.allocate_ui_with_layout(Vec2::new(col_cost, 18.0), Layout::right_to_left(Align::Center), |ui| {
                                let txt = if is_wisp_ign { format!("{}E*", c.final_cost) } else { format!("{} E", c.final_cost) };
                                ui.label(rt_bold(txt, 10.5, fg));
                            });
                            if ui.add_sized([col_edit, 18.0], egui::Button::new(RichText::new("Sửa").size(9.5).color(tp.accent)).fill(tp.bg_card).stroke(Stroke::new(0.8_f32, tp.border))).clicked() {
                                open_mod_for = Some(mm.clone());
                            }
                        });
                    });
            }
        }
    });

    open_mod_for
}

fn draw_build_evaluation_card(
    app: &BalancerApp,
    ui: &mut egui::Ui,
    m: &BuildMetrics,
    def: &model::DefensiveBreakdown,
) {
    let tp = pal();

    // 1) Survivability score
    let mut surv_score = 0i32;
    if def.total_hp >= 520 { surv_score += 2; } else if def.total_hp >= 460 { surv_score += 1; }
    if def.total_posture >= 26.0 { surv_score += 1; }
    if def.phys_dr_pct >= 45.0 { surv_score += 2; } else if def.phys_dr_pct >= 35.0 { surv_score += 1; }
    if def.elem_dr_pct >= 28.0 { surv_score += 1; }

    let (surv_lbl, surv_fg, surv_bg) = if surv_score >= 5 {
        ("Trâu bò", ACCENT_GREEN, BG_GREEN)
    } else if surv_score >= 3 {
        ("Cân bằng", ACCENT_AMBER, BG_AMBER)
    } else {
        ("Mỏng (Glass Cannon)", ACCENT_ROSE, BG_ROSE)
    };

    // 2) Ether Economy score
    let ratio = if m.combo_budget > 0 {
        m.combo_cost as f64 / m.combo_budget as f64
    } else {
        0.0
    };
    let (eth_lbl, eth_fg, eth_bg) = if m.combat_selected.is_empty() {
        ("Chưa đủ dữ liệu", TEXT_MUTED, tp.bg_input)
    } else if ratio <= 0.85 && m.ether_left >= m.reserve {
        ("Dư dả", ACCENT_GREEN, BG_GREEN)
    } else if ratio <= 1.0 && m.ether_left >= m.reserve {
        ("Vừa đủ", ACCENT_AMBER, BG_AMBER)
    } else {
        ("Dễ cạn Ether", ACCENT_ROSE, BG_ROSE)
    };

    // 3) Dynamic warnings / optimization tips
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
        warnings.push((false, "Chưa bật Neuroplasticity — lấy talent này giúp giảm 20% Ether cộng thêm từ Modifier.".to_string()));
    }
    if warnings.is_empty() {
        warnings.push((false, "Chỉ số phòng thủ và kinh tế Ether đều ổn định — không phát hiện điểm yếu lớn!".to_string()));
    }

    card_frame(BG_CARD, BORDER_STRONG).show(ui, |ui| {
        ui.set_width(ui.available_width().max(240.0));
        ui.spacing_mut().item_spacing.y = 10.0;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(14.0, 8.0);
            eval_pill_box(
                ui,
                "Sống sót (Survivability)",
                surv_lbl,
                format!("{} HP  •  {} Posture  •  {:.1}% Phys  •  {:.1}% Elem", def.total_hp, fmt_f64(def.total_posture), def.phys_dr_pct, def.elem_dr_pct),
                surv_fg,
                surv_bg,
            );
            eval_pill_box(
                ui,
                "Kinh tế Ether (Economy)",
                eth_lbl,
                format!("Combo {} / {} E ({:.0}%)  •  Dự phòng còn {} E", m.combo_cost, m.combo_budget, ratio * 100.0, m.ether_left),
                eth_fg,
                eth_bg,
            );
        });

        ui.separator();
        ui.label(RichText::new("GỢI Ý TỐI ƯU & CẢNH BÁO").size(9.5).color(TEXT_DIM));
        for (severe, msg) in warnings {
            let dot_col = if severe { ACCENT_ROSE } else { ACCENT_AMBER };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter().circle_filled(dr.center(), 3.0, dot_col);
                ui.add(egui::Label::new(RichText::new(msg).size(11.5).color(TEXT_MAIN)).wrap());
            });
        }
    });
}

fn eval_pill_box(ui: &mut egui::Ui, label: &str, verdict: &str, detail: String, fg: Color32, bg: Color32) {
    let tp = pal();
    Frame::none()
        .fill(tp.bg_input)
        .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.4)))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::symmetric(12.0, 9.0))
        .show(ui, |ui| {
            ui.set_min_width(250.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(label).size(10.5).color(TEXT_DIM));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Frame::none()
                            .fill(bg)
                            .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.5)))
                            .rounding(Rounding::same(4.0))
                            .inner_margin(Margin::symmetric(7.0, 2.0))
                            .show(ui, |ui| {
                                ui.label(rt_bold(verdict, 10.5, fg));
                            });
                    });
                });
                ui.label(RichText::new(detail).size(11.0).color(TEXT_MAIN));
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

    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.set_width(ui.available_width().max(220.0));
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Gem, tp.accent, "Phân bổ Deep Gems");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{} chiêu", m.selected.len())).size(11.0).color(TEXT_DIM));
            });
        });
        if gem_entries.is_empty() {
            ui.label(RichText::new("Chưa có Mantra nào trong build.").size(11.0).color(TEXT_DIM));
        } else {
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
        }
    });
}

fn draw_materials_card(app: &mut BalancerApp, ui: &mut egui::Ui, mat_entries: &[(String, u32)]) {
    let tp = pal();
    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.set_width(ui.available_width().max(220.0));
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
