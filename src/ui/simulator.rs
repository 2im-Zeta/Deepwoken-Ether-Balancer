use crate::ui::BuildMetrics;
use crate::*;

pub fn draw(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let avail = ui.available_width();
    let max_w = avail.min(1260.0);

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
                    ui.spacing_mut().item_spacing.y = 14.0;

                    let two_col = max_w >= 820.0;
                    let gap = 14.0;
                    let col_w = if two_col { (max_w - gap) * 0.5 } else { max_w };

                    if two_col {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                ui.spacing_mut().item_spacing.y = 14.0;
                                draw_combo_overview_card(app, ui, m);
                                draw_feint_card(app, ui, m);
                            });
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                ui.spacing_mut().item_spacing.y = 14.0;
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

                    // Full-width Smart Tips card
                    draw_smart_tips_card(app, ui, m);
                    ui.add_space(12.0);
                });
            });
        });
}

fn draw_combo_overview_card(app: &BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let (v_color, v_bg, v_title, v_desc) = if m.selected.is_empty() {
        (
            tp.accent,
            BG_CARD,
            "Chưa chọn Mantra",
            "Sang tab \"Danh sách Mantra\" để chọn chiêu hoặc bấm Import .json.".to_string(),
        )
    } else if m.combat_selected.is_empty() {
        (
            TEXT_MUTED,
            BG_CARD,
            "Chỉ có Wisp (ngoài combat)",
            "Wisp đang được bỏ qua vì chỉ cast 1 lần ngoài combat rồi hồi Ether ngay. Thêm Mantra combat hoặc tắt \"Bỏ qua Wisp\" trong tab Build & Chỉ số.".to_string(),
        )
    } else if m.combo_cost > m.max_ether
        || m.heavy_count > m.heavy_limit + 1
        || (m.combo_cost > m.combo_budget && m.heavy_count > m.heavy_limit)
    {
        (
            ACCENT_ROSE,
            BG_ROSE,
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
            ACCENT_AMBER,
            BG_AMBER,
            "Cân bằng (có đột biến)",
            format!(
                "Bạn có {}/{} chiêu nặng — giữ Tempo cao và hạn chế xả chiêu nặng ngay sau khi Vent.",
                m.heavy_count, m.heavy_limit
            ),
        )
    } else {
        (
            ACCENT_GREEN,
            BG_GREEN,
            "Ổn định & tiết kiệm!",
            format!(
                "Chuỗi combo chỉ chiếm {}% Max Ether, vẫn dư {} E cho Mobility hoặc phản công.",
                m.pct_of_max,
                m.ether_left.max(0)
            ),
        )
    };

    card_frame(v_bg, v_color.linear_multiply(0.55)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
            ui.painter().circle_filled(dot_rect.center(), 5.0, v_color);
            ui.label(rt_bold(v_title, 15.0, v_color));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                Frame::none()
                    .fill(tp.bg_input)
                    .stroke(Stroke::new(1.0_f32, tp.border))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(8.0, 2.0))
                    .show(ui, |ui| {
                        ui.label(rt_bold(app.state.tier_label(), 10.5, TEXT_MUTED));
                    });
            });
        });

        ui.label(RichText::new(v_desc).size(11.5).color(TEXT_MAIN));

        // Gauge header
        ui.horizontal(|ui| {
            ui.label(rt_bold(
                format!("Combo: {} / {} E", m.combo_cost, m.combo_budget),
                11.5,
                TEXT_MAIN,
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(rt_bold(format!("{}%", m.pct_of_max), 12.0, v_color));
            });
        });

        // Painted progress bar with reserve marker
        let gw = ui.available_width();
        let (grect, _) = ui.allocate_exact_size(Vec2::new(gw, 14.0), Sense::hover());
        let gp = ui.painter();
        gp.rect_filled(grect, Rounding::same(7.0), tp.bg_input);
        gp.rect_stroke(grect, Rounding::same(7.0), Stroke::new(1.0_f32, tp.border));
        let reserve_frac = (m.reserve as f32 / m.max_ether.max(1) as f32).clamp(0.0, 0.5);
        let res_x = grect.right() - grect.width() * reserve_frac;
        gp.rect_filled(
            Rect::from_min_max(
                Pos2::new(res_x, grect.top() + 1.0),
                Pos2::new(grect.right() - 1.0, grect.bottom() - 1.0),
            ),
            Rounding::same(6.0),
            BG_AMBER,
        );
        let fill_frac = (m.combo_cost as f32 / m.max_ether.max(1) as f32).clamp(0.0, 1.0);
        if fill_frac > 0.0 {
            gp.rect_filled(
                Rect::from_min_size(
                    Pos2::new(grect.left() + 1.0, grect.top() + 1.0),
                    Vec2::new((grect.width() - 2.0) * fill_frac, grect.height() - 2.0),
                ),
                Rounding::same(6.0),
                v_color,
            );
        }
        gp.line_segment(
            [Pos2::new(res_x, grect.top() - 2.0), Pos2::new(res_x, grect.bottom() + 2.0)],
            Stroke::new(1.5_f32, ACCENT_AMBER),
        );

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Nhẹ <{}E", m.th_light)).size(10.5).color(ACCENT_GREEN));
            ui.label(RichText::new("•").size(10.5).color(TEXT_DIM));
            ui.label(RichText::new(format!("Vừa {}-{}E", m.th_light, m.th_heavy)).size(10.5).color(ACCENT_AMBER));
            ui.label(RichText::new("•").size(10.5).color(TEXT_DIM));
            ui.label(RichText::new(format!("Nặng >{}E", m.th_heavy)).size(10.5).color(ACCENT_ROSE));
        });

        let kpi_col_w = ((ui.available_width() - 8.0) / 2.0).max(120.0);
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
                    if m.heavy_count > m.heavy_limit { ACCENT_ROSE } else { TEXT_MAIN },
                );
                kpi_box(ui, "TB / Chiêu", format!("{} E", m.avg_cost), TEXT_MAIN);
                ui.end_row();
                kpi_box(ui, "Tổng 1 lượt", format!("{} E", m.total_cost), TEXT_MAIN);
                kpi_box(
                    ui,
                    "Dự phòng",
                    format!("{} E", m.ether_left),
                    if m.ether_left < m.reserve { ACCENT_ROSE } else { ACCENT_GREEN },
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

    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Bolt, ACCENT_AMBER, "Mô phỏng Tempo & Vent");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let vbtn = egui::Button::new(rt_bold("Vừa Vent (-40)", 11.0, ACCENT_ROSE))
                    .fill(BG_ROSE)
                    .stroke(Stroke::new(1.0_f32, ACCENT_ROSE.linear_multiply(0.5)))
                    .rounding(Rounding::same(6.0));
                if ui.add(vbtn).clicked() {
                    app.state.tempo = (app.state.tempo - 40).max(0);
                }
            });
        });

        ui.horizontal(|ui| {
            ui.add_sized(
                [(ui.available_width() - 88.0).max(120.0), 22.0],
                Slider::new(&mut app.state.tempo, 0..=m.max_tempo).show_value(false),
            );
            ui.label(rt_bold(
                format!("{} / {}", app.state.tempo, m.max_tempo),
                12.5,
                tp.accent,
            ));
        });

        let secs = if m.combo_cost > 0 {
            (m.combo_cost as f64 / regen).ceil() as i32
        } else {
            0
        };
        let half_w = ((ui.available_width() - 8.0) / 2.0).max(120.0);
        egui::Grid::new("tempo_kpi_grid")
            .num_columns(2)
            .spacing([8.0, 8.0])
            .min_col_width(half_w)
            .max_col_width(half_w)
            .show(ui, |ui| {
                kpi_box(ui, "Hồi ước tính", format!("~{:.1} E/s", regen), TEXT_MAIN);
                kpi_box(ui, "Hồi đủ Combo", format!("~{}s", secs), tp.accent);
                ui.end_row();
            });

        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("Tempo Gain: +{}% ({} Erud)", app.state.tempo_gain_pct(), app.state.erud))
                    .size(11.0)
                    .color(ACCENT_GREEN),
            );
            if app.state.magical_resolve {
                let mr_pct = app.state.magical_resolve_pct();
                let mr_e = m.max_ether_exact * mr_pct / 100.0;
                ui.label(RichText::new("•").size(11.0).color(TEXT_DIM));
                ui.label(
                    RichText::new(format!("Magical Resolve: +{:.1}% (~{:.1} E khi bị đánh)", mr_pct, mr_e))
                        .size(11.0)
                        .color(tp.accent),
                );
            }
        });

        if app.state.tempo <= 0 {
            Frame::none()
                .fill(BG_ROSE)
                .stroke(Stroke::new(1.0_f32, ACCENT_ROSE.linear_multiply(0.55)))
                .rounding(Rounding::same(6.0))
                .inner_margin(Margin::symmetric(10.0, 8.0))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Cảnh báo: 0 Tempo → hồi Ether tụt xuống 0.5% thanh/s! M1 / parry lấy lại Tempo trước khi xả chiêu nặng.")
                            .size(11.0)
                            .color(ACCENT_ROSE),
                    );
                });
        }
    });
}

