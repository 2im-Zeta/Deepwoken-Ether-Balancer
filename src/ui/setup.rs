use crate::theme::{show_double_border_card, wiki_divider};
use crate::ui::{draw_equipment_card, draw_over_cap_pill, ether_breakdown_tooltip, BuildMetrics};
use crate::*;

pub fn draw(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let max_w = (ui.available_width() - 12.0).clamp(280.0, 1180.0);

    ScrollArea::vertical()
        .id_salt("setup_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let pad_x = ((ui.available_width() - max_w) * 0.5).max(0.0);
            ui.horizontal(|ui| {
                if pad_x > 0.0 {
                    ui.add_space(pad_x);
                }
                ui.vertical(|ui| {
                    ui.set_width(max_w);
                    ui.spacing_mut().item_spacing.y = 12.0;

                    // Section 1: Character Stats & Ether
                    canvas_section_heading(ui, "CHARACTER STATS", &tp);
                    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(14.0), |ui| {
                        ui.set_width(ui.available_width().max(220.0));
                        ui.spacing_mut().item_spacing.y = 10.0;

                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(14.0, 10.0);
                            stat_drag(ui, "INT", &mut app.state.int_stat, 0..=100, 64.0);
                            stat_drag(ui, "CHA", &mut app.state.cha_stat, 0..=100, 64.0);
                            stat_drag(ui, "WLP", &mut app.state.wlp_stat, 0..=100, 64.0);
                            stat_drag(ui, "Erudition", &mut app.state.erud, 0..=6, 64.0);
                            stat_drag(ui, "Songchant", &mut app.state.songchant, 0..=6, 68.0);
                            stat_drag(ui, "Equip E", &mut app.state.equip_ether, 0..=400, 70.0);
                            stat_drag(ui, "Sanity → E", &mut app.state.equip_sanity, 0..=200, 70.0);

                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(RichText::new("Outfit Regen").size(10.5).color(tp.text_muted));
                                let cur_label = OUTFIT_OPTIONS
                                    .iter()
                                    .find(|(_, v)| *v == app.state.outfit_regen)
                                    .map(|(l, _)| *l)
                                    .unwrap_or("Khác / +0%");
                                ComboBox::from_id_salt("setup_outfit_select")
                                    .width(220.0)
                                    .selected_text(RichText::new(cur_label).size(11.5).color(tp.text_main))
                                    .show_ui(ui, |ui| {
                                        for &(label, val) in OUTFIT_OPTIONS {
                                            ui.selectable_value(&mut app.state.outfit_regen, val, label);
                                        }
                                    });
                            });
                        });

                        wiki_divider(ui, &tp);

                        // Max Ether highlighted box + derived summary tiles
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(10.0, 8.0);

                            Frame::none()
                                .fill(tp.header_bg)
                                .stroke(Stroke::new(1.0_f32, tp.border_outer))
                                .rounding(Rounding::same(tp.rounding))
                                .inner_margin(Margin::symmetric(14.0, 9.0))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 3.0;
                                        ui.horizontal(|ui| {
                                            ui.label(rt_bold("Max Ether", 11.0, tp.header_text_muted));
                                            ui.add_space(6.0);
                                            let prev_manual = app.state.manual_ether;
                                            ui.checkbox(
                                                &mut app.state.manual_ether,
                                                RichText::new("Tự nhập").size(10.5).color(tp.header_text_muted),
                                            );
                                            if app.state.manual_ether && !prev_manual {
                                                app.state.manual_max_ether = m.max_ether;
                                            }
                                        });
                                        if app.state.manual_ether {
                                            ui.add_sized(
                                                [120.0, 26.0],
                                                DragValue::new(&mut app.state.manual_max_ether)
                                                    .range(100..=900)
                                                    .suffix(" E"),
                                            );
                                        } else {
                                            let me_txt = if (m.max_ether_exact - m.max_ether_exact.round()).abs() > 0.01 {
                                                format!("{:.1} E", m.max_ether_exact)
                                            } else {
                                                format!("{} E", m.max_ether)
                                            };
                                            ui.label(rt_bold(me_txt, 21.0, tp.header_text))
                                                .on_hover_text(ether_breakdown_tooltip(&app.state));
                                        }
                                    });
                                });

                            summary_tile(ui, "Max Tempo", format!("{}", m.max_tempo), tp.text_main, "120 + WLP×0.5 + Erud×5");
                            summary_tile(ui, "Dự phòng chạy", format!("{} E", m.reserve), tp.accent_warn, "Mốc Ether để thoát hiểm");
                            summary_tile(ui, "Ngân sách Combo", format!("{} E", m.combo_budget), tp.accent_pos, "Max Ether − Dự phòng");
                            summary_tile(ui, "Phân hạng", app.state.tier_label().to_string(), tp.text_main, "Quy định số chiêu nặng tối đa");
                        });
                    });

                    // Section 2: Conditions & Talents (2–3 col responsive grid)
                    ui.horizontal(|ui| {
                        canvas_section_heading_inline(ui, "CONDITIONS & TALENTS", &tp);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            draw_over_cap_pill(app, ui);
                        });
                    });

                    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(14.0), |ui| {
                        let avail = ui.available_width().max(220.0);
                        let cols = if avail >= 800.0 {
                            3
                        } else if avail >= 500.0 {
                            2
                        } else {
                            1
                        };
                        let gap = 8.0;
                        let col_w = ((avail - gap * (cols - 1) as f32) / cols as f32).max(180.0);

                        let prev_overload = app.state.overload;

                        let items: Vec<(u8, &str, &str)> = vec![
                            (0, "Neuroplasticity", "Giảm 10% Ether cộng thêm từ Modifier."),
                            (1, "Bluestone Boots (I'm Blue)", "Blue Gem giảm từ 25% lên 45% Ether."),
                            (2, "Đang bơi (Warped Blue)", "Warped Blue Gem giảm 50% tổng Ether."),
                            (3, "Neural Overload (Cap 4)", "Cho phép gắn 4 viên cùng loại thay vì 3."),
                            (4, "Devastating Power", "+10 Max Ether mỗi Mantra đang chọn (tối đa +140 E)."),
                            (5, "Magical Resolve", "Hồi thêm Ether theo WLP khi bị đánh trúng."),
                            (6, "Deficient (Flaw)", "Giảm 20% tốc độ hồi Ether tổng thể."),
                            (7, "Keen Recovery", "M1 trúng sau feint hoàn 100% E (≥55 INT hoàn 200%)."),
                            (8, "Bỏ qua Wisp", "Wisp dùng ngoài combat nên không tính vào Ether/Combo."),
                            (9, "Cryonis (trên băng)", "Giảm 40% Ether cho mantra Frostdraw khi đứng trên băng."),
                        ];

                        egui::Grid::new("setup_toggles_grid")
                            .num_columns(cols)
                            .spacing([gap, gap])
                            .min_col_width(col_w)
                            .max_col_width(col_w)
                            .show(ui, |ui| {
                                for (i, (id, title, desc)) in items.iter().enumerate() {
                                    let val = match id {
                                        0 => &mut app.state.neuro,
                                        1 => &mut app.state.im_blue,
                                        2 => &mut app.state.swimming,
                                        3 => &mut app.state.overload,
                                        4 => &mut app.state.devastating_power,
                                        5 => &mut app.state.magical_resolve,
                                        6 => &mut app.state.deficient,
                                        7 => &mut app.state.keen_recovery,
                                        8 => &mut app.state.ignore_wisp_ether,
                                        _ => &mut app.state.cryonis_on_ice,
                                    };
                                    toggle_tile(ui, val, title, desc, col_w);
                                    if (i + 1) % cols == 0 {
                                        ui.end_row();
                                    }
                                }
                            });

                        let special = app.state.active_special_talents();
                        if !special.is_empty() {
                            wiki_divider(ui, &tp);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                ui.label(rt_bold("TALENT ĐẶC BIỆT ĐÃ NHẬN:", 9.5, tp.text_dim));
                                for (name, tip) in special {
                                    Frame::none()
                                        .fill(tp.header_bg)
                                        .stroke(Stroke::new(1.0_f32, tp.border_outer))
                                        .rounding(Rounding::same(tp.rounding))
                                        .inner_margin(Margin::symmetric(7.0, 2.0))
                                        .show(ui, |ui| {
                                            ui.label(rt_bold(name, 9.5, tp.header_text));
                                        })
                                        .response
                                        .on_hover_text(tip);
                                }
                            });
                        }

                        if prev_overload && !app.state.overload {
                            let over_caps = app.state.over_cap_modifiers(&app.mantras);
                            if !over_caps.is_empty() {
                                app.show_toast(format!(
                                    "Có {} chiêu đang gắn 4 viên cùng loại — bấm \"Cắt về 3\" để hạ về giới hạn!",
                                    over_caps.len()
                                ));
                            }
                        }
                    });

                    // Section 3: Equipment (if imported)
                    if app.state.equipment_summary.is_some() {
                        canvas_section_heading(ui, "EQUIPMENT", &tp);
                        draw_equipment_card(app, ui);
                    }

                    ui.add_space(16.0);
                });
            });
        });
}

