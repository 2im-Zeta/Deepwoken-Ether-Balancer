#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bg_media;
mod builder_fetch;
mod card_export;
mod equipment;
mod model;
mod overlay;
mod progress;
mod shrine;
mod theme;
mod ui;
mod updater;
mod wiki_gif;

use ui::{modals, modals::ModModalState, AppTab, WikiSelection};

use eframe::egui::{
    self, Align, Align2, Color32, ComboBox, DragValue, FontData, FontDefinitions, FontFamily,
    FontId, Frame, Key, Layout, Margin, Order, Pos2, Rect, RichText, Rounding, ScrollArea, Sense,
    Shape, Slider, Stroke, TextEdit, Vec2, Window,
};
use model::{
    gem_def, load_mantras, load_presets_checked, modifier_tier, save_presets, short_mod_name,
    verify_mantras, BuildState, CostLevel, ItemState, Mantra, PresetEntry, ViewMode, GEMS,
    MODIFIERS, OUTFIT_OPTIONS, SPARKS,
};
use std::collections::BTreeMap;
use std::cell::Cell;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::{BgFit, ThemeConfig, ThemePalette, PRESETS as THEME_PRESETS};
use updater::{ReleaseInfo, UpdateEvent, UpdateUiState, APP_VERSION, REPO_SLUG};

thread_local! {
    static ACTIVE_PAL: Cell<ThemePalette> = Cell::new(ThemeConfig::default().palette(false));
}

fn pal() -> ThemePalette {
    ACTIVE_PAL.with(|c| c.get())
}

const SCRIM: Color32 = Color32::from_rgba_premultiplied(8, 12, 10, 175);
const WIKI_HOVER_DEBOUNCE: Duration = Duration::from_millis(125);

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(v_key: i32) -> i16;
}

#[cfg(windows)]
fn is_ctrl_v_down() -> bool {
    const VK_CONTROL: i32 = 0x11;
    const VK_V: i32 = 0x56;
    // SAFETY: GetAsyncKeyState is a stateless Win32 query taking a virtual-key code.
    unsafe { GetAsyncKeyState(VK_CONTROL) < 0 && GetAsyncKeyState(VK_V) < 0 }
}

#[cfg(not(windows))]
fn is_ctrl_v_down() -> bool {
    false
}

const FONT_BOLD_NAME: &str = "bold";

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_BOLD_NAME.into()))
}

fn rt_bold(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(bold_font(size)).color(color)
}

fn log_line(msg: &str) {
    let _ = writeln!(io::stdout(), "{}", msg);
    let _ = io::stdout().flush();
}

#[derive(Clone, Copy)]
enum IconKind {
    Diamond,
    Bolt,
    Lightbulb,
    Gem,
    Box,
    Search,
    Update,
}

