use crate::theme::wiki_divider;
use crate::*;

pub(crate) struct ModModalState {
    pub(crate) mantra_id: String,
    pub(crate) temp_mods: BTreeMap<String, u32>,
    pub(crate) temp_spark: String,
}

pub(crate) fn draw_mod_modal(app: &mut BalancerApp, ctx: &egui::Context) {
    let Some(mut modal) = app.mod_modal.take() else {
        return;
    };
    let Some(m) = app.mantras.iter().find(|x| x.id == modal.mantra_id).cloned() else {
        return;
    };
    let per_cap = app.state.mod_per_type_cap();
    let tp = pal();
    let mut keep_open = true;
    let mut apply = false;

    let win_resp = Window::new(format!("Chỉnh Modifiers & Spark — {}", m.name))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(620.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!(
                    "Tối đa 18 viên tổng  •  Tối đa {} viên mỗi loại  •  {} ({})  •  Esc để đóng",
                    per_cap, m.category, m.mtype
                ))
                .size(11.0)
                .color(tp.text_muted),
            );
            ui.add_space(8.0);

            let mut preview_it = app.state.get_item(&m);
            preview_it.mods = modal.temp_mods.clone();
            preview_it.spark = modal.temp_spark.clone();
            let preview = app.state.mantra_cost(&m, &preview_it);
            let delta = model::compute_mod_stat_delta(&modal.temp_mods, app.state.neuro);
            let compat = model::check_spark_compatibility(&m.name, &modal.temp_spark);
            let matched_spark_eff = model::spark_effect_match(&m.name, &modal.temp_spark);
            let special_mod_eff: Option<&model::SparkEffectEntry> = if matched_spark_eff.is_none() {
                model::spark_effects_for_mantra(&m.name)
                    .into_iter()
                    .find(|e| modal.temp_mods.get(&e.spark).copied().unwrap_or(0) > 0)
            } else {
                None
            };
            let active_eff = matched_spark_eff.or(special_mod_eff);

            ui.horizontal(|ui| {
                ui.label(rt_bold("Spark:", 12.0, tp.text_main));
                ComboBox::from_id_salt("modal_spark")
                    .width(215.0)
                    .selected_text(if modal.temp_spark == "None" {
                        "— Không Spark —"
                    } else {
                        &modal.temp_spark
                    })
                    .show_ui(ui, |ui| {
                        for sp in SPARKS {
                            let lbl = if *sp == "None" { "— Không Spark —" } else { sp };
                            ui.selectable_value(&mut modal.temp_spark, sp.to_string(), lbl);
                        }
                    });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    Frame::none()
                        .fill(tp.header_bg)
                        .stroke(Stroke::new(1.0_f32, tp.border_outer))
                        .rounding(Rounding::same(tp.rounding))
                        .inner_margin(Margin::symmetric(10.0, 4.0))
                        .show(ui, |ui| {
                            ui.label(rt_bold(
                                format!(
                                    "{} Ether  •  {}/18 mod",
                                    preview.final_cost, preview.total_mods
                                ),
                                12.0,
                                tp.header_text,
                            ));
                        });
                });
            });

            // Live "Thay đổi dữ liệu thực tế" preview panel
            ui.add_space(7.0);
            Frame::none()
                .fill(tp.bg_input)
                .stroke(Stroke::new(1.0_f32, tp.border_inner))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::symmetric(10.0, 7.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.horizontal(|ui| {
                        ui.label(rt_bold("THAY ĐỔI DỮ LIỆU THỰC TẾ", 9.8, tp.text_main));
                        if app.state.neuro {
                            ui.label(
                                RichText::new("• Neuroplasticity (-20% E mod)")
                                    .size(9.5)
                                    .color(tp.accent_pos),
                            );
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            match compat {
                                Some(true) => {
                                    ui.label(rt_bold("Tương thích (Wiki)", 9.5, tp.accent_pos));
                                }
                                Some(false) => {
                                    ui.label(rt_bold(
                                        "Cảnh báo: Có thể Incompatible Ingredients",
                                        9.5,
                                        tp.accent_neg,
                                    ));
                                }
                                None => {}
                            }
                        });
                    });

                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        for (lbl, val) in [
                            ("Size", delta.size),
                            ("Speed", delta.speed),
                            ("Range", delta.range),
                            ("AoE", delta.aoe),
                            ("Duration", delta.duration),
                            ("Intensity", delta.intensity),
                            ("Ether", delta.ether_add),
                        ] {
                            let (fg, bg) = if val == 0 {
                                (tp.text_dim, tp.bg_card)
                            } else if lbl == "Ether" {
                                (tp.accent_warn, tp.bg_warn)
                            } else if val > 0 {
                                (tp.accent_pos, tp.bg_pos)
                            } else {
                                (tp.accent_neg, tp.bg_neg)
                            };
                            let txt = if val > 0 {
                                format!("{} +{}", lbl, val)
                            } else {
                                format!("{} {}", lbl, val)
                            };
                            Frame::none()
                                .fill(bg)
                                .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.45)))
                                .rounding(Rounding::same(tp.rounding))
                                .inner_margin(Margin::symmetric(6.0, 2.0))
                                .show(ui, |ui| {
                                    ui.label(rt_bold(txt, 9.8, fg));
                                });
                        }
                    });

                    if compat == Some(false) {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "Lưu ý: \"{}\" chưa nằm trong danh sách {} Spark trên Wiki — kiểm tra kỹ trước khi gắn tại Mantra Lectern (gắn sai có thể mất Spark).",
                                    m.name, modal.temp_spark
                                ))
                                .size(9.6)
                                .color(tp.accent_neg),
                            )
                            .wrap(),
                        );
                    }

                    if let Some(eff) = active_eff {
                        Frame::none()
                            .fill(if eff.ether_mult > 1.0 {
                                tp.bg_neg
                            } else {
                                tp.bg_pos
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if eff.ether_mult > 1.0 {
                                    tp.accent_neg.linear_multiply(0.6)
                                } else {
                                    tp.accent_pos.linear_multiply(0.55)
                                },
                            ))
                            .rounding(Rounding::same(tp.rounding))
                            .inner_margin(Margin::symmetric(8.0, 5.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 4.0;
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(rt_bold(
                                        format!("{} + {}", eff.mantra_name, eff.spark),
                                        10.2,
                                        if eff.ether_mult > 1.0 {
                                            tp.accent_neg
                                        } else {
                                            tp.accent_pos
                                        },
                                    ));
                                    if eff.ether_mult > 1.0 {
                                        let est = (preview.final_cost as f64 * eff.ether_mult)
                                            .round() as i32;
                                        ui.label(rt_bold(
                                            format!(
                                                "•  ×{:.0} Ether thực tế (~{} E)",
                                                eff.ether_mult, est
                                            ),
                                            10.0,
                                            tp.accent_neg,
                                        ));
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.checkbox(
                                            &mut app.wiki_auto_load_gif,
                                            RichText::new("Tự tải GIF").size(9.5).color(tp.text_muted),
                                        );
                                    });
                                });
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&eff.effect_vi)
                                            .size(10.0)
                                            .color(tp.text_main),
                                    )
                                    .wrap(),
                                );
                                if eff.original_gif_url.is_some() || eff.modified_gif_url.is_some() {
                                    let slot_w = ((ui.available_width() - 8.0) * 0.5).clamp(130.0, 276.0);
                                    let slot_h = 128.0;
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        app.wiki_gif_cache.draw_slot(
                                            ui,
                                            ctx,
                                            eff.original_gif_url.as_deref(),
                                            "Gốc (Original)",
                                            slot_w,
                                            slot_h,
                                            app.wiki_auto_load_gif,
                                            &tp,
                                        );
                                        app.wiki_gif_cache.draw_slot(
                                            ui,
                                            ctx,
                                            eff.modified_gif_url.as_deref(),
                                            "Sau khi gắn (Modified)",
                                            slot_w,
                                            slot_h,
                                            app.wiki_auto_load_gif,
                                            &tp,
                                        );
                                    });
                                }
                            });
                    }
                });

            ui.add_space(8.0);
            ScrollArea::vertical()
                .id_salt("mod_modal_tiers_scroll")
                .max_height(310.0)
                .show(ui, |ui| {
                    draw_mod_tier_grid(
                        ui,
                        "Tier 1 Modifiers (+10 E / viên  •  Neuroplasticity: +8)",
                        1,
                        per_cap,
                        &mut modal.temp_mods,
                    );
                    ui.add_space(10.0);
                    draw_mod_tier_grid(
                        ui,
                        "Tier 2 Modifiers (+20 E / viên  •  Neuroplasticity: +16)",
                        2,
                        per_cap,
                        &mut modal.temp_mods,
                    );
                });

            ui.add_space(10.0);
            wiki_divider(ui, &tp);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("Về mặc định Sheet").clicked() {
                    modal.temp_mods = m.default_mods.clone();
                    modal.temp_spark = if m.default_spark.is_empty() {
                        "None".to_string()
                    } else {
                        m.default_spark.clone()
                    };
                }
                if ui.button("Xóa hết Mod").clicked() {
                    modal.temp_mods.clear();
                    modal.temp_spark = "None".to_string();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(rt_bold("Xong", 11.5, tp.header_text))
                                .fill(tp.header_bg)
                                .stroke(Stroke::new(1.0_f32, tp.border_outer))
                                .rounding(Rounding::same(tp.rounding))
                                .min_size(Vec2::new(72.0, 26.0)),
                        )
                        .clicked()
                    {
                        apply = true;
                        keep_open = false;
                    }
                    if ui.button("Hủy").clicked() {
                        keep_open = false;
                    }
                });
            });
        });

    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }

    if apply {
        let it = app.state.ensure_item(&m);
        it.mods = modal.temp_mods;
        it.spark = modal.temp_spark;
    } else if keep_open {
        app.mod_modal = Some(modal);
    }
}

