use crate::ui::{draw_equipment_card, draw_over_cap_pill, ether_breakdown_tooltip, BuildMetrics};
use crate::*;

pub fn draw(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let max_w = ui.available_width().min(1080.0);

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
                    ui.spacing_mut().item_spacing.y = 14.0;

                    // Quick heading + Link Builder shortcut
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(rt_bold("Thiết lập Build & Chỉ số", 16.0, TEXT_MAIN));
                            ui.label(
                                RichText::new("Nhập chỉ số nhân vật và điều kiện combat để hệ thống tự tính Max Ether, Tempo và giới hạn Modifier.")
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(rt_bold("Link Builder", 11.5, tp.accent))
                                        .fill(tp.accent_soft)
                                        .stroke(Stroke::new(1.0_f32, tp.accent.linear_multiply(0.5)))
                                        .rounding(Rounding::same(6.0))
                                        .min_size(Vec2::new(0.0, 30.0)),
                                )
                                .on_hover_text("Nhập build trực tiếp từ https://deepwoken.co/builder?id=...")
                                .clicked()
                            {
                                app.url_error = None;
                                app.show_url_modal = true;
                            }
                        });
                    });

                    // Card 1: Character Stats & Ether
                    card_frame(BG_CARD, BORDER).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        card_header_with_icon(ui, IconKind::Diamond, tp.accent, "Chỉ số nhân vật & Ether");

                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(16.0, 12.0);
                            stat_drag(ui, "INT", &mut app.state.int_stat, 0..=100, 68.0);
                            stat_drag(ui, "CHA", &mut app.state.cha_stat, 0..=100, 68.0);
                            stat_drag(ui, "WLP", &mut app.state.wlp_stat, 0..=100, 68.0);
                            stat_drag(ui, "Erudition", &mut app.state.erud, 0..=6, 68.0);
                            stat_drag(ui, "Equip E", &mut app.state.equip_ether, 0..=400, 74.0);
                            stat_drag(ui, "Sanity → E", &mut app.state.equip_sanity, 0..=200, 74.0);

                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                ui.label(RichText::new("Outfit Regen").size(11.0).color(TEXT_DIM));
                                let cur_label = OUTFIT_OPTIONS
                                    .iter()
                                    .find(|(_, v)| *v == app.state.outfit_regen)
                                    .map(|(l, _)| *l)
                                    .unwrap_or("Khác / +0%");
                                ComboBox::from_id_salt("setup_outfit_select")
                                    .width(230.0)
                                    .selected_text(RichText::new(cur_label).size(12.0).color(TEXT_MAIN))
                                    .show_ui(ui, |ui| {
                                        for &(label, val) in OUTFIT_OPTIONS {
                                            ui.selectable_value(&mut app.state.outfit_regen, val, label);
                                        }
                                    });
                            });
                        });

                        ui.separator();

                        // Max Ether highlight + derived summary row
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(12.0, 10.0);

                            Frame::none()
                                .fill(tp.accent_soft)
                                .stroke(Stroke::new(1.0_f32, tp.accent.linear_multiply(0.5)))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(Margin::symmetric(14.0, 10.0))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        ui.horizontal(|ui| {
                                            ui.label(rt_bold("Max Ether", 11.5, tp.accent));
                                            ui.add_space(6.0);
                                            let prev_manual = app.state.manual_ether;
                                            ui.checkbox(
                                                &mut app.state.manual_ether,
                                                RichText::new("Tự nhập").size(11.0).color(TEXT_MUTED),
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
                                            ui.label(rt_bold(me_txt, 22.0, tp.accent))
                                                .on_hover_text(ether_breakdown_tooltip(&app.state));
                                        }
                                    });
                                });

                            summary_tile(ui, "Max Tempo", format!("{}", m.max_tempo), TEXT_MAIN, "120 + WLP×0.5 + Erud×5");
                            summary_tile(ui, "Dự phòng chạy", format!("{} E", m.reserve), ACCENT_AMBER, "Mốc Ether để thoát hiểm");
                            summary_tile(ui, "Ngân sách Combo", format!("{} E", m.combo_budget), tp.accent, "Max Ether − Dự phòng");
                            summary_tile(ui, "Phân hạng build", app.state.tier_label().to_string(), TEXT_MAIN, "Quy định số chiêu nặng tối đa");
                        });
                    });

                    // Card 2: Conditions & Talents (2–3 col responsive grid)
                    card_frame(BG_CARD, BORDER).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        ui.horizontal(|ui| {
                            card_header_with_icon(ui, IconKind::Bolt, tp.accent, "Điều kiện & Talent");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                draw_over_cap_pill(app, ui);
                            });
                        });

                        let avail = ui.available_width();
                        let cols = if avail >= 820.0 {
                            3
                        } else if avail >= 520.0 {
                            2
                        } else {
                            1
                        };
                        let gap = 10.0;
                        let col_w = ((avail - gap * (cols - 1) as f32) / cols as f32).max(200.0);

                        let prev_overload = app.state.overload;

                        let items: Vec<(u8, &str, &str)> = vec![
                            (0, "Neuroplasticity", "Giảm 20% Ether cộng thêm từ Modifier."),
                            (1, "Bluestone Boots (I'm Blue)", "Blue Gem giảm từ 25% lên 45% Ether."),
                            (2, "Đang bơi (Warped Blue)", "Warped Blue Gem giảm 50% tổng Ether."),
                            (3, "Neural Overload (Cap 4)", "Cho phép gắn 4 viên cùng loại thay vì 3."),
                            (4, "Devastating Power", "+10 Max Ether mỗi Mantra đang chọn (tối đa +140 E)."),
                            (5, "Magical Resolve", "Hồi thêm Ether theo WLP khi bị đánh trúng."),
                            (6, "Deficient (Flaw)", "Giảm 20% tốc độ hồi Ether tổng thể."),
                            (7, "Keen Recovery", "M1 trúng sau feint hoàn 100% E (≥55 INT hoàn 200%)."),
                            (8, "Bỏ qua Wisp", "Wisp dùng ngoài combat nên không tính vào Ether/Combo."),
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
                                        _ => &mut app.state.ignore_wisp_ether,
                                    };
                                    toggle_tile(ui, val, title, desc, col_w);
                                    if (i + 1) % cols == 0 {
                                        ui.end_row();
                                    }
                                }
                            });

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

                    // Card 3: Equipment summary (if imported)
                    if app.state.equipment_summary.is_some() {
                        draw_equipment_card(app, ui);
                    }

                    ui.add_space(12.0);
                });
            });
        });
}

