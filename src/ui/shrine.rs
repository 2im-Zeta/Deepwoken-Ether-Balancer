use crate::shrine::{
    self,
    comparator::{
        classify_extra_group, compare_talents, dedupe_scanned_talents, format_checklist,
        format_missing_only, parse_talent_lines, stat_drop_summary, ExtraGroup, ShrineComparison,
        TalentEntry,
    },
    normalize_talent_key, ocr,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RarityFilter {
    #[default]
    All,
    Common,
    Rare,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShrineSort {
    #[default]
    NameAsc,
    StatReq,
    Rarity,
}

impl ShrineSort {
    fn label(self) -> &'static str {
        match self {
            ShrineSort::NameAsc => "A→Z",
            ShrineSort::StatReq => "Yêu cầu stat",
            ShrineSort::Rarity => "Độ hiếm",
        }
    }
}

pub struct PendingImage {
    pub full_png: Vec<u8>,
    pub label: String,
    pub orig_size: [u32; 2],
    pub thumb: Option<egui::TextureHandle>,
}

#[derive(Default)]
pub struct ShrineUiState {
    pub pending_images: Vec<PendingImage>,
    pub img_loading: bool,
    pub img_rx: Option<Receiver<ocr::BatchLoadResult>>,
    pub clip_rx: Option<Receiver<Result<ocr::LoadedImage, String>>>,
    pub file_drop_hovered: bool,
    pub ocr_loading: bool,
    pub ocr_rx: Option<Receiver<Result<Vec<String>, String>>>,
    pub ocr_error: Option<String>,
    pub manual_text: String,
    pub show_ai_settings: bool,
    pub zoom_image_idx: Option<usize>,
    zoom_tex_cache: Option<(usize, usize, egui::TextureHandle)>,
    next_thumb_id: u64,
    pub filter: ShrineFilter,
    pub rarity_filter: RarityFilter,
    pub sort_mode: ShrineSort,
    pub search_query: String,
    pub show_scanned_manager: bool,
    pub quick_add_talent: String,
    pub collapsed_extra_groups: std::collections::BTreeSet<u8>,
}

fn is_supported_image_path(path: &std::path::Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp"
    )
}

impl ShrineUiState {
    pub fn start_clipboard_paste(&mut self) {
        if self.img_loading {
            return;
        }
        self.img_loading = true;
        self.ocr_error = None;
        self.clip_rx = Some(ocr::spawn_clipboard_load_thread());
    }

    pub fn start_files_load(&mut self, paths: Vec<std::path::PathBuf>) {
        if self.img_loading {
            return;
        }
        let img_paths: Vec<std::path::PathBuf> = paths
            .into_iter()
            .filter(|p| is_supported_image_path(p))
            .collect();
        if img_paths.is_empty() {
            return;
        }
        self.img_loading = true;
        self.ocr_error = None;
        self.img_rx = Some(ocr::spawn_files_load_thread(img_paths));
    }

    pub fn push_loaded_image(&mut self, ctx: &egui::Context, img: ocr::LoadedImage) {
        let [tw, th] = img.thumb_size;
        let thumb = if tw > 0
            && th > 0
            && img.thumb_rgba.len() == tw.saturating_mul(th).saturating_mul(4)
        {
            let ci = egui::ColorImage::from_rgba_unmultiplied([tw, th], &img.thumb_rgba);
            let tid = self.next_thumb_id;
            self.next_thumb_id = self.next_thumb_id.wrapping_add(1);
            let tex_name = format!(
                "shrine_thumb_{}_{}_{}",
                tid, img.orig_size[0], img.orig_size[1]
            );
            Some(ctx.load_texture(tex_name, ci, egui::TextureOptions::LINEAR))
        } else {
            None
        };
        self.pending_images.push(PendingImage {
            full_png: img.full_png,
            label: img.label,
            orig_size: img.orig_size,
            thumb,
        });
    }

    pub fn pick_images(&mut self) -> Result<usize, String> {
        let Some(paths) = rfd::FileDialog::new()
            .set_title("Chọn một hoặc nhiều ảnh danh sách Talent")
            .add_filter("Ảnh", &["png", "jpg", "jpeg", "webp", "bmp"])
            .pick_files()
        else {
            return Ok(0);
        };
        let count = paths
            .iter()
            .filter(|p| is_supported_image_path(p))
            .count();
        if count > 0 {
            self.start_files_load(paths);
        }
        Ok(count)
    }

    fn remove_pending_image(&mut self, idx: usize) {
        if idx < self.pending_images.len() {
            self.pending_images.remove(idx);
            self.zoom_tex_cache = None;
            match self.zoom_image_idx {
                Some(z) if z == idx => self.zoom_image_idx = None,
                Some(z) if z > idx => self.zoom_image_idx = Some(z - 1),
                _ => {}
            }
        }
    }

    fn clear_pending_images(&mut self) {
        self.pending_images.clear();
        self.zoom_image_idx = None;
        self.zoom_tex_cache = None;
    }
}

