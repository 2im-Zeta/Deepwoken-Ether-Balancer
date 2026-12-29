use crate::shrine::{
    self,
    comparator::{compare_talents, format_checklist, parse_talent_lines, ShrineComparison, TalentEntry},
    ocr, normalize_talent_key, GEMINI_MODEL_OPTIONS,
};
use crate::theme::{show_double_border_card, wiki_divider};
use crate::ui::flat_btn;
use crate::*;

const PURPLE_SHRINE: Color32 = Color32::from_rgb(139, 92, 246);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShrineFilter {
    #[default]
    All,
    ToObtain,
    Obtained,
}

#[derive(Default)]
pub struct ShrineUiState {
    pub pending_images: Vec<(Vec<u8>, String)>,
    pub ocr_loading: bool,
    pub ocr_rx: Option<Receiver<Result<Vec<String>, String>>>,
    pub ocr_error: Option<String>,
    pub manual_text: String,
    pub show_ai_settings: bool,
    pub filter: ShrineFilter,
    pub search_query: String,
}

impl ShrineUiState {
    pub fn paste_clipboard_image(&mut self) -> Result<String, String> {
        let (bytes, label) = ocr::read_clipboard_image_png()?;
        self.pending_images.push((bytes, label.clone()));
        self.ocr_error = None;
        Ok(label)
    }

    pub fn pick_images(&mut self) -> Result<usize, String> {
        let Some(paths) = rfd::FileDialog::new()
            .set_title("Chọn một hoặc nhiều ảnh danh sách Talent")
            .add_filter("Ảnh", &["png", "jpg", "jpeg", "webp", "bmp"])
            .pick_files()
        else {
            return Ok(0);
        };
        let mut added = 0usize;
        for p in paths {
            let (bytes, label) = ocr::load_image_file_png(&p)?;
            self.pending_images.push((bytes, label));
            added += 1;
        }
        if added > 0 {
            self.ocr_error = None;
        }
        Ok(added)
    }
}

