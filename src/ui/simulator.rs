use crate::theme::{show_double_border_card, wiki_divider};
use crate::ui::{flat_btn, BuildMetrics};
use crate::*;

pub fn draw(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let avail = ui.available_width();
    let max_w = (avail - 12.0).clamp(280.0, 1220.0);

    ScrollArea::vertical()
        .id_salt("sim_scroll")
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

                    sim_section_heading(ui, "ETHER & TEMPO SIMULATION", &tp);

                    let two_col = max_w >= 760.0;
                    let gap = 12.0;
                    let col_w = if two_col { (max_w - gap) * 0.5 } else { max_w };

                    if two_col {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                ui.spacing_mut().item_spacing.y = 12.0;
                                draw_combo_overview_card(app, ui, m);
                                draw_feint_card(app, ui, m);
                            });
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                ui.spacing_mut().item_spacing.y = 12.0;
                                draw_tempo_vent_card(app, ui, m);
                                draw_bloodless_card(app, ui, m);
                            });
                        });
                    } else {
                        draw_combo_overview_card(app, ui, m);
                        draw_tempo_vent_card(app, ui, m);
                        draw_feint_card(app, ui, m);
                        draw_bloodless_card(app, ui, m);
                    }

                    sim_section_heading(ui, "OPTIMIZATION TIPS", &tp);
                    draw_smart_tips_card(app, ui, m);
                    ui.add_space(18.0);
                });
            });
        });
}

fn sim_section_heading(ui: &mut egui::Ui, label: &str, tp: &theme::ThemePalette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(rt_bold(label, 11.0, tp.canvas_text));
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(10.0), 1.0), Sense::hover());
        ui.painter().rect_filled(r, Rounding::ZERO, tp.canvas_text_muted.linear_multiply(0.35));
    });
}