pub fn draw(app: &mut BalancerApp, ui: &mut egui::Ui) {
    let tp = pal();
    let total_w = (ui.available_width() - 6.0).max(280.0);
    let total_h = ui.available_height().max(260.0);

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

    let show_missing = !matches!(app.shrine_ui.filter, ShrineFilter::Obtained);
    let show_obtained = !matches!(app.shrine_ui.filter, ShrineFilter::ToObtain);
    let q = app.shrine_ui.search_query.trim().to_ascii_lowercase();
    let rf = app.shrine_ui.rarity_filter;
    let sort_mode = app.shrine_ui.sort_mode;
    let matches_filter = |e: &TalentEntry| -> bool {
        if !matches_rarity_filter(e, rf) {
            return false;
        }
        if q.is_empty() {
            return true;
        }
        e.name.to_ascii_lowercase().contains(&q)
            || e.category.to_ascii_lowercase().contains(&q)
            || e.rarity.to_ascii_lowercase().contains(&q)
            || e.req_summary.to_ascii_lowercase().contains(&q)
    };
    let mut pre_filtered: Vec<TalentEntry> =
        cmp.pre_shrine_missing.iter().filter(|e| matches_filter(e)).cloned().collect();
    let mut post_filtered: Vec<TalentEntry> =
        cmp.post_shrine_obtainable.iter().filter(|e| matches_filter(e)).cloned().collect();
    let mut matched_filtered: Vec<TalentEntry> =
        cmp.matched.iter().filter(|e| matches_filter(e)).cloned().collect();
    let mut extra_filtered: Vec<TalentEntry> = cmp
        .extra_off_build
        .iter()
        .chain(cmp.extra_non_power.iter())
        .filter(|e| matches_filter(e))
        .cloned()
        .collect();
    let extra_total_count = cmp.extra_off_build.len() + cmp.extra_non_power.len();
    sort_entries(&mut pre_filtered, sort_mode);
    sort_entries(&mut post_filtered, sort_mode);
    sort_entries(&mut matched_filtered, sort_mode);
    sort_entries(&mut extra_filtered, sort_mode);

    let gap = 12.0;
    let use_right_rail = total_w >= 1040.0;

    if use_right_rail {
        let rail_w = (total_w * 0.24).clamp(300.0, 380.0);
        let main_w = (total_w - rail_w - gap).max(640.0);
        let two_col = main_w >= 720.0;
        let col_w = if two_col { (main_w - gap) * 0.5 } else { main_w };

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            // LEFT/MAIN COLUMN (scrollable independently)
            ui.allocate_ui_with_layout(
                Vec2::new(main_w, total_h),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(main_w);
                    ui.set_max_width(main_w);
                    ScrollArea::vertical()
                        .id_salt("shrine_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let content_w = (main_w - 14.0).max(580.0);
                            let c_col_w = if two_col { (content_w - gap) * 0.5 } else { content_w };
                            ui.set_width(content_w);
                            ui.set_max_width(content_w);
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
                            section_heading(ui, "QUÉT ẢNH TALENT (OCR OFFLINE / NHẬP TAY)", &tp);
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

                            // 4) BUILD CARDS (Extra / Off-Build lives pinned on the dedicated right rail)
                            if two_col && show_missing && show_obtained {
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    ui.vertical(|ui| {
                                        ui.set_width(c_col_w);
                                        ui.set_max_width(c_col_w);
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
                                            c_col_w,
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
                                            c_col_w,
                                            ui,
                                            "post_shrine",
                                        );
                                    });
                                    ui.vertical(|ui| {
                                        ui.set_width(c_col_w);
                                        ui.set_max_width(c_col_w);
                                        draw_matched_card(
                                            &matched_filtered,
                                            cmp.matched.len(),
                                            &mut app.state.manual_acquired_talents,
                                            &mut checklist_changed,
                                            c_col_w,
                                            ui,
                                        );
                                    });
                                });
                            } else if two_col && show_missing {
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    ui.vertical(|ui| {
                                        ui.set_width(c_col_w);
                                        ui.set_max_width(c_col_w);
                                        draw_missing_card(
                                            "Phải lấy TRƯỚC Shrine",
                                            "Pre-Shrine Missing",
                                            tp.accent_neg,
                                            tp.bg_neg,
                                            &pre_filtered,
                                            cmp.pre_shrine_missing.len(),
                                            &mut app.state.manual_acquired_talents,
                                            &mut checklist_changed,
                                            c_col_w,
                                            ui,
                                            "pre_shrine",
                                        );
                                    });
                                    ui.vertical(|ui| {
                                        ui.set_width(c_col_w);
                                        ui.set_max_width(c_col_w);
                                        draw_missing_card(
                                            "Có thể lấy SAU Shrine",
                                            "Post-Shrine Obtainable",
                                            tp.accent_warn,
                                            tp.bg_warn,
                                            &post_filtered,
                                            cmp.post_shrine_obtainable.len(),
                                            &mut app.state.manual_acquired_talents,
                                            &mut checklist_changed,
                                            c_col_w,
                                            ui,
                                            "post_shrine",
                                        );
                                    });
                                });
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
                                        content_w,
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
                                        content_w,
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
                                        content_w,
                                        ui,
                                    );
                                }
                            }
                            let _ = col_w;

                            ui.add_space(24.0);
                        });
                },
            );

            // DEDICATED FULL-HEIGHT RIGHT RAIL: Lấy dư / Lệch build (always visible on wide screens)
            ui.allocate_ui_with_layout(
                Vec2::new(rail_w, total_h),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(rail_w);
                    ui.set_max_width(rail_w);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    section_heading(ui, "LẤY DƯ / LỆCH BUILD", &tp);
                    let list_max_h = (ui.available_height() - 68.0).max(200.0);
                    draw_extra_card(
                        &extra_filtered,
                        extra_total_count,
                        &mut app.shrine_ui.collapsed_extra_groups,
                        rail_w,
                        list_max_h,
                        true,
                        ui,
                    );
                },
            );
        });
    } else {
        // Fallback stacked layout for narrow viewports (< 1040px)
        let max_w = (total_w - 14.0).max(260.0);
        let two_col = max_w >= 720.0;
        let col_w = if two_col { (max_w - gap) * 0.5 } else { max_w };

        ScrollArea::vertical()
            .id_salt("shrine_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(max_w);
                    ui.set_max_width(max_w);
                    ui.spacing_mut().item_spacing.y = 12.0;

                    section_heading(ui, "SHRINE OF ORDER STATUS & POWER TIMELINE", &tp);
                    draw_status_and_timeline_card(app, ui, &cmp, &mut checklist_changed);

                    section_heading(ui, "QUÉT ẢNH TALENT (OCR OFFLINE / NHẬP TAY)", &tp);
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

                    section_heading(ui, "CHECKLIST TALENT", &tp);
                    draw_toolbar_card(app, ui, &cmp, &mut checklist_changed, &mut toast_msg);

                    if two_col && show_missing && show_obtained {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                ui.set_max_width(col_w);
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
                                    col_w,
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
                                    col_w,
                                    ui,
                                    "post_shrine",
                                );
                            });
                            ui.vertical(|ui| {
                                ui.set_width(col_w);
                                ui.set_max_width(col_w);
                                ui.spacing_mut().item_spacing.y = 12.0;
                                draw_matched_card(
                                    &matched_filtered,
                                    cmp.matched.len(),
                                    &mut app.state.manual_acquired_talents,
                                    &mut checklist_changed,
                                    col_w,
                                    ui,
                                );
                                draw_extra_card(
                                    &extra_filtered,
                                    extra_total_count,
                                    &mut app.shrine_ui.collapsed_extra_groups,
                                    col_w,
                                    460.0,
                                    false,
                                    ui,
                                );
                            });
                        });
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
                                max_w,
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
                                max_w,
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
                                max_w,
                                ui,
                            );
                            draw_extra_card(
                                &extra_filtered,
                                extra_total_count,
                                &mut app.shrine_ui.collapsed_extra_groups,
                                max_w,
                                460.0,
                                false,
                                ui,
                            );
                        }
                    }

                    ui.add_space(24.0);
                });
            });
    }

    if pick_imgs {
        match app.shrine_ui.pick_images() {
            Ok(n) if n > 0 => toast_msg = Some(format!("Đang tải {} ảnh vào hàng chờ quét OCR...", n)),
            Ok(_) => {}
            Err(e) => app.shrine_ui.ocr_error = Some(e),
        }
    }
    if paste_img {
        if app.shrine_ui.img_loading {
            toast_msg = Some("Đang xử lý ảnh trước đó, vui lòng chờ...".to_string());
        } else {
            app.shrine_ui.start_clipboard_paste();
        }
    }
    if add_manual_text {
        let lines = parse_talent_lines(&app.shrine_ui.manual_text);
        if !lines.is_empty() {
            let (merged, added) = dedupe_scanned_talents(
                &app.state.scanned_talents,
                &lines,
                db,
                &app.state.imported_talents,
                app.shrine_cfg.fuzzy_threshold,
            );
            let skipped = lines.len().saturating_sub(added);
            app.shrine_ui.manual_text.clear();
            if added > 0 || merged.len() != app.state.scanned_talents.len() {
                app.state.scanned_talents = merged;
                checklist_changed = true;
            }
            toast_msg = Some(if skipped > 0 {
                format!("Đã thêm {} talent (bỏ qua {} mục trùng).", added, skipped)
            } else {
                format!("Đã thêm {} dòng talent để đối chiếu!", added)
            });
        } else {
            toast_msg = Some("Chưa nhập tên talent nào trong ô text.".to_string());
        }
    }
    if trigger_ocr {
        let imgs: Vec<Vec<u8>> = app
            .shrine_ui
            .pending_images
            .iter()
            .map(|p| p.full_png.clone())
            .collect();
        if imgs.is_empty() {
            app.shrine_ui.ocr_error = Some(
                "Chưa có ảnh — bấm \"Chọn ảnh...\", kéo thả ảnh hoặc dán Ctrl+V trước."
                    .to_string(),
            );
        } else {
            app.shrine_ui.ocr_error = None;
            app.shrine_ui.ocr_loading = true;
            app.shrine_ui.ocr_rx = Some(ocr::spawn_local_ocr_thread(imgs));
        }
    }
    draw_zoom_preview_window(app, ui.ctx(), &tp);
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

        // Pre-Shrine Stat Drop Strip (shows why Pre-Shrine talents are urgent)
        if app.state.has_pre_shrine
            && !app.state.pre_shrine_stats.is_empty()
            && !app.state.post_shrine_stats.is_empty()
        {
            let drops =
                stat_drop_summary(&app.state.pre_shrine_stats, &app.state.post_shrine_stats);
            if !drops.is_empty() {
                wiki_divider(ui, &tp);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    ui.label(rt_bold("Stat giảm sau Shrine:", 10.5, tp.accent_neg));
                    for (short_lbl, pre_v, post_v) in &drops {
                        let drop_amt = pre_v - post_v;
                        Frame::none()
                            .fill(tp.bg_neg)
                            .stroke(Stroke::new(1.0_f32, tp.accent_neg.linear_multiply(0.55)))
                            .rounding(Rounding::same(tp.rounding))
                            .inner_margin(Margin::symmetric(6.0, 2.0))
                            .show(ui, |ui| {
                                ui.label(rt_bold(
                                    format!("{} {}→{}", short_lbl, pre_v, post_v),
                                    9.8,
                                    tp.accent_neg,
                                ));
                            })
                            .response
                            .on_hover_text(format!(
                                "{} giảm {} điểm sau Shrine of Order ({} → {}) — ưu tiên lấy talent yêu cầu stat này trước Shrine!",
                                short_lbl, drop_amt, pre_v, post_v
                            ));
                    }
                });
            }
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

        let has_imgs = !app.shrine_ui.pending_images.is_empty();
        let busy_img = app.shrine_ui.img_loading;

        let mut draw_left = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                let pick_btn = if busy_img {
                    flat_btn(
                        RichText::new("Chọn ảnh...").size(11.0).color(tp.text_dim),
                        tp.bg_input,
                        tp.divider,
                        tp.rounding,
                    )
                } else {
                    flat_btn(
                        rt_bold("Chọn ảnh...", 11.0, tp.text_main),
                        tp.bg_input,
                        tp.border_outer,
                        tp.rounding,
                    )
                };
                if ui
                    .add_enabled(!busy_img, pick_btn)
                    .on_disabled_hover_text("Đang tải ảnh trước đó, vui lòng chờ...")
                    .clicked()
                {
                    *pick_imgs = true;
                }

                let paste_btn = if busy_img {
                    flat_btn(
                        RichText::new("Đang dán...").size(11.0).color(tp.text_dim),
                        tp.bg_input,
                        tp.divider,
                        tp.rounding,
                    )
                } else {
                    flat_btn(
                        rt_bold("Dán ảnh (Ctrl+V)", 11.0, tp.accent_pos),
                        tp.bg_pos,
                        tp.accent_pos.linear_multiply(0.65),
                        tp.rounding,
                    )
                };
                if ui
                    .add_enabled(!busy_img, paste_btn)
                    .on_disabled_hover_text("Đang đọc và nén ảnh từ Clipboard/file...")
                    .clicked()
                {
                    *paste_img = true;
                }

                let can_scan = !app.shrine_ui.ocr_loading && !busy_img && has_imgs;
                let scan_lbl = if app.shrine_ui.ocr_loading {
                    "Đang quét..."
                } else {
                    "Quét ảnh (OCR)"
                };
                let scan_btn = if can_scan {
                    flat_btn(
                        rt_bold(scan_lbl, 11.0, tp.header_text),
                        tp.header_bg,
                        tp.border_outer,
                        tp.rounding,
                    )
                } else {
                    flat_btn(
                        RichText::new(scan_lbl).size(11.0).color(tp.text_dim),
                        tp.bg_input,
                        tp.divider,
                        tp.rounding,
                    )
                };
                let scan_disabled_tip = if app.shrine_ui.ocr_loading {
                    "Đang quét OCR offline trên máy, vui lòng chờ..."
                } else if busy_img {
                    "Đang tải ảnh vào hàng chờ..."
                } else {
                    "Chưa có ảnh — bấm Chọn ảnh, Dán ảnh (Ctrl+V) hoặc kéo thả ảnh vào khung bên dưới."
                };
                if ui
                    .add_enabled(can_scan, scan_btn)
                    .on_disabled_hover_text(scan_disabled_tip)
                    .on_hover_text("Quét toàn bộ ảnh trong hàng chờ bằng Windows OCR offline")
                    .clicked()
                {
                    *trigger_ocr = true;
                }

                let opt_lbl = if app.shrine_ui.show_ai_settings {
                    "Tùy chọn OCR (-)"
                } else {
                    "Tùy chọn OCR (+)"
                };
                let opt_btn = flat_btn(
                    rt_bold(opt_lbl, 10.5, tp.text_main),
                    if app.shrine_ui.show_ai_settings {
                        tp.accent_soft
                    } else {
                        tp.bg_input
                    },
                    if app.shrine_ui.show_ai_settings {
                        tp.border_outer
                    } else {
                        tp.border_inner
                    },
                    tp.rounding,
                );
                if ui
                    .add(opt_btn)
                    .on_hover_text("Tùy chọn lọc danh mục và ngưỡng fuzzy match cho OCR offline")
                    .clicked()
                {
                    app.shrine_ui.show_ai_settings = !app.shrine_ui.show_ai_settings;
                }
            });

            if app.shrine_ui.ocr_loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new("Đang quét OCR offline trên máy...")
                            .size(10.5)
                            .color(tp.text_muted),
                    );
                });
            }

            if let Some(err_txt) = app.shrine_ui.ocr_error.clone() {
                Frame::none()
                    .fill(tp.bg_neg)
                    .stroke(Stroke::new(1.0_f32, tp.accent_neg))
                    .rounding(Rounding::same(tp.rounding))
                    .inner_margin(Margin::symmetric(8.0, 5.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let msg_w = (ui.available_width() - 28.0).max(90.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(msg_w, 0.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_max_width(msg_w);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(err_txt).size(10.5).color(tp.accent_neg),
                                        )
                                        .wrap(),
                                    );
                                },
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(flat_btn(
                                        rt_bold("×", 10.5, tp.accent_neg),
                                        tp.bg_card,
                                        tp.accent_neg.linear_multiply(0.55),
                                        tp.rounding,
                                    ))
                                    .on_hover_text("Đóng thông báo lỗi")
                                    .clicked()
                                {
                                    app.shrine_ui.ocr_error = None;
                                }
                            });
                        });
                    });
            }

            if app.shrine_ui.show_ai_settings {
                wiki_divider(ui, &tp);
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "OCR chạy offline bằng Windows OCR — không cần API Key, không gửi ảnh ra ngoài.",
                        )
                        .size(10.0)
                        .color(tp.text_muted),
                    )
                    .wrap(),
                );
                if ui
                    .checkbox(
                        &mut app.shrine_cfg.filter_non_power,
                        RichText::new("Lọc Origin/Aspect/Echo/Quest")
                            .size(10.0)
                            .color(tp.text_main),
                    )
                    .changed()
                {
                    *cfg_changed = true;
                }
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

        let mut draw_right = |app: &mut BalancerApp, ui: &mut egui::Ui, toast_msg: &mut Option<String>| {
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
                    draw_right(app, ui, toast_msg);
                });
            });
        } else {
            draw_left(app, ui);
            wiki_divider(ui, &tp);
            draw_right(app, ui, toast_msg);
        }

        // Full-width Drag & Drop box and Thumbnail Preview strip
        draw_image_queue_strip(app, ui, &tp, toast_msg);

        // Collapsible manager to add/remove individual scanned talents
        wiki_divider(ui, &tp);
        let scanned_cnt = app.state.scanned_talents.len();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
            let toggle_resp = Frame::none()
                .fill(if app.shrine_ui.show_scanned_manager {
                    tp.accent_soft
                } else {
                    tp.bg_input
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    if app.shrine_ui.show_scanned_manager {
                        tp.border_outer
                    } else {
                        tp.border_inner
                    },
                ))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::symmetric(8.0, 4.5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        paint_chevron(ui, app.shrine_ui.show_scanned_manager, tp.text_main);
                        ui.label(rt_bold(
                            format!("Quản lý talent đã quét ({})", scanned_cnt),
                            10.5,
                            tp.text_main,
                        ));
                    });
                })
                .response;
            let toggle_click = ui
                .interact(
                    toggle_resp.rect,
                    ui.id().with("shrine_scanned_toggle"),
                    Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Mở để xem, thêm nhanh 1 talent hoặc xóa lẻ từng mục OCR bị đọc sai");
            if toggle_click.clicked() {
                app.shrine_ui.show_scanned_manager = !app.shrine_ui.show_scanned_manager;
            }
            if !app.shrine_ui.show_scanned_manager {
                let hint = if scanned_cnt > 0 {
                    "Bấm mở để xóa lẻ từng mục OCR sai hoặc thêm nhanh 1 talent."
                } else {
                    "Bấm mở để thêm nhanh từng talent vào danh sách đối chiếu."
                };
                ui.label(RichText::new(hint).size(9.8).color(tp.text_dim));
            }
        });

        if app.shrine_ui.show_scanned_manager {
            Frame::none()
                .fill(tp.bg_input)
                .stroke(Stroke::new(1.0_f32, tp.divider))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::symmetric(10.0, 8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 7.0;

                    let mut quick_add_submit = false;
                    let mut enter_hit = false;
                    let add_input_w = (ui.available_width() - 68.0).clamp(120.0, 320.0);

                    let input_resp = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let resp = ui.add_sized(
                                [add_input_w, 23.0],
                                TextEdit::singleline(&mut app.shrine_ui.quick_add_talent)
                                    .hint_text("Thêm 1 talent... (Enter để thêm)")
                                    .margin(Margin::symmetric(7.0, 4.0)),
                            );
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                enter_hit = true;
                                quick_add_submit = true;
                            }

                            let can_add = !app.shrine_ui.quick_add_talent.trim().is_empty();
                            let add_btn = if can_add {
                                flat_btn(
                                    rt_bold("Thêm", 10.5, tp.header_text),
                                    tp.header_bg,
                                    tp.border_outer,
                                    tp.rounding,
                                )
                            } else {
                                flat_btn(
                                    RichText::new("Thêm").size(10.5).color(tp.text_dim),
                                    tp.bg_input,
                                    tp.divider,
                                    tp.rounding,
                                )
                            };
                            if ui
                                .add_enabled(can_add, add_btn)
                                .on_disabled_hover_text("Nhập tên talent trước khi bấm Thêm.")
                                .clicked()
                            {
                                quick_add_submit = true;
                            }
                            if ui.available_width() >= 220.0 {
                                ui.label(
                                    RichText::new("Tự bỏ qua trùng (không phân biệt hoa/thường).")
                                        .size(9.5)
                                        .color(tp.text_dim),
                                );
                            }
                            resp
                        })
                        .inner;

                    if quick_add_submit {
                        let candidate = app.shrine_ui.quick_add_talent.trim().to_string();
                        if !candidate.is_empty() {
                            let incoming = [candidate.clone()];
                            let (merged, added) = dedupe_scanned_talents(
                                &app.state.scanned_talents,
                                &incoming,
                                shrine::talents_db(),
                                &app.state.imported_talents,
                                app.shrine_cfg.fuzzy_threshold,
                            );
                            if added == 0 {
                                *toast_msg = Some(format!(
                                    "\"{}\" đã có (hoặc trùng fuzzy) trong danh sách đã quét.",
                                    candidate
                                ));
                            } else {
                                let label = merged
                                    .last()
                                    .cloned()
                                    .unwrap_or_else(|| candidate.clone());
                                app.state.scanned_talents = merged;
                                app.shrine_ui.quick_add_talent.clear();
                                *checklist_changed = true;
                                *toast_msg = Some(format!(
                                    "Đã thêm \"{}\" vào danh sách đã quét.",
                                    label
                                ));
                            }
                            if enter_hit {
                                input_resp.request_focus();
                            }
                        }
                    }

                    if app.state.scanned_talents.is_empty() {
                        ui.label(
                            RichText::new("Chưa có talent nào trong danh sách đã quét.")
                                .size(10.0)
                                .color(tp.text_dim),
                        );
                    } else {
                        let mut remove_idx: Option<usize> = None;
                        ScrollArea::vertical()
                            .id_salt("shrine_scanned_chips")
                            .max_height(132.0)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                                    for (i, name) in app.state.scanned_talents.iter().enumerate() {
                                        let chip_btn = flat_btn(
                                            RichText::new(format!("{} ×", name))
                                                .size(10.0)
                                                .color(tp.text_main),
                                            tp.bg_card,
                                            tp.border_inner,
                                            tp.rounding,
                                        );
                                        if ui
                                            .add(chip_btn)
                                            .on_hover_text(format!(
                                                "Bấm để xóa \"{}\" khỏi danh sách đã quét",
                                                name
                                            ))
                                            .clicked()
                                        {
                                            remove_idx = Some(i);
                                        }
                                    }
                                });
                            });
                        if let Some(ri) = remove_idx {
                            let removed = app.state.scanned_talents.remove(ri);
                            *checklist_changed = true;
                            *toast_msg = Some(format!(
                                "Đã xóa \"{}\" khỏi danh sách đã quét.",
                                removed
                            ));
                        }
                    }
                });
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
        ui.spacing_mut().item_spacing.y = 7.0;
        let avail = ui.available_width();

        // ROW 1: Status filters (LEFT) | Bulk & Export actions (RIGHT)
        let draw_status_filters = |app: &mut BalancerApp, ui: &mut egui::Ui| {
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
                format!(
                    "Obtained {} · build {}/{} ({:.0}%)",
                    cmp.obtained_count, cmp.obtained_count, cmp.target_count, cmp.progress_pct
                ),
                &tp,
            );
        };

        if avail >= 980.0 {
            ui.horizontal(|ui| {
                draw_status_filters(app, ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    draw_toolbar_actions(app, ui, cmp, checklist_changed, toast_msg, &tp, true);
                });
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                draw_status_filters(app, ui);
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                draw_toolbar_actions(app, ui, cmp, checklist_changed, toast_msg, &tp, false);
            });
        }

        wiki_divider(ui, &tp);

        // ROW 2: Rarity filter pills (LEFT) | Sort ComboBox & Search bar (RIGHT)
        let draw_rarity_filters = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(RichText::new("Độ hiếm:").size(10.0).color(tp.text_muted));
            rarity_filter_pill(
                ui,
                &mut app.shrine_ui.rarity_filter,
                RarityFilter::All,
                "Mọi độ hiếm",
                tp.text_main,
                &tp,
            );
            rarity_filter_pill(
                ui,
                &mut app.shrine_ui.rarity_filter,
                RarityFilter::Common,
                "Common",
                tp.text_muted,
                &tp,
            );
            rarity_filter_pill(
                ui,
                &mut app.shrine_ui.rarity_filter,
                RarityFilter::Rare,
                "Rare",
                tp.accent_neg,
                &tp,
            );
            rarity_filter_pill(
                ui,
                &mut app.shrine_ui.rarity_filter,
                RarityFilter::Advanced,
                "Advanced",
                PURPLE_SHRINE,
                &tp,
            );
        };

        let draw_sort_combo = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            ComboBox::from_id_salt("shrine_sort_mode")
                .width(116.0)
                .selected_text(app.shrine_ui.sort_mode.label())
                .show_ui(ui, |ui| {
                    for mode in [ShrineSort::NameAsc, ShrineSort::StatReq, ShrineSort::Rarity] {
                        ui.selectable_value(&mut app.shrine_ui.sort_mode, mode, mode.label());
                    }
                });
        };

        let draw_search_box = |app: &mut BalancerApp, ui: &mut egui::Ui| {
            ui.add_sized(
                [178.0, 23.0],
                TextEdit::singleline(&mut app.shrine_ui.search_query)
                    .hint_text("Tìm talent, stat...")
                    .margin(Margin::symmetric(7.0, 4.0)),
            );
        };

        if avail >= 740.0 {
            ui.horizontal(|ui| {
                draw_rarity_filters(app, ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if !app.shrine_ui.search_query.is_empty()
                        && ui.small_button("×").on_hover_text("Xóa tìm kiếm").clicked()
                    {
                        app.shrine_ui.search_query.clear();
                    }
                    draw_search_box(app, ui);
                    let (sr, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                    paint_icon(ui.painter(), sr, IconKind::Search, tp.text_dim);
                    ui.add_space(6.0);
                    draw_sort_combo(app, ui);
                    ui.label(RichText::new("Sắp xếp:").size(10.0).color(tp.text_muted));
                });
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                draw_rarity_filters(app, ui);
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                ui.label(RichText::new("Sắp xếp:").size(10.0).color(tp.text_muted));
                draw_sort_combo(app, ui);
                ui.add_space(4.0);
                let (sr, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                paint_icon(ui.painter(), sr, IconKind::Search, tp.text_dim);
                draw_search_box(app, ui);
                if !app.shrine_ui.search_query.is_empty()
                    && ui.small_button("×").on_hover_text("Xóa tìm kiếm").clicked()
                {
                    app.shrine_ui.search_query.clear();
                }
            });
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_toolbar_actions(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    cmp: &ShrineComparison,
    checklist_changed: &mut bool,
    toast_msg: &mut Option<String>,
    tp: &theme::ThemePalette,
    rtl: bool,
) {
    #[derive(Clone, Copy)]
    enum ToolbarAction {
        TickPre,
        TickPost,
        ClearManual,
        CopyMissing,
        CopyAll,
    }

    let order = if rtl {
        [
            ToolbarAction::CopyAll,
            ToolbarAction::CopyMissing,
            ToolbarAction::ClearManual,
            ToolbarAction::TickPost,
            ToolbarAction::TickPre,
        ]
    } else {
        [
            ToolbarAction::TickPre,
            ToolbarAction::TickPost,
            ToolbarAction::ClearManual,
            ToolbarAction::CopyMissing,
            ToolbarAction::CopyAll,
        ]
    };

    for act in order {
        match act {
            ToolbarAction::CopyAll => {
                if ui
                    .add(flat_btn(
                        rt_bold("Copy Checklist", 10.5, tp.header_text),
                        tp.header_bg,
                        tp.border_outer,
                        tp.rounding,
                    ))
                    .on_hover_text("Copy toàn bộ Checklist ([x] / [ ]) để dán vào Discord")
                    .clicked()
                {
                    let md = format_checklist(
                        cmp,
                        &app.state.build_name,
                        app.state.current_power.clamp(0, 20),
                        app.state.shrine_power.clamp(1, 20),
                    );
                    ui.ctx().copy_text(md);
                    *toast_msg =
                        Some("Đã copy Checklist ([x] / [ ]) để dán vào Discord!".to_string());
                }
            }
            ToolbarAction::CopyMissing => {
                let missing_total =
                    cmp.pre_shrine_missing.len() + cmp.post_shrine_obtainable.len();
                if ui
                    .add(flat_btn(
                        rt_bold("Copy còn thiếu", 10.5, tp.text_main),
                        tp.bg_input,
                        tp.border_outer,
                        tp.rounding,
                    ))
                    .on_hover_text("Chỉ copy danh sách talent Pre/Post-Shrine còn thiếu cho Discord")
                    .clicked()
                {
                    let md = format_missing_only(cmp, &app.state.build_name);
                    ui.ctx().copy_text(md);
                    *toast_msg = Some(if missing_total == 0 {
                        "Đã đủ talent — đã copy thông báo hoàn thành cho Discord!".to_string()
                    } else {
                        format!(
                            "Đã copy {} talent còn thiếu (định dạng Discord)!",
                            missing_total
                        )
                    });
                }
            }
            ToolbarAction::ClearManual => {
                if ui
                    .add_enabled(
                        !app.state.manual_acquired_talents.is_empty(),
                        flat_btn(
                            RichText::new(format!(
                                "Bỏ tick tay ({})",
                                app.state.manual_acquired_talents.len()
                            ))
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
                    *toast_msg = Some(
                        "Đã bỏ toàn bộ đánh dấu tay (reset theo ảnh quét gốc).".to_string(),
                    );
                }
            }
            ToolbarAction::TickPost => {
                if ui
                    .add_enabled(
                        !cmp.post_shrine_obtainable.is_empty(),
                        flat_btn(
                            RichText::new("Tick hết Post-Shrine")
                                .size(10.5)
                                .color(tp.accent_warn),
                            tp.bg_warn,
                            tp.accent_warn.linear_multiply(0.60),
                            tp.rounding,
                        ),
                    )
                    .on_hover_text("Đánh dấu đã lấy toàn bộ talent Post-Shrine")
                    .clicked()
                {
                    let cnt = cmp.post_shrine_obtainable.len();
                    for e in &cmp.post_shrine_obtainable {
                        app.state
                            .manual_acquired_talents
                            .insert(normalize_talent_key(&e.name));
                    }
                    *checklist_changed = true;
                    *toast_msg = Some(format!("Đã đánh dấu {} talent Post-Shrine!", cnt));
                }
            }
            ToolbarAction::TickPre => {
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
                        app.state
                            .manual_acquired_talents
                            .insert(normalize_talent_key(&e.name));
                    }
                    *checklist_changed = true;
                    *toast_msg = Some(format!("Đã đánh dấu {} talent Pre-Shrine!", cnt));
                }
            }
        }
    }
}

fn rarity_filter_pill(
    ui: &mut egui::Ui,
    cur: &mut RarityFilter,
    target: RarityFilter,
    label: &str,
    accent: Color32,
    tp: &theme::ThemePalette,
) {
    let active = *cur == target;
    let btn = flat_btn(
        if active {
            rt_bold(label, 10.0, tp.header_text)
        } else {
            RichText::new(label).size(10.0).color(if target == RarityFilter::All {
                tp.text_main
            } else {
                accent
            })
        },
        if active { tp.header_bg } else { tp.bg_input },
        if active { tp.border_outer } else { tp.border_inner },
        tp.rounding,
    );
    let tip = match target {
        RarityFilter::All => "Hiện tất cả độ hiếm (kể cả talent chưa có metadata)",
        RarityFilter::Common => "Chỉ hiện talent độ hiếm Common",
        RarityFilter::Rare => "Chỉ hiện talent độ hiếm Rare",
        RarityFilter::Advanced => "Chỉ hiện talent độ hiếm Advanced",
    };
    if ui.add(btn).on_hover_text(tip).clicked() {
        *cur = target;
    }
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
    card_w: f32,
    ui: &mut egui::Ui,
    id_salt: &str,
) {
    let tp = pal();
    let inner_w = (card_w - 26.0).max(160.0);
    let scroll_w = (inner_w - 14.0).max(140.0);
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(inner_w);
        ui.set_max_width(inner_w);
        ui.spacing_mut().item_spacing.y = 6.0;
        card_title_bar(ui, title, subtitle, accent, badge_bg, entries.len(), total_count, &tp);
        wiki_divider(ui, &tp);

        if entries.is_empty() {
            let empty_msg = if total_count == 0 {
                "Không còn talent nào thiếu ở nhóm này."
            } else {
                "Không có talent khớp bộ lọc / tìm kiếm."
            };
            ui.add_space(4.0);
            ui.label(
                RichText::new(empty_msg)
                    .size(11.0)
                    .color(if total_count == 0 { tp.accent_pos } else { tp.text_dim }),
            );
            ui.add_space(4.0);
        } else {
            let section_badge = if id_salt == "pre_shrine" {
                "Pre-Shrine Missing"
            } else {
                "Post-Shrine Obtainable"
            };
            let mut to_add = None;
            ScrollArea::vertical()
                .id_salt(("shrine_list", id_salt))
                .max_height(460.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.set_width(scroll_w);
                    ui.set_max_width(scroll_w);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (idx, e) in entries.iter().enumerate() {
                        if idx > 0 {
                            wiki_divider(ui, &tp);
                        }
                        let mut checked = false;
                        let mut child_hovered = false;
                        let row_bg = if idx % 2 == 1 {
                            tp.bg_input
                        } else {
                            Color32::TRANSPARENT
                        };
                        let resp = Frame::none()
                            .fill(row_bg)
                            .inner_margin(Margin::symmetric(8.0, 6.0))
                            .show(ui, |ui| {
                                let row_inner_w = (scroll_w - 16.0).max(120.0);
                                ui.set_width(row_inner_w);
                                ui.set_max_width(row_inner_w);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let row_avail = row_inner_w;
                                    let has_rarity =
                                        !e.rarity.is_empty() && !e.rarity.eq_ignore_ascii_case("Common");
                                    let req_w = if e.req_summary.is_empty() {
                                        0.0
                                    } else {
                                        (e.req_summary.len() as f32 * 5.6 + 18.0).clamp(58.0, 145.0)
                                    };
                                    let rar_w = if has_rarity {
                                        (e.rarity.len() as f32 * 5.8 + 16.0).clamp(48.0, 74.0)
                                    } else {
                                        0.0
                                    };
                                    let tags_reserve = req_w
                                        + rar_w
                                        + if req_w > 0.0 && rar_w > 0.0 { 8.0 } else { 0.0 };
                                    let name_col_w = (row_avail - 32.0 - tags_reserve).max(80.0);

                                    // Crisp compact checkbox only (aligns every talent name cleanly)
                                    let cb_resp = ui
                                        .checkbox(&mut checked, "")
                                        .on_hover_text("Đánh dấu đã lấy (chuyển sang nhóm Đã có)");
                                    if cb_resp.hovered() {
                                        child_hovered = true;
                                    }
                                    if cb_resp.changed() && checked {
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
                                                .on_hover_ui(|ui| {
                                                    show_talent_tooltip(
                                                        ui,
                                                        e,
                                                        section_badge,
                                                        accent,
                                                        Some("Bấm tên hoặc checkbox để đánh dấu đã lấy."),
                                                        &tp,
                                                    );
                                                });
                                            if name_resp.hovered() {
                                                child_hovered = true;
                                            }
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
                                                let sub_resp = ui
                                                    .add(
                                                        egui::Label::new(
                                                            RichText::new(sub).size(9.5).color(tp.text_muted),
                                                        )
                                                        .truncate()
                                                        .sense(Sense::hover()),
                                                    )
                                                    .on_hover_ui(|ui| {
                                                        show_talent_tooltip(
                                                            ui,
                                                            e,
                                                            section_badge,
                                                            accent,
                                                            Some("Bấm tên hoặc checkbox để đánh dấu đã lấy."),
                                                            &tp,
                                                        );
                                                    });
                                                if sub_resp.hovered() {
                                                    child_hovered = true;
                                                }
                                            }
                                        },
                                    );

                                    // Right-aligned quiet tags (rarity only if Rare/Advanced + stat req)
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if !e.req_summary.is_empty() {
                                            let tr = mini_tag(
                                                ui,
                                                &e.req_summary,
                                                tp.text_muted,
                                                tp.bg_input,
                                                tp.divider,
                                                tp.rounding,
                                            )
                                            .on_hover_ui(|ui| {
                                                show_talent_tooltip(
                                                    ui,
                                                    e,
                                                    section_badge,
                                                    accent,
                                                    Some("Bấm tên hoặc checkbox để đánh dấu đã lấy."),
                                                    &tp,
                                                );
                                            });
                                            if tr.hovered() {
                                                child_hovered = true;
                                            }
                                        }
                                        if has_rarity {
                                            let (rfg, rbg) = rarity_colors(&e.rarity, &tp);
                                            let tr = mini_tag(
                                                ui,
                                                &e.rarity,
                                                rfg,
                                                rbg,
                                                rfg.linear_multiply(0.45),
                                                tp.rounding,
                                            )
                                            .on_hover_ui(|ui| {
                                                show_talent_tooltip(
                                                    ui,
                                                    e,
                                                    section_badge,
                                                    accent,
                                                    Some("Bấm tên hoặc checkbox để đánh dấu đã lấy."),
                                                    &tp,
                                                );
                                            });
                                            if tr.hovered() {
                                                child_hovered = true;
                                            }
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
                        if !child_hovered {
                            resp.response.on_hover_ui(|ui| {
                                show_talent_tooltip(
                                    ui,
                                    e,
                                    section_badge,
                                    accent,
                                    Some("Bấm tên hoặc checkbox để đánh dấu đã lấy."),
                                    &tp,
                                );
                            });
                        }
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
    card_w: f32,
    ui: &mut egui::Ui,
) {
    let tp = pal();
    let inner_w = (card_w - 26.0).max(160.0);
    let scroll_w = (inner_w - 14.0).max(140.0);
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(inner_w);
        ui.set_max_width(inner_w);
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
                "Không có talent khớp bộ lọc / tìm kiếm."
            };
            ui.add_space(4.0);
            ui.label(RichText::new(empty_msg).size(11.0).color(tp.text_dim));
            ui.add_space(4.0);
        } else {
            let mut to_remove = None;
            ScrollArea::vertical()
                .id_salt("shrine_list_matched")
                .max_height(460.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.set_width(scroll_w);
                    ui.set_max_width(scroll_w);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (idx, e) in entries.iter().enumerate() {
                        if idx > 0 {
                            wiki_divider(ui, &tp);
                        }
                        let mut child_hovered = false;
                        let action_hint = if e.acquired_manually {
                            Some("Bấm tên hoặc checkbox để bỏ đánh dấu tay (đưa lại nhóm Pre/Post-Shrine).")
                        } else {
                            Some("Đã khớp từ ảnh / text quét.")
                        };
                        let row_bg = if idx % 2 == 1 {
                            tp.bg_input
                        } else {
                            Color32::TRANSPARENT
                        };
                        let resp = Frame::none()
                            .fill(row_bg)
                            .inner_margin(Margin::symmetric(8.0, 5.5))
                            .show(ui, |ui| {
                                let row_inner_w = (scroll_w - 16.0).max(120.0);
                                ui.set_width(row_inner_w);
                                ui.set_max_width(row_inner_w);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let row_avail = row_inner_w;
                                    let tags_reserve = match (e.acquired_manually, e.acquired_scanned) {
                                        (true, true) => 146.0,
                                        (true, false) => 96.0,
                                        (false, true) => 58.0,
                                        (false, false) => 0.0,
                                    };
                                    let name_col_w = (row_avail - 32.0 - tags_reserve).max(80.0);

                                    if e.acquired_manually {
                                        let mut is_on = true;
                                        let cb_resp = ui
                                            .checkbox(&mut is_on, "")
                                            .on_hover_text("Bỏ tick để đưa talent quay lại nhóm Pre/Post-Shrine");
                                        if cb_resp.hovered() {
                                            child_hovered = true;
                                        }
                                        if cb_resp.changed() && !is_on {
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
                                            let name_resp = ui
                                                .add(
                                                    egui::Label::new(rt_bold(&e.name, 11.5, tp.text_main))
                                                        .truncate()
                                                        .sense(if e.acquired_manually {
                                                            Sense::click()
                                                        } else {
                                                            Sense::hover()
                                                        }),
                                                )
                                                .on_hover_ui(|ui| {
                                                    show_talent_tooltip(
                                                        ui,
                                                        e,
                                                        "Đã có (Matched)",
                                                        tp.accent_pos,
                                                        action_hint,
                                                        &tp,
                                                    );
                                                });
                                            if name_resp.hovered() {
                                                child_hovered = true;
                                            }
                                            if e.acquired_manually && name_resp.clicked() {
                                                to_remove = Some(e.norm_key.clone());
                                            }
                                            if !e.category.is_empty() {
                                                let sub_resp = ui
                                                    .add(
                                                        egui::Label::new(
                                                            RichText::new(&e.category).size(9.5).color(tp.text_dim),
                                                        )
                                                        .truncate()
                                                        .sense(Sense::hover()),
                                                    )
                                                    .on_hover_ui(|ui| {
                                                        show_talent_tooltip(
                                                            ui,
                                                            e,
                                                            "Đã có (Matched)",
                                                            tp.accent_pos,
                                                            action_hint,
                                                            &tp,
                                                        );
                                                    });
                                                if sub_resp.hovered() {
                                                    child_hovered = true;
                                                }
                                            }
                                        },
                                    );

                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if e.acquired_manually {
                                            let tr = mini_tag(
                                                ui,
                                                "Đánh dấu tay",
                                                tp.accent_pos,
                                                tp.bg_pos,
                                                tp.accent_pos.linear_multiply(0.45),
                                                tp.rounding,
                                            )
                                            .on_hover_ui(|ui| {
                                                show_talent_tooltip(
                                                    ui,
                                                    e,
                                                    "Đã có (Matched)",
                                                    tp.accent_pos,
                                                    action_hint,
                                                    &tp,
                                                );
                                            });
                                            if tr.hovered() {
                                                child_hovered = true;
                                            }
                                        }
                                        if e.acquired_scanned {
                                            let tr = mini_tag(
                                                ui,
                                                "Từ ảnh",
                                                tp.text_muted,
                                                tp.bg_input,
                                                tp.divider,
                                                tp.rounding,
                                            )
                                            .on_hover_ui(|ui| {
                                                show_talent_tooltip(
                                                    ui,
                                                    e,
                                                    "Đã có (Matched)",
                                                    tp.accent_pos,
                                                    action_hint,
                                                    &tp,
                                                );
                                            });
                                            if tr.hovered() {
                                                child_hovered = true;
                                            }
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
                        if !child_hovered {
                            resp.response.on_hover_ui(|ui| {
                                show_talent_tooltip(
                                    ui,
                                    e,
                                    "Đã có (Matched)",
                                    tp.accent_pos,
                                    action_hint,
                                    &tp,
                                );
                            });
                        }
                    }
                });
            if let Some(nk) = to_remove {
                manual_set.remove(&nk);
                *checklist_changed = true;
            }
        }
    });
}

fn extra_group_style(group: ExtraGroup, tp: &theme::ThemePalette) -> (Color32, Color32) {
    match group {
        ExtraGroup::Power => (tp.accent_warn, tp.bg_warn),
        ExtraGroup::Unbounded => {
            let bg = if tp.is_light_cards {
                Color32::from_rgb(236, 230, 248)
            } else {
                Color32::from_rgba_unmultiplied(139, 92, 246, 42)
            };
            (PURPLE_SHRINE, bg)
        }
        ExtraGroup::Equipment => {
            let bg = if tp.is_light_cards {
                Color32::from_rgb(217, 228, 238)
            } else {
                Color32::from_rgba_unmultiplied(47, 94, 133, 46)
            };
            (tp.accent_info, bg)
        }
        ExtraGroup::OathQuest => (tp.accent_pos, tp.bg_pos),
        ExtraGroup::Background => (tp.text_muted, tp.bg_input),
        ExtraGroup::Unknown => (tp.accent_neg, tp.bg_neg),
    }
}

fn draw_extra_card(
    entries: &[TalentEntry],
    total_count: usize,
    collapsed_groups: &mut std::collections::BTreeSet<u8>,
    card_w: f32,
    list_max_h: f32,
    wrap_names: bool,
    ui: &mut egui::Ui,
) {
    let tp = pal();
    let inner_w = (card_w - 26.0).max(160.0);
    let scroll_w = (inner_w - 14.0).max(140.0);
    show_double_border_card(ui, &tp, tp.bg_card, Margin::same(13.0), |ui| {
        ui.set_width(inner_w);
        ui.set_max_width(inner_w);
        ui.spacing_mut().item_spacing.y = 6.0;
        card_title_bar(
            ui,
            "Lấy dư / Phân loại",
            "Off-Build & Non-Power",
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
                "Không có talent khớp bộ lọc / tìm kiếm."
            };
            ui.add_space(4.0);
            ui.label(RichText::new(empty_msg).size(11.0).color(tp.text_dim));
            ui.add_space(4.0);
        } else {
            ScrollArea::vertical()
                .id_salt("shrine_list_extra")
                .max_height(list_max_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.set_width(scroll_w);
                    ui.set_max_width(scroll_w);
                    ui.spacing_mut().item_spacing.y = 4.0;

                    for group in ExtraGroup::ALL {
                        let items: Vec<&TalentEntry> = entries
                            .iter()
                            .filter(|e| classify_extra_group(e) == group)
                            .collect();
                        if items.is_empty() {
                            continue;
                        }
                        let gid = group.id();
                        let (accent, badge_bg) = extra_group_style(group, &tp);
                        let is_collapsed = collapsed_groups.contains(&gid);

                        // Collapsible section header bar
                        let hdr_resp = Frame::none()
                            .fill(badge_bg)
                            .stroke(Stroke::new(1.0_f32, accent.linear_multiply(0.45)))
                            .rounding(Rounding::same(tp.rounding))
                            .inner_margin(Margin::symmetric(8.0, 4.5))
                            .show(ui, |ui| {
                                let hdr_w = (scroll_w - 16.0).max(120.0);
                                ui.set_width(hdr_w);
                                ui.set_max_width(hdr_w);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    paint_chevron(ui, !is_collapsed, accent);
                                    ui.label(rt_bold(group.label(), 10.2, accent));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(rt_bold(format!("{}", items.len()), 10.0, accent));
                                    });
                                });
                            })
                            .response;
                        let hdr_click = ui
                            .interact(
                                hdr_resp.rect,
                                ui.id().with(("extra_grp_hdr", gid)),
                                Sense::click(),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(format!(
                                "{} — bấm để {} nhóm",
                                group.reason(),
                                if is_collapsed { "mở" } else { "thu gọn" }
                            ));
                        if hdr_click.clicked() {
                            if is_collapsed {
                                collapsed_groups.remove(&gid);
                            } else {
                                collapsed_groups.insert(gid);
                            }
                        }

                        if is_collapsed {
                            continue;
                        }

                        ui.spacing_mut().item_spacing.y = 0.0;
                        let sec_badge = group.label();
                        for (idx, e) in items.iter().enumerate() {
                            if idx > 0 {
                                wiki_divider(ui, &tp);
                            }
                            let mut child_hovered = false;
                            let action_hint = Some(group.reason());
                            let row_bg = if idx % 2 == 1 {
                                tp.bg_input
                            } else {
                                Color32::TRANSPARENT
                            };
                            let resp = Frame::none()
                                .fill(row_bg)
                                .inner_margin(Margin::symmetric(8.0, 5.0))
                                .show(ui, |ui| {
                                    let row_inner_w = (scroll_w - 16.0).max(120.0);
                                    ui.set_width(row_inner_w);
                                    ui.set_max_width(row_inner_w);
                                    let has_rarity = !e.rarity.is_empty()
                                        && !e.rarity.eq_ignore_ascii_case("Common");
                                    if wrap_names {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            let name_resp = ui
                                                .add(
                                                    egui::Label::new(rt_bold(&e.name, 11.2, tp.text_main))
                                                        .wrap()
                                                        .sense(Sense::hover()),
                                                )
                                                .on_hover_ui(|ui| {
                                                    show_talent_tooltip(
                                                        ui,
                                                        e,
                                                        sec_badge,
                                                        accent,
                                                        action_hint,
                                                        &tp,
                                                    );
                                                });
                                            if name_resp.hovered() {
                                                child_hovered = true;
                                            }
                                            if has_rarity || !e.category.is_empty() {
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
                                                    if has_rarity {
                                                        let (rfg, rbg) = rarity_colors(&e.rarity, &tp);
                                                        let tr = mini_tag(
                                                            ui,
                                                            &e.rarity,
                                                            rfg,
                                                            rbg,
                                                            rfg.linear_multiply(0.45),
                                                            tp.rounding,
                                                        )
                                                        .on_hover_ui(|ui| {
                                                            show_talent_tooltip(
                                                                ui,
                                                                e,
                                                                sec_badge,
                                                                accent,
                                                                action_hint,
                                                                &tp,
                                                            );
                                                        });
                                                        if tr.hovered() {
                                                            child_hovered = true;
                                                        }
                                                    }
                                                    if !e.category.is_empty() {
                                                        let tr = mini_tag(
                                                            ui,
                                                            &e.category,
                                                            tp.text_muted,
                                                            tp.bg_input,
                                                            tp.divider,
                                                            tp.rounding,
                                                        )
                                                        .on_hover_ui(|ui| {
                                                            show_talent_tooltip(
                                                                ui,
                                                                e,
                                                                sec_badge,
                                                                accent,
                                                                action_hint,
                                                                &tp,
                                                            );
                                                        });
                                                        if tr.hovered() {
                                                            child_hovered = true;
                                                        }
                                                    }
                                                });
                                            }
                                        });
                                    } else {
                                        ui.horizontal(|ui| {
                                            let row_avail = row_inner_w;
                                            let cat_w = if e.category.is_empty() {
                                                0.0
                                            } else {
                                                (e.category.len() as f32 * 5.6 + 16.0).clamp(52.0, 112.0)
                                            };
                                            let rar_w = if has_rarity {
                                                (e.rarity.len() as f32 * 5.8 + 16.0).clamp(48.0, 74.0)
                                            } else {
                                                0.0
                                            };
                                            let tags_reserve = cat_w
                                                + rar_w
                                                + if cat_w > 0.0 && rar_w > 0.0 { 8.0 } else { 0.0 };
                                            let name_col_w = (row_avail - tags_reserve - 10.0).max(80.0);
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(name_col_w, 24.0),
                                                Layout::top_down(Align::Min),
                                                |ui| {
                                                    ui.set_width(name_col_w);
                                                    ui.set_max_width(name_col_w);
                                                    let name_resp = ui
                                                        .add(
                                                            egui::Label::new(rt_bold(&e.name, 11.2, tp.text_main))
                                                                .truncate()
                                                                .sense(Sense::hover()),
                                                        )
                                                        .on_hover_ui(|ui| {
                                                            show_talent_tooltip(
                                                                ui,
                                                                e,
                                                                sec_badge,
                                                                accent,
                                                                action_hint,
                                                                &tp,
                                                            );
                                                        });
                                                    if name_resp.hovered() {
                                                        child_hovered = true;
                                                    }
                                                },
                                            );
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                if !e.category.is_empty() {
                                                    let tr = mini_tag(
                                                        ui,
                                                        &e.category,
                                                        tp.text_muted,
                                                        tp.bg_input,
                                                        tp.divider,
                                                        tp.rounding,
                                                    )
                                                    .on_hover_ui(|ui| {
                                                        show_talent_tooltip(
                                                            ui,
                                                            e,
                                                            sec_badge,
                                                            accent,
                                                            action_hint,
                                                            &tp,
                                                        );
                                                    });
                                                    if tr.hovered() {
                                                        child_hovered = true;
                                                    }
                                                }
                                                if has_rarity {
                                                    let (rfg, rbg) = rarity_colors(&e.rarity, &tp);
                                                    let tr = mini_tag(
                                                        ui,
                                                        &e.rarity,
                                                        rfg,
                                                        rbg,
                                                        rfg.linear_multiply(0.45),
                                                        tp.rounding,
                                                    )
                                                    .on_hover_ui(|ui| {
                                                        show_talent_tooltip(
                                                            ui,
                                                            e,
                                                            sec_badge,
                                                            accent,
                                                            action_hint,
                                                            &tp,
                                                        );
                                                    });
                                                    if tr.hovered() {
                                                        child_hovered = true;
                                                    }
                                                }
                                            });
                                        });
                                    }
                                });
                            let r = resp.response.rect;
                            ui.painter().rect_filled(
                                Rect::from_min_max(r.left_top(), Pos2::new(r.left() + 3.0, r.bottom())),
                                Rounding::ZERO,
                                accent,
                            );
                            if !child_hovered {
                                resp.response.on_hover_ui(|ui| {
                                    show_talent_tooltip(
                                        ui,
                                        e,
                                        sec_badge,
                                        accent,
                                        action_hint,
                                        &tp,
                                    );
                                });
                            }
                        }
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.add_space(4.0);
                    }
                });
        }
    });
}