pub fn draw(app: &mut BalancerApp, ui: &mut egui::Ui) {
    let tp = pal();
    let max_w = (ui.available_width() - 12.0).clamp(280.0, 1220.0);

    let db = shrine::talents_db();
    let cmp = compare_talents(
        &app.state.imported_talents,
        &app.state.scanned_talents,
        &app.state.manual_acquired_talents,
        db,
        app.state.has_pre_shrine,
        &app.state.pre_shrine_stats,
        &app.state.post_shrine_stats,
        app.state.current_power.clamp(0, 20),
        app.state.shrine_power.clamp(1, 20),
        app.shrine_cfg.filter_non_power,
        app.shrine_cfg.fuzzy_threshold,
    );

    let mut checklist_changed = false;
    let mut cfg_changed = false;
    let mut trigger_ocr = false;
    let mut pick_imgs = false;
    let mut paste_img = false;
    let mut add_manual_text = false;
    let mut toast_msg: Option<String> = None;

    ScrollArea::vertical()
        .id_salt("shrine_scroll")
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

                    // 1) STATUS BANNER & TIMELINE POWER 0 -> 20
                    section_heading(ui, "SHRINE OF ORDER STATUS & POWER TIMELINE", &tp);
                    draw_status_and_timeline_card(
                        app,
                        ui,
                        &cmp,
                        &mut checklist_changed,
                    );

                    // 2) OCR & MANUAL FALLBACK INPUT
                    section_heading(ui, "QUÉT ẢNH TALENT (GEMINI VISION / NHẬP TAY)", &tp);
                    draw_ocr_and_input_card(
                        app,
                        ui,
                        &mut trigger_ocr,
                        &mut pick_imgs,
                        &mut paste_img,
                        &mut add_manual_text,
                        &mut cfg_changed,
                        &mut checklist_changed,
                        &mut toast_msg,
                    );

                    // 3) QUICK TOOLBAR & FILTERS
                    section_heading(ui, "CHECKLIST TALENT", &tp);
                    draw_toolbar_card(
                        app,
                        ui,
                        &cmp,
                        &mut checklist_changed,
                        &mut toast_msg,
                    );

                    // 4) 4 CATEGORIZED TALENT CARDS
                    let two_col = max_w >= 760.0;
                    let gap = 12.0;
                    let col_w = if two_col { (max_w - gap) * 0.5 } else { max_w };

                    let show_missing = !matches!(app.shrine_ui.filter, ShrineFilter::Obtained);
                    let show_obtained = !matches!(app.shrine_ui.filter, ShrineFilter::ToObtain);
                    let q = app.shrine_ui.search_query.trim().to_ascii_lowercase();
                    let matches_q = |e: &TalentEntry| -> bool {
                        if q.is_empty() {
                            return true;
                        }
                        e.name.to_ascii_lowercase().contains(&q)
                            || e.category.to_ascii_lowercase().contains(&q)
                            || e.rarity.to_ascii_lowercase().contains(&q)
                            || e.req_summary.to_ascii_lowercase().contains(&q)
                    };
                    let pre_filtered: Vec<TalentEntry> =
                        cmp.pre_shrine_missing.iter().filter(|e| matches_q(e)).cloned().collect();
                    let post_filtered: Vec<TalentEntry> =
                        cmp.post_shrine_obtainable.iter().filter(|e| matches_q(e)).cloned().collect();
                    let matched_filtered: Vec<TalentEntry> =
                        cmp.matched.iter().filter(|e| matches_q(e)).cloned().collect();
                    let extra_filtered: Vec<TalentEntry> =
                        cmp.extra_off_build.iter().filter(|e| matches_q(e)).cloned().collect();

                    if two_col {
                        if show_missing && show_obtained {
                            // Intuitive 2-column split: LEFT = Cần lấy (TODO), RIGHT = Đã có & Lấy dư (DONE / EXTRA)
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    ui.spacing_mut().item_spacing.y = 12.0;
                                    draw_missing_card(
                                        "Phải lấy TRƯỚC Shrine",
                                        "Pre-Shrine Missing",
                                        tp.accent_neg,
                                        tp.bg_neg,
                                        &pre_filtered,
                                        cmp.pre_shrine_missing.len(),
                                        &mut app.state.manual_acquired_talents,
                                        &mut checklist_changed,
                                        ui,
                                        "pre_shrine",
                                    );
                                    draw_missing_card(
                                        "Có thể lấy SAU Shrine",
                                        "Post-Shrine Obtainable",
                                        tp.accent_warn,
                                        tp.bg_warn,
                                        &post_filtered,
                                        cmp.post_shrine_obtainable.len(),
                                        &mut app.state.manual_acquired_talents,
                                        &mut checklist_changed,
                                        ui,
                                        "post_shrine",
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    ui.spacing_mut().item_spacing.y = 12.0;
                                    draw_matched_card(
                                        &matched_filtered,
                                        cmp.matched.len(),
                                        &mut app.state.manual_acquired_talents,
                                        &mut checklist_changed,
                                        ui,
                                    );
                                    draw_extra_card(&extra_filtered, cmp.extra_off_build.len(), ui);
                                });
                            });
                        } else if show_missing {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    draw_missing_card(
                                        "Phải lấy TRƯỚC Shrine",
                                        "Pre-Shrine Missing",
                                        tp.accent_neg,
                                        tp.bg_neg,
                                        &pre_filtered,
                                        cmp.pre_shrine_missing.len(),
                                        &mut app.state.manual_acquired_talents,
                                        &mut checklist_changed,
                                        ui,
                                        "pre_shrine",
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    draw_missing_card(
                                        "Có thể lấy SAU Shrine",
                                        "Post-Shrine Obtainable",
                                        tp.accent_warn,
                                        tp.bg_warn,
                                        &post_filtered,
                                        cmp.post_shrine_obtainable.len(),
                                        &mut app.state.manual_acquired_talents,
                                        &mut checklist_changed,
                                        ui,
                                        "post_shrine",
                                    );
                                });
                            });
                        } else {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    draw_matched_card(
                                        &matched_filtered,
                                        cmp.matched.len(),
                                        &mut app.state.manual_acquired_talents,
                                        &mut checklist_changed,
                                        ui,
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    draw_extra_card(&extra_filtered, cmp.extra_off_build.len(), ui);
                                });
                            });
                        }
                    } else {
                        if show_missing {
                            draw_missing_card(
                                "Phải lấy TRƯỚC Shrine",
                                "Pre-Shrine Missing",
                                tp.accent_neg,
                                tp.bg_neg,
                                &pre_filtered,
                                cmp.pre_shrine_missing.len(),
                                &mut app.state.manual_acquired_talents,
                                &mut checklist_changed,
                                ui,
                                "pre_shrine",
                            );
                            draw_missing_card(
                                "Có thể lấy SAU Shrine",
                                "Post-Shrine Obtainable",
                                tp.accent_warn,
                                tp.bg_warn,
                                &post_filtered,
                                cmp.post_shrine_obtainable.len(),
                                &mut app.state.manual_acquired_talents,
                                &mut checklist_changed,
                                ui,
                                "post_shrine",
                            );
                        }
                        if show_obtained {
                            draw_matched_card(
                                &matched_filtered,
                                cmp.matched.len(),
                                &mut app.state.manual_acquired_talents,
                                &mut checklist_changed,
                                ui,
                            );
                            draw_extra_card(&extra_filtered, cmp.extra_off_build.len(), ui);
                        }
                    }

                    ui.add_space(24.0);
                });
            });
        });

    if pick_imgs {
        match app.shrine_ui.pick_images() {
            Ok(n) if n > 0 => toast_msg = Some(format!("Đã thêm {} ảnh vào hàng chờ quét OCR.", n)),
            Ok(_) => {}
            Err(e) => app.shrine_ui.ocr_error = Some(e),
        }
    }
    if paste_img {
        match app.shrine_ui.paste_clipboard_image() {
            Ok(lbl) => toast_msg = Some(format!("Đã dán ảnh từ Clipboard ({})", lbl)),
            Err(e) => app.shrine_ui.ocr_error = Some(e),
        }
    }
    if add_manual_text {
        let lines = parse_talent_lines(&app.shrine_ui.manual_text);
        let added = lines.len();
        if added > 0 {
            for l in lines {
                if !app.state.scanned_talents.iter().any(|x| x.eq_ignore_ascii_case(&l)) {
                    app.state.scanned_talents.push(l);
                }
            }
            app.shrine_ui.manual_text.clear();
            checklist_changed = true;
            toast_msg = Some(format!("Đã thêm {} dòng talent để đối chiếu!", added));
        } else {
            toast_msg = Some("Chưa nhập tên talent nào trong ô text.".to_string());
        }
    }
    if trigger_ocr {
        let imgs: Vec<Vec<u8>> = app.shrine_ui.pending_images.iter().map(|(b, _)| b.clone()).collect();
        if imgs.is_empty() {
            app.shrine_ui.ocr_error = Some("Chưa có ảnh — bấm \"Chọn ảnh...\" hoặc dán Ctrl+V trước.".to_string());
        } else if app.shrine_cfg.gemini_api_key.trim().is_empty() {
            app.shrine_ui.show_ai_settings = true;
            app.shrine_ui.ocr_error = Some("Hãy nhập Gemini API Key bên dưới để quét ảnh.".to_string());
        } else {
            app.shrine_ui.ocr_error = None;
            app.shrine_ui.ocr_loading = true;
            app.shrine_ui.ocr_rx = Some(ocr::spawn_gemini_ocr_thread(
                app.shrine_cfg.gemini_api_key.clone(),
                app.shrine_cfg.effective_model().to_string(),
                imgs,
            ));
        }
    }
    if cfg_changed {
        let _ = shrine::save_config(&app.shrine_cfg);
    }
    if checklist_changed {
        app.persist_shrine_progress();
    }
    if let Some(msg) = toast_msg {
        app.show_toast(msg);
    }
}