pub(crate) fn draw_presets_modal(app: &mut BalancerApp, ctx: &egui::Context) {
    if !app.show_presets {
        return;
    }
    let tp = pal();
    let mut open = true;
    let mut load_idx: Option<usize> = None;
    let mut del_idx: Option<usize> = None;
    let mut do_save = false;

    let win_resp = Window::new("Quản lý Presets")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(440.0)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let resp = ui.add_sized(
                    [320.0, 28.0],
                    TextEdit::singleline(&mut app.preset_name_input)
                        .hint_text("Tên preset muốn lưu (nhấn Enter để lưu)..."),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    do_save = true;
                }
                if ui
                    .add(
                        egui::Button::new(rt_bold("Lưu", 11.5, tp.header_text))
                            .fill(tp.header_bg)
                            .stroke(Stroke::new(1.0_f32, tp.border_outer))
                            .rounding(Rounding::same(tp.rounding))
                            .min_size(Vec2::new(66.0, 28.0)),
                    )
                    .clicked()
                {
                    do_save = true;
                }
            });

            ui.add_space(6.0);
            if let Some(w) = &app.presets_warning {
                Frame::none()
                    .fill(tp.bg_neg)
                    .stroke(Stroke::new(1.0_f32, tp.accent_neg))
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::symmetric(8.0, 6.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(w).size(10.5).color(tp.accent_neg));
                    });
                ui.add_space(6.0);
            }
            ui.label(
                RichText::new(format!("Lưu tại: {}", model::resolve_presets_path().display()))
                    .size(10.0)
                    .color(tp.text_dim),
            );
            wiki_divider(ui, &tp);

            ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                if app.presets.is_empty() {
                    ui.label(RichText::new("Chưa có preset nào được lưu.").color(tp.text_dim));
                } else {
                    for (i, p) in app.presets.iter().enumerate() {
                        Frame::none()
                            .fill(tp.bg_input)
                            .stroke(Stroke::new(1.0_f32, tp.border_inner))
                            .rounding(Rounding::same(tp.rounding))
                            .inner_margin(Margin::symmetric(10.0, 7.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(rt_bold(&p.name, 12.0, tp.text_main));
                                        ui.label(
                                            RichText::new(format!(
                                                "{} Mantra  •  {} Ether",
                                                p.count, p.max_ether
                                            ))
                                            .size(10.5)
                                            .color(tp.text_muted),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui
                                            .small_button(RichText::new("Xóa").color(tp.accent_neg))
                                            .clicked()
                                        {
                                            del_idx = Some(i);
                                        }
                                        if ui.small_button("Mở").clicked() {
                                            load_idx = Some(i);
                                        }
                                    });
                                });
                            });
                        ui.add_space(4.0);
                    }
                }
            });
        });

    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }

    if do_save {
        let name = if app.preset_name_input.trim().is_empty() {
            if app.state.build_name.trim().is_empty() {
                "Preset mới".to_string()
            } else {
                app.state.build_name.trim().to_string()
            }
        } else {
            app.preset_name_input.trim().to_string()
        };
        let count = app
            .mantras
            .iter()
            .filter(|m| app.state.get_item(m).selected)
            .count();
        let mut saved_state = app.state.clone();
        saved_state.build_name = name.clone();
        let entry = PresetEntry {
            name: name.clone(),
            count,
            max_ether: app.state.max_ether(),
            state: saved_state,
        };
        if let Some(pos) = app
            .presets
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(&name))
        {
            app.presets[pos] = entry;
        } else {
            app.presets.insert(0, entry);
        }
        if let Err(e) = save_presets(&app.presets) {
            app.show_toast(format!("Lỗi lưu preset: {}", e));
        } else {
            app.show_toast(format!("Đã lưu preset \"{}\"!", name));
        }
    }
    if let Some(i) = load_idx {
        let p = app.presets[i].clone();
        app.state = p.state;
        let synced = app.state.sync_base_ether_if_outdated(&app.mantras);
        app.show_presets = false;
        if synced > 0 {
            app.show_toast(format!(
                "Đã mở preset \"{}\" (đồng bộ {} chiêu theo Wiki)",
                p.name, synced
            ));
        } else {
            app.show_toast(format!("Đã mở preset \"{}\"", p.name));
        }
        return;
    }
    if let Some(i) = del_idx {
        app.presets.remove(i);
        let _ = save_presets(&app.presets);
    }
    if !open {
        app.show_presets = false;
    }
}