fn rarity_rank(rarity: &str) -> u8 {
    let r = rarity.trim().to_ascii_lowercase();
    if r == "advanced" {
        3
    } else if r == "rare" {
        2
    } else if r == "common" {
        1
    } else {
        0
    }
}

fn rarity_colors(rarity: &str, tp: &theme::ThemePalette) -> (Color32, Color32) {
    if rarity.eq_ignore_ascii_case("Advanced") {
        let bg = if tp.is_light_cards {
            Color32::from_rgb(236, 230, 248)
        } else {
            Color32::from_rgba_unmultiplied(139, 92, 246, 42)
        };
        (PURPLE_SHRINE, bg)
    } else if rarity.eq_ignore_ascii_case("Rare") {
        (tp.accent_neg, tp.bg_neg)
    } else {
        (tp.text_muted, tp.bg_input)
    }
}

fn matches_rarity_filter(entry: &TalentEntry, rf: RarityFilter) -> bool {
    let r = entry.rarity.trim();
    match rf {
        RarityFilter::All => true,
        RarityFilter::Common => r.eq_ignore_ascii_case("Common"),
        RarityFilter::Rare => r.eq_ignore_ascii_case("Rare"),
        RarityFilter::Advanced => r.eq_ignore_ascii_case("Advanced"),
    }
}