fn draw_combo_overview_card(app: &BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let (v_color, v_bg, v_title, v_desc) = if m.selected.is_empty() {
        (
            tp.text_main,
            tp.bg_card,
            "Chưa chọn Mantra",
            "Sang tab \"Mantras\" để chọn chiêu hoặc bấm Import .json.".to_string(),
        )
    } else if m.combat_selected.is_empty() {
        (
            tp.text_muted,
            tp.bg_card,
            "Chỉ có Wisp (ngoài combat)",
            "Wisp đang được bỏ qua vì chỉ cast 1 lần ngoài combat rồi hồi Ether ngay. Thêm Mantra combat hoặc tắt \"Bỏ qua Wisp\" trong Setup.".to_string(),
        )
    } else if m.combo_cost > m.max_ether
        || m.heavy_count > m.heavy_limit + 1
        || (m.combo_cost > m.combo_budget && m.heavy_count > m.heavy_limit)
    {
        (
            tp.accent_neg,
            tp.bg_neg,
            "Quá tốn Ether!",
            format!(
                "Chuỗi {} tốn {} E (vượt ngân sách {} E sau khi chừa {} E dự phòng) và có {} chiêu nặng.",
                if !m.using_fallback_combo { "combo chính" } else { "4 chiêu đầu" },
                m.combo_cost,
                m.combo_budget,
                m.reserve,
                m.heavy_count
            ),
        )
    } else if m.combo_cost > m.combo_budget || m.heavy_count >= m.heavy_limit.max(1) {
        (
            tp.accent_warn,
            tp.bg_warn,
            "Cân bằng (có đột biến)",
            format!(
                "Bạn có {}/{} chiêu nặng — giữ Tempo cao và hạn chế xả chiêu nặng ngay sau khi Vent.",
                m.heavy_count, m.heavy_limit
            ),
        )
    } else {
        (
            tp.accent_pos,
            tp.bg_pos,
            "Ổn định & tiết kiệm!",
            format!(
                "Chuỗi combo chỉ chiếm {}% Max Ether, vẫn dư {} E cho Mobility hoặc phản công.",
                m.pct_of_max,
                m.ether_left.max(0)
            ),
        )
    };

    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 7.0;

        ui.horizontal(|ui| {
            let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().rect_filled(dot_rect.shrink(1.5), Rounding::same(1.0), v_color);
            ui.label(rt_bold("Ngân sách Combo", 13.0, tp.text_main));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                Frame::none()
                    .fill(v_bg)
                    .stroke(Stroke::new(1.0_f32, v_color.linear_multiply(0.6)))
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::symmetric(7.0, 2.0))
                    .show(ui, |ui| {
                        ui.label(rt_bold(v_title, 10.0, v_color));
                    });
            });
        });

        ui.label(RichText::new(v_desc).size(11.0).color(tp.text_muted));
        wiki_divider(ui, &tp);

        // Gauge header
        ui.horizontal(|ui| {
            ui.label(rt_bold(
                format!("Combo: {} / {} E ({})", m.combo_cost, m.combo_budget, app.state.tier_label()),
                11.0,
                tp.text_main,
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(format!("{}%", m.pct_of_max), 12.0, v_color));
            });
        });

        // Engraved progress bar with reserve marker
        let gw = ui.available_width();
        let (grect, _) = ui.allocate_exact_size(Vec2::new(gw, 14.0), Sense::hover());
        let gp = ui.painter();
        gp.rect_filled(grect, Rounding::same(tp.rounding), tp.bg_input);
        gp.rect_stroke(grect, Rounding::same(tp.rounding), Stroke::new(1.0_f32, tp.border_outer));
        let reserve_frac = (m.reserve as f32 / m.max_ether.max(1) as f32).clamp(0.0, 0.5);
        let res_x = grect.right() - grect.width() * reserve_frac;
        gp.rect_filled(
            Rect::from_min_max(
                Pos2::new(res_x, grect.top() + 1.0),
                Pos2::new(grect.right() - 1.0, grect.bottom() - 1.0),
            ),
            Rounding::ZERO,
            tp.bg_warn,
        );
        let fill_frac = (m.combo_cost as f32 / m.max_ether.max(1) as f32).clamp(0.0, 1.0);
        if fill_frac > 0.0 {
            gp.rect_filled(
                Rect::from_min_size(
                    Pos2::new(grect.left() + 1.0, grect.top() + 1.0),
                    Vec2::new((grect.width() - 2.0) * fill_frac, grect.height() - 2.0),
                ),
                Rounding::ZERO,
                v_color,
            );
        }
        gp.line_segment(
            [Pos2::new(res_x, grect.top() - 2.0), Pos2::new(res_x, grect.bottom() + 2.0)],
            Stroke::new(1.5_f32, tp.accent_warn),
        );

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Nhẹ <{}E", m.th_light)).size(10.0).color(tp.accent_pos));
            ui.label(RichText::new("•").size(10.0).color(tp.text_dim));
            ui.label(RichText::new(format!("Vừa {}-{}E", m.th_light, m.th_heavy)).size(10.0).color(tp.accent_warn));
            ui.label(RichText::new("•").size(10.0).color(tp.text_dim));
            ui.label(RichText::new(format!("Nặng >{}E", m.th_heavy)).size(10.0).color(tp.accent_neg));
        });

        let kpi_col_w = ((ui.available_width() - 8.0) / 2.0).max(110.0);
        egui::Grid::new("sim_kpi_grid")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .min_col_width(kpi_col_w)
            .max_col_width(kpi_col_w)
            .show(ui, |ui| {
                kpi_box(
                    ui,
                    "Chiêu nặng",
                    format!("{} / {}", m.heavy_count, m.heavy_limit),
                    if m.heavy_count > m.heavy_limit { tp.accent_neg } else { tp.text_main },
                );
                kpi_box(ui, "TB / Chiêu", format!("{} E", m.avg_cost), tp.text_main);
                ui.end_row();
                kpi_box(ui, "Tổng 1 lượt", format!("{} E", m.total_cost), tp.text_main);
                kpi_box(
                    ui,
                    "Dự phòng còn",
                    format!("{} E", m.ether_left),
                    if m.ether_left < m.reserve { tp.accent_neg } else { tp.accent_pos },
                );
                ui.end_row();
            });
    });
}