fn summary_tile(ui: &mut egui::Ui, label: &str, value: String, color: Color32, tip: &str) {
    let tp = pal();
    Frame::none()
        .fill(tp.bg_input)
        .stroke(Stroke::new(1.0_f32, tp.border_inner))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(12.0, 9.0))
        .show(ui, |ui| {
            ui.set_min_width(118.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(label).size(10.0).color(tp.text_muted));
                ui.label(rt_bold(value, 15.5, color));
            });
        })
        .response
        .on_hover_text(tip);
}

fn toggle_tile(ui: &mut egui::Ui, val: &mut bool, title: &str, desc: &str, width: f32) {
    let tp = pal();
    let active = *val;
    let bg = if active { tp.bg_pos } else { tp.bg_input };
    let border = if active { tp.accent_pos } else { tp.border_inner };

    let resp = Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(10.0, 9.0))
        .show(ui, |ui| {
            ui.set_width((width - 22.0).max(150.0));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                ui.checkbox(val, "");
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(rt_bold(title, 11.5, tp.text_main));
                    ui.add(
                        egui::Label::new(RichText::new(desc).size(10.0).color(tp.text_muted)).wrap(),
                    );
                });
            });
        });

    if active {
        let r = resp.response.rect;
        ui.painter().rect_filled(
            Rect::from_min_max(r.left_top(), Pos2::new(r.left() + 3.0, r.bottom())),
            Rounding::ZERO,
            tp.accent_pos,
        );
    }

    if resp.response.interact(Sense::click()).clicked() {
        *val = !*val;
    }
}

fn canvas_section_heading(ui: &mut egui::Ui, label: &str, tp: &theme::ThemePalette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(rt_bold(label, 11.0, tp.canvas_text));
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(10.0), 1.0), Sense::hover());
        ui.painter().rect_filled(r, Rounding::ZERO, tp.canvas_text_muted.linear_multiply(0.35));
    });
}

fn canvas_section_heading_inline(ui: &mut egui::Ui, label: &str, tp: &theme::ThemePalette) {
    ui.label(rt_bold(label, 11.0, tp.canvas_text));
}