fn paint_icon(painter: &egui::Painter, rect: Rect, kind: IconKind, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.42;
    let stroke = Stroke::new(1.5_f32, color);
    match kind {
        IconKind::Diamond => {
            let pts = vec![
                Pos2::new(c.x, c.y - r),
                Pos2::new(c.x + r, c.y),
                Pos2::new(c.x, c.y + r),
                Pos2::new(c.x - r, c.y),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Bolt => {
            let pts = vec![
                Pos2::new(c.x + r * 0.15, c.y - r),
                Pos2::new(c.x - r * 0.55, c.y + r * 0.12),
                Pos2::new(c.x + r * 0.05, c.y + r * 0.12),
                Pos2::new(c.x - r * 0.15, c.y + r),
                Pos2::new(c.x + r * 0.55, c.y - r * 0.12),
                Pos2::new(c.x - r * 0.05, c.y - r * 0.12),
            ];
            painter.add(Shape::line(pts, Stroke::new(1.4_f32, color)));
        }
        IconKind::Lightbulb => {
            painter.circle_stroke(Pos2::new(c.x, c.y - r * 0.2), r * 0.55, stroke);
            painter.line_segment(
                [Pos2::new(c.x - r * 0.3, c.y + r * 0.55), Pos2::new(c.x + r * 0.3, c.y + r * 0.55)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - r * 0.2, c.y + r * 0.82), Pos2::new(c.x + r * 0.2, c.y + r * 0.82)],
                stroke,
            );
        }
        IconKind::Gem => {
            let pts = vec![
                Pos2::new(c.x - r * 0.55, c.y - r * 0.55),
                Pos2::new(c.x + r * 0.55, c.y - r * 0.55),
                Pos2::new(c.x + r * 0.9, c.y - r * 0.05),
                Pos2::new(c.x, c.y + r * 0.9),
                Pos2::new(c.x - r * 0.9, c.y - r * 0.05),
            ];
            painter.add(Shape::closed_line(pts, stroke));
        }
        IconKind::Box => {
            let br = Rect::from_center_size(c, Vec2::splat(r * 1.65));
            painter.rect_stroke(br, Rounding::same(2.0), stroke);
            painter.line_segment([Pos2::new(br.left(), c.y - r * 0.15), Pos2::new(br.right(), c.y - r * 0.15)], stroke);
            painter.line_segment([Pos2::new(c.x, br.top()), Pos2::new(c.x, c.y - r * 0.15)], stroke);
        }
        IconKind::Search => {
            let sc = Pos2::new(c.x - r * 0.15, c.y - r * 0.15);
            painter.circle_stroke(sc, r * 0.55, stroke);
            painter.line_segment(
                [Pos2::new(sc.x + r * 0.4, sc.y + r * 0.4), Pos2::new(c.x + r * 0.85, c.y + r * 0.85)],
                stroke,
            );
        }
        IconKind::Update => {
            painter.line_segment([Pos2::new(c.x, c.y - r * 0.8), Pos2::new(c.x, c.y + r * 0.45)], stroke);
            painter.line_segment([Pos2::new(c.x - r * 0.48, c.y), Pos2::new(c.x, c.y + r * 0.5)], stroke);
            painter.line_segment([Pos2::new(c.x + r * 0.48, c.y), Pos2::new(c.x, c.y + r * 0.5)], stroke);
            painter.line_segment([Pos2::new(c.x - r * 0.7, c.y + r * 0.82), Pos2::new(c.x + r * 0.7, c.y + r * 0.82)], stroke);
        }
    }
}

fn card_header_with_icon(ui: &mut egui::Ui, icon: IconKind, icon_color: Color32, title: &str) {
    let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    paint_icon(ui.painter(), ir, icon, icon_color);
    ui.label(rt_bold(title, 13.0, pal().text_main));
}

struct TipAction {
    kind: TipActionKind,
    mantra_id: String,
}

enum TipActionKind {
    SetBlueGem,
    TrimOneTier2,
}

struct SmartTip {
    level: u8,
    text: String,
    action: Option<TipAction>,
}

struct BalancerApp {
    mantras: Vec<Mantra>,
    categories: Vec<String>,
    state: BuildState,
    view: ViewMode,
    active_tab: AppTab,
    show_cat_pills: bool,
    category: String,
    type_filter: String,
    search: String,
    focus_search: bool,

    mod_modal: Option<ModModalState>,
    show_presets: bool,
    presets: Vec<PresetEntry>,
    presets_warning: Option<String>,
    preset_name_input: String,
    show_reset_confirm: bool,

    toast: Option<(String, Instant)>,
    last_mats_clipboard: String,

    update_state: UpdateUiState,
    update_rx: Option<Receiver<UpdateEvent>>,
    show_update_modal: bool,
    manual_update_check: bool,

    show_url_modal: bool,
    url_input: String,
    url_loading: bool,
    url_error: Option<String>,
    url_rx: Option<Receiver<Result<String, String>>>,
    show_equip_modal: bool,
    selected_equip_idx: usize,
    show_compare_modal: bool,
    compare_a_idx: usize,
    compare_b_idx: usize,

    show_wiki_sidebar: bool,
    wiki_selection: WikiSelection,
    wiki_preview: Option<WikiSelection>,
    wiki_locked: bool,
    wiki_hover_candidate: Option<(WikiSelection, Instant)>,
    wiki_hover_frame: Option<WikiSelection>,
    wiki_sidebar_hovered: bool,
    wiki_search: String,
    wiki_recent: Vec<WikiSelection>,
    wiki_gif_cache: wiki_gif::WikiGifCache,
    wiki_preview_spark: Option<(String, String)>,
    wiki_auto_load_gif: bool,

    feint_mantra_id: String,
    feint_followup_mode: u8, // 0 = same (A -> A), 1 = other (A -> B), 2 = full combo
    feint_followup_id: String,
    feint_count: u32,
    feint_land_m1: bool,

    theme_cfg: ThemeConfig,
    bg_player: bg_media::BackgroundPlayer,
    bg_init_done: bool,
    show_theme_modal: bool,

    shrine_cfg: shrine::ShrineConfig,
    shrine_ui: ui::shrine::ShrineUiState,
    ctrl_v_was_down: bool,

    show_progress_sidebar: bool,
    progress_state: progress::ProgressState,
    progress_read_stats_rx: Option<Receiver<Result<Vec<String>, String>>>,
    progress_read_stats_loading: bool,
    progress_read_stats_error: Option<String>,
    last_always_on_top: bool,

    overlay: overlay::OverlayHandle,
    available_monitors: Vec<shrine::ocr::MonitorInfo>,
    screen_scan_rx: Option<Receiver<Result<shrine::ocr::ScreenScanResult, String>>>,
    screen_scan_loading: bool,
    screen_scan_error: Option<String>,
    last_scan_matches: Vec<overlay::OverlayMarker>,
}

impl BalancerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_vietnamese_fonts(&cc.egui_ctx);
        let theme_cfg = theme::load_theme();
        let initial_pal = theme_cfg.palette(false);
        ACTIVE_PAL.with(|c| c.set(initial_pal));
        apply_theme(&cc.egui_ctx, &initial_pal);

        let mantras = load_mantras();
        let mut categories = vec!["ALL".to_string()];
        for m in &mantras {
            if !categories.contains(&m.category) {
                categories.push(m.category.clone());
            }
        }
        let (presets, presets_warning) = load_presets_checked();
        let startup_toast = presets_warning.clone().map(|m| (m, Instant::now()));
        let update_rx = Some(updater::spawn_check_thread());

        Self {
            mantras,
            categories,
            state: BuildState::default(),
            view: ViewMode::All,
            active_tab: AppTab::Setup,
            show_cat_pills: true,
            category: "ALL".to_string(),
            type_filter: "ALL".to_string(),
            search: String::new(),
            focus_search: false,
            mod_modal: None,
            show_presets: false,
            presets,
            presets_warning,
            preset_name_input: String::new(),
            show_reset_confirm: false,
            toast: startup_toast,
            last_mats_clipboard: String::new(),
            update_state: UpdateUiState::Checking,
            update_rx,
            show_update_modal: false,
            manual_update_check: false,
            show_url_modal: false,
            url_input: String::new(),
            url_loading: false,
            url_error: None,
            url_rx: None,
            show_equip_modal: false,
            selected_equip_idx: 0,
            show_compare_modal: false,
            compare_a_idx: 0,
            compare_b_idx: 1,
            show_wiki_sidebar: true,
            wiki_selection: WikiSelection::None,
            wiki_preview: None,
            wiki_locked: false,
            wiki_hover_candidate: None,
            wiki_hover_frame: None,
            wiki_sidebar_hovered: false,
            wiki_search: String::new(),
            wiki_recent: Vec::new(),
            wiki_gif_cache: wiki_gif::WikiGifCache::default(),
            wiki_preview_spark: None,
            wiki_auto_load_gif: false,
            feint_mantra_id: String::new(),
            feint_followup_mode: 0,
            feint_followup_id: String::new(),
            feint_count: 1,
            feint_land_m1: false,
            theme_cfg,
            bg_player: bg_media::BackgroundPlayer::default(),
            bg_init_done: false,
            show_theme_modal: false,

            shrine_cfg: shrine::load_config(),
            shrine_ui: ui::shrine::ShrineUiState::default(),
            ctrl_v_was_down: false,

            show_progress_sidebar: false,
            progress_state: progress::load_progress_state(""),
            progress_read_stats_rx: None,
            progress_read_stats_loading: false,
            progress_read_stats_error: None,
            last_always_on_top: false,

            overlay: overlay::OverlayHandle::start(),
            available_monitors: shrine::ocr::list_monitors(),
            screen_scan_rx: None,
            screen_scan_loading: false,
            screen_scan_error: None,
            last_scan_matches: Vec::new(),
        }
    }

    fn push_wiki_recent(&mut self, sel: WikiSelection) {
        if sel == WikiSelection::None {
            return;
        }
        self.wiki_recent.retain(|x| x != &sel);
        self.wiki_recent.insert(0, sel);
        if self.wiki_recent.len() > 6 {
            self.wiki_recent.truncate(6);
        }
    }

    fn active_wiki_selection(&self) -> WikiSelection {
        if self.wiki_locked {
            self.wiki_selection.clone()
        } else {
            self.wiki_preview
                .clone()
                .unwrap_or_else(|| self.wiki_selection.clone())
        }
    }

    fn wiki_is_previewing(&self) -> bool {
        !self.wiki_locked
            && self
                .wiki_preview
                .as_ref()
                .is_some_and(|p| p != &self.wiki_selection)
    }

    fn toggle_wiki_lock(&mut self) {
        if self.wiki_locked {
            self.wiki_locked = false;
        } else {
            if let Some(prev) = self.wiki_preview.take() {
                if prev != WikiSelection::None {
                    self.wiki_selection = prev.clone();
                    self.push_wiki_recent(prev);
                }
            }
            self.wiki_hover_candidate = None;
            if self.wiki_selection != WikiSelection::None {
                self.wiki_locked = true;
            }
        }
    }

    fn note_wiki_hover(&mut self, sel: WikiSelection) {
        if !self.show_wiki_sidebar || self.wiki_locked || sel == WikiSelection::None {
            return;
        }
        // Allow Equipment hover inside Equip Inspector modal; ignore background hover behind other modals.
        if self.mod_modal.is_some()
            || self.show_presets
            || self.show_reset_confirm
            || self.show_update_modal
            || self.show_url_modal
            || self.show_compare_modal
            || self.show_theme_modal
        {
            return;
        }
        if self.wiki_hover_frame.is_none() {
            self.wiki_hover_frame = Some(sel);
        }
    }

    fn finish_wiki_hover(&mut self, ctx: &egui::Context) {
        if !self.show_wiki_sidebar || self.wiki_locked {
            self.wiki_hover_candidate = None;
            self.wiki_preview = None;
            self.wiki_hover_frame = None;
            return;
        }
        let now = Instant::now();
        match self.wiki_hover_frame.take() {
            Some(sel) => {
                if sel == self.wiki_selection {
                    self.wiki_hover_candidate = None;
                    if self.wiki_preview.is_some() {
                        self.wiki_preview = None;
                        ctx.request_repaint();
                    }
                    return;
                }
                if self.wiki_preview.as_ref() == Some(&sel) {
                    self.wiki_hover_candidate = Some((sel, now));
                    return;
                }
                match &self.wiki_hover_candidate {
                    Some((cand, since)) if cand == &sel => {
                        let elapsed = now.saturating_duration_since(*since);
                        if elapsed >= WIKI_HOVER_DEBOUNCE {
                            self.wiki_preview = Some(sel);
                            ctx.request_repaint();
                        } else {
                            ctx.request_repaint_after(WIKI_HOVER_DEBOUNCE.saturating_sub(elapsed));
                        }
                    }
                    _ => {
                        self.wiki_hover_candidate = Some((sel, now));
                        ctx.request_repaint_after(WIKI_HOVER_DEBOUNCE);
                    }
                }
            }
            None => {
                self.wiki_hover_candidate = None;
                // Keep preview active while user moves into the Wiki sidebar to pin or edit mods.
                if !self.wiki_sidebar_hovered && self.wiki_preview.is_some() {
                    self.wiki_preview = None;
                    ctx.request_repaint();
                }
            }
        }
    }

    fn select_wiki_mantra(&mut self, id: &str) {
        let sel = WikiSelection::Mantra(id.to_string());
        self.wiki_selection = sel.clone();
        self.wiki_preview = None;
        self.wiki_hover_candidate = None;
        self.push_wiki_recent(sel);
        self.show_wiki_sidebar = true;
    }

    fn select_wiki_equipment(&mut self, idx: usize) {
        let sel = WikiSelection::Equipment(idx);
        self.wiki_selection = sel.clone();
        self.wiki_preview = None;
        self.wiki_hover_candidate = None;
        self.push_wiki_recent(sel);
        self.show_wiki_sidebar = true;
    }

    fn any_modal_open(&self) -> bool {
        self.mod_modal.is_some()
            || self.show_presets
            || self.show_reset_confirm
            || self.show_update_modal
            || self.show_url_modal
            || self.show_equip_modal
            || self.show_compare_modal
            || self.show_theme_modal
    }

    fn restore_shrine_progress_for_current_build(&mut self) {
        if let Some(prog) = shrine::load_build_progress(&self.state.build_name) {
            if !prog.manual_acquired_talents.is_empty() {
                self.state.manual_acquired_talents = prog.manual_acquired_talents;
            }
            if !prog.scanned_talents.is_empty() {
                self.state.scanned_talents = prog.scanned_talents;
            }
            if prog.current_power > 0 {
                self.state.current_power = prog.current_power.clamp(0, 20);
            }
            if prog.shrine_power > 0 {
                self.state.shrine_power = prog.shrine_power.clamp(1, 20);
            }
        }
    }

    fn persist_shrine_progress(&mut self) {
        let prog = shrine::SavedShrineProgress {
            manual_acquired_talents: self.state.manual_acquired_talents.clone(),
            scanned_talents: self.state.scanned_talents.clone(),
            current_power: self.state.current_power.clamp(0, 20),
            shrine_power: self.state.shrine_power.clamp(1, 20),
        };
        let _ = shrine::save_build_progress(&self.state.build_name, &prog);
    }

    fn poll_shrine_image_loads(&mut self, ctx: &egui::Context) {
        let clip_res = self.shrine_ui.clip_rx.as_ref().map(|rx| rx.try_recv());
        if let Some(res) = clip_res {
            match res {
                Ok(Ok(img)) => {
                    let lbl = img.label.clone();
                    self.shrine_ui.clip_rx = None;
                    self.shrine_ui.img_loading = self.shrine_ui.img_rx.is_some();
                    self.shrine_ui.push_loaded_image(ctx, img);
                    self.show_toast(format!("Đã dán ảnh từ Clipboard ({})", lbl));
                }
                Ok(Err(e)) => {
                    self.shrine_ui.clip_rx = None;
                    self.shrine_ui.img_loading = self.shrine_ui.img_rx.is_some();
                    self.shrine_ui.ocr_error = Some(e);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(60));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.shrine_ui.clip_rx = None;
                    self.shrine_ui.img_loading = self.shrine_ui.img_rx.is_some();
                    self.shrine_ui.ocr_error =
                        Some("Tiến trình đọc ảnh từ Clipboard bị gián đoạn.".to_string());
                }
            }
        }

        let img_res = self.shrine_ui.img_rx.as_ref().map(|rx| rx.try_recv());
        if let Some(res) = img_res {
            match res {
                Ok(batch) => {
                    self.shrine_ui.img_rx = None;
                    self.shrine_ui.img_loading = self.shrine_ui.clip_rx.is_some();
                    let loaded_count = batch.images.len();
                    let err_count = batch.errors.len();
                    for img in batch.images {
                        self.shrine_ui.push_loaded_image(ctx, img);
                    }
                    if !batch.errors.is_empty() {
                        self.shrine_ui.ocr_error = Some(batch.errors.join("\n"));
                    }
                    if loaded_count > 0 && err_count > 0 {
                        self.show_toast(format!(
                            "Đã thêm {} ảnh ({} lỗi)",
                            loaded_count, err_count
                        ));
                    } else if loaded_count > 0 {
                        self.show_toast(format!("Đã thêm {} ảnh để quét OCR", loaded_count));
                    } else if err_count > 0 {
                        self.show_toast(format!("Không thể tải ảnh ({} lỗi)", err_count));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(60));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.shrine_ui.img_rx = None;
                    self.shrine_ui.img_loading = self.shrine_ui.clip_rx.is_some();
                    self.shrine_ui.ocr_error = Some("Tiến trình tải ảnh bị gián đoạn.".to_string());
                }
            }
        }
    }

    fn poll_shrine_ocr(&mut self, ctx: &egui::Context) {
        let Some(ref rx) = self.shrine_ui.ocr_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(names)) => {
                self.shrine_ui.ocr_loading = false;
                self.shrine_ui.ocr_rx = None;
                let valid_incoming = names
                    .iter()
                    .filter(|s| !shrine::normalize_talent_key(s).is_empty())
                    .count();
                let (merged, added) = shrine::comparator::dedupe_scanned_talents(
                    &self.state.scanned_talents,
                    &names,
                    shrine::talents_db(),
                    &self.state.imported_talents,
                    self.shrine_cfg.fuzzy_threshold,
                );
                let skipped = valid_incoming.saturating_sub(added);
                self.state.scanned_talents = merged;
                self.shrine_ui.pending_images.clear();
                self.shrine_ui.zoom_image_idx = None;
                self.shrine_ui.ocr_error = None;
                self.persist_shrine_progress();
                if skipped > 0 {
                    self.show_toast(format!(
                        "Đã quét OCR offline: thêm {} talent mới (bỏ qua {} trùng)!",
                        added, skipped
                    ));
                } else {
                    self.show_toast(format!("Đã quét OCR offline: thêm {} talent mới!", added));
                }
            }
            Ok(Err(e)) => {
                self.shrine_ui.ocr_loading = false;
                self.shrine_ui.ocr_rx = None;
                self.shrine_ui.ocr_error = Some(e);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.shrine_ui.ocr_loading = false;
                self.shrine_ui.ocr_rx = None;
                self.shrine_ui.ocr_error = Some("Tiến trình OCR bị gián đoạn.".to_string());
            }
        }
    }

    fn is_image_paste_active(&self) -> bool {
        self.active_tab == AppTab::Shrine
            || (self.show_progress_sidebar
                && self.progress_state.active_tab == progress::ProgressTab::Live)
    }

    fn start_progress_read_stats(&mut self) {
        if self.progress_read_stats_loading {
            return;
        }
        let imgs: Vec<Vec<u8>> = self
            .shrine_ui
            .pending_images
            .iter()
            .map(|p| p.full_png.clone())
            .collect();
        if imgs.is_empty() {
            self.progress_read_stats_error =
                Some("Hãy dán ảnh bảng chỉ số (Ctrl+V) trước khi bấm Đọc Stats.".to_string());
            return;
        }
        self.progress_read_stats_loading = true;
        self.progress_read_stats_error = None;
        self.progress_read_stats_rx = Some(shrine::ocr::spawn_local_stats_ocr_thread(imgs));
    }

    fn poll_progress_read_stats(&mut self, ctx: &egui::Context) {
        let res = self
            .progress_read_stats_rx
            .as_ref()
            .map(|rx| rx.try_recv());
        let Some(res) = res else {
            return;
        };
        match res {
            Ok(Ok(lines)) => {
                self.progress_read_stats_loading = false;
                self.progress_read_stats_rx = None;
                let (parsed_stats, _other_lines) =
                    progress::parse_ingame_build_text(&lines.join("\n"));
                if parsed_stats.is_empty() {
                    self.progress_read_stats_error = Some(
                        "Không tìm thấy chỉ số hợp lệ trong ảnh OCR. Hãy chụp rõ bảng chỉ số hơn hoặc nhập tay ở tab Me."
                            .to_string(),
                    );
                } else {
                    let count = parsed_stats.len();
                    for (k, v) in parsed_stats {
                        self.progress_state.my_stats.insert(k, v);
                    }
                    self.progress_read_stats_error = None;
                    let _ =
                        progress::save_progress_state(&self.state.build_name, &self.progress_state);
                    self.show_toast(format!("Đã đọc {} chỉ số từ ảnh OCR!", count));
                }
            }
            Ok(Err(e)) => {
                self.progress_read_stats_loading = false;
                self.progress_read_stats_rx = None;
                self.progress_read_stats_error = Some(e);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.progress_read_stats_loading = false;
                self.progress_read_stats_rx = None;
                self.progress_read_stats_error =
                    Some("Tiến trình đọc chỉ số OCR bị gián đoạn.".to_string());
            }
        }
    }

    fn refresh_monitors(&mut self) {
        self.available_monitors = shrine::ocr::list_monitors();
        if self.available_monitors.is_empty()
            || self.progress_state.selected_monitor >= self.available_monitors.len()
        {
            self.progress_state.selected_monitor = 0;
        }
    }

    fn start_screen_scan(&mut self) {
        if self.screen_scan_loading {
            return;
        }
        self.overlay.hide();
        self.screen_scan_error = None;
        self.screen_scan_loading = true;
        let mon_idx = if self.available_monitors.is_empty() {
            0
        } else {
            self.progress_state
                .selected_monitor
                .min(self.available_monitors.len() - 1)
        };
        self.screen_scan_rx = Some(shrine::ocr::spawn_screen_scan_thread(mon_idx));
    }

    fn poll_screen_scan(&mut self, ctx: &egui::Context) {
        let res = self.screen_scan_rx.as_ref().map(|rx| rx.try_recv());
        let Some(res) = res else {
            return;
        };
        match res {
            Ok(Ok(scan)) => {
                self.screen_scan_loading = false;
                self.screen_scan_rx = None;

                let db = shrine::talents_db();
                // Compare BEFORE merging this scan so offered cards still match missing targets.
                let cmp_before = shrine::comparator::compare_talents(
                    &self.state.imported_talents,
                    &self.state.scanned_talents,
                    &self.state.manual_acquired_talents,
                    db,
                    self.state.has_pre_shrine,
                    &self.state.pre_shrine_stats,
                    &self.state.post_shrine_stats,
                    self.state.current_power.clamp(0, 20),
                    self.state.shrine_power.clamp(1, 20),
                    self.shrine_cfg.filter_non_power,
                    self.shrine_cfg.fuzzy_threshold,
                );
                let pre_missing_keys: std::collections::BTreeSet<String> = cmp_before
                    .pre_shrine_missing
                    .iter()
                    .map(|e| e.norm_key.clone())
                    .collect();
                let post_missing_keys: std::collections::BTreeSet<String> = cmp_before
                    .post_shrine_obtainable
                    .iter()
                    .map(|e| e.norm_key.clone())
                    .collect();

                let (merged, added) = shrine::comparator::dedupe_scanned_talents(
                    &self.state.scanned_talents,
                    &scan.raw_names,
                    db,
                    &self.state.imported_talents,
                    self.shrine_cfg.fuzzy_threshold,
                );
                self.state.scanned_talents = merged;
                self.persist_shrine_progress();

                let mut best_by_key: BTreeMap<String, (f64, bool, overlay::OverlayMarker)> =
                    BTreeMap::new();
                for b in &scan.boxes {
                    let Some((canon, score)) = shrine::comparator::fuzzy_match_talent(
                        &b.text,
                        db,
                        &self.state.imported_talents,
                        self.shrine_cfg.fuzzy_threshold,
                    ) else {
                        continue;
                    };
                    let nk = shrine::normalize_talent_key(&canon);
                    if nk.is_empty() {
                        continue;
                    }
                    let (is_pre, kind, badge) = if pre_missing_keys.contains(&nk) {
                        (true, overlay::MarkerKind::BestPreShrine, "PRE-SHRINE TAKE")
                    } else if post_missing_keys.contains(&nk) {
                        (false, overlay::MarkerKind::InBuild, "BUILD")
                    } else {
                        continue;
                    };
                    let replace = best_by_key
                        .get(&nk)
                        .is_none_or(|(prev_score, _, _)| score > *prev_score);
                    if replace {
                        best_by_key.insert(
                            nk,
                            (
                                score,
                                is_pre,
                                overlay::OverlayMarker {
                                    label: canon,
                                    badge: badge.to_string(),
                                    x: b.x,
                                    y: b.y,
                                    w: b.w,
                                    h: b.h,
                                    kind,
                                },
                            ),
                        );
                    }
                }

                let has_pre = best_by_key.values().any(|(_, is_pre, _)| *is_pre);
                let mut markers: Vec<overlay::OverlayMarker> = if has_pre {
                    best_by_key.into_values().map(|(_, _, m)| m).collect()
                } else {
                    let mut entries: Vec<(String, f64, overlay::OverlayMarker)> = best_by_key
                        .into_iter()
                        .map(|(k, (sc, _, m))| (k, sc, m))
                        .collect();
                    if !entries.is_empty() {
                        let rarity_rank = |nk: &str| -> u8 {
                            db.iter()
                                .find(|d| shrine::normalize_talent_key(&d.name) == nk)
                                .map(|d| match d.rarity.trim().to_ascii_lowercase().as_str() {
                                    "advanced" | "legendary" => 3,
                                    "rare" => 2,
                                    "common" => 1,
                                    _ => 0,
                                })
                                .unwrap_or(0)
                        };
                        if let Some(best_idx) = entries
                            .iter()
                            .enumerate()
                            .max_by(|(_, (ka, sa, ma)), (_, (kb, sb, mb))| {
                                rarity_rank(ka)
                                    .cmp(&rarity_rank(kb))
                                    .then_with(|| sa.total_cmp(sb))
                                    .then_with(|| mb.label.cmp(&ma.label))
                            })
                            .map(|(i, _)| i)
                        {
                            if let Some((_, _, m)) = entries.get_mut(best_idx) {
                                m.kind = overlay::MarkerKind::Best;
                                m.badge = "TAKE".to_string();
                            }
                        }
                    }
                    entries.into_iter().map(|(_, _, m)| m).collect()
                };
                markers.sort_by(|a, b| a.y.cmp(&b.y).then_with(|| a.x.cmp(&b.x)));

                let raw_count = scan.raw_names.len();
                let match_count = markers.len();
                self.last_scan_matches = markers.clone();
                if self.progress_state.overlay_enabled && !markers.is_empty() {
                    self.overlay.show_markers(scan.monitor, markers);
                } else if markers.is_empty() {
                    self.overlay.clear();
                } else {
                    self.overlay.hide();
                }

                if match_count == 0 {
                    self.show_toast(format!(
                        "Đã quét {} mục nhưng chưa khớp thẻ build nào đang thiếu.",
                        raw_count
                    ));
                } else {
                    self.show_toast(format!(
                        "Đã quét màn hình: tìm thấy {} thẻ build ({} mới)!",
                        match_count, added
                    ));
                }
            }
            Ok(Err(e)) => {
                self.screen_scan_loading = false;
                self.screen_scan_rx = None;
                self.screen_scan_error = Some(e);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.screen_scan_loading = false;
                self.screen_scan_rx = None;
                self.screen_scan_error =
                    Some("Tiến trình quét màn hình bị gián đoạn.".to_string());
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, Key::F)) {
            self.active_tab = AppTab::Mantras;
            self.focus_search = true;
        }
        let can_paste = ctx.input(|i| i.focused)
            && self.is_image_paste_active()
            && !ctx.wants_keyboard_input()
            && !self.any_modal_open();
        let ctrl_v_down = is_ctrl_v_down();
        if can_paste && ctrl_v_down && !self.ctrl_v_was_down {
            self.shrine_ui.start_clipboard_paste();
        }
        self.ctrl_v_was_down = ctrl_v_down;
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.shrine_ui.zoom_image_idx.is_some() {
                self.shrine_ui.zoom_image_idx = None;
            } else if self.progress_state.stat_popover_power.is_some() {
                self.progress_state.stat_popover_power = None;
            } else if self.show_reset_confirm {
                self.show_reset_confirm = false;
            } else if self.show_theme_modal {
                self.show_theme_modal = false;
            } else if self.show_compare_modal {
                self.show_compare_modal = false;
            } else if self.show_equip_modal {
                self.show_equip_modal = false;
            } else if self.show_url_modal && !self.url_loading {
                self.show_url_modal = false;
            } else if self.mod_modal.is_some() {
                self.mod_modal = None;
            } else if self.show_presets {
                self.show_presets = false;
            } else if self.show_update_modal
                && !matches!(self.update_state, UpdateUiState::Downloading { .. })
            {
                self.show_update_modal = false;
            }
        }
    }

    fn poll_url_fetch(&mut self, ctx: &egui::Context) {
        let Some(ref rx) = self.url_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(json_str)) => {
                self.url_loading = false;
                self.url_rx = None;
                let prev_name = self.state.build_name.clone();
                match self.state.import_builder_json(&json_str, &self.mantras) {
                    Ok((name, matched, total)) => {
                        if !prev_name.eq_ignore_ascii_case(&name) {
                            self.state.manual_acquired_talents.clear();
                            self.state.scanned_talents.clear();
                        }
                        let me = self.state.max_ether();
                        let eq_hp = self
                            .state
                            .equipment_summary
                            .as_ref()
                            .map(|e| e.total_health)
                            .unwrap_or(0);
                        let eq_eth = self
                            .state
                            .equipment_summary
                            .as_ref()
                            .map(|e| e.total_ether)
                            .unwrap_or(0);
                        self.active_tab = AppTab::Mantras;
                        self.view = ViewMode::Selected;
                        self.category = "ALL".to_string();
                        self.restore_shrine_progress_for_current_build();
                        self.progress_state = progress::load_progress_state(&self.state.build_name);
                        self.show_url_modal = false;
                        self.url_error = None;
                        self.show_toast(format!(
                            "Đã tải \"{}\" — {}/{} Mantra ({} E, đồ: +{} HP / +{} E)",
                            name, matched, total, me, eq_hp, eq_eth
                        ));
                    }
                    Err(e) => {
                        self.url_error = Some(e);
                    }
                }
            }
            Ok(Err(e)) => {
                self.url_loading = false;
                self.url_rx = None;
                self.url_error = Some(e);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.url_loading = false;
                self.url_rx = None;
                self.url_error = Some("Tiến trình tải build bị gián đoạn.".to_string());
            }
        }
    }

    fn draw_modal_scrim(&self, ctx: &egui::Context) {
        if !self.any_modal_open() {
            return;
        }
        egui::Area::new("modal_scrim".into())
            .order(Order::Middle)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                let resp = ui.allocate_rect(screen, Sense::click());
                ui.painter().rect_filled(screen, Rounding::ZERO, SCRIM);
                let _ = resp;
            });
    }

    fn start_manual_update_check(&mut self) {
        self.manual_update_check = true;
        self.update_state = UpdateUiState::Checking;
        self.update_rx = Some(updater::spawn_check_thread());
    }

    fn start_update_install(&mut self, info: ReleaseInfo) {
        self.update_state = UpdateUiState::Downloading {
            info: info.clone(),
            done: 0,
            total: None,
        };
        self.update_rx = Some(updater::spawn_install_thread(info));
    }

    fn poll_updater(&mut self, ctx: &egui::Context) {
        let mut finished = false;
        let mut events = Vec::new();
        if let Some(ref rx) = self.update_rx {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }
        for ev in events {
            match ev {
                UpdateEvent::UpToDate(v) => {
                    self.update_state = UpdateUiState::UpToDate(v);
                    if self.manual_update_check {
                        self.show_toast(format!("Bạn đang dùng bản mới nhất (v{}).", APP_VERSION));
                    }
                    finished = true;
                }
                UpdateEvent::Available(info) => {
                    let v = info.version.clone();
                    self.update_state = UpdateUiState::Available(info);
                    self.show_toast(format!("Đã có bản cập nhật mới v{}!", v));
                    finished = true;
                }
                UpdateEvent::CheckError(e) => {
                    if self.manual_update_check {
                        self.update_state = UpdateUiState::Error(e);
                    } else {
                        self.update_state = UpdateUiState::Idle;
                    }
                    finished = true;
                }
                UpdateEvent::Progress(done, total) => {
                    if let UpdateUiState::Downloading { ref info, .. } = self.update_state {
                        self.update_state = UpdateUiState::Downloading {
                            info: info.clone(),
                            done,
                            total,
                        };
                    }
                }
                UpdateEvent::ReadyToRestart => {
                    std::process::exit(0);
                }
                UpdateEvent::InstallError(e) => {
                    self.update_state = UpdateUiState::Error(e);
                    finished = true;
                }
            }
        }
        if finished {
            self.update_rx = None;
        }
        if matches!(
            self.update_state,
            UpdateUiState::Checking | UpdateUiState::Downloading { .. }
        ) {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_secs(3)));
    }

    fn open_mod_modal(&mut self, m: &Mantra) {
        let it = self.state.get_item(m);
        self.mod_modal = Some(ModModalState {
            mantra_id: m.id.clone(),
            temp_mods: it.mods.clone(),
            temp_spark: it.spark.clone(),
        });
    }

    fn open_import_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Chọn file .json từ Deepwoken Builder")
            .add_filter("JSON", &["json"])
            .pick_file()
        else {
            return;
        };
        let Ok(content) = fs::read_to_string(&path) else {
            self.show_toast("Không thể đọc file JSON!");
            return;
        };
        let prev_name = self.state.build_name.clone();
        match self.state.import_builder_json(&content, &self.mantras) {
            Ok((name, matched, total)) => {
                if !prev_name.eq_ignore_ascii_case(&name) {
                    self.state.manual_acquired_talents.clear();
                    self.state.scanned_talents.clear();
                }
                self.active_tab = AppTab::Mantras;
                self.view = ViewMode::Selected;
                self.category = "ALL".to_string();
                self.restore_shrine_progress_for_current_build();
                self.progress_state = progress::load_progress_state(&self.state.build_name);
                let me = self.state.max_ether();
                self.show_toast(format!(
                    "Đã import \"{}\" — {}/{} Mantra ({} E)",
                    name, matched, total, me
                ));
            }
            Err(e) => self.show_toast(e),
        }
    }

    fn draw_toast(&mut self, ctx: &egui::Context) {
        let Some((msg, until)) = self.toast.clone() else {
            return;
        };
        if Instant::now() >= until {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(200));
        egui::Area::new("toast_area".into())
            .order(Order::Tooltip)
            .anchor(Align2::RIGHT_BOTTOM, [-20.0, -20.0])
            .show(ctx, |ui| {
                let tp_toast = pal();
                Frame::none()
                    .fill(tp_toast.header_bg)
                    .stroke(Stroke::new(1.5_f32, tp_toast.accent_pos))
                    .rounding(Rounding::same(tp_toast.rounding))
                    .inner_margin(Margin::symmetric(14.0, 9.0))
                    .show(ui, |ui| {
                        ui.label(rt_bold(msg, 11.5, tp_toast.header_text));
                    });
            });
    }
}