fn parse_max_stat_req(req_summary: &str) -> i32 {
    req_summary
        .split(',')
        .filter_map(|part| {
            part.split_whitespace()
                .next()
                .and_then(|num| num.parse::<i32>().ok())
        })
        .max()
        .unwrap_or(0)
}

fn parse_total_stat_req(req_summary: &str) -> i32 {
    req_summary
        .split(',')
        .filter_map(|part| {
            part.split_whitespace()
                .next()
                .and_then(|num| num.parse::<i32>().ok())
        })
        .sum()
}

fn sort_entries(entries: &mut [TalentEntry], mode: ShrineSort) {
    match mode {
        ShrineSort::NameAsc => {
            entries.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
        }
        ShrineSort::StatReq => {
            entries.sort_by(|a, b| {
                let ma = parse_max_stat_req(&a.req_summary);
                let mb = parse_max_stat_req(&b.req_summary);
                mb.cmp(&ma)
                    .then_with(|| {
                        parse_total_stat_req(&b.req_summary)
                            .cmp(&parse_total_stat_req(&a.req_summary))
                    })
                    .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
            });
        }
        ShrineSort::Rarity => {
            entries.sort_by(|a, b| {
                rarity_rank(&b.rarity)
                    .cmp(&rarity_rank(&a.rarity))
                    .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
            });
        }
    }
}