fn summary_tile(ui: &mut egui::Ui, label: &str, value: String, color: Color32, tip: &str) {
    let tp = pal();
    Frame::none()
        .fill(tp.bg_input)
        .stroke(Stroke::new(1.0_f32, tp.border))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_min_width(128.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(RichText::new(label).size(10.5).color(TEXT_DIM));
                ui.label(rt_bold(value, 16.0, color));
            });
        })
        .response
        .on_hover_text(tip);
}

fn toggle_tile(ui: &mut egui::Ui, val: &mut bool, title: &str, desc: &str, width: f32) {
    let tp = pal();
    let active = *val;
    let bg = if active { tp.accent_soft } else { tp.bg_input };
    let border = if active {
        tp.accent.linear_multiply(0.55)
    } else {
        tp.border
    };

    let resp = Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::symmetric(12.0, 10.0))
        .show(ui, |ui| {
            ui.set_width((width - 26.0).max(160.0));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.checkbox(val, "");
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(rt_bold(title, 12.0, if active { TEXT_MAIN } else { TEXT_MUTED }));
                    ui.add(
                        egui::Label::new(RichText::new(desc).size(10.5).color(TEXT_DIM)).wrap(),
                    );
                });
            });
        });

    if resp.response.interact(Sense::click()).clicked() {
        *val = !*val;
    }
}