fn draw_status_and_timeline_card(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    cmp: &ShrineComparison,
    checklist_changed: &mut bool,
) {
    let tp = pal();
    let (ban_fg, ban_bg) = if cmp.target_count == 0 {
        (tp.text_muted, tp.bg_input)
    } else if cmp.ready_for_shrine {
        (tp.accent_pos, tp.bg_pos)
    } else {
        (tp.accent_neg, tp.bg_neg)
    };

    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(220.0));
        ui.spacing_mut().item_spacing.y = 8.0;

        // Status banner + progress count
        Frame::none()
            .fill(ban_bg)
            .stroke(Stroke::new(1.2_f32, ban_fg.linear_multiply(0.75)))
            .rounding(Rounding::same(tp.rounding))
            .inner_margin(Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter().rect_filled(dr.shrink(1.0), Rounding::same(1.0), ban_fg);
                    ui.label(rt_bold(&cmp.status_banner, 13.0, ban_fg));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(rt_bold(
                            format!(
                                "{}/{} ({:.0}%)",
                                cmp.obtained_count, cmp.target_count, cmp.progress_pct
                            ),
                            13.0,
                            ban_fg,
                        ));
                    });
                });
            });

        // Power warning banner when current_power >= shrine_power with missing Pre-Shrine talents
        if let Some(ref warn) = cmp.power_warning {
            Frame::none()
                .fill(tp.bg_neg)
                .stroke(Stroke::new(1.2_f32, tp.accent_neg))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(rt_bold(warn, 11.0, tp.accent_neg)).wrap());
                });
        }

        // Progress Bar
        let pw = ui.available_width();
        let (prect, _) = ui.allocate_exact_size(Vec2::new(pw, 10.0), Sense::hover());
        let pp = ui.painter();
        pp.rect_filled(prect, Rounding::same(tp.rounding), tp.bg_input);
        pp.rect_stroke(prect, Rounding::same(tp.rounding), Stroke::new(1.0_f32, tp.border_outer));
        let frac = (cmp.progress_pct / 100.0).clamp(0.0, 1.0);
        if frac > 0.0 {
            pp.rect_filled(
                Rect::from_min_size(
                    Pos2::new(prect.left() + 1.0, prect.top() + 1.0),
                    Vec2::new((prect.width() - 2.0) * frac, prect.height() - 2.0),
                ),
                Rounding::ZERO,
                if cmp.ready_for_shrine { tp.accent_pos } else { tp.accent_warn },
            );
        }

        wiki_divider(ui, &tp);

        // Timeline Power 0 -> 20 controls
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
            if ui
                .add(flat_btn(
                    rt_bold("<", 12.0, tp.text_main),
                    tp.bg_input,
                    tp.border_outer,
                    tp.rounding,
                ))
                .clicked()
            {
                app.state.current_power = (app.state.current_power - 1).clamp(0, 20);
                *checklist_changed = true;
            }
            ui.label(rt_bold(
                format!("Power {}", app.state.current_power.clamp(0, 20)),
                12.5,
                tp.text_main,
            ));
            if ui
                .add(flat_btn(
                    rt_bold(">", 12.0, tp.text_main),
                    tp.bg_input,
                    tp.border_outer,
                    tp.rounding,
                ))
                .clicked()
            {
                app.state.current_power = (app.state.current_power + 1).clamp(0, 20);
                *checklist_changed = true;
            }
            ui.add_space(10.0);
            let (dm, _) = ui.allocate_exact_size(Vec2::splat(11.0), Sense::hover());
            paint_icon(ui.painter(), dm, IconKind::Diamond, PURPLE_SHRINE);
            ui.label(RichText::new("Mốc Shrine:").size(10.5).color(tp.text_muted));
            let prev_sp = app.state.shrine_power;
            ui.add_sized(
                [52.0, 22.0],
                DragValue::new(&mut app.state.shrine_power).range(1..=20),
            );
            if app.state.shrine_power != prev_sp {
                *checklist_changed = true;
            }
            let type_txt = if app.state.has_pre_shrine {
                "Build có Pre-Shrine (bấm số để nhảy Power)"
            } else {
                "Build thường / chưa phát hiện preShrine (bấm số để nhảy Power)"
            };
            ui.label(RichText::new(format!("•  {}", type_txt)).size(10.0).color(tp.text_dim));
        });

        // Interactive horizontal Power 0..=20 track
        let track_w = ui.available_width().max(240.0);
        let track_h = 44.0;
        let (trect, _) = ui.allocate_exact_size(Vec2::new(track_w, track_h), Sense::hover());
        let p = ui.painter();
        let pad = 16.0;
        let x0 = trect.left() + pad;
        let x1 = trect.right() - pad;
        let cy = trect.top() + 14.0;
        let cur_p = app.state.current_power.clamp(0, 20);
        let shrine_p = app.state.shrine_power.clamp(1, 20);

        p.line_segment([Pos2::new(x0, cy), Pos2::new(x1, cy)], Stroke::new(2.0_f32, tp.divider));
        let cur_x = x0 + (x1 - x0) * (cur_p as f32 / 20.0);
        p.line_segment([Pos2::new(x0, cy), Pos2::new(cur_x, cy)], Stroke::new(3.0_f32, tp.accent_pos));

        let step_w = (x1 - x0) / 20.0;
        for lv in 0..=20 {
            let lx = x0 + (x1 - x0) * (lv as f32 / 20.0);
            let hit = Rect::from_center_size(
                Pos2::new(lx, trect.center().y),
                Vec2::new(step_w.max(14.0), track_h),
            );
            let resp = ui
                .interact(hit, ui.id().with(("shrine_pwr_tick", lv)), Sense::click())
                .on_hover_text(format!("Nhảy tới Power {}", lv));
            if resp.clicked() {
                app.state.current_power = lv;
                *checklist_changed = true;
            }

            let is_cur = lv == cur_p;
            let is_shrine = lv == shrine_p;

            if is_shrine {
                let d_rect = Rect::from_center_size(Pos2::new(lx, cy), Vec2::splat(13.0));
                paint_icon(p, d_rect, IconKind::Diamond, PURPLE_SHRINE);
            } else {
                p.circle_filled(
                    Pos2::new(lx, cy),
                    if resp.hovered() { 3.5 } else { 2.2 },
                    if lv <= cur_p { tp.accent_pos } else { tp.border_inner },
                );
            }
            if is_cur {
                p.circle_filled(Pos2::new(lx, cy), 6.0, tp.accent_pos);
                p.circle_stroke(Pos2::new(lx, cy), 6.0, Stroke::new(1.5_f32, tp.border_outer));
            }

            let lbl_col = if is_cur {
                tp.accent_pos
            } else if is_shrine {
                PURPLE_SHRINE
            } else if resp.hovered() {
                tp.text_main
            } else {
                tp.text_dim
            };
            let g = p.layout_no_wrap(
                format!("{}", lv),
                if is_cur || is_shrine { bold_font(10.0) } else { FontId::proportional(9.5) },
                lbl_col,
            );
            p.galley(Pos2::new(lx - g.size().x * 0.5, cy + 12.0), g, lbl_col);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_ocr_and_input_card(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    trigger_ocr: &mut bool,
    pick_imgs: &mut bool,
    paste_img: &mut bool,
    add_manual_text: &mut bool,
    cfg_changed: &mut bool,
    checklist_changed: &mut bool,
    toast_msg: &mut Option<String>,
) {
    let tp = pal();
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(220.0));
        ui.spacing_mut().item_spacing.y = 8.0;

        let wide = ui.available_width() >= 760.0;
        let gap = 14.0;
        let col_w = if wide { (ui.available_width() - gap) * 0.5 } else { ui.available_width() };

        let mut draw_left = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                if ui
                    .add(flat_btn(
                        rt_bold("Chọn ảnh...", 11.0, tp.text_main),
                        tp.bg_input,
                        tp.border_outer,
                        tp.rounding,
                    ))
                    .clicked()
                {
                    *pick_imgs = true;
                }
                if ui
                    .add(flat_btn(
                        rt_bold("Dán ảnh (Ctrl+V)", 11.0, tp.accent_pos),
                        tp.bg_pos,
                        tp.accent_pos.linear_multiply(0.65),
                        tp.rounding,
                    ))
                    .clicked()
                {
                    *paste_img = true;
                }
                let scan_btn = flat_btn(
                    rt_bold(
                        if app.shrine_ui.ocr_loading {
                            "Đang quét..."
                        } else {
                            "Quét Gemini AI"
                        },
                        11.0,
                        tp.header_text,
                    ),
                    tp.header_bg,
                    tp.border_outer,
                    tp.rounding,
                );
                if ui
                    .add_enabled(!app.shrine_ui.ocr_loading && !app.shrine_ui.pending_images.is_empty(), scan_btn)
                    .clicked()
                {
                    *trigger_ocr = true;
                }
                let ai_lbl = if app.shrine_ui.show_ai_settings { "Cài đặt AI (-)" } else { "Cài đặt AI (+)" };
                if ui.small_button(ai_lbl).clicked() {
                    app.shrine_ui.show_ai_settings = !app.shrine_ui.show_ai_settings;
                }
            });

            if app.shrine_ui.ocr_loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Đang gọi Gemini Vision đọc tên Talent...").size(10.5).color(tp.text_muted));
                });
            }

            if !app.shrine_ui.pending_images.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                    ui.label(RichText::new(format!("Hàng chờ ({} ảnh):", app.shrine_ui.pending_images.len())).size(10.0).color(tp.text_muted));
                    let mut remove_idx = None;
                    for (i, (_, lbl)) in app.shrine_ui.pending_images.iter().enumerate() {
                        if ui.small_button(format!("{} ×", lbl)).clicked() {
                            remove_idx = Some(i);
                        }
                    }
                    if let Some(ri) = remove_idx {
                        app.shrine_ui.pending_images.remove(ri);
                    }
                });
            } else {
                ui.label(
                    RichText::new("Mẹo: Chụp màn hình Talent (Win+Shift+S) rồi bấm Ctrl+V ở tab này để dán ảnh nhanh.")
                        .size(10.0)
                        .color(tp.text_dim),
                );
            }

            if let Some(ref err) = app.shrine_ui.ocr_error {
                Frame::none()
                    .fill(tp.bg_neg)
                    .stroke(Stroke::new(1.0_f32, tp.accent_neg))
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::symmetric(8.0, 5.0))
                    .show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(err).size(10.5).color(tp.accent_neg)).wrap());
                    });
            }

            if app.shrine_ui.show_ai_settings {
                wiki_divider(ui, &tp);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Gemini Key:").size(10.5).color(tp.text_muted));
                    let resp = ui.add_sized(
                        [(ui.available_width() - 4.0).max(120.0), 22.0],
                        TextEdit::singleline(&mut app.shrine_cfg.gemini_api_key)
                            .password(true)
                            .hint_text("AIza... (lưu cục bộ tại %AppData%\\ZetaDeepwokenTool\\)"),
                    );
                    if resp.changed() {
                        *cfg_changed = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Model:").size(10.5).color(tp.text_muted));
                    ComboBox::from_id_salt("shrine_gemini_model")
                        .width(150.0)
                        .selected_text(app.shrine_cfg.effective_model())
                        .show_ui(ui, |ui| {
                            for mname in GEMINI_MODEL_OPTIONS {
                                if ui
                                    .selectable_value(&mut app.shrine_cfg.gemini_model, (*mname).to_string(), *mname)
                                    .changed()
                                {
                                    *cfg_changed = true;
                                }
                            }
                        });
                    if ui
                        .checkbox(
                            &mut app.shrine_cfg.filter_non_power,
                            RichText::new("Lọc Origin/Aspect/Echo/Quest").size(10.0).color(tp.text_main),
                        )
                        .changed()
                    {
                        *cfg_changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Ngưỡng fuzzy:").size(10.5).color(tp.text_muted));
                    if ui
                        .add(
                            Slider::new(&mut app.shrine_cfg.fuzzy_threshold, 0.60..=0.95)
                                .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                        )
                        .changed()
                    {
                        *cfg_changed = true;
                    }
                });
            }
        };

        let mut draw_right = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.horizontal(|ui| {
                ui.label(rt_bold("Nhập / Dán text danh sách Talent (mỗi dòng 1 tên)", 10.5, tp.text_main));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("Đã quét: {}", app.state.scanned_talents.len()))
                            .size(10.0)
                            .color(tp.text_dim),
                    );
                });
            });
            ui.add_sized(
                [ui.available_width(), 58.0],
                TextEdit::multiline(&mut app.shrine_ui.manual_text)
                    .desired_rows(3)
                    .hint_text("Ví dụ:\nGhost\nExoskeleton\nReinforcd Armr (tự fuzzy match)..."),
            );
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                if ui
                    .add(flat_btn(
                        rt_bold("Thêm từ text", 10.5, tp.header_text),
                        tp.header_bg,
                        tp.border_outer,
                        tp.rounding,
                    ))
                    .clicked()
                {
                    *add_manual_text = true;
                }
                if !app.state.scanned_talents.is_empty()
                    && ui
                        .add(flat_btn(
                            RichText::new("Xóa hết talent đã quét").size(10.5).color(tp.accent_neg),
                            tp.bg_neg,
                            tp.accent_neg.linear_multiply(0.55),
                            tp.rounding,
                        ))
                        .clicked()
                {
                    app.state.scanned_talents.clear();
                    *checklist_changed = true;
                    *toast_msg = Some("Đã xóa toàn bộ talent từ ảnh/text quét.".to_string());
                }
            });
        };

        if wide {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    draw_left(app, ui);
                });
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    draw_right(app, ui);
                });
            });
        } else {
            draw_left(app, ui);
            wiki_divider(ui, &tp);
            draw_right(app, ui);
        }
    });
}