fn draw_feint_card(app: &mut BalancerApp, ui: &mut egui::Ui, m: &BuildMetrics) {
    let tp = pal();
    let mut feint_switch_blue: Option<(String, String)> = None;

    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Bolt, tp.accent, "Mô phỏng Feint → Cast");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("Feint = tốn 100% E").size(10.5).color(TEXT_DIM));
            });
        });

        if m.combat_selected.is_empty() {
            ui.label(
                RichText::new("Chọn ít nhất 1 Mantra combat/utility ở tab \"Danh sách Mantra\" để tính Ether khi feint rồi dùng lại / nối chiêu.")
                    .size(11.5)
                    .color(TEXT_DIM),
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

            let a_m = m.combat_selected.iter().find(|x| x.id == app.feint_mantra_id).unwrap();
            let a_it = app.state.get_item(a_m);
            let a_c = app.state.calc_cost(&a_it);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Feint:").size(11.5).color(TEXT_MUTED));
                ComboBox::from_id_salt("sim_feint_mantra_a")
                    .width((ui.available_width() - 108.0).max(120.0))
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
                    ui.label(rt_bold(format!("{}x", app.feint_count), 11.5, ACCENT_AMBER));
                    if ui.small_button("-").clicked() && app.feint_count > 1 {
                        app.feint_count -= 1;
                    }
                });
            });

            ui.horizontal(|ui| {
                ui.label(RichText::new("Rồi dùng:").size(11.5).color(TEXT_MUTED));
                let mode_lbl = match app.feint_followup_mode {
                    0 => "Lại chính chiêu đó (A→A)",
                    1 => "Chiêu khác (A→B)",
                    _ => "Cả vòng Combo chính",
                };
                ComboBox::from_id_salt("sim_feint_mode")
                    .width((ui.available_width() - 8.0).max(160.0))
                    .selected_text(mode_lbl)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut app.feint_followup_mode, 0, "Lại chính chiêu đó (A→A)");
                        ui.selectable_value(&mut app.feint_followup_mode, 1, "Chiêu khác (A→B)");
                        ui.selectable_value(&mut app.feint_followup_mode, 2, "Cả vòng Combo chính");
                    });
            });

            let (b_label, b_cost) = if app.feint_followup_mode == 1 {
                let b_m = m.combat_selected.iter().find(|x| x.id == app.feint_followup_id).unwrap();
                let b_c = app.state.calc_cost(&app.state.get_item(b_m)).final_cost;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Chiêu B:").size(11.5).color(TEXT_MUTED));
                    ComboBox::from_id_salt("sim_feint_mantra_b")
                        .width((ui.available_width() - 8.0).max(140.0))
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
            } else if app.feint_followup_mode == 2 {
                ("Combo chính".to_string(), m.combo_cost)
            } else {
                (a_m.name.clone(), a_c.final_cost)
            };

            ui.horizontal_wrapped(|ui| {
                ui.checkbox(
                    &mut app.feint_land_m1,
                    RichText::new("M1 trúng sau feint").size(11.0).color(TEXT_MUTED),
                );
                if app.state.keen_recovery {
                    let pct_ref = if app.state.int_stat >= 55 { "hoàn 200%" } else { "hoàn 100%" };
                    ui.label(RichText::new(format!("(Keen Recovery: {})", pct_ref)).size(10.5).color(ACCENT_GREEN));
                } else {
                    ui.label(RichText::new("(cần Keen Recovery)").size(10.5).color(TEXT_DIM));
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
                (ACCENT_ROSE, BG_ROSE, "Không đủ Ether — tạch chiêu!")
            } else if left_after < m.reserve {
                (ACCENT_AMBER, BG_AMBER, "Đủ nhưng cạn dự phòng chạy!")
            } else {
                (ACCENT_GREEN, BG_GREEN, "Ổn định, vẫn đủ dự phòng")
            };

            let bw = ui.available_width();
            let (br, _) = ui.allocate_exact_size(Vec2::new(bw, 12.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(br, Rounding::same(6.0), tp.bg_input);
            let f_frac = (feint_net.max(0) as f32 / m.max_ether.max(1) as f32).clamp(0.0, 1.0);
            let b_frac = (b_cost.max(0) as f32 / m.max_ether.max(1) as f32).clamp(0.0, 1.0 - f_frac);
            if f_frac > 0.0 {
                p.rect_filled(
                    Rect::from_min_size(br.min, Vec2::new(br.width() * f_frac, br.height())),
                    Rounding::same(6.0),
                    ACCENT_AMBER,
                );
            }
            if b_frac > 0.0 {
                p.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(br.left() + br.width() * f_frac, br.top()),
                        Vec2::new(br.width() * b_frac, br.height()),
                    ),
                    Rounding::same(6.0),
                    res_fg,
                );
            }

            Frame::none()
                .fill(res_bg.linear_multiply(0.85))
                .stroke(Stroke::new(1.0_f32, res_fg.linear_multiply(0.45)))
                .rounding(Rounding::same(6.0))
                .inner_margin(Margin::symmetric(10.0, 8.0))
                .show(ui, |ui| {
                    let formula_line = if feint_net < 0 {
                        format!("Feint lãi +{} E (hoàn 200%) + {} ({} E) = ròng {} E", -feint_net, b_label, b_cost, total_net)
                    } else if feint_net == 0 {
                        format!("Feint 0 E (đã hoàn 100%, lúc feint vẫn cần {} E) + {} ({} E) = {} E", a_c.final_cost, b_label, b_cost, total_net)
                    } else {
                        format!("{}x Feint ({} E) + {} ({} E) = {} E ({}%)", app.feint_count, raw_feint, b_label, b_cost, total_net, pct_bar)
                    };
                    ui.label(rt_bold(formula_line, 11.5, TEXT_MAIN));
                    ui.label(
                        RichText::new(format!("{}  •  Còn lại: {} E (dự phòng {} E)", res_tag, left_after, m.reserve))
                            .size(10.5)
                            .color(res_fg),
                    );
                    if total_net > m.combo_budget && a_it.gem != "Blue" && a_it.gem != "Warped Blue" {
                        let new_a = (a_c.raw_cost as f64 * app.state.blue_gem_mult()).round() as i32;
                        let new_f = app.state.feint_net_cost(new_a, app.feint_count, app.feint_land_m1);
                        let new_b = if app.feint_followup_mode == 0 { new_a } else { b_cost };
                        let new_tot = new_f + new_b;
                        if new_tot < total_net {
                            ui.add_space(4.0);
                            if ui
                                .small_button(rt_bold(
                                    format!("Gắn Blue cho {} (còn {} E)", a_m.name, new_tot),
                                    10.5,
                                    tp.accent,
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
    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Diamond, ACCENT_ROSE, "Phân tích Bloodless vs Blue");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("Cap {:.0} HP • -20% dmg", app.state.bloodless_cap()))
                        .size(10.5)
                        .color(TEXT_DIM),
                );
            });
        });

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 4.0);
            ui.checkbox(&mut app.state.bloodless_brain, RichText::new("Brain (+5 cap)").size(11.0).color(TEXT_MUTED));
            ui.checkbox(&mut app.state.bloodless_nlk, RichText::new("No-Life King").size(11.0).color(TEXT_MUTED));
            ui.checkbox(&mut app.state.bloodless_gank, RichText::new("Gank (2+ mục tiêu)").size(11.0).color(TEXT_MUTED));
        });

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
                RichText::new("Chọn Mantra combat ở tab \"Danh sách Mantra\" để so sánh HP hồi (Bloodless) và Ether tiết kiệm (Blue).")
                    .size(11.5)
                    .color(TEXT_DIM),
            );
        } else {
            let tp = pal();
            for (mm, it, est) in rows.into_iter().take(8) {
                let (badge_txt, badge_fg) = if est.no_on_hit_wiki {
                    ("Ko proc!", ACCENT_ROSE)
                } else if !est.can_proc {
                    ("Blue", tp.accent)
                } else if est.high_value {
                    ("Bloodless", ACCENT_GREEN)
                } else if est.heal_hp >= 12.0 && est.hp_per_ether >= 0.55 {
                    ("Cân nhắc", ACCENT_AMBER)
                } else {
                    ("Blue/Khác", TEXT_MUTED)
                };
                ui.horizontal(|ui| {
                    let name_col = if it.gem == "Bloodless" { ACCENT_ROSE } else { TEXT_MAIN };
                    ui.add_sized(
                        [150.0, 18.0],
                        egui::Label::new(rt_bold(&mm.name, 11.0, name_col)).truncate(),
                    );
                    if est.no_on_hit_wiki || !est.can_proc {
                        ui.label(RichText::new("—").size(10.5).color(TEXT_DIM));
                    } else {
                        ui.label(
                            RichText::new(format!("{:.1} HP / -{} E  ({:.2})", est.heal_hp, est.blue_save, est.hp_per_ether))
                                .size(10.5)
                                .color(TEXT_MUTED),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(rt_bold(badge_txt, 10.5, badge_fg));
                    });
                });
            }
            ui.label(
                RichText::new("Ước tính Lv.5, 80 stat (chưa Songchant). Auto-Tune giữ Bloodless nếu ≥12 HP & ≥0.75 HP/E.")
                    .size(10.0)
                    .color(TEXT_DIM),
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
    card_frame(BG_CARD, BORDER).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            card_header_with_icon(ui, IconKind::Lightbulb, tp.accent, "Gợi ý tối ưu cho build");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                Frame::none()
                    .fill(tp.bg_input)
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(8.0, 2.0))
                    .show(ui, |ui| {
                        ui.label(rt_bold(format!("{}", tips.len()), 10.5, TEXT_MUTED));
                    });
            });
        });
        if tips.is_empty() {
            ui.label(
                RichText::new("Mọi thứ sẽ tự phân tích ngay khi bạn chọn Mantra combat.")
                    .size(11.5)
                    .color(TEXT_DIM),
            );
        } else {
            for tip in tips {
                let (fg, bg) = match tip.level {
                    2 => (ACCENT_ROSE, BG_ROSE),
                    1 => (ACCENT_AMBER, BG_AMBER),
                    _ => (ACCENT_GREEN, BG_GREEN),
                };
                Frame::none()
                    .fill(bg.linear_multiply(0.85))
                    .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.42)))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::symmetric(12.0, 8.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let w = if tip.action.is_some() {
                                ui.available_width() - 80.0
                            } else {
                                ui.available_width()
                            };
                            ui.add_sized(
                                [w.max(120.0), 0.0],
                                egui::Label::new(RichText::new(&tip.text).size(11.5).color(TEXT_MAIN)).wrap(),
                            );
                            if let Some(act) = tip.action {
                                let abtn = egui::Button::new(rt_bold("Áp dụng", 11.0, fg))
                                    .fill(tp.bg_card)
                                    .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.5)))
                                    .rounding(Rounding::same(5.0));
                                if ui.add(abtn).clicked() {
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