fn draw_tempo_vent_card(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    if app.state.tempo > m.max_tempo {
        app.state.tempo = m.max_tempo;
    }
    let regen = app.state.regen_per_sec();

    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 7.0;

        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Bolt, tp.accent_warn, "Mô phỏng Tempo & Vent");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(flat_btn(
                        rt_bold("Vừa Vent (-40)", 10.5, tp.accent_neg),
                        tp.bg_neg,
                        tp.accent_neg.linear_multiply(0.6),
                        tp.rounding,
                    ))
                    .clicked()
                {
                    app.state.tempo = (app.state.tempo - 40).max(0);
                }
            });
        });

        wiki_divider(ui, &tp);

        ui.horizontal(|ui| {
            ui.add_sized(
                [(ui.available_width() - 82.0).max(110.0), 22.0],
                Slider::new(&mut app.state.tempo, 0..=m.max_tempo).show_value(false),
            );
            ui.label(rt_bold(
                format!("{} / {}", app.state.tempo, m.max_tempo),
                12.0,
                tp.text_main,
            ));
        });

        let secs = if m.combo_cost > 0 {
            (m.combo_cost as f64 / regen).ceil() as i32
        } else {
            0
        };
        let half_w = ((ui.available_width() - 8.0) / 2.0).max(110.0);
        egui::Grid::new("tempo_kpi_grid")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .min_col_width(half_w)
            .max_col_width(half_w)
            .show(ui, |ui| {
                kpi_box(ui, "Hồi ước tính", format!("~{:.1} E/s", regen), tp.text_main);
                kpi_box(ui, "Hồi đủ Combo", format!("~{}s", secs), tp.accent_pos);
                ui.end_row();
            });

        wiki_divider(ui, &tp);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("Tempo Gain: +{}% ({} Erud)", app.state.tempo_gain_pct(), app.state.erud))
                    .size(10.5)
                    .color(tp.accent_pos),
            );
            if app.state.magical_resolve {
                let mr_pct = app.state.magical_resolve_pct();
                let mr_e = m.max_ether_exact * mr_pct / 100.0;
                ui.label(RichText::new("•").size(10.5).color(tp.text_dim));
                ui.label(
                    RichText::new(format!("Magical Resolve: +{:.1}% (~{:.1} E khi bị đánh)", mr_pct, mr_e))
                        .size(10.5)
                        .color(tp.accent_info),
                );
            }
        });

        if app.state.tempo <= 0 {
            Frame::none()
                .fill(tp.bg_neg)
                .stroke(Stroke::new(1.0_f32, tp.accent_neg))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::symmetric(9.0, 7.0))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Cảnh báo: 0 Tempo → hồi Ether tụt xuống 0.5% thanh/s! M1 / parry lấy lại Tempo trước khi xả chiêu nặng.")
                            .size(10.5)
                            .color(tp.accent_neg),
                    );
                });
        }
    });
}