impl eframe::App for BalancerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.bg_init_done {
            self.bg_init_done = true;
            if let Some(pstr) = self.theme_cfg.bg_media_path.clone() {
                let p = Path::new(&pstr);
                if p.is_file() {
                    let _ = self.bg_player.load(
                        ctx,
                        p,
                        self.theme_cfg.bg_fit,
                        self.theme_cfg.video_fps,
                        self.theme_cfg.media_paused,
                    );
                }
            }
        }

        self.bg_player.sync_video_settings(
            self.theme_cfg.media_paused,
            self.theme_cfg.bg_fit,
            self.theme_cfg.video_fps,
        );
        self.bg_player.update_and_paint(
            ctx,
            self.theme_cfg.media_paused,
            self.theme_cfg.bg_fit,
            self.theme_cfg.bg_dim,
        );

        let cur_pal = self.theme_cfg.palette(self.bg_player.has_active_media());
        ACTIVE_PAL.with(|c| c.set(cur_pal));
        apply_theme(ctx, &cur_pal);

        self.poll_updater(ctx);
        self.poll_url_fetch(ctx);
        self.poll_shrine_image_loads(ctx);
        self.poll_shrine_ocr(ctx);
        self.poll_progress_read_stats(ctx);
        self.poll_screen_scan(ctx);
        self.wiki_gif_cache.poll(ctx);
        self.handle_shortcuts(ctx);

        if self.progress_state.popout_on_top != self.last_always_on_top {
            self.last_always_on_top = self.progress_state.popout_on_top;
            let level = if self.progress_state.popout_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
        }

        if self.is_image_paste_active() {
            self.shrine_ui.file_drop_hovered = !ctx.input(|i| i.raw.hovered_files.is_empty());
            let dropped_paths: Vec<std::path::PathBuf> = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect()
            });
            if !dropped_paths.is_empty() {
                self.shrine_ui.start_files_load(dropped_paths);
            }
        } else {
            self.shrine_ui.file_drop_hovered = false;
        }

        self.wiki_hover_frame = None;
        self.wiki_sidebar_hovered = false;

        let metrics = ui::BuildMetrics::compute(self);
        let sel_count = metrics.selected.len();

        let has_media = self.bg_player.has_active_media();
        if !has_media {
            let bg_painter = ctx.layer_painter(egui::LayerId::background());
            let screen = ctx.screen_rect();
            bg_painter.rect_filled(screen, Rounding::ZERO, cur_pal.bg_app);
            theme::paint_canvas_texture(&bg_painter, screen, ctx, false);
        }
        let panel_canvas_fill = if has_media { cur_pal.bg_app } else { Color32::TRANSPARENT };

        // 1) Optional Right Quick Wiki Inspector or Progress Sidebar (toggleable, mutually exclusive)
        if self.show_wiki_sidebar {
            let sr = egui::SidePanel::right("wiki_sidebar")
                .resizable(true)
                .default_width(292.0)
                .width_range(248.0..=360.0)
                .frame(
                    Frame::none()
                        .fill(cur_pal.bg_panel)
                        .stroke(Stroke::new(1.0_f32, cur_pal.border_outer))
                        .inner_margin(Margin::same(10.0)),
                )
                .show(ctx, |ui| ui::draw_wiki_sidebar(self, ui));
            self.wiki_sidebar_hovered =
                ctx.pointer_hover_pos().is_some_and(|p| sr.response.rect.contains(p));
        } else if self.show_progress_sidebar {
            egui::SidePanel::right("progress_sidebar")
                .resizable(true)
                .default_width(396.0)
                .width_range(340.0..=520.0)
                .frame(
                    Frame::none()
                        .fill(cur_pal.bg_panel)
                        .stroke(Stroke::new(1.0_f32, cur_pal.border_outer))
                        .inner_margin(Margin::same(10.0)),
                )
                .show(ctx, |ui| ui::progress::draw_sidebar(self, ui));
        }

        // 2) Parchment Double-Border Header (Build Name + Action Strip + Row 2 Quick Metrics)
        egui::TopBottomPanel::top("header")
            .frame(
                Frame::none()
                    .fill(panel_canvas_fill)
                    .inner_margin(Margin::symmetric(14.0, 10.0)),
            )
            .show(ctx, |ui| ui::draw_header(self, ui, &metrics));

        // 3) Full-Width Connected 4-Tab Bar (Setup | Mantras | Simulator | Summary)
        egui::TopBottomPanel::top("tab_bar")
            .frame(
                Frame::none()
                    .fill(panel_canvas_fill)
                    .inner_margin(Margin {
                        left: 14.0,
                        right: 14.0,
                        top: 0.0,
                        bottom: 0.0,
                    }),
            )
            .show(ctx, |ui| ui::draw_tab_bar(self, ui, sel_count));

        // 4) Spacious Outer-Canvas Workspace
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(panel_canvas_fill)
                    .inner_margin(Margin::symmetric(14.0, 12.0)),
            )
            .show(ctx, |ui| match self.active_tab {
                AppTab::Setup => ui::setup::draw(self, ui, &metrics),
                AppTab::Mantras => ui::mantras::draw(self, ui),
                AppTab::Simulator => ui::simulator::draw(self, ui, &metrics),
                AppTab::Summary => ui::summary::draw(self, ui, &metrics),
                AppTab::Shrine => ui::shrine::draw(self, ui),
            });

        self.draw_modal_scrim(ctx);
        modals::draw_mod_modal(self, ctx);
        modals::draw_presets_modal(self, ctx);
        ui::compare::draw_modal(self, ctx);
        modals::draw_reset_modal(self, ctx);
        modals::draw_update_modal(self, ctx);
        modals::draw_url_modal(self, ctx);
        modals::draw_equip_modal(self, ctx);
        modals::draw_theme_modal(self, ctx);
        self.finish_wiki_hover(ctx);
        self.draw_toast(ctx);
    }
}