fn draw_toolbar_card(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    cmp: &ShrineComparison,
    checklist_changed: &mut bool,
    toast_msg: &mut Option<String>,
) {
    let tp = pal();
    let missing_total = cmp.pre_shrine_missing.len() + cmp.post_shrine_obtainable.len();
    show_double_border_card(ui, &tp, tp.bg_card, Margin::symmetric(13.0, 9.0), |ui| {
        ui.set_width(ui.available_width().max(220.0));
        let wide = ui.available_width() >= 960.0;

        let draw_filters = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            filter_pill(
                ui,
                &mut app.shrine_ui.filter,
                ShrineFilter::All,
                format!("Tất cả ({})", cmp.target_count + cmp.extra_off_build.len()),
                &tp,
            );
            filter_pill(
                ui,
                &mut app.shrine_ui.filter,
                ShrineFilter::ToObtain,
                format!("To obtain ({})", missing_total),
                &tp,
            );
            filter_pill(
                ui,
                &mut app.shrine_ui.filter,
                ShrineFilter::Obtained,
                format!("Obtained {} · build {}/{} ({:.0}%)", cmp.obtained_count, cmp.obtained_count, cmp.target_count, cmp.progress_pct),
                &tp,
            );
            ui.add_space(4.0);
            let (sr, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
            paint_icon(ui.painter(), sr, IconKind::Search, tp.text_dim);
            ui.add_sized(
                [168.0, 24.0],
                TextEdit::singleline(&mut app.shrine_ui.search_query)
                    .hint_text("Tìm talent, stat...")
                    .margin(Margin::symmetric(7.0, 4.0)),
            );
            if !app.shrine_ui.search_query.is_empty() && ui.small_button("×").on_hover_text("Xóa tìm kiếm").clicked() {
                app.shrine_ui.search_query.clear();
            }
        };

        let mut draw_actions = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            if ui
                .add(flat_btn(
                    rt_bold("Copy Checklist", 10.5, tp.header_text),
                    tp.header_bg,
                    tp.border_outer,
                    tp.rounding,
                ))
                .clicked()
            {
                let md = format_checklist(
                    cmp,
                    &app.state.build_name,
                    app.state.current_power.clamp(0, 20),
                    app.state.shrine_power.clamp(1, 20),
                );
                ui.ctx().copy_text(md);
                *toast_msg = Some("Đã copy Checklist ([x] / [ ]) để dán vào Discord!".to_string());
            }
            if ui
                .add_enabled(
                    !app.state.manual_acquired_talents.is_empty(),
                    flat_btn(
                        RichText::new(format!("Bỏ tick tay ({})", app.state.manual_acquired_talents.len()))
                            .size(10.5)
                            .color(tp.accent_neg),
                        tp.bg_neg,
                        tp.accent_neg.linear_multiply(0.55),
                        tp.rounding,
                    ),
                )
                .on_hover_text("Xóa toàn bộ đánh dấu tay, quay về đúng ảnh quét gốc")
                .clicked()
            {
                app.state.manual_acquired_talents.clear();
                *checklist_changed = true;
                *toast_msg = Some("Đã bỏ toàn bộ đánh dấu tay (reset theo ảnh quét gốc).".to_string());
            }
            if ui
                .add_enabled(
                    !cmp.pre_shrine_missing.is_empty(),
                    flat_btn(
                        rt_bold("Tick hết Pre-Shrine", 10.5, tp.accent_pos),
                        tp.bg_pos,
                        tp.accent_pos.linear_multiply(0.65),
                        tp.rounding,
                    ),
                )
                .on_hover_text("Đánh dấu đã lấy toàn bộ talent Pre-Shrine")
                .clicked()
            {
                let cnt = cmp.pre_shrine_missing.len();
                for e in &cmp.pre_shrine_missing {
                    app.state.manual_acquired_talents.insert(normalize_talent_key(&e.name));
                }
                *checklist_changed = true;
                *toast_msg = Some(format!("Đã đánh dấu {} talent Pre-Shrine!", cnt));
            }
        };

        if wide {
            ui.horizontal(|ui| {
                draw_filters(app, ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    draw_actions(app, ui);
                });
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                draw_filters(app, ui);
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                draw_actions(app, ui);
            });
        }
    });
}