fn draw_feint_card(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let mut feint_switch_blue: Option<(String, String)> = None;

    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 7.0;

        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Bolt, tp.accent_info, "Mô phỏng Feint → Cast");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("Feint = tốn 100% E").size(10.0).color(tp.text_dim));
            });
        });
        wiki_divider(ui, &tp);

        if m.combat_selected.is_empty() {
            ui.label(
                RichText::new("Chọn ít nhất 1 Mantra combat/utility ở tab \"Mantras\" để tính Ether khi feint rồi dùng lại / nối chiêu.")
                    .size(11.0)
                    .color(tp.text_dim),
            );
        } else {
            if !m.combat_selected.iter().any(|x| x.id == app.feint_mantra_id) {
                if let Some((heaviest, _, _)) = m.costs.iter().max_by_key(|(_, _, c)| c.final_cost) {
                    app.feint_mantra_id = heaviest.id.clone();
                }
            }
            if !m.combat_selected.iter().any(|x| x.id == app.feint_followup_id) {
                if let Some(other) = m.combat_selected.iter().find(|x| x.id != app.feint_mantra_id) {
                    app.feint_followup_id = other.id.clone();
                } else {
                    app.feint_followup_id = app.feint_mantra_id.clone();
                }
            }

            let Some(a_m) = m.combat_selected.iter().find(|x| x.id == app.feint_mantra_id) else {
                return;
            };
            let a_it = app.state.get_item(a_m);
            let a_c = app.state.mantra_cost(a_m, &a_it);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Feint:").size(11.0).color(tp.text_muted));
                ComboBox::from_id_salt("sim_feint_mantra_a")
                    .width((ui.available_width() - 96.0).max(110.0))
                    .selected_text(format!("{} ({}E)", a_m.name, a_c.final_cost))
                    .show_ui(ui, |ui| {
                        for (mm, _, c) in &m.costs {
                            ui.selectable_value(
                                &mut app.feint_mantra_id,
                                mm.id.clone(),
                                format!("{} ({} E)", mm.name, c.final_cost),
                            );
                        }
                    });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("+").clicked() && app.feint_count < 3 {
                        app.feint_count += 1;
                    }
                    ui.label(rt_bold(format!("{}x", app.feint_count), 11.0, tp.accent_warn));
                    if ui.small_button("-").clicked() && app.feint_count > 1 {
                        app.feint_count -= 1;
                    }
                });
            });

            ui.horizontal(|ui| {
                ui.label(RichText::new("Rồi dùng:").size(11.0).color(tp.text_muted));
                let mode_lbl = match app.feint_followup_mode {
                    0 => "Lại chính chiêu đó (A→A)",
                    1 => "Chiêu khác (A→B)",
                    _ => "Cả vòng Combo chính",
                };
                ComboBox::from_id_salt("sim_feint_mode")
                    .width((ui.available_width() - 6.0).max(150.0))
                    .selected_text(mode_lbl)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut app.feint_followup_mode, 0, "Lại chính chiêu đó (A→A)");
                        ui.selectable_value(&mut app.feint_followup_mode, 1, "Chiêu khác (A→B)");
                        ui.selectable_value(&mut app.feint_followup_mode, 2, "Cả vòng Combo chính");
                    });
            });

            let (b_label, b_cost) = if app.feint_followup_mode == 1 {
                if let Some(b_m) = m.combat_selected.iter().find(|x| x.id == app.feint_followup_id) {
                    let b_c = app.state.mantra_cost(b_m, &app.state.get_item(b_m)).final_cost;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Chiêu B:").size(11.0).color(tp.text_muted));
                        ComboBox::from_id_salt("sim_feint_mantra_b")
                            .width((ui.available_width() - 6.0).max(130.0))
                            .selected_text(format!("{} ({}E)", b_m.name, b_c))
                            .show_ui(ui, |ui| {
                                for (mm, _, c) in &m.costs {
                                    ui.selectable_value(
                                        &mut app.feint_followup_id,
                                        mm.id.clone(),
                                        format!("{} ({} E)", mm.name, c.final_cost),
                                    );
                                }
                            });
                    });
                    (b_m.name.clone(), b_c)
                } else {
                    (a_m.name.clone(), a_c.final_cost)
                }
            } else if app.feint_followup_mode == 2 {
                ("Combo chính".to_string(), m.combo_cost)
            } else {
                (a_m.name.clone(), a_c.final_cost)
            };

            ui.horizontal_wrapped(|ui| {
                ui.checkbox(
                    &mut app.feint_land_m1,
                    RichText::new("M1 trúng sau feint").size(10.5).color(tp.text_main),
                );
                if app.state.keen_recovery {
                    let pct_ref = if app.state.int_stat >= 55 { "hoàn 200%" } else { "hoàn 100%" };
                    ui.label(RichText::new(format!("(Keen Recovery: {})", pct_ref)).size(10.0).color(tp.accent_pos));
                } else {
                    ui.label(RichText::new("(cần Keen Recovery)").size(10.0).color(tp.text_dim));
                }
            });

            let feint_net = app.state.feint_net_cost(a_c.final_cost, app.feint_count, app.feint_land_m1);
            let raw_feint = a_c.final_cost * app.feint_count as i32;
            let total_net = feint_net + b_cost;
            let left_after = m.max_ether - total_net;
            let pct_bar = if m.max_ether > 0 {
                ((total_net.max(0) as f64 / m.max_ether as f64) * 100.0).round() as i32
            } else {
                0
            };

            let (res_fg, res_bg, res_tag) = if total_net > m.max_ether {
                (tp.accent_neg, tp.bg_neg, "Không đủ Ether — tạch chiêu!")
            } else if left_after < m.reserve {
                (tp.accent_warn, tp.bg_warn, "Đủ nhưng cạn dự phòng chạy!")
            } else {
                (tp.accent_pos, tp.bg_pos, "Ổn định, vẫn đủ dự phòng")
            };

            let bw = ui.available_width();
            let (br, _) = ui.allocate_exact_size(Vec2::new(bw, 11.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(br, Rounding::same(tp.rounding), tp.bg_input);
            p.rect_stroke(br, Rounding::same(tp.rounding), Stroke::new(1.0_f32, tp.border_inner));
            let f_frac = (feint_net.max(0) as f32 / m.max_ether.max(1) as f32).clamp(0.0, 1.0);
            let b_frac = (b_cost.max(0) as f32 / m.max_ether.max(1) as f32).clamp(0.0, 1.0 - f_frac);
            if f_frac > 0.0 {
                p.rect_filled(
                    Rect::from_min_size(br.min, Vec2::new(br.width() * f_frac, br.height())),
                    Rounding::ZERO,
                    tp.accent_warn,
                );
            }
            if b_frac > 0.0 {
                p.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(br.left() + br.width() * f_frac, br.top()),
                        Vec2::new(br.width() * b_frac, br.height()),
                    ),
                    Rounding::ZERO,
                    res_fg,
                );
            }

            Frame::none()
                .fill(res_bg)
                .stroke(Stroke::new(1.0_f32, res_fg.linear_multiply(0.55)))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::symmetric(9.0, 7.0))
                .show(ui, |ui| {
                    let formula_line = if feint_net < 0 {
                        format!("Feint lãi +{} E (hoàn 200%) + {} ({} E) = ròng {} E", -feint_net, b_label, b_cost, total_net)
                    } else if feint_net == 0 {
                        format!("Feint 0 E (đã hoàn 100%, lúc feint vẫn cần {} E) + {} ({} E) = {} E", a_c.final_cost, b_label, b_cost, total_net)
                    } else {
                        format!("{}x Feint ({} E) + {} ({} E) = {} E ({}%)", app.feint_count, raw_feint, b_label, b_cost, total_net, pct_bar)
                    };
                    ui.label(rt_bold(formula_line, 11.0, tp.text_main));
                    ui.label(
                        RichText::new(format!("{}  •  Còn lại: {} E (dự phòng {} E)", res_tag, left_after, m.reserve))
                            .size(10.0)
                            .color(res_fg),
                    );
                    if total_net > m.combo_budget && a_it.gem != "Blue" && a_it.gem != "Warped Blue" {
                        let cryonis_m = if app.state.cryonis_on_ice && a_m.category == "Frostdraw" { 0.60 } else { 1.0 };
                        let new_a = ((a_c.raw_cost as f64 * app.state.blue_gem_mult()).round() * cryonis_m).round() as i32;
                        let new_f = app.state.feint_net_cost(new_a, app.feint_count, app.feint_land_m1);
                        let new_b = if app.feint_followup_mode == 0 { new_a } else { b_cost };
                        let new_tot = new_f + new_b;
                        if new_tot < total_net {
                            ui.add_space(4.0);
                            if ui
                                .add(flat_btn(
                                    rt_bold(
                                        format!("Gắn Blue cho {} (còn {} E)", a_m.name, new_tot),
                                        10.0,
                                        tp.header_text,
                                    ),
                                    tp.header_bg,
                                    tp.border_outer,
                                    tp.rounding,
                                ))
                                .clicked()
                            {
                                feint_switch_blue = Some((a_m.id.clone(), a_m.name.clone()));
                            }
                        }
                    }
                });
        }
    });

    if let Some((mid, mname)) = feint_switch_blue {
        if let Some(it) = app.state.items.get_mut(&mid) {
            it.gem = "Blue".to_string();
            app.show_toast(format!("Đã gắn Blue Gem cho {} để tối ưu Feint!", mname));
        }
    }
}