fn show_talent_tooltip(
    ui: &mut egui::Ui,
    e: &TalentEntry,
    section_badge: &str,
    section_color: Color32,
    action_hint: Option<&str>,
    tp: &theme::ThemePalette,
) {
    ui.set_max_width(320.0);
    ui.spacing_mut().item_spacing.y = 4.0;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
        ui.label(rt_bold(&e.name, 12.0, tp.text_main));
        mini_tag(
            ui,
            section_badge,
            section_color,
            tp.bg_input,
            section_color.linear_multiply(0.55),
            tp.rounding,
        );
    });

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(5.0, 3.0);
        if !e.rarity.is_empty() {
            let (rfg, rbg) = rarity_colors(&e.rarity, tp);
            mini_tag(
                ui,
                &e.rarity,
                rfg,
                rbg,
                rfg.linear_multiply(0.45),
                tp.rounding,
            );
        } else {
            mini_tag(
                ui,
                "Độ hiếm: Chưa rõ",
                tp.text_dim,
                tp.bg_input,
                tp.divider,
                tp.rounding,
            );
        }
        if !e.category.is_empty() {
            mini_tag(
                ui,
                &e.category,
                tp.text_muted,
                tp.bg_input,
                tp.divider,
                tp.rounding,
            );
        }
        if !e.req_summary.is_empty() {
            mini_tag(
                ui,
                &format!("Yêu cầu: {}", e.req_summary),
                tp.text_main,
                tp.bg_input,
                tp.border_inner,
                tp.rounding,
            );
        }
    });

    if !e.desc.is_empty() {
        wiki_divider(ui, tp);
        ui.add(
            egui::Label::new(
                RichText::new(&e.desc)
                    .size(10.0)
                    .color(tp.text_muted),
            )
            .wrap(),
        );
    }

    if !e.reason.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(format!("Lý do: {}", e.reason))
                    .size(10.5)
                    .color(tp.text_muted),
            )
            .wrap(),
        );
    }

    if e.acquired_scanned || e.acquired_manually {
        let mut src_parts = Vec::new();
        if e.acquired_scanned {
            src_parts.push("Từ ảnh / text");
        }
        if e.acquired_manually {
            src_parts.push("Đánh dấu tay");
        }
        ui.label(
            RichText::new(format!("Nguồn: {}", src_parts.join(" + ")))
                .size(10.0)
                .color(tp.accent_pos),
        );
    }

    if e.acquired_scanned {
        let raw_txt = e.raw_ocr_text.as_deref().unwrap_or(&e.name);
        let score_line = if e.match_score > 0.0 {
            format!("OCR match: \"{}\" ({:.0}%)", raw_txt, e.match_score * 100.0)
        } else {
            format!("OCR raw: \"{}\" (chưa khớp DB)", raw_txt)
        };
        ui.add(egui::Label::new(RichText::new(score_line).size(10.0).color(tp.text_dim)).wrap());
    }

    if let Some(hint) = action_hint {
        wiki_divider(ui, tp);
        ui.label(RichText::new(hint).size(9.5).color(tp.text_dim));
    }
}