fn draw_wrapped_mat_chips(ui: &mut egui::Ui, entries: &[(String, u32)]) {
    let pairs: Vec<(String, String)> = entries
        .iter()
        .map(|(name, cnt)| (format!("{}x ", cnt), name.clone()))
        .collect();
    draw_wrapped_kv_chips(ui, &pairs);
}

fn draw_wrapped_kv_chips(ui: &mut egui::Ui, entries: &[(String, String)]) {
    let font_cnt = bold_font(11.0);
    let font_nm = FontId::proportional(11.0);
    let pad_x = 8.0;
    let pad_y = 4.0;
    let gap_x = 6.0;
    let gap_y = 6.0;
    let max_w = ui.available_width().max(80.0);

    struct ChipGalley {
        g_cnt: Arc<egui::Galley>,
        g_nm: Arc<egui::Galley>,
        w: f32,
        h: f32,
    }

    let mut rows: Vec<Vec<ChipGalley>> = Vec::new();
    let mut cur_row: Vec<ChipGalley> = Vec::new();
    let mut cur_w = 0.0_f32;

    let tp = pal();
    for (prefix, name) in entries {
        let sep = if prefix.ends_with(' ') { "" } else { " " };
        let g_cnt = ui
            .painter()
            .layout_no_wrap(format!("{}{}", prefix, sep), font_cnt.clone(), tp.accent_pos);
        let g_nm = ui
            .painter()
            .layout_no_wrap(name.clone(), font_nm.clone(), tp.text_main);
        let chip_w = g_cnt.size().x + g_nm.size().x + pad_x * 2.0;
        let chip_h = g_cnt.size().y.max(g_nm.size().y) + pad_y * 2.0;

        let needed = if cur_row.is_empty() { chip_w } else { gap_x + chip_w };
        if !cur_row.is_empty() && cur_w + needed > max_w {
            rows.push(cur_row);
            cur_row = vec![ChipGalley { g_cnt, g_nm, w: chip_w, h: chip_h }];
            cur_w = chip_w;
        } else {
            cur_row.push(ChipGalley { g_cnt, g_nm, w: chip_w, h: chip_h });
            cur_w += needed;
        }
    }
    if !cur_row.is_empty() {
        rows.push(cur_row);
    }

    for (ri, row) in rows.iter().enumerate() {
        let row_h = row.iter().map(|c| c.h).fold(22.0_f32, f32::max);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(max_w, row_h), Sense::hover());
        let mut x = rect.left();
        let p = ui.painter();
        for chip in row {
            let crect = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(chip.w, chip.h));
            p.rect_filled(crect, Rounding::same(tp.rounding), tp.bg_input);
            p.rect_stroke(crect, Rounding::same(tp.rounding), Stroke::new(1.0_f32, tp.border_inner));
            let cx = crect.left() + pad_x;
            let cy = crect.top() + pad_y;
            p.galley(Pos2::new(cx, cy), Arc::clone(&chip.g_cnt), tp.accent_pos);
            p.galley(Pos2::new(cx + chip.g_cnt.size().x, cy), Arc::clone(&chip.g_nm), tp.text_main);
            x += chip.w + gap_x;
        }
        if ri + 1 < rows.len() {
            ui.add_space(gap_y - ui.spacing().item_spacing.y.min(gap_y));
        }
    }
}