pub(crate) fn draw_reset_modal(app: &mut BalancerApp, ctx: &egui::Context) {
    if !app.show_reset_confirm {
        return;
    }
    let tp = pal();
    let mut close = false;
    let win_resp = Window::new("Xác nhận Reset")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(360.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Xóa toàn bộ Mantra đã chọn và đưa Modifier về mặc định Sheet?")
                    .size(12.0)
                    .color(tp.text_main),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(rt_bold("Xác nhận Reset", 11.5, tp.header_text))
                                .fill(tp.accent_neg)
                                .rounding(Rounding::same(tp.rounding))
                                .min_size(Vec2::new(110.0, 26.0)),
                        )
                        .clicked()
                    {
                        app.state.items.clear();
                        app.state.build_name.clear();
                        app.show_toast("Đã reset toàn bộ lựa chọn.");
                        close = true;
                    }
                    if ui.button("Hủy").clicked() {
                        close = true;
                    }
                });
            });
        });
    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }
    if close {
        app.show_reset_confirm = false;
    }
}

pub(crate) fn draw_update_modal(app: &mut BalancerApp, ctx: &egui::Context) {
    if !app.show_update_modal {
        return;
    }
    let tp = pal();
    let mut open = true;
    let mut trigger_check = false;
    let mut trigger_install: Option<ReleaseInfo> = None;

    let win_resp = Window::new("Cập nhật phần mềm — GitHub Releases")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(470.0)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                card_header_with_icon(
                    ui,
                    IconKind::Update,
                    tp.accent_pos,
                    &format!("Phiên bản hiện tại: v{}", APP_VERSION),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.hyperlink_to(
                        RichText::new("Mở GitHub Repo").size(11.0).color(tp.accent_pos),
                        format!("https://github.com/{}", REPO_SLUG),
                    );
                });
            });
            wiki_divider(ui, &tp);

            match &app.update_state {
                UpdateUiState::Idle => {
                    ui.label(
                        RichText::new("Bấm \"Kiểm tra lại\" để kiểm tra bản phát hành mới.")
                            .color(tp.text_muted),
                    );
                }
                UpdateUiState::Checking => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Đang kiểm tra phiên bản mới từ GitHub...");
                    });
                }
                UpdateUiState::UpToDate(v) => {
                    ui.label(rt_bold(
                        format!("Bạn đang dùng phiên bản mới nhất (v{}).", v),
                        12.0,
                        tp.accent_pos,
                    ));
                }
                UpdateUiState::Available(info) => {
                    ui.label(rt_bold(
                        format!(
                            "Đã có bản mới: {}  (hiện tại v{})",
                            info.tag_name, APP_VERSION
                        ),
                        13.5,
                        tp.accent_pos,
                    ));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Ghi chú phát hành:")
                            .size(11.0)
                            .color(tp.text_muted),
                    );
                    Frame::none()
                        .fill(tp.bg_input)
                        .stroke(Stroke::new(1.0_f32, tp.border_inner))
                        .rounding(Rounding::same(tp.rounding))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                                let notes = if info.notes.trim().is_empty() {
                                    "(Không có ghi chú phát hành)"
                                } else {
                                    info.notes.trim()
                                };
                                ui.label(RichText::new(notes).size(11.5).color(tp.text_main));
                            });
                        });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(rt_bold(
                                    "Tải & Cập nhật ngay",
                                    11.5,
                                    tp.header_text,
                                ))
                                .fill(tp.header_bg)
                                .rounding(Rounding::same(tp.rounding))
                                .min_size(Vec2::new(150.0, 28.0)),
                            )
                            .clicked()
                        {
                            trigger_install = Some(info.clone());
                        }
                        ui.hyperlink_to(
                            RichText::new("Mở trang Release").color(tp.accent_pos),
                            &info.html_url,
                        );
                    });
                }
                UpdateUiState::Downloading { info, done, total } => {
                    ui.label(rt_bold(
                        format!("Đang tải {} ({})...", info.asset_name, info.tag_name),
                        12.0,
                        tp.accent_pos,
                    ));
                    let frac = total
                        .filter(|&t| t > 0)
                        .map(|t| (*done as f32 / t as f32).clamp(0.0, 1.0))
                        .unwrap_or(0.0);
                    ui.add(egui::ProgressBar::new(frac).show_percentage());
                    let mb_done = *done as f64 / (1024.0 * 1024.0);
                    let detail = match total {
                        Some(t) => format!(
                            "{:.2} / {:.2} MB (đối chiếu SHA256 sau khi tải)",
                            mb_done,
                            *t as f64 / (1024.0 * 1024.0)
                        ),
                        None => format!("{:.2} MB...", mb_done),
                    };
                    ui.label(RichText::new(detail).size(11.0).color(tp.text_muted));
                }
                UpdateUiState::Error(msg) => {
                    Frame::none()
                        .fill(tp.bg_neg)
                        .stroke(Stroke::new(1.0_f32, tp.accent_neg))
                        .rounding(Rounding::same(tp.rounding))
                        .inner_margin(Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(msg).size(11.5).color(tp.accent_neg));
                        });
                }
            }

            ui.add_space(8.0);
            wiki_divider(ui, &tp);
            ui.horizontal(|ui| {
                let busy = matches!(
                    app.update_state,
                    UpdateUiState::Checking | UpdateUiState::Downloading { .. }
                );
                if ui
                    .add_enabled(!busy, egui::Button::new("Kiểm tra lại"))
                    .clicked()
                {
                    trigger_check = true;
                }
                ui.label(
                    RichText::new("Presets tại %AppData% luôn được giữ nguyên.")
                        .size(10.5)
                        .color(tp.text_dim),
                );
            });
        });

    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }

    if trigger_check {
        app.start_manual_update_check();
    }
    if let Some(info) = trigger_install {
        app.start_update_install(info);
    }
    if !open {
        app.show_update_modal = false;
    }
}