fn paint_chevron(ui: &mut egui::Ui, expanded: bool, color: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    let c = r.center();
    let pts = if expanded {
        vec![
            Pos2::new(c.x - 3.5, c.y - 2.0),
            Pos2::new(c.x + 3.5, c.y - 2.0),
            Pos2::new(c.x, c.y + 3.0),
        ]
    } else {
        vec![
            Pos2::new(c.x - 2.0, c.y - 3.5),
            Pos2::new(c.x + 3.0, c.y),
            Pos2::new(c.x - 2.0, c.y + 3.5),
        ]
    };
    ui.painter().add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn fit_image_size(src_w: f32, src_h: f32, max_w: f32, max_h: f32) -> Vec2 {
    if src_w <= 0.0 || src_h <= 0.0 || max_w <= 0.0 || max_h <= 0.0 {
        return Vec2::new(max_w.max(1.0), max_h.max(1.0));
    }
    let scale = (max_w / src_w).min(max_h / src_h);
    Vec2::new((src_w * scale).max(1.0), (src_h * scale).max(1.0))
}

fn draw_image_queue_strip(
    app: &mut BalancerApp,
    ui: &mut egui::Ui,
    tp: &theme::ThemePalette,
    toast_msg: &mut Option<String>,
) {
    let hovered = app.shrine_ui.file_drop_hovered;
    let is_empty = app.shrine_ui.pending_images.is_empty();
    let loading = app.shrine_ui.img_loading;

    let (fill, stroke) = if hovered {
        (tp.bg_pos, Stroke::new(1.8_f32, tp.accent_pos))
    } else if is_empty {
        (tp.bg_input, Stroke::new(1.0_f32, tp.border_inner))
    } else {
        (tp.bg_input, Stroke::new(1.0_f32, tp.divider))
    };

    Frame::none()
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(10.0, 8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;

            if loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(rt_bold(
                        "Đang tải & tạo ảnh xem trước (không treo giao diện)...",
                        10.5,
                        tp.accent_pos,
                    ));
                });
            }

            if is_empty {
                if !loading {
                    let msg = if hovered {
                        "Thả ảnh PNG / JPG / WebP / BMP vào đây để thêm vào hàng chờ OCR!"
                    } else {
                        "Kéo thả ảnh vào đây  •  bấm \"Chọn ảnh...\"  •  hoặc chụp màn hình (Win+Shift+S) rồi bấm Ctrl+V"
                    };
                    ui.horizontal_wrapped(|ui| {
                        let col = if hovered { tp.accent_pos } else { tp.text_dim };
                        let txt = if hovered {
                            rt_bold(msg, 10.5, col)
                        } else {
                            RichText::new(msg).size(10.2).color(col)
                        };
                        ui.label(txt);
                    });
                }
                return;
            }

            let mut clear_all = false;
            let mut remove_idx: Option<usize> = None;
            let mut open_zoom: Option<usize> = None;
            let total = app.shrine_ui.pending_images.len();

            ui.horizontal(|ui| {
                ui.label(rt_bold(
                    format!("Hàng chờ ảnh ({})", total),
                    10.5,
                    tp.text_main,
                ));
                ui.label(
                    RichText::new(if hovered {
                        "•  Thả thêm ảnh để nối vào hàng chờ"
                    } else {
                        "•  Bấm vào ảnh để phóng to kiểm tra chữ"
                    })
                    .size(9.8)
                    .color(if hovered { tp.accent_pos } else { tp.text_dim }),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(flat_btn(
                            RichText::new("Xóa hết ảnh").size(10.0).color(tp.accent_neg),
                            tp.bg_neg,
                            tp.accent_neg.linear_multiply(0.55),
                            tp.rounding,
                        ))
                        .on_hover_text("Xóa toàn bộ ảnh khỏi hàng chờ quét OCR")
                        .clicked()
                    {
                        clear_all = true;
                    }
                });
            });

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                for (i, item) in app.shrine_ui.pending_images.iter().enumerate() {
                    let card_w = 132.0;
                    let box_w = 120.0;
                    let box_h = 72.0;

                    Frame::none()
                        .fill(tp.bg_card)
                        .stroke(Stroke::new(1.0_f32, tp.border_inner))
                        .rounding(Rounding::same(tp.rounding))
                        .inner_margin(Margin::same(5.0))
                        .show(ui, |ui| {
                            ui.set_width(box_w);
                            ui.set_max_width(card_w);
                            ui.spacing_mut().item_spacing.y = 4.0;

                            let (img_rect, _) =
                                ui.allocate_exact_size(Vec2::new(box_w, box_h), Sense::hover());
                            ui.painter()
                                .rect_filled(img_rect, Rounding::same(tp.rounding), tp.header_bg);

                            let click_resp = ui
                                .interact(
                                    img_rect,
                                    ui.id().with(("shrine_thumb_click", i, item.full_png.len())),
                                    Sense::click(),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(format!(
                                    "Ảnh #{} ({}×{}) — bấm để xem phóng to",
                                    i + 1,
                                    item.orig_size[0],
                                    item.orig_size[1]
                                ));

                            if let Some(ref tex) = item.thumb {
                                let ts = tex.size_vec2();
                                let fit = fit_image_size(ts.x, ts.y, box_w - 2.0, box_h - 2.0);
                                let draw_rect = Rect::from_center_size(img_rect.center(), fit);
                                ui.painter().image(
                                    tex.id(),
                                    draw_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                let g = ui.painter().layout_no_wrap(
                                    "Không preview".to_string(),
                                    FontId::proportional(9.0),
                                    tp.header_text_muted,
                                );
                                ui.painter().galley(
                                    img_rect.center() - g.size() * 0.5,
                                    g,
                                    tp.header_text_muted,
                                );
                            }

                            if click_resp.hovered() {
                                ui.painter().rect_stroke(
                                    img_rect,
                                    Rounding::same(tp.rounding),
                                    Stroke::new(1.5_f32, tp.accent_pos),
                                );
                            }
                            if click_resp.clicked() {
                                open_zoom = Some(i);
                            }

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let dim_txt = if item.orig_size[0] > 0 && item.orig_size[1] > 0 {
                                    format!("#{} {}×{}", i + 1, item.orig_size[0], item.orig_size[1])
                                } else {
                                    format!("#{} {}", i + 1, item.label)
                                };
                                let lbl_w = (box_w - 24.0).max(52.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(lbl_w, 18.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.set_max_width(lbl_w);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(dim_txt)
                                                    .size(9.2)
                                                    .color(tp.text_muted),
                                            )
                                            .truncate(),
                                        );
                                    },
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add_sized(
                                            [18.0, 18.0],
                                            egui::Button::new(
                                                rt_bold("×", 10.0, tp.accent_neg),
                                            )
                                            .fill(tp.bg_neg)
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                tp.accent_neg.linear_multiply(0.45),
                                            ))
                                            .rounding(Rounding::same(tp.rounding)),
                                        )
                                        .on_hover_text("Xóa ảnh này khỏi hàng chờ")
                                        .clicked()
                                    {
                                        remove_idx = Some(i);
                                    }
                                });
                            });
                        });
                }
            });

            if clear_all {
                app.shrine_ui.clear_pending_images();
                *toast_msg = Some("Đã xóa toàn bộ ảnh khỏi hàng chờ OCR.".to_string());
            } else if let Some(ri) = remove_idx {
                app.shrine_ui.remove_pending_image(ri);
                *toast_msg = Some(format!("Đã xóa ảnh #{} khỏi hàng chờ.", ri + 1));
            } else if let Some(zi) = open_zoom {
                app.shrine_ui.zoom_image_idx = Some(zi);
            }
        });
}