fn filter_pill(
    ui: &mut egui::Ui,
    cur: &mut ShrineFilter,
    target: ShrineFilter,
    label: String,
    tp: &theme::ThemePalette,
) {
    let active = *cur == target;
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
        *cur = target;
    }
}

fn mini_tag(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32, border: Color32, r: f32) -> egui::Response {
    Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(r))
        .inner_margin(Margin::symmetric(5.0, 1.5))
        .show(ui, |ui| {
            ui.label(rt_bold(text, 8.8, fg));
        })
        .response
}

fn card_title_bar(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    accent: Color32,
    badge_bg: Color32,
    shown: usize,
    total: usize,
    tp: &theme::ThemePalette,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        let (dr, _) = ui.allocate_exact_size(Vec2::new(4.0, 16.0), Sense::hover());
        ui.painter().rect_filled(dr, Rounding::same(1.0), accent);
        ui.label(rt_bold(title, 12.5, tp.text_main));
        ui.label(RichText::new(subtitle).size(9.5).color(tp.text_dim));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let count_txt = if shown != total {
                format!("{}/{}", shown, total)
            } else {
                format!("{}", total)
            };
            Frame::none()
                .fill(badge_bg)
                .stroke(Stroke::new(1.0_f32, accent.linear_multiply(0.55)))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::symmetric(7.0, 1.5))
                .show(ui, |ui| {
                    ui.label(rt_bold(count_txt, 10.0, accent));
                });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_missing_card(
    title: &str,
    subtitle: &str,
    accent: Color32,
    badge_bg: Color32,
    entries: &[TalentEntry],
    total_count: usize,
    manual_set: &mut std::collections::BTreeSet<String>,
    checklist_changed: &mut bool,
    ui: &mut egui::Ui,
    id_salt: &str,
) {
    let tp = pal();
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 6.0;
        card_title_bar(ui, title, subtitle, accent, badge_bg, entries.len(), total_count, &tp);
        wiki_divider(ui, &tp);

        if entries.is_empty() {
            let empty_msg = if total_count == 0 {
                "Không còn talent nào thiếu ở nhóm này."
            } else {
                "Không có talent khớp từ khóa tìm kiếm."
            };
            ui.add_space(4.0);
            ui.label(
                RichText::new(empty_msg)
                    .size(11.0)
                    .color(if total_count == 0 { tp.accent_pos } else { tp.text_dim }),
            );
            ui.add_space(4.0);
        } else {
            let mut to_add = None;
            ScrollArea::vertical()
                .id_salt(("shrine_list", id_salt))
                .max_height(460.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (idx, e) in entries.iter().enumerate() {
                        if idx > 0 {
                            wiki_divider(ui, &tp);
                        }
                        let mut checked = false;
                        let row_bg = if idx % 2 == 1 {
                            tp.bg_input
                        } else {
                            Color32::TRANSPARENT
                        };
                        let resp = Frame::none()
                            .fill(row_bg)
                            .inner_margin(Margin::symmetric(8.0, 6.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let row_avail = ui.available_width();
                                    let has_rarity = !e.rarity.is_empty() && !e.rarity.eq_ignore_ascii_case("Common");
                                    let tags_reserve = if !e.req_summary.is_empty() && has_rarity {
                                        168.0
                                    } else if !e.req_summary.is_empty() {
                                        110.0
                                    } else if has_rarity {
                                        68.0
                                    } else {
                                        0.0
                                    };
                                    let name_col_w = (row_avail - 28.0 - tags_reserve).max(95.0);

                                    // Crisp compact checkbox only (aligns every talent name cleanly)
                                    if ui
                                        .checkbox(&mut checked, "")
                                        .on_hover_text("Đánh dấu đã lấy (chuyển sang nhóm Đã có)")
                                        .changed()
                                        && checked
                                    {
                                        to_add = Some(e.norm_key.clone());
                                    }

                                    // Talent name + calm single-line metadata
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(name_col_w, 30.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_width(name_col_w);
                                            ui.set_max_width(name_col_w);
                                            ui.spacing_mut().item_spacing.y = 1.5;
                                            let name_resp = ui
                                                .add(
                                                    egui::Label::new(rt_bold(&e.name, 12.0, tp.text_main))
                                                        .truncate()
                                                        .sense(Sense::click()),
                                                )
                                                .on_hover_text("Bấm để đánh dấu đã lấy");
                                            if name_resp.clicked() {
                                                to_add = Some(e.norm_key.clone());
                                            }
                                            let sub = match (e.category.is_empty(), e.reason.is_empty()) {
                                                (false, false) => format!("{}  •  {}", e.category, e.reason),
                                                (false, true) => e.category.clone(),
                                                (true, false) => e.reason.clone(),
                                                (true, true) => String::new(),
                                            };
                                            if !sub.is_empty() {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(sub).size(9.5).color(tp.text_muted),
                                                    )
                                                    .truncate(),
                                                );
                                            }
                                        },
                                    );

                                    // Right-aligned quiet tags (rarity only if Rare/Advanced + stat req)
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if !e.req_summary.is_empty() {
                                            mini_tag(
                                                ui,
                                                &e.req_summary,
                                                tp.text_muted,
                                                tp.bg_input,
                                                tp.divider,
                                                tp.rounding,
                                            );
                                        }
                                        if !e.rarity.is_empty() && !e.rarity.eq_ignore_ascii_case("Common") {
                                            let (rfg, rbg) = if e.rarity.eq_ignore_ascii_case("Advanced") {
                                                (PURPLE_SHRINE, Color32::from_rgb(236, 230, 248))
                                            } else {
                                                (tp.accent_neg, tp.bg_neg)
                                            };
                                            mini_tag(
                                                ui,
                                                &e.rarity,
                                                rfg,
                                                rbg,
                                                rfg.linear_multiply(0.45),
                                                tp.rounding,
                                            );
                                        }
                                    });
                                });
                            });

                        // Crisp 3px left status bar
                        let r = resp.response.rect;
                        ui.painter().rect_filled(
                            Rect::from_min_max(r.left_top(), Pos2::new(r.left() + 3.0, r.bottom())),
                            Rounding::ZERO,
                            accent,
                        );
                    }
                });
            if let Some(nk) = to_add {
                manual_set.insert(nk);
                *checklist_changed = true;
            }
        }
    });
}