pub(crate) fn draw_url_modal(app: &mut BalancerApp, ctx: &egui::Context) {
    if !app.show_url_modal {
        return;
    }
    let tp = pal();
    let mut open = true;
    let mut do_fetch = false;

    let win_resp = Window::new("Nhập build từ deepwoken.co")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(470.0)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(
                    "Dán link build hoặc mã ID (vd: https://deepwoken.co/builder?id=u8pI1nZh hoặc u8pI1nZh)",
                )
                .size(11.5)
                .color(tp.text_muted),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let resp = ui.add_sized(
                    [340.0, 28.0],
                    TextEdit::singleline(&mut app.url_input)
                        .hint_text("https://deepwoken.co/builder?id=...")
                        .margin(Margin::symmetric(8.0, 5.0)),
                );
                if resp.lost_focus()
                    && ui.input(|i| i.key_pressed(Key::Enter))
                    && !app.url_loading
                {
                    do_fetch = true;
                }
                let fetch_btn = egui::Button::new(rt_bold(
                    if app.url_loading {
                        "Đang tải..."
                    } else {
                        "Nhập build"
                    },
                    11.5,
                    tp.header_text,
                ))
                .fill(tp.header_bg)
                .stroke(Stroke::new(1.0_f32, tp.border_outer))
                .rounding(Rounding::same(tp.rounding))
                .min_size(Vec2::new(92.0, 28.0));
                if ui.add_enabled(!app.url_loading, fetch_btn).clicked() {
                    do_fetch = true;
                }
            });

            if app.url_loading {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Đang lấy build & tính chỉ số Equipment từ deepwoken.co...");
                });
            }

            if let Some(ref err) = app.url_error {
                ui.add_space(8.0);
                Frame::none()
                    .fill(tp.bg_neg)
                    .stroke(Stroke::new(1.0_f32, tp.accent_neg))
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::same(9.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(err).size(11.5).color(tp.accent_neg));
                    });
            }

            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Tự động đồng bộ: INT/WLP/Erudition/Songchant, Outfit, Neuroplasticity, Neural Overload, Bluestone Boots, Cryonis, Mantras và toàn bộ stat Equipment (441 món nhúng sẵn).",
                )
                .size(10.5)
                .color(tp.text_dim),
            );
        });

    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }

    if do_fetch {
        let raw = app.url_input.trim().to_string();
        if builder_fetch::extract_build_id(&raw).is_none() {
            app.url_error = Some(
                "Link hoặc ID không hợp lệ (vd: https://deepwoken.co/builder?id=u8pI1nZh)."
                    .to_string(),
            );
        } else {
            app.url_error = None;
            app.url_loading = true;
            app.url_rx = Some(builder_fetch::spawn_fetch_build_thread(raw));
        }
    }
    if !open && !app.url_loading {
        app.show_url_modal = false;
    }
}