fn draw_bloodless_card(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 6.0;

        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Diamond, tp.accent_neg, "Phân tích Bloodless vs Blue");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("Cap {:.0} HP • -20% dmg", app.state.bloodless_cap()))
                        .size(10.0)
                        .color(tp.text_dim),
                );
            });
        });

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 4.0);
            ui.checkbox(&mut app.state.bloodless_brain, RichText::new("Brain (+5 cap)").size(10.5).color(tp.text_main));
            ui.checkbox(&mut app.state.bloodless_nlk, RichText::new("No-Life King").size(10.5).color(tp.text_main));
            ui.checkbox(&mut app.state.bloodless_gank, RichText::new("Gank (2+ mục tiêu)").size(10.5).color(tp.text_main));
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
            ui.label(RichText::new("Songchant:").size(10.5).color(tp.text_muted));
            ui.add_sized([50.0, 22.0], DragValue::new(&mut app.state.songchant).range(0..=6));
            ui.add_space(4.0);
            ui.label(RichText::new("Stat hệ:").size(10.5).color(tp.text_muted));
            ui.add_sized([58.0, 22.0], DragValue::new(&mut app.state.bloodless_stat).range(0..=100));
        });
        wiki_divider(ui, &tp);

        let mut rows: Vec<(&Mantra, &ItemState, model::BloodlessEstimate)> = m
            .costs
            .iter()
            .filter_map(|(mm, it, _)| {
                let est = app.state.bloodless_estimate(mm, it)?;
                if est.can_proc || it.gem == "Bloodless" {
                    Some((mm, it, est))
                } else {
                    None
                }
            })
            .collect();
        rows.sort_by(|a, b| {
            b.2.hp_per_ether
                .partial_cmp(&a.2.hp_per_ether)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        if rows.is_empty() {
            ui.label(
                RichText::new("Chọn Mantra combat ở tab \"Mantras\" để so sánh HP hồi (Bloodless) và Ether tiết kiệm (Blue).")
                    .size(11.0)
                    .color(tp.text_dim),
            );
        } else {
            for (i, (mm, it, est)) in rows.into_iter().take(8).enumerate() {
                if i > 0 {
                    wiki_divider(ui, &tp);
                }
                let (badge_txt, badge_fg) = if est.no_on_hit_wiki {
                    ("Ko proc!", tp.accent_neg)
                } else if !est.can_proc {
                    ("Blue", tp.accent_info)
                } else if est.high_value {
                    ("Bloodless", tp.accent_pos)
                } else if est.heal_hp >= 12.0 && est.hp_per_ether >= 0.55 {
                    ("Cân nhắc", tp.accent_warn)
                } else {
                    ("Blue/Khác", tp.text_muted)
                };
                ui.horizontal(|ui| {
                    let name_col = if it.gem == "Bloodless" { tp.accent_neg } else { tp.text_main };
                    ui.add_sized(
                        [135.0, 17.0],
                        egui::Label::new(rt_bold(&mm.name, 10.5, name_col)).truncate(),
                    );
                    if est.no_on_hit_wiki || !est.can_proc {
                        ui.label(RichText::new("—").size(10.0).color(tp.text_dim));
                    } else {
                        ui.label(
                            RichText::new(format!("{:.1} HP / -{} E ({:.2})", est.heal_hp, est.blue_save, est.hp_per_ether))
                                .size(10.0)
                                .color(tp.text_muted),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(rt_bold(badge_txt, 10.0, badge_fg));
                    });
                });
            }
            wiki_divider(ui, &tp);
            ui.label(
                RichText::new(format!(
                    "Ước tính Lv.5, {} stat, Songchant {}. Auto-Tune giữ Bloodless nếu ≥12 HP & ≥0.75 HP/E.",
                    app.state.bloodless_stat, app.state.songchant
                ))
                .size(9.5)
                .color(tp.text_dim),
            );
        }
    });
}