fn draw_zoom_preview_window(
    app: &mut BalancerApp,
    ctx: &egui::Context,
    tp: &theme::ThemePalette,
) {
    let Some(zidx) = app.shrine_ui.zoom_image_idx else {
        app.shrine_ui.zoom_tex_cache = None;
        return;
    };
    let count = app.shrine_ui.pending_images.len();
    if zidx >= count {
        app.shrine_ui.zoom_image_idx = None;
        app.shrine_ui.zoom_tex_cache = None;
        return;
    }

    let png_len = app.shrine_ui.pending_images[zidx].full_png.len();
    let label = app.shrine_ui.pending_images[zidx].label.clone();
    let orig = app.shrine_ui.pending_images[zidx].orig_size;

    let need_decode = !matches!(
        app.shrine_ui.zoom_tex_cache.as_ref(),
        Some((ci, cl, _)) if *ci == zidx && *cl == png_len
    );
    if need_decode {
        let decoded = image::load_from_memory(&app.shrine_ui.pending_images[zidx].full_png)
            .ok()
            .and_then(|d| {
                let rgba = d.to_rgba8();
                let w = rgba.width() as usize;
                let h = rgba.height() as usize;
                if w > 0 && h > 0 {
                    let ci = egui::ColorImage::from_rgba_unmultiplied([w, h], rgba.as_raw());
                    Some(ctx.load_texture(
                        format!("shrine_zoom_{}_{}", zidx, png_len),
                        ci,
                        egui::TextureOptions::LINEAR,
                    ))
                } else {
                    None
                }
            });
        app.shrine_ui.zoom_tex_cache = decoded.map(|t| (zidx, png_len, t));
    }

    let screen = ctx.screen_rect().size();
    let max_win_w = (screen.x - 64.0).clamp(320.0, 1080.0);
    let max_win_h = (screen.y - 110.0).clamp(240.0, 760.0);
    let mut open = true;
    let mut next_idx: Option<usize> = None;
    let mut delete_cur = false;

    Window::new(format!(
        "Xem trước ảnh #{}/{} — {} ({}×{})",
        zidx + 1,
        count,
        label,
        orig[0],
        orig[1]
    ))
    .id(egui::Id::new("shrine_image_zoom_window"))
    .collapsible(false)
    .resizable(false)
    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
    .open(&mut open)
    .show(ctx, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        let tex_opt = app
            .shrine_ui
            .zoom_tex_cache
            .as_ref()
            .map(|(_, _, t)| t)
            .or_else(|| app.shrine_ui.pending_images[zidx].thumb.as_ref());

        if let Some(tex) = tex_opt {
            let ts = tex.size_vec2();
            let fit = fit_image_size(ts.x, ts.y, max_win_w - 24.0, max_win_h - 68.0);
            Frame::none()
                .fill(tp.header_bg)
                .stroke(Stroke::new(1.0_f32, tp.border_outer))
                .rounding(Rounding::same(tp.rounding))
                .inner_margin(Margin::same(4.0))
                .show(ui, |ui| {
                    ui.add(egui::Image::new(egui::load::SizedTexture::new(
                        tex.id(),
                        fit,
                    )));
                });
        } else {
            ui.label(
                RichText::new("Không giải mã được ảnh xem trước.")
                    .size(11.0)
                    .color(tp.accent_neg),
            );
        }

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if count > 1 {
                let prev = if zidx == 0 { count - 1 } else { zidx - 1 };
                let next = if zidx + 1 >= count { 0 } else { zidx + 1 };
                if ui
                    .add(flat_btn(
                        rt_bold("< Ảnh trước", 10.5, tp.text_main),
                        tp.bg_input,
                        tp.border_outer,
                        tp.rounding,
                    ))
                    .clicked()
                {
                    next_idx = Some(prev);
                }
                if ui
                    .add(flat_btn(
                        rt_bold("Ảnh sau >", 10.5, tp.text_main),
                        tp.bg_input,
                        tp.border_outer,
                        tp.rounding,
                    ))
                    .clicked()
                {
                    next_idx = Some(next);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui
                    .add(flat_btn(
                        rt_bold("Đóng (Esc)", 10.5, tp.header_text),
                        tp.header_bg,
                        tp.border_outer,
                        tp.rounding,
                    ))
                    .clicked()
                {
                    app.shrine_ui.zoom_image_idx = None;
                }
                if ui
                    .add(flat_btn(
                        RichText::new("Xóa ảnh này").size(10.5).color(tp.accent_neg),
                        tp.bg_neg,
                        tp.accent_neg.linear_multiply(0.55),
                        tp.rounding,
                    ))
                    .clicked()
                {
                    delete_cur = true;
                }
            });
        });
    });

    if !open {
        app.shrine_ui.zoom_image_idx = None;
        app.shrine_ui.zoom_tex_cache = None;
    } else if delete_cur {
        app.shrine_ui.remove_pending_image(zidx);
    } else if let Some(ni) = next_idx {
        app.shrine_ui.zoom_image_idx = Some(ni);
    }
}

fn section_heading(ui: &mut egui::Ui, label: &str, tp: &theme::ThemePalette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(rt_bold(label, 11.0, tp.canvas_text));
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(10.0), 1.0), Sense::hover());
        ui.painter().rect_filled(r, Rounding::ZERO, tp.canvas_text_muted.linear_multiply(0.35));
    });
}