fn draw_matched_card(
    entries: &[TalentEntry],
    total_count: usize,
    manual_set: &mut std::collections::BTreeSet<String>,
    checklist_changed: &mut bool,
    ui: &mut egui::Ui,
) {
    let tp = pal();
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 6.0;
        card_title_bar(
            ui,
            "Đã có",
            "Matched",
            tp.accent_pos,
            tp.bg_pos,
            entries.len(),
            total_count,
            &tp,
        );
        wiki_divider(ui, &tp);

        if entries.is_empty() {
            let empty_msg = if total_count == 0 {
                "Chưa có talent nào khớp (quét ảnh hoặc tick chọn bên trái)."
            } else {
                "Không có talent khớp từ khóa tìm kiếm."
            };
            ui.add_space(4.0);
            ui.label(RichText::new(empty_msg).size(11.0).color(tp.text_dim));
            ui.add_space(4.0);
        } else {
            let mut to_remove = None;
            ScrollArea::vertical()
                .id_salt("shrine_list_matched")
                .max_height(460.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (idx, e) in entries.iter().enumerate() {
                        if idx > 0 {
                            wiki_divider(ui, &tp);
                        }
                        let row_bg = if idx % 2 == 1 {
                            tp.bg_input
                        } else {
                            Color32::TRANSPARENT
                        };
                        let resp = Frame::none()
                            .fill(row_bg)
                            .inner_margin(Margin::symmetric(8.0, 5.5))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let row_avail = ui.available_width();
                                    let tags_reserve = match (e.acquired_manually, e.acquired_scanned) {
                                        (true, true) => 138.0,
                                        (true, false) => 92.0,
                                        (false, true) => 56.0,
                                        (false, false) => 0.0,
                                    };
                                    let name_col_w = (row_avail - 28.0 - tags_reserve).max(95.0);

                                    if e.acquired_manually {
                                        let mut is_on = true;
                                        if ui
                                            .checkbox(&mut is_on, "")
                                            .on_hover_text("Bỏ tick để đưa talent quay lại nhóm Pre/Post-Shrine")
                                            .changed()
                                            && !is_on
                                        {
                                            to_remove = Some(e.norm_key.clone());
                                        }
                                    } else {
                                        let (cr, _) = ui.allocate_exact_size(Vec2::new(18.0, 16.0), Sense::hover());
                                        let g = ui.painter().layout_no_wrap("✓".to_string(), bold_font(12.0), tp.accent_pos);
                                        ui.painter().galley(cr.center() - g.size() * 0.5, g, tp.accent_pos);
                                    }

                                    ui.allocate_ui_with_layout(
                                        Vec2::new(name_col_w, 28.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_width(name_col_w);
                                            ui.set_max_width(name_col_w);
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            let name_resp = ui.add(
                                                egui::Label::new(rt_bold(&e.name, 11.5, tp.text_main))
                                                    .truncate()
                                                    .sense(if e.acquired_manually { Sense::click() } else { Sense::hover() }),
                                            );
                                            if e.acquired_manually && name_resp.on_hover_text("Bấm để bỏ đánh dấu tay").clicked() {
                                                to_remove = Some(e.norm_key.clone());
                                            }
                                            if !e.category.is_empty() {
                                                ui.add(
                                                    egui::Label::new(RichText::new(&e.category).size(9.5).color(tp.text_dim))
                                                        .truncate(),
                                                );
                                            }
                                        },
                                    );

                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if e.acquired_manually {
                                            mini_tag(
                                                ui,
                                                "Đánh dấu tay",
                                                tp.accent_pos,
                                                tp.bg_pos,
                                                tp.accent_pos.linear_multiply(0.45),
                                                tp.rounding,
                                            );
                                        }
                                        if e.acquired_scanned {
                                            let tip = if let Some(ref raw) = e.raw_ocr_text {
                                                format!("Khớp từ \"{}\": {:.0}%", raw, e.match_score * 100.0)
                                            } else {
                                                "Quét từ ảnh".to_string()
                                            };
                                            mini_tag(
                                                ui,
                                                "Từ ảnh",
                                                tp.text_muted,
                                                tp.bg_input,
                                                tp.divider,
                                                tp.rounding,
                                            )
                                            .on_hover_text(tip);
                                        }
                                    });
                                });
                            });

                        let r = resp.response.rect;
                        ui.painter().rect_filled(
                            Rect::from_min_max(r.left_top(), Pos2::new(r.left() + 3.0, r.bottom())),
                            Rounding::ZERO,
                            tp.accent_pos,
                        );
                    }
                });
            if let Some(nk) = to_remove {
                manual_set.remove(&nk);
                *checklist_changed = true;
            }
        }
    });
}