fn kpi_box(ui: &mut egui::Ui, label: &str, value: String, color: Color32) {
    let tp = pal();
    Frame::none()
        .fill(tp.bg_input)
        .stroke(Stroke::new(1.0_f32, tp.border_inner))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.set_min_width(110.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(label).size(10.0).color(tp.text_muted));
                ui.label(rt_bold(value, 15.5, color));
            });
        });
}

fn stat_drag(
    ui: &mut egui::Ui,
    label: &str,
    val: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    w: f32,
) {
    let tp = pal();
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(RichText::new(label).size(10.5).color(tp.text_muted));
        ui.add_sized([w, 24.0], DragValue::new(val).range(range));
    });
}

fn view_tab(ui: &mut egui::Ui, cur: &mut ViewMode, target: ViewMode, label: String) {
    let tp = pal();
    let active = *cur == target;
    let btn = egui::Button::new(if active {
        rt_bold(label, 11.0, tp.header_text)
    } else {
        RichText::new(label).size(11.0).color(tp.text_main)
    })
    .fill(if active { tp.header_bg } else { tp.bg_input })
    .stroke(Stroke::new(
        1.0_f32,
        if active { tp.border_outer } else { tp.border_inner },
    ))
    .rounding(Rounding::same(tp.rounding))
    .min_size(Vec2::new(0.0, 26.0));
    if ui.add(btn).clicked() {
        *cur = target;
    }
}