pub(crate) fn draw_equip_modal(app: &mut BalancerApp, ctx: &egui::Context) {
    if !app.show_equip_modal {
        return;
    }
    let Some(eq_sum) = app.state.equipment_summary.clone() else {
        app.show_equip_modal = false;
        return;
    };
    let prev_sel = app.selected_equip_idx;
    let mut hovered_eq: Option<usize> = None;
    let tp = pal();
    let mut open = true;
    let win_resp = Window::new("Equipment — Wiki Inspector")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(860.0)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(832.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(rt_bold(
                    format!("Tổng: {} món", eq_sum.items.len()),
                    11.5,
                    tp.text_main,
                ));
                ui.label(RichText::new("•").color(tp.text_dim));
                ui.label(rt_bold(
                    format!("HP +{}", eq_sum.total_health),
                    11.5,
                    tp.accent_pos,
                ));
                ui.label(RichText::new("•").color(tp.text_dim));
                ui.label(rt_bold(
                    format!("Ether +{}", eq_sum.total_ether),
                    11.5,
                    tp.accent_pos,
                ));
                ui.label(RichText::new("•").color(tp.text_dim));
                ui.label(rt_bold(
                    format!("Phys +{:.0}%", eq_sum.total_phys),
                    11.5,
                    tp.accent_warn,
                ));
                ui.label(RichText::new("•").color(tp.text_dim));
                ui.label(rt_bold(
                    format!("Elem +{:.0}%", eq_sum.total_elem),
                    11.5,
                    tp.accent_info,
                ));
                ui.label(RichText::new("•").color(tp.text_dim));
                ui.label(rt_bold(
                    format!("Posture +{}", eq_sum.total_posture),
                    11.5,
                    tp.text_main,
                ));
                if eq_sum.total_sanity > 0 {
                    ui.label(RichText::new("•").color(tp.text_dim));
                    ui.label(rt_bold(
                        format!("Sanity +{}", eq_sum.total_sanity),
                        11.5,
                        tp.text_muted,
                    ));
                }
            });
            wiki_divider(ui, &tp);

            ScrollArea::vertical()
                .id_salt("equip_modal_scroll")
                .max_height(500.0)
                .show(ui, |ui| {
                    hovered_eq = ui::draw_equipment_wiki_browser(
                        ui,
                        &eq_sum,
                        &mut app.selected_equip_idx,
                        "modal",
                    );
                });

            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Lưu ý: Chỉ số đồ tính theo DB deepwoken.co (innate + pips + Quality Stars + Drowned). Một số pip hiếm có thể chênh ±1 so với roll thực tế trong game.",
                )
                .size(10.0)
                .color(tp.text_dim),
            );
        });

    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }
    if app.selected_equip_idx != prev_sel {
        app.select_wiki_equipment(app.selected_equip_idx);
    } else if let Some(hi) = hovered_eq {
        app.note_wiki_hover(WikiSelection::Equipment(hi));
    }
    if !open {
        app.show_equip_modal = false;
    }
}