fn draw_extra_card(entries: &[TalentEntry], total_count: usize, ui: &mut egui::Ui) {
    let tp = pal();
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(ui.available_width().max(200.0));
        ui.spacing_mut().item_spacing.y = 6.0;
        card_title_bar(
            ui,
            "Lấy dư / Lệch build",
            "Extra / Off-Build",
            tp.accent_warn,
            tp.bg_warn,
            entries.len(),
            total_count,
            &tp,
        );
        wiki_divider(ui, &tp);

        if entries.is_empty() {
            let empty_msg = if total_count == 0 {
                "Không phát hiện talent dư ngoài build."
            } else {
                "Không có talent khớp từ khóa tìm kiếm."
            };
            ui.add_space(4.0);
            ui.label(RichText::new(empty_msg).size(11.0).color(tp.text_dim));
            ui.add_space(4.0);
        } else {
            ScrollArea::vertical()
                .id_salt("shrine_list_extra")
                .max_height(300.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (idx, e) in entries.iter().enumerate() {
                        if idx > 0 {
                            wiki_divider(ui, &tp);
                        }
                        let row_bg = if idx % 2 == 1 {
                            tp.bg_input
                        } else {
                            Color32::TRANSPARENT
                        };
                        let resp = Frame::none()
                            .fill(row_bg)
                            .inner_margin(Margin::symmetric(8.0, 5.5))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let row_avail = ui.available_width();
                                    let has_rarity = !e.rarity.is_empty() && !e.rarity.eq_ignore_ascii_case("Common");
                                    let tags_reserve = if !e.category.is_empty() && has_rarity {
                                        140.0
                                    } else if !e.category.is_empty() || has_rarity {
                                        82.0
                                    } else {
                                        0.0
                                    };
                                    let name_col_w = (row_avail - tags_reserve - 8.0).max(95.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(name_col_w, 28.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_width(name_col_w);
                                            ui.set_max_width(name_col_w);
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            ui.add(
                                                egui::Label::new(rt_bold(&e.name, 11.5, tp.text_main)).truncate(),
                                            );
                                            ui.add(
                                                egui::Label::new(RichText::new(&e.reason).size(9.5).color(tp.text_muted))
                                                    .truncate(),
                                            );
                                        },
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if !e.category.is_empty() {
                                            mini_tag(ui, &e.category, tp.text_muted, tp.bg_input, tp.divider, tp.rounding);
                                        }
                                        if !e.rarity.is_empty() && !e.rarity.eq_ignore_ascii_case("Common") {
                                            mini_tag(
                                                ui,
                                                &e.rarity,
                                                tp.accent_warn,
                                                tp.bg_warn,
                                                tp.accent_warn.linear_multiply(0.45),
                                                tp.rounding,
                                            );
                                        }
                                    });
                                });
                            });
                        let r = resp.response.rect;
                        ui.painter().rect_filled(
                            Rect::from_min_max(r.left_top(), Pos2::new(r.left() + 3.0, r.bottom())),
                            Rounding::ZERO,
                            tp.accent_warn,
                        );
                    }
                });
        }
    });
}

fn section_heading(ui: &mut egui::Ui, label: &str, tp: &theme::ThemePalette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(rt_bold(label, 11.0, tp.canvas_text));
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(10.0), 1.0), Sense::hover());
        ui.painter().rect_filled(r, Rounding::ZERO, tp.canvas_text_muted.linear_multiply(0.35));
    });
}