fn install_vietnamese_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let regular_candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
    ];
    let bold_candidates = [
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\arialbd.ttf",
        r"C:\Windows\Fonts\tahomabd.ttf",
    ];

    let mut reg_loaded = false;
    for path in regular_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts.font_data.insert("vn_ui".to_owned(), FontData::from_owned(bytes));
            fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "vn_ui".to_owned());
            fonts.families.entry(FontFamily::Monospace).or_default().push("vn_ui".to_owned());
            reg_loaded = true;
            break;
        }
    }

    let mut bold_loaded = false;
    for path in bold_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts.font_data.insert("vn_ui_bold".to_owned(), FontData::from_owned(bytes));
            let mut list = vec!["vn_ui_bold".to_owned()];
            if reg_loaded {
                list.push("vn_ui".to_owned());
            }
            fonts.families.insert(FontFamily::Name(FONT_BOLD_NAME.into()), list);
            bold_loaded = true;
            break;
        }
    }
    if !bold_loaded {
        let fallback = if reg_loaded {
            vec!["vn_ui".to_owned()]
        } else {
            fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default()
        };
        fonts.families.insert(FontFamily::Name(FONT_BOLD_NAME.into()), fallback);
    }

    ctx.set_fonts(fonts);
}

fn apply_theme(ctx: &egui::Context, tp: &ThemePalette) {
    let mut style = (*ctx.style()).clone();
    style.spacing.button_padding = Vec2::new(9.0, 4.0);
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    let r = Rounding::same(tp.rounding);
    let mut v = if tp.is_light_cards {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.panel_fill = tp.bg_app;
    v.window_fill = tp.bg_panel_solid;
    v.extreme_bg_color = tp.bg_input;
    v.faint_bg_color = tp.bg_row_alt;
    v.window_stroke = Stroke::new(1.5_f32, tp.border_outer);
    v.window_rounding = r;
    v.menu_rounding = r;
    v.override_text_color = Some(tp.text_main);
    v.widgets.noninteractive.bg_fill = tp.bg_card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, tp.divider);
    v.widgets.noninteractive.rounding = r;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, tp.text_main);
    v.widgets.inactive.bg_fill = tp.bg_input;
    v.widgets.inactive.weak_bg_fill = tp.bg_input;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, tp.border_inner);
    v.widgets.inactive.rounding = r;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, tp.text_main);
    v.widgets.hovered.bg_fill = tp.accent_soft;
    v.widgets.hovered.weak_bg_fill = tp.accent_soft;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, tp.border_outer);
    v.widgets.hovered.rounding = r;
    v.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, tp.text_main);
    v.widgets.active.bg_fill = tp.accent_soft;
    v.widgets.active.weak_bg_fill = tp.accent_soft;
    v.widgets.active.bg_stroke = Stroke::new(1.2_f32, tp.accent_pos);
    v.widgets.active.rounding = r;
    v.widgets.active.fg_stroke = Stroke::new(1.5_f32, tp.text_main);
    v.widgets.open.bg_fill = tp.bg_input;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, tp.border_outer);
    v.widgets.open.rounding = r;
    v.selection.bg_fill = tp.bg_pos;
    v.selection.stroke = Stroke::new(1.0_f32, tp.accent_pos);
    style.visuals = v;
    ctx.set_style(style);
}