fn draw_smart_tips_card(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let mut tips: Vec<SmartTip> = Vec::new();
    if !m.combat_selected.is_empty() {
        if !app.state.neuro && m.costs.iter().any(|(_, _, c)| c.total_mods > 0) {
            let save_total: f64 = m
                .costs
                .iter()
                .map(|(_, _, c)| (c.t1 * 2 + c.t2 * 4) as f64 * c.gem_mult)
                .sum();
            tips.push(SmartTip {
                level: 1,
                text: format!(
                    "Lấy Neuroplasticity sẽ tiết kiệm ~{} E trên toàn bộ Modifier của build này.",
                    save_total.round() as i32
                ),
                action: None,
            });
        }

        let mut expensive_no_blue: Vec<(&Mantra, &ItemState, &model::CostResult)> = m
            .costs
            .iter()
            .filter(|(mm, it, c)| {
                let protected_bl = it.gem == "Bloodless"
                    && app
                        .state
                        .bloodless_estimate(mm, it)
                        .map(|e| e.high_value)
                        .unwrap_or(false);
                !protected_bl
                    && it.gem != "Blue"
                    && it.gem != "Warped Blue"
                    && (c.final_cost > m.th_heavy
                        || matches!(mm.mtype.as_str(), "Wisp" | "Support" | "Mobility"))
            })
            .map(|(mm, it, c)| (mm, it, c))
            .collect();
        expensive_no_blue.sort_by(|a, b| b.2.final_cost.cmp(&a.2.final_cost));

        for (mm, _, c) in expensive_no_blue.into_iter().take(3) {
            let new_cost = (c.raw_cost as f64 * app.state.blue_gem_mult()).round() as i32;
            let save = c.final_cost - new_cost;
            if save >= 8 {
                tips.push(SmartTip {
                    level: if c.final_cost > m.th_heavy { 2 } else { 1 },
                    text: format!("Đổi {} sang Blue Gem: {} → {} E (-{} E).", mm.name, c.final_cost, new_cost, save),
                    action: Some(TipAction {
                        kind: TipActionKind::SetBlueGem,
                        mantra_id: mm.id.clone(),
                    }),
                });
            }
        }

        if m.heavy_count > m.heavy_limit {
            let mut heavies: Vec<(&Mantra, &model::CostResult)> = m
                .costs
                .iter()
                .filter(|(_, _, c)| c.final_cost > m.th_heavy)
                .map(|(mm, _, c)| (mm, c))
                .collect();
            heavies.sort_by(|a, b| b.1.final_cost.cmp(&a.1.final_cost));
            if let Some((worst, wc)) = heavies.first() {
                if wc.t2 > 0 {
                    tips.push(SmartTip {
                        level: 2,
                        text: format!("{} quá nặng ({} E). Gọt bớt 1 viên Tier 2 ở chiêu này.", worst.name, wc.final_cost),
                        action: Some(TipAction {
                            kind: TipActionKind::TrimOneTier2,
                            mantra_id: worst.id.clone(),
                        }),
                    });
                }
            }
        }

        let bloodless_cnt = m.costs.iter().filter(|(_, it, _)| it.gem == "Bloodless").count();
        if m.costs.len() >= 4 && (bloodless_cnt as f64 / m.costs.len() as f64) > 0.55 {
            tips.push(SmartTip {
                level: 1,
                text: format!(
                    "Đang gắn {}/{} Bloodless ({}%). Khuyên giữ ~50% và chia sang Blue / Blessed / Insignia.",
                    bloodless_cnt,
                    m.costs.len(),
                    ((bloodless_cnt as f64 / m.costs.len() as f64) * 100.0).round() as i32
                ),
                action: None,
            });
        }

        if tips.is_empty() {
            tips.push(SmartTip {
                level: 0,
                text: format!("Build cân bằng đẹp so với {} E — chưa phát hiện chiêu nào lãng phí Ether!", m.max_ether),
                action: None,
            });
        }
    }

    let mut applied_action: Option<(TipAction, String)> = None;
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(220.0));
        ui.spacing_mut().item_spacing.y = 7.0;
        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Lightbulb, tp.accent_warn, "Gợi ý tối ưu cho build");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                Frame::none()
                    .fill(tp.header_bg)
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::symmetric(7.0, 2.0))
                    .show(ui, |ui| {
                        ui.label(rt_bold(format!("{}", tips.len()), 10.0, tp.header_text));
                    });
            });
        });
        wiki_divider(ui, &tp);

        if tips.is_empty() {
            ui.label(
                RichText::new("Mọi thứ sẽ tự phân tích ngay khi bạn chọn Mantra combat.")
                    .size(11.0)
                    .color(tp.text_dim),
            );
        } else {
            for tip in tips {
                let (fg, bg) = match tip.level {
                    2 => (tp.accent_neg, tp.bg_neg),
                    1 => (tp.accent_warn, tp.bg_warn),
                    _ => (tp.accent_pos, tp.bg_pos),
                };
                Frame::none()
                    .fill(bg)
                    .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.55)))
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::symmetric(10.0, 7.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let w = if tip.action.is_some() {
                                ui.available_width() - 80.0
                            } else {
                                ui.available_width()
                            };
                            ui.add_sized(
                                [w.max(120.0), 0.0],
                                egui::Label::new(RichText::new(&tip.text).size(11.0).color(tp.text_main)).wrap(),
                            );
                            if let Some(act) = tip.action {
                                if ui
                                    .add(flat_btn(
                                        rt_bold("Áp dụng", 10.5, tp.header_text),
                                        tp.header_bg,
                                        tp.border_outer,
                                        tp.rounding,
                                    ))
                                    .clicked()
                                {
                                    let nm = app
                                        .mantras
                                        .iter()
                                        .find(|mm| mm.id == act.mantra_id)
                                        .map(|mm| mm.name.clone())
                                        .unwrap_or_default();
                                    applied_action = Some((act, nm));
                                }
                            }
                        });
                    });
            }
        }
    });

    if let Some((act, nm)) = applied_action {
        if let Some(it) = app.state.items.get_mut(&act.mantra_id) {
            match act.kind {
                TipActionKind::SetBlueGem => {
                    it.gem = "Blue".to_string();
                    app.show_toast(format!("Đã đổi {} sang Blue Gem", nm));
                }
                TipActionKind::TrimOneTier2 => {
                    let k_opt = it
                        .mods
                        .iter()
                        .find(|(k, &v)| v > 0 && modifier_tier(k) == Some(2))
                        .map(|(k, _)| k.clone());
                    if let Some(k) = k_opt {
                        if let Some(v) = it.mods.get_mut(&k) {
                            *v = v.saturating_sub(1);
                            if *v == 0 {
                                it.mods.remove(&k);
                            }
                        }
                        app.show_toast(format!("Đã giảm 1 đá Tier 2 ở {}", nm));
                    }
                }
            }
        }
    }
}