pub(crate) fn draw_theme_modal(app: &mut BalancerApp, ctx: &egui::Context) {
    if !app.show_theme_modal {
        return;
    }
    let tp = pal();
    let mut open = true;
    let mut dirty = false;
    let mut pick_media = false;
    let mut clear_media = false;
    let mut copy_ffmpeg_cmd = false;

    let win_resp = Window::new("Tùy chỉnh Giao diện & Nền (Ảnh / GIF / Video)")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(530.0)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(rt_bold("1. Bộ màu có sẵn", 12.0, tp.accent_pos));
            ui.add_space(4.0);
            egui::Grid::new("theme_presets_grid")
                .num_columns(3)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    for (i, pr) in THEME_PRESETS.iter().enumerate() {
                        let active = app.theme_cfg.preset_name == pr.name;
                        let ac = Color32::from_rgb(pr.accent[0], pr.accent[1], pr.accent[2]);
                        let bg = Color32::from_rgb(pr.surface[0], pr.surface[1], pr.surface[2]);
                        let txt_col = if pr.is_parchment {
                            Color32::from_rgb(31, 29, 26)
                        } else {
                            Color32::from_rgb(226, 232, 240)
                        };
                        let btn = egui::Button::new(rt_bold(
                            format!("● {}", pr.name),
                            10.5,
                            if active && !pr.is_parchment {
                                ac
                            } else {
                                txt_col
                            },
                        ))
                        .fill(bg)
                        .stroke(Stroke::new(
                            if active { 2.0_f32 } else { 1.0_f32 },
                            if active { ac } else { tp.border_strong },
                        ))
                        .rounding(Rounding::same(tp.rounding))
                        .min_size(Vec2::new(158.0, 28.0));
                        if ui.add(btn).clicked() {
                            app.theme_cfg.apply_preset(pr.name);
                            dirty = true;
                        }
                        if i % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });

            ui.add_space(10.0);
            wiki_divider(ui, &tp);
            ui.add_space(4.0);
            ui.label(rt_bold("2. Tùy chỉnh màu sắc chi tiết", 12.0, tp.accent_pos));
            ui.add_space(4.0);
            egui::Grid::new("theme_colors_grid")
                .num_columns(4)
                .spacing([14.0, 6.0])
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Accent chính:")
                            .size(11.5)
                            .color(tp.text_muted),
                    );
                    if ui
                        .color_edit_button_srgb(&mut app.theme_cfg.accent)
                        .changed()
                    {
                        app.theme_cfg.preset_name = "Custom".to_string();
                        dirty = true;
                    }
                    ui.label(
                        RichText::new("Accent phụ:")
                            .size(11.5)
                            .color(tp.text_muted),
                    );
                    if ui
                        .color_edit_button_srgb(&mut app.theme_cfg.accent_alt)
                        .changed()
                    {
                        app.theme_cfg.preset_name = "Custom".to_string();
                        dirty = true;
                    }
                    ui.end_row();

                    ui.label(
                        RichText::new("Màu nền chính:")
                            .size(11.5)
                            .color(tp.text_muted),
                    );
                    if ui
                        .color_edit_button_srgb(&mut app.theme_cfg.bg_base)
                        .changed()
                    {
                        app.theme_cfg.preset_name = "Custom".to_string();
                        dirty = true;
                    }
                    ui.label(
                        RichText::new("Màu thẻ (Card):")
                            .size(11.5)
                            .color(tp.text_muted),
                    );
                    if ui
                        .color_edit_button_srgb(&mut app.theme_cfg.surface)
                        .changed()
                    {
                        app.theme_cfg.preset_name = "Custom".to_string();
                        dirty = true;
                    }
                    ui.end_row();
                });

            ui.add_space(10.0);
            wiki_divider(ui, &tp);
            ui.add_space(4.0);
            ui.label(rt_bold(
                "3. Hình nền / GIF động / Video",
                12.0,
                tp.accent_pos,
            ));
            ui.add_space(4.0);

            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(
                        egui::Button::new(rt_bold(
                            "Chọn Ảnh / GIF / Video",
                            11.5,
                            tp.header_text,
                        ))
                        .fill(tp.header_bg)
                        .rounding(Rounding::same(tp.rounding)),
                    )
                    .clicked()
                {
                    pick_media = true;
                }
                if app.theme_cfg.bg_media_path.is_some() {
                    let p_lbl = if app.theme_cfg.media_paused {
                        "Phát tiếp"
                    } else {
                        "Tạm dừng"
                    };
                    if ui.button(p_lbl).clicked() {
                        app.theme_cfg.media_paused = !app.theme_cfg.media_paused;
                        dirty = true;
                    }
                    if ui
                        .button(RichText::new("Xóa nền").color(tp.accent_neg))
                        .clicked()
                    {
                        clear_media = true;
                    }
                }
            });

            if let Some(ref p) = app.theme_cfg.bg_media_path {
                let fname = Path::new(p)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(p.as_str());
                ui.label(
                    RichText::new(format!("File: {}", fname))
                        .size(11.0)
                        .color(tp.text_main),
                );
            }
            if let Some(ref st) = app.bg_player.status_msg {
                ui.label(
                    RichText::new(st).size(10.5).color(
                        if st.contains("Chưa có ffmpeg")
                            || st.contains("Lỗi")
                            || st.contains("Không")
                        {
                            tp.accent_warn
                        } else {
                            tp.accent_pos
                        },
                    ),
                );
            }
            if !app.bg_player.ffmpeg_available {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(
                            "Ảnh & GIF chạy thẳng. Để phát Video (.mp4/.webm/.mov/.mkv) cần ffmpeg:",
                        )
                        .size(10.5)
                        .color(tp.text_dim),
                    );
                    if ui.small_button("Copy lệnh cài FFmpeg").clicked() {
                        copy_ffmpeg_cmd = true;
                    }
                });
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Chế độ khung:")
                        .size(11.0)
                        .color(tp.text_muted),
                );
                if ui
                    .selectable_value(&mut app.theme_cfg.bg_fit, BgFit::Cover, "Cover (phủ kín)")
                    .changed()
                {
                    dirty = true;
                }
                if ui
                    .selectable_value(
                        &mut app.theme_cfg.bg_fit,
                        BgFit::Contain,
                        "Contain (vừa khung)",
                    )
                    .changed()
                {
                    dirty = true;
                }
            });

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Độ tối phủ nền:")
                        .size(11.0)
                        .color(tp.text_muted),
                );
                if ui
                    .add(
                        Slider::new(&mut app.theme_cfg.bg_dim, 0.0..=0.90)
                            .custom_formatter(|v, _| format!("{}%", (v * 100.0).round() as i32)),
                    )
                    .changed()
                {
                    dirty = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Độ đặc thẻ (Glass):")
                        .size(11.0)
                        .color(tp.text_muted),
                );
                if ui
                    .add(
                        Slider::new(&mut app.theme_cfg.panel_opacity, 0.35..=1.0)
                            .custom_formatter(|v, _| format!("{}%", (v * 100.0).round() as i32)),
                    )
                    .changed()
                {
                    dirty = true;
                }
            });
            if app.bg_player.active_kind() == Some(bg_media::MediaKind::Video) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("FPS Video:").size(11.0).color(tp.text_muted));
                    if ui
                        .add(Slider::new(&mut app.theme_cfg.video_fps, 8..=30).suffix(" fps"))
                        .changed()
                    {
                        dirty = true;
                    }
                });
            }

            ui.add_space(8.0);
            wiki_divider(ui, &tp);
            ui.horizontal(|ui| {
                if ui.button("Mặc định (Deepwoken Parchment)").clicked() {
                    app.theme_cfg = ThemeConfig::default();
                    app.bg_player.clear();
                    dirty = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("Tự lưu tại %AppData%\\DeepwokenEtherBalancer\\theme.json")
                            .size(9.5)
                            .color(tp.text_dim),
                    );
                });
            });
        });

    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }

    if copy_ffmpeg_cmd {
        ctx.copy_text("winget install Gyan.FFmpeg.Essentials".to_string());
        app.show_toast("Đã copy: winget install Gyan.FFmpeg.Essentials");
    }
    if clear_media {
        app.bg_player.clear();
        app.theme_cfg.bg_media_path = None;
        dirty = true;
    }
    if pick_media {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Chọn Ảnh, GIF động hoặc Video làm nền")
            .add_filter(
                "Ảnh / GIF / Video",
                &[
                    "png", "jpg", "jpeg", "webp", "bmp", "gif", "mp4", "webm", "mov", "mkv", "avi",
                ],
            )
            .pick_file()
        {
            let pstr = path.to_string_lossy().to_string();
            app.theme_cfg.media_paused = false;
            match app.bg_player.load(
                ctx,
                &path,
                app.theme_cfg.bg_fit,
                app.theme_cfg.video_fps,
                false,
            ) {
                Ok(()) => {
                    app.theme_cfg.bg_media_path = Some(pstr);
                    dirty = true;
                }
                Err(e) => {
                    if bg_media::classify_media(&path) == Some(bg_media::MediaKind::Video) {
                        app.theme_cfg.bg_media_path = Some(pstr);
                        dirty = true;
                    }
                    app.show_toast(e);
                }
            }
        }
    }
    if dirty {
        app.bg_player.sync_video_settings(
            app.theme_cfg.media_paused,
            app.theme_cfg.bg_fit,
            app.theme_cfg.video_fps,
        );
        let _ = theme::save_theme(&app.theme_cfg);
    }
    if !open {
        app.show_theme_modal = false;
    }
}