fn run_cli_test() -> i32 {
    let mantras = load_mantras();
    if let Err(e) = verify_mantras(&mantras) {
        log_line(&format!("FAIL:{}", e));
        return 1;
    }
    let Some(storm) = mantras.iter().find(|m| m.name == "Storm Blades") else {
        log_line("FAIL:missing Storm Blades");
        return 1;
    };
    let mut s = BuildState::default();
    let mut it = ItemState::from_mantra(storm);
    it.mods.clear();
    it.mods.insert("Stratus Stone".into(), 3);
    it.mods.insert("Cloud Stone".into(), 3);
    it.gem = "Blue".into();
    let c1 = s.calc_cost(&it).final_cost;
    s.neuro = true;
    let c2 = s.calc_cost(&it).final_cost;
    s.im_blue = true;
    let c3 = s.calc_cost(&it).final_cost;
    if (c1, c2, c3) != (105, 92, 67) {
        log_line(&format!("FAIL:math {} {} {}", c1, c2, c3));
        return 1;
    }
    log_line(&format!(
        "OK:native-rust-egui v{} mantras={} storm_blades={}/{}/{} browser=none http=none",
        APP_VERSION,
        mantras.len(),
        c1,
        c2,
        c3
    ));
    0
}

fn main() -> eframe::Result<()> {
    updater::cleanup_old_exe();

    if env::args().skip(1).any(|a| a == "--test") {
        std::process::exit(run_cli_test());
    }
    if env::args().skip(1).any(|a| a == "--check-update") {
        match updater::check_latest_release() {
            Ok(Some(info)) => log_line(&format!("UPDATE_AVAILABLE:{} {}", info.tag_name, info.download_url)),
            Ok(None) => log_line(&format!("UP_TO_DATE:v{}", APP_VERSION)),
            Err(e) => {
                log_line(&format!("CHECK_ERR:{}", e));
                std::process::exit(1);
            }
        }
        std::process::exit(0);
    }

    let args: Vec<String> = env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--import-url") {
        let Some(url) = args.get(pos + 1) else {
            log_line("ERR:missing url");
            std::process::exit(1);
        };
        let mantras = load_mantras();
        let mut s = BuildState::default();
        match builder_fetch::fetch_build_json(url).and_then(|j| s.import_builder_json(&j, &mantras)) {
            Ok((name, matched, total)) => {
                let eq = s.equipment_summary.clone().unwrap_or_default();
                log_line(&format!(
                    "OK_IMPORT name=\"{}\" mantras={}/{} max_ether={:.1} max_tempo={} cha={} int={} erud={} outfit_regen={} neuro={} im_blue={} eq_hp={} eq_ether={} eq_phys={:.0}% eq_elem={:.0}% eq_posture={} eq_sanity={} items={} sets={:?}",
                    name, matched, total, s.max_ether_exact(), s.max_tempo(),
                    s.cha_stat, s.int_stat, s.erud, s.outfit_regen, s.neuro, s.im_blue,
                    eq.total_health, eq.total_ether, eq.total_phys, eq.total_elem,
                    eq.total_posture, eq.total_sanity, eq.items.len(), eq.sets
                ));
                std::process::exit(0);
            }
            Err(e) => {
                log_line(&format!("IMPORT_ERR:{}", e));
                std::process::exit(1);
            }
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(&format!("Zeta Deepwoken Tool v{} — By Zeta (Native Rust)", APP_VERSION))
            .with_inner_size([1920.0, 1080.0])
            .with_min_inner_size([1100.0, 680.0]),
        ..Default::default()
    };

    eframe::run_native(
        "DeepwokenEtherBalancer",
        options,
        Box::new(|cc| Ok(Box::new(BalancerApp::new(cc)))),
    )
}