fn draw_mod_tier_grid(
    ui: &mut egui::Ui,
    heading: &str,
    tier: u8,
    per_cap: u32,
    temp_mods: &mut BTreeMap<String, u32>,
) {
    let tp = pal();
    ui.label(rt_bold(heading, 11.5, tp.text_main));
    ui.add_space(4.0);
    let mods: Vec<_> = MODIFIERS.iter().filter(|m| m.tier == tier).collect();
    egui::Grid::new(("mod_grid", tier))
        .num_columns(2)
        .spacing([10.0, 6.0])
        .min_col_width(280.0)
        .show(ui, |ui| {
            for (i, md) in mods.iter().enumerate() {
                let cur = temp_mods.get(md.name).copied().unwrap_or(0);
                let note = model::regular_mod_note(md.name).unwrap_or("");
                let resp = Frame::none()
                    .fill(if cur > 0 { tp.bg_warn } else { tp.bg_input })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if cur > 0 {
                            tp.accent_warn
                        } else {
                            tp.border_inner
                        },
                    ))
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::symmetric(9.0, 6.0))
                    .show(ui, |ui| {
                        ui.set_width(272.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(rt_bold(md.name, 11.5, tp.text_main));
                                ui.label(RichText::new(md.eff).size(10.0).color(tp.text_muted));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let total: u32 = temp_mods.values().sum();
                                if ui.small_button("+").clicked() && cur < per_cap && total < 18 {
                                    temp_mods.insert(md.name.to_string(), cur + 1);
                                }
                                ui.label(rt_bold(
                                    format!("{}", cur),
                                    12.0,
                                    if cur > 0 {
                                        tp.accent_warn
                                    } else {
                                        tp.text_dim
                                    },
                                ));
                                if ui.small_button("-").clicked() && cur > 0 {
                                    if cur == 1 {
                                        temp_mods.remove(md.name);
                                    } else {
                                        temp_mods.insert(md.name.to_string(), cur - 1);
                                    }
                                }
                            });
                        });
                    })
                    .response;
                if !note.is_empty() {
                    resp.on_hover_text(format!(
                        "{} (Tier {} • +{} E / +{} Neuro)\n{}",
                        md.name,
                        md.tier,
                        if md.tier == 2 { 20 } else { 10 },
                        if md.tier == 2 { 16 } else { 8 },
                        note
                    ));
                }
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
}
