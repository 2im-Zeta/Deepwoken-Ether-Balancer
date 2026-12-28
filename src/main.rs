#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bg_media;
mod builder_fetch;
mod equipment;
mod model;
mod theme;
mod updater;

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

// Design Tokens — Obsidian Black & Electric Blue Dark Mode (WCAG AA >= 4.5:1 verified)
const BG_APP: Color32 = Color32::from_rgb(6, 8, 13);            // #06080D Obsidian Black
const BG_CARD: Color32 = Color32::from_rgb(13, 18, 29);         // #0D121D Carbon Obsidian
const BG_INPUT: Color32 = Color32::from_rgb(20, 28, 44);        // #141C2C Elevated Input
const BORDER: Color32 = Color32::from_rgb(30, 46, 74);          // #1E2E4A Dark Blue Hairline
const BORDER_STRONG: Color32 = Color32::from_rgb(50, 84, 142);  // #32548E Blue Focus Border
const SCRIM: Color32 = Color32::from_rgba_premultiplied(2, 4, 9, 190);

const TEXT_MAIN: Color32 = Color32::from_rgb(238, 244, 255);    // #EEF4FF (16.96:1 on BG_CARD)
const TEXT_MUTED: Color32 = Color32::from_rgb(169, 188, 217);   // #A9BCD9 (9.70:1 on BG_CARD)
const TEXT_DIM: Color32 = Color32::from_rgb(135, 158, 191);     // #879EBF (6.84:1 on BG_CARD)

const ACCENT_CYAN: Color32 = Color32::from_rgb(96, 165, 250);      // #60A5FA Electric Blue (7.37:1)
const ACCENT_CYAN_SOFT: Color32 = Color32::from_rgb(14, 36, 71);   // #0E2447 Deep Blue Tint
const ACCENT_INDIGO: Color32 = Color32::from_rgb(59, 130, 246);    // #3B82F6 Royal Blue (5.09:1)
const ACCENT_GREEN: Color32 = Color32::from_rgb(52, 211, 153);
const BG_GREEN: Color32 = Color32::from_rgb(11, 43, 34);
const ACCENT_AMBER: Color32 = Color32::from_rgb(251, 191, 36);
const BG_AMBER: Color32 = Color32::from_rgb(46, 32, 9);
const ACCENT_ROSE: Color32 = Color32::from_rgb(251, 113, 133);
const BG_ROSE: Color32 = Color32::from_rgb(51, 18, 28);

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
    ui.label(rt_bold(title, 13.0, TEXT_MAIN));
}

struct ModModalState {
    mantra_id: String,
    temp_mods: BTreeMap<String, u32>,
    temp_spark: String,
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

    feint_mantra_id: String,
    feint_followup_mode: u8, // 0 = same (A -> A), 1 = other (A -> B), 2 = full combo
    feint_followup_id: String,
    feint_count: u32,
    feint_land_m1: bool,

    theme_cfg: ThemeConfig,
    bg_player: bg_media::BackgroundPlayer,
    bg_init_done: bool,
    show_theme_modal: bool,
}

impl BalancerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_vietnamese_fonts(&cc.egui_ctx);
        let theme_cfg = theme::load_theme();
        let initial_pal = theme_cfg.palette(false);
        ACTIVE_PAL.with(|c| c.set(initial_pal));
        apply_dark_theme(&cc.egui_ctx, &initial_pal);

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
            feint_mantra_id: String::new(),
            feint_followup_mode: 0,
            feint_followup_id: String::new(),
            feint_count: 1,
            feint_land_m1: false,
            theme_cfg,
            bg_player: bg_media::BackgroundPlayer::default(),
            bg_init_done: false,
            show_theme_modal: false,
        }
    }

    fn any_modal_open(&self) -> bool {
        self.mod_modal.is_some()
            || self.show_presets
            || self.show_reset_confirm
            || self.show_update_modal
            || self.show_url_modal
            || self.show_equip_modal
            || self.show_theme_modal
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, Key::F)) {
            self.focus_search = true;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.show_reset_confirm {
                self.show_reset_confirm = false;
            } else if self.show_theme_modal {
                self.show_theme_modal = false;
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
                match self.state.import_builder_json(&json_str, &self.mantras) {
                    Ok((name, matched, total)) => {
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
                        self.view = ViewMode::Selected;
                        self.category = "ALL".to_string();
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
        match self.state.import_builder_json(&content, &self.mantras) {
            Ok((name, matched, total)) => {
                self.view = ViewMode::Selected;
                self.category = "ALL".to_string();
                let me = self.state.max_ether();
                self.show_toast(format!(
                    "Đã import \"{}\" — {}/{} Mantra ({} E)",
                    name, matched, total, me
                ));
            }
            Err(e) => self.show_toast(e),
        }
    }

    fn draw_topbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            // Brand emblem (crisp vector diamond inside rounded square)
            let tp = pal();
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, Rounding::same(10.0), tp.accent_soft);
            p.rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.5_f32, tp.accent));
            paint_icon(p, rect.shrink(6.0), IconKind::Diamond, tp.accent);

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(rt_bold("ETHER BALANCER", 16.5, TEXT_MAIN));
                    Frame::none()
                        .fill(tp.accent_soft)
                        .stroke(Stroke::new(1.0_f32, tp.accent.linear_multiply(0.55)))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(7.0, 2.0))
                        .show(ui, |ui| {
                            ui.label(rt_bold("BY ZETA", 10.0, tp.accent));
                        });
                    Frame::none()
                        .fill(tp.bg_input)
                        .stroke(Stroke::new(1.0_f32, tp.border))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            ui.label(rt_bold("RUST NATIVE", 9.5, TEXT_MUTED));
                        });
                });
                ui.label(
                    RichText::new("Cân bằng Modifier, Deep Gem & Tempo theo từng build Deepwoken (244 Mantra)")
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                // Ghost action
                let reset_btn = egui::Button::new(RichText::new("Reset").size(12.0).color(TEXT_MUTED))
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(6.0))
                    .min_size(Vec2::new(0.0, 28.0));
                if ui
                    .add(reset_btn)
                    .on_hover_text("Xóa chọn tất cả Mantra và đưa Modifier về mặc định")
                    .clicked()
                {
                    self.show_reset_confirm = true;
                }

                // Version / Auto-update pill
                let has_update = matches!(self.update_state, UpdateUiState::Available(_));
                let upd_label = match &self.update_state {
                    UpdateUiState::Available(info) => format!("● v{} mới", info.version),
                    UpdateUiState::Downloading { .. } => "Đang tải...".to_string(),
                    _ => format!("v{}", APP_VERSION),
                };
                let upd_btn = egui::Button::new(rt_bold(
                    upd_label,
                    11.5,
                    if has_update { BG_APP } else { TEXT_MUTED },
                ))
                .fill(if has_update { ACCENT_GREEN } else { BG_INPUT })
                .stroke(Stroke::new(
                    1.0_f32,
                    if has_update { ACCENT_GREEN } else { BORDER_STRONG },
                ))
                .rounding(Rounding::same(6.0))
                .min_size(Vec2::new(0.0, 28.0));
                if ui
                    .add(upd_btn)
                    .on_hover_text("Kiểm tra cập nhật từ GitHub Releases")
                    .clicked()
                {
                    self.show_update_modal = true;
                    if matches!(
                        self.update_state,
                        UpdateUiState::Idle | UpdateUiState::UpToDate(_) | UpdateUiState::Error(_)
                    ) {
                        self.start_manual_update_check();
                    }
                }

                // Secondary actions
                let tp = pal();
                if ui
                    .add(
                        egui::Button::new(RichText::new("● Theme").size(12.0).color(tp.accent))
                            .fill(tp.accent_soft)
                            .stroke(Stroke::new(1.0_f32, tp.accent.linear_multiply(0.55)))
                            .rounding(Rounding::same(6.0))
                            .min_size(Vec2::new(0.0, 28.0)),
                    )
                    .on_hover_text("Tùy chỉnh màu sắc giao diện, hình nền, GIF hoặc Video")
                    .clicked()
                {
                    self.bg_player.ffmpeg_available = bg_media::find_ffmpeg().is_some();
                    self.show_theme_modal = true;
                }

                if ui
                    .add(
                        egui::Button::new(RichText::new("Presets").size(12.0).color(TEXT_MAIN))
                            .fill(tp.bg_input)
                            .stroke(Stroke::new(1.0_f32, tp.border_strong))
                            .rounding(Rounding::same(6.0))
                            .min_size(Vec2::new(0.0, 28.0)),
                    )
                    .clicked()
                {
                    let (list, warn) = load_presets_checked();
                    self.presets = list;
                    if warn.is_some() {
                        self.presets_warning = warn;
                    }
                    self.preset_name_input = self.state.build_name.clone();
                    self.show_presets = true;
                }

                // Primary CTA
                let auto_btn = egui::Button::new(rt_bold("Auto-Tune", 12.0, Color32::from_rgb(5, 8, 15)))
                    .fill(tp.accent)
                    .stroke(Stroke::NONE)
                    .rounding(Rounding::same(6.0))
                    .min_size(Vec2::new(0.0, 28.0));
                if ui
                    .add(auto_btn)
                    .on_hover_text("Tối ưu Mod & Gem theo Max Ether (giữ Warped Blue khi bơi & ưu tiên Bloodless hồi HP cao)")
                    .clicked()
                {
                    match self.state.auto_tune(&self.mantras) {
                        Ok(rep) => {
                            let delta = format!(
                                "đổi {} gem, cắt {} mod",
                                rep.gems_changed, rep.mods_trimmed
                            );
                            if rep.reached_target {
                                if rep.protected_bloodless > 0 {
                                    self.show_toast(format!(
                                        "Đã Auto-Tune đạt mục tiêu! ({} / {} E • {} • giữ {} Bloodless)",
                                        rep.combo_cost, rep.combo_budget, delta, rep.protected_bloodless
                                    ));
                                } else {
                                    self.show_toast(format!(
                                        "Đã Auto-Tune đạt mục tiêu! (Combo {} / {} E • {})",
                                        rep.combo_cost, rep.combo_budget, delta
                                    ));
                                }
                            } else {
                                self.show_toast(format!(
                                    "Chưa đạt mục tiêu: Combo {} / {} E, {}/{} chiêu nặng ({} — đã hết mod/gem để hạ).",
                                    rep.combo_cost, rep.combo_budget, rep.heavy_count, rep.heavy_limit, delta
                                ));
                            }
                        }
                        Err(msg) => self.show_toast(msg),
                    }
                }

                if ui
                    .add(
                        egui::Button::new(RichText::new("Import .json").size(12.0).color(TEXT_MAIN))
                            .fill(BG_INPUT)
                            .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                            .rounding(Rounding::same(6.0))
                            .min_size(Vec2::new(0.0, 28.0)),
                    )
                    .on_hover_text("Mở file .json xuất từ Deepwoken Builder")
                    .clicked()
                {
                    self.open_import_dialog();
                }

                if ui
                    .add(
                        egui::Button::new(rt_bold("Link Builder", 12.0, ACCENT_CYAN))
                            .fill(ACCENT_CYAN_SOFT)
                            .stroke(Stroke::new(1.0_f32, ACCENT_CYAN.linear_multiply(0.65)))
                            .rounding(Rounding::same(6.0))
                            .min_size(Vec2::new(0.0, 28.0)),
                    )
                    .on_hover_text("Nhập build trực tiếp từ link https://deepwoken.co/builder?id=...")
                    .clicked()
                {
                    self.url_error = None;
                    self.show_url_modal = true;
                }

                ui.add_sized(
                    [156.0, 28.0],
                    TextEdit::singleline(&mut self.state.build_name)
                        .hint_text("Tên build...")
                        .margin(Margin::symmetric(8.0, 5.0)),
                );
            });
        });
    }

    fn draw_config_strip(&mut self, ui: &mut egui::Ui) {
        let max_ether = self.state.max_ether();
        let max_tempo = self.state.max_tempo();
        let reserve = self.state.reserve();
        let combo_budget = self.state.combo_budget();

        if self.state.tempo > max_tempo {
            self.state.tempo = max_tempo;
        }

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(12.0, 6.0);

            stat_drag(ui, "INT", &mut self.state.int_stat, 0..=100, 46.0);
            stat_drag(ui, "CHA", &mut self.state.cha_stat, 0..=100, 46.0);
            stat_drag(ui, "WLP", &mut self.state.wlp_stat, 0..=100, 46.0);
            stat_drag(ui, "Erud", &mut self.state.erud, 0..=6, 40.0);
            stat_drag(ui, "Equip E", &mut self.state.equip_ether, 0..=400, 50.0);
            stat_drag(ui, "Sanity→E", &mut self.state.equip_sanity, 0..=200, 50.0);

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(RichText::new("Outfit Regen").size(10.5).color(TEXT_DIM));
                let cur_label = OUTFIT_OPTIONS
                    .iter()
                    .find(|(_, v)| *v == self.state.outfit_regen)
                    .map(|(l, _)| *l)
                    .unwrap_or("Khác / +0%");
                ComboBox::from_id_salt("outfit_select")
                    .width(185.0)
                    .selected_text(RichText::new(cur_label).size(11.5).color(TEXT_MAIN))
                    .show_ui(ui, |ui| {
                        for &(label, val) in OUTFIT_OPTIONS {
                            ui.selectable_value(&mut self.state.outfit_regen, val, label);
                        }
                    });
            });

            // Vertical divider
            let tp = pal();
            let (dr, _) = ui.allocate_exact_size(Vec2::new(1.0, 36.0), Sense::hover());
            ui.painter().rect_filled(dr, Rounding::ZERO, tp.border);

            // Highlighted Max Ether chip
            Frame::none()
                .fill(tp.accent_soft)
                .stroke(Stroke::new(1.0_f32, tp.accent.linear_multiply(0.6)))
                .rounding(Rounding::same(6.0))
                .inner_margin(Margin::symmetric(10.0, 4.0))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            ui.label(rt_bold("Max Ether", 10.5, tp.accent));
                            let prev_manual = self.state.manual_ether;
                            ui.checkbox(
                                &mut self.state.manual_ether,
                                RichText::new("Tự nhập").size(10.0).color(TEXT_MUTED),
                            );
                            if self.state.manual_ether && !prev_manual {
                                self.state.manual_max_ether = max_ether;
                            }
                        });
                        if self.state.manual_ether {
                            ui.add(
                                DragValue::new(&mut self.state.manual_max_ether)
                                    .range(100..=900)
                                    .suffix(" E"),
                            );
                        } else {
                            let me_exact = self.state.max_ether_exact();
                            let me_txt = if (me_exact - me_exact.round()).abs() > 0.01 {
                                format!("{:.1} E", me_exact)
                            } else {
                                format!("{} E", max_ether)
                            };
                            let breakdown = format!(
                                "Chi tiết Ether (khớp deepwoken.co):\n• Base: +120\n• INT ({} × 2): +{}\n• CHA ({} × 1.5): +{:.1}\n• Erudition ({} × 25): +{}\n• Equip Ether: +{}\n• Sanity pips ({} × 1): +{}\n• Devastating Power: +{}\n→ Tổng: {:.1} E",
                                self.state.int_stat, self.state.int_stat * 2,
                                self.state.cha_stat, self.state.cha_stat as f64 * 1.5,
                                self.state.erud, self.state.erud * 25,
                                self.state.equip_ether,
                                self.state.equip_sanity, self.state.equip_sanity,
                                self.state.devastating_bonus(),
                                me_exact
                            );
                            ui.label(rt_bold(me_txt, 16.0, ACCENT_CYAN)).on_hover_text(breakdown);
                        }
                    });
                });

            readonly_stat(ui, "Max Tempo", format!("{}", max_tempo), TEXT_MAIN);
            readonly_stat(ui, "Dự phòng chạy", format!("{} E", reserve), ACCENT_AMBER);
            readonly_stat(ui, "Ngân sách Combo", format!("{} E", combo_budget), ACCENT_CYAN);
        });

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
            toggle_chip(
                ui,
                &mut self.state.neuro,
                "Neuroplasticity (-20% mod)",
                "Giảm 20% Ether cộng thêm từ Modifier (T1: 10->8, T2: 20->16)",
            );
            toggle_chip(
                ui,
                &mut self.state.im_blue,
                "Bluestone Boots (Blue -45%)",
                "I'm Blue: tăng mức giảm của Blue Gem từ 25% lên 45%",
            );
            toggle_chip(
                ui,
                &mut self.state.swimming,
                "Đang bơi (Warped -50%)",
                "Khi đang bơi, Warped Blue Gem giảm 50% tổng Ether",
            );
            let prev_overload = self.state.overload;
            toggle_chip(
                ui,
                &mut self.state.overload,
                "Neural Overload (Cap 4)",
                "Cho phép tối đa 4 viên cùng loại modifier thay vì 3",
            );
            let over_caps = self.state.over_cap_modifiers(&self.mantras);
            if prev_overload && !self.state.overload && !over_caps.is_empty() {
                self.show_toast(format!(
                    "Có {} chiêu đang gắn 4 viên cùng loại — bấm \"Cắt về 3\" để hạ về giới hạn!",
                    over_caps.len()
                ));
            }
            if !over_caps.is_empty() {
                let clamp_btn = egui::Button::new(rt_bold(
                    format!("{} vượt cap • Cắt về 3", over_caps.len()),
                    10.5,
                    ACCENT_ROSE,
                ))
                .fill(BG_ROSE)
                .stroke(Stroke::new(1.0_f32, ACCENT_ROSE.linear_multiply(0.75)))
                .rounding(Rounding::same(14.0))
                .min_size(Vec2::new(0.0, 24.0));
                let names: String = over_caps
                    .iter()
                    .map(|(_, n, c)| format!("• {} ({} viên)", n, c))
                    .collect::<Vec<_>>()
                    .join("\n");
                if ui
                    .add(clamp_btn)
                    .on_hover_text(format!("Vượt cap modifier:\n{}", names))
                    .clicked()
                {
                    let trimmed = self.state.clamp_modifiers_to_cap();
                    self.show_toast(format!("Đã cắt {} viên modifier vượt giới hạn về 3!", trimmed));
                }
            }
            toggle_chip(
                ui,
                &mut self.state.devastating_power,
                "Devastating Power (+10 E/chiêu)",
                "Pathfinder Arch-Sorcerer: +10 Max Ether mỗi Mantra đang chọn (tối đa +140 E)",
            );
            toggle_chip(
                ui,
                &mut self.state.magical_resolve,
                "Magical Resolve",
                "Khi bị đánh tăng hồi Ether theo Willpower (tối đa ~4.2% Max Ether ở 100 WLP)",
            );
            toggle_chip(
                ui,
                &mut self.state.deficient,
                "Deficient (-20% regen)",
                "Flaw Deficient: làm chậm tốc độ hồi Ether",
            );
            toggle_chip(
                ui,
                &mut self.state.keen_recovery,
                "Keen Recovery (Feint M1)",
                "M1 trúng sau khi feint mantra hoàn 100% Ether (≥55 INT hoàn 200%)",
            );
            toggle_chip(
                ui,
                &mut self.state.ignore_wisp_ether,
                "Bỏ qua Wisp (dùng ngoài combat)",
                "Wisp cast 1 lần ngoài combat rồi hồi Ether ngay nên không tính vào Combo, Chiêu nặng, Auto-Tune hay Feint (vẫn tính trong Nguyên liệu & Devastating Power)",
            );
        });
    }

    fn draw_left_panel(&mut self, ui: &mut egui::Ui) {
        let max_ether = self.state.max_ether();
        let count_all = self.mantras.len();
        let count_sel = self.mantras.iter().filter(|m| self.state.get_item(m).selected).count();
        let count_combo = self
            .mantras
            .iter()
            .filter(|m| {
                let it = self.state.get_item(m);
                it.selected && it.combo
            })
            .count();

        // Toolbar row
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            view_tab(ui, &mut self.view, ViewMode::All, format!("Tất cả ({})", count_all));
            view_tab(ui, &mut self.view, ViewMode::Selected, format!("Trong Build ({})", count_sel));
            view_tab(ui, &mut self.view, ViewMode::Combo, format!("Combo chính ({})", count_combo));

            ui.add_space(6.0);

            // Search box with vector magnifier icon & clear button
            Frame::none()
                .fill(BG_INPUT)
                .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                .rounding(Rounding::same(6.0))
                .inner_margin(Margin::symmetric(8.0, 3.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let (sr, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        paint_icon(ui.painter(), sr, IconKind::Search, TEXT_DIM);
                        let resp = ui.add(
                            TextEdit::singleline(&mut self.search)
                                .hint_text("Tìm Mantra, Mod, Gem... (Ctrl+F)")
                                .frame(false)
                                .desired_width(190.0),
                        );
                        if self.focus_search {
                            resp.request_focus();
                            self.focus_search = false;
                        }
                        if !self.search.is_empty()
                            && ui
                                .add(
                                    egui::Button::new(RichText::new("x").size(11.0).color(TEXT_MUTED))
                                        .frame(false),
                                )
                                .on_hover_text("Xóa từ khóa tìm kiếm")
                                .clicked()
                        {
                            self.search.clear();
                        }
                    });
                });

            ComboBox::from_id_salt("type_filter")
                .width(106.0)
                .selected_text(if self.type_filter == "ALL" {
                    "Mọi loại"
                } else {
                    self.type_filter.as_str()
                })
                .show_ui(ui, |ui| {
                    for (k, lbl) in [
                        ("ALL", "Mọi loại"),
                        ("Combat", "Combat"),
                        ("Mobility", "Mobility"),
                        ("Support", "Support"),
                        ("Wisp", "Wisp"),
                    ] {
                        ui.selectable_value(&mut self.type_filter, k.to_string(), lbl);
                    }
                });

            let has_filter =
                !self.search.is_empty() || self.category != "ALL" || self.type_filter != "ALL";
            if has_filter
                && ui
                    .small_button(RichText::new("Xóa lọc").color(ACCENT_AMBER))
                    .clicked()
            {
                self.search.clear();
                self.category = "ALL".to_string();
                self.type_filter = "ALL".to_string();
            }
        });

        ui.add_space(6.0);

        // Category pills
        ScrollArea::horizontal()
            .id_salt("cat_pills")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for c in &self.categories {
                        let tp = pal();
                        let active = &self.category == c;
                        let label = if c == "ALL" { "Tất cả hệ" } else { c.as_str() };
                        let btn = egui::Button::new(if active {
                            rt_bold(label, 11.5, Color32::from_rgb(5, 8, 15))
                        } else {
                            RichText::new(label).size(11.5).color(TEXT_MUTED)
                        })
                        .fill(if active { tp.accent } else { tp.bg_input })
                        .stroke(Stroke::new(1.0_f32, if active { tp.accent } else { tp.border }))
                        .rounding(Rounding::same(12.0));
                        if ui.add(btn).clicked() {
                            self.category = c.clone();
                        }
                    }
                });
            });

        ui.add_space(8.0);

        // Table Header
        let tp_hdr = pal();
        Frame::none()
            .fill(tp_hdr.bg_card)
            .stroke(Stroke::new(1.0_f32, tp_hdr.border))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    col_hdr(ui, 36.0, "Chọn");
                    col_hdr(ui, 42.0, "Combo");
                    col_hdr(ui, 200.0, "Mantra");
                    col_hdr(ui, 56.0, "Gốc");
                    let rem = (ui.available_width() - 222.0).max(160.0);
                    col_hdr(ui, rem, "Modifiers & Spark");
                    col_hdr(ui, 122.0, "Deep Gem");
                    col_hdr(ui, 92.0, "Chi phí");
                });
            });

        ui.add_space(4.0);

        // Filter indices
        let q = self.search.trim().to_ascii_lowercase();
        let filtered_indices: Vec<usize> = self
            .mantras
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                let it = self.state.get_item(m);
                match self.view {
                    ViewMode::All => {}
                    ViewMode::Selected => {
                        if !it.selected {
                            return false;
                        }
                    }
                    ViewMode::Combo => {
                        if !it.selected || !it.combo {
                            return false;
                        }
                    }
                }
                if self.category != "ALL" && m.category != self.category {
                    return false;
                }
                if self.type_filter != "ALL" && m.mtype != self.type_filter {
                    return false;
                }
                if !q.is_empty() {
                    let hay = format!(
                        "{} {} {} {} {} {}",
                        m.name, m.category, m.mtype, m.recommended_gems, it.gem, m.note
                    )
                    .to_ascii_lowercase();
                    if !hay.contains(&q) {
                        return false;
                    }
                }
                true
            })
            .map(|(i, _)| i)
            .collect();

        if filtered_indices.is_empty() {
            ui.add_space(48.0);
            ui.vertical_centered(|ui| {
                ui.label(rt_bold("Không tìm thấy Mantra phù hợp", 14.0, TEXT_MUTED));
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Thử xóa bộ lọc hoặc chuyển sang tab \"Tất cả\".")
                        .size(12.0)
                        .color(TEXT_DIM),
                );
            });
            return;
        }

        let mut modal_open_idx: Option<usize> = None;
        let row_h = 54.0;
        ScrollArea::vertical()
            .id_salt("mantra_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, row_h, filtered_indices.len(), |ui, range| {
                for pos in range {
                    let idx = filtered_indices[pos];
                    let m = self.mantras[idx].clone();
                    let mut it = self.state.get_item(&m);
                    let mut changed = false;

                    let cost = self.state.calc_cost(&it);
                    let (lvl, lvl_label, pct) = CostLevel::classify(cost.final_cost, max_ether);

                    let tp = pal();
                    let row_bg = if it.selected && it.combo {
                        tp.bg_row_combo
                    } else if it.selected {
                        tp.bg_row_sel
                    } else if pos % 2 == 1 {
                        tp.bg_row_alt
                    } else {
                        tp.bg_panel
                    };
                    let row_stroke = if it.selected && it.combo {
                        Stroke::new(1.0_f32, ACCENT_AMBER.linear_multiply(0.55))
                    } else if it.selected {
                        Stroke::new(1.0_f32, tp.accent.linear_multiply(0.5))
                    } else {
                        Stroke::new(0.5_f32, tp.border.linear_multiply(0.7))
                    };

                    let frame_resp = Frame::none()
                        .fill(row_bg)
                        .stroke(row_stroke)
                        .rounding(Rounding::same(6.0))
                        .inner_margin(Margin::symmetric(10.0, 4.0))
                        .show(ui, |ui| {
                            ui.set_height(row_h - 10.0);
                            ui.horizontal_centered(|ui| {
                                // Select checkbox
                                ui.allocate_ui_with_layout(
                                    Vec2::new(36.0, 36.0),
                                    Layout::centered_and_justified(egui::Direction::LeftToRight),
                                    |ui| {
                                        if ui.checkbox(&mut it.selected, "").changed() {
                                            if !it.selected {
                                                it.combo = false;
                                            }
                                            changed = true;
                                        }
                                    },
                                );

                                // Combo toggle button
                                ui.allocate_ui_with_layout(
                                    Vec2::new(42.0, 30.0),
                                    Layout::centered_and_justified(egui::Direction::LeftToRight),
                                    |ui| {
                                        let on = it.selected && it.combo;
                                        let cbtn = egui::Button::new(rt_bold(
                                            if on { "ON" } else { "OFF" },
                                            10.0,
                                            if on { BG_APP } else { TEXT_DIM },
                                        ))
                                        .fill(if on { ACCENT_AMBER } else { BG_INPUT })
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if on { ACCENT_AMBER } else { BORDER },
                                        ))
                                        .rounding(Rounding::same(5.0))
                                        .min_size(Vec2::new(36.0, 24.0));
                                        if ui
                                            .add(cbtn)
                                            .on_hover_text("Đưa vào vòng Combo chính")
                                            .clicked()
                                        {
                                            it.selected = true;
                                            it.combo = !it.combo;
                                            changed = true;
                                        }
                                    },
                                );

                                // Mantra Name + Meta (strictly clamped to 200px so Base Ether column never shifts!)
                                ui.allocate_ui_with_layout(
                                    Vec2::new(200.0, 40.0),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.set_width(200.0);
                                        ui.set_max_width(200.0);
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        let name_resp = ui.add(
                                            egui::Label::new(rt_bold(
                                                &m.name,
                                                12.5,
                                                if it.selected { Color32::WHITE } else { TEXT_MAIN },
                                            ))
                                            .truncate(),
                                        );
                                        let meta = if m.note.is_empty() {
                                            format!("{}  •  {}", m.category, m.mtype)
                                        } else {
                                            format!("{}  •  {}  •  {}", m.category, m.mtype, m.note)
                                        };
                                        let meta_resp = ui.add(
                                            egui::Label::new(
                                                RichText::new(&meta).size(10.5).color(TEXT_DIM),
                                            )
                                            .truncate(),
                                        );
                                        let tip_text = format!(
                                            "{}\nHệ: {} ({})\nGem gợi ý Sheet: {}{}",
                                            m.name,
                                            m.category,
                                            m.mtype,
                                            if m.recommended_gems.is_empty() {
                                                "—"
                                            } else {
                                                &m.recommended_gems
                                            },
                                            if m.note.is_empty() {
                                                String::new()
                                            } else {
                                                format!("\nGhi chú: {}", m.note)
                                            }
                                        );
                                        name_resp.on_hover_text(&tip_text);
                                        meta_resp.on_hover_text(&tip_text);
                                    },
                                );

                                // Base Ether DragValue
                                ui.allocate_ui_with_layout(
                                    Vec2::new(56.0, 28.0),
                                    Layout::centered_and_justified(egui::Direction::LeftToRight),
                                    |ui| {
                                        if ui
                                            .add(
                                                DragValue::new(&mut it.base_ether)
                                                    .range(0..=200)
                                                    .speed(1),
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                    },
                                );

                                // Modifiers & Spark button
                                let mod_w = (ui.available_width() - 222.0).max(160.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(mod_w, 34.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        let mut parts: Vec<String> = Vec::new();
                                        for (mn, &cnt) in &it.mods {
                                            if cnt > 0 {
                                                let tag = if modifier_tier(mn) == Some(2) {
                                                    "T2"
                                                } else {
                                                    "T1"
                                                };
                                                parts.push(format!("{} {} ({})", cnt, short_mod_name(mn), tag));
                                            }
                                        }
                                        if !it.spark.is_empty() && it.spark != "None" {
                                            parts.push(format!("Spark: {}", it.spark));
                                        }
                                        let has_mods = !parts.is_empty();
                                        let btn_txt = if !has_mods {
                                            "+ Mod / Spark".to_string()
                                        } else {
                                            parts.join("  •  ")
                                        };
                                        let tp_mod = pal();
                                        let mbtn = egui::Button::new(
                                            RichText::new(btn_txt).size(11.0).color(if has_mods {
                                                Color32::from_rgb(219, 234, 254)
                                            } else {
                                                TEXT_DIM
                                            }),
                                        )
                                        .fill(if has_mods {
                                            tp_mod.accent_soft
                                        } else {
                                            tp_mod.bg_input
                                        })
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if has_mods { tp_mod.border_strong } else { tp_mod.border },
                                        ))
                                        .rounding(Rounding::same(5.0))
                                        .truncate();
                                        if ui
                                            .add_sized([mod_w - 6.0, 28.0], mbtn)
                                            .on_hover_text(if has_mods {
                                                parts.join("\n")
                                            } else {
                                                "Bấm để thêm Modifiers & Spark".to_string()
                                            })
                                            .clicked()
                                        {
                                            modal_open_idx = Some(idx);
                                        }
                                    },
                                );

                                // Deep Gem selector with colored diamond dot
                                let gd = gem_def(&it.gem);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(122.0, 28.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        let (gr, _) = ui.allocate_exact_size(Vec2::splat(11.0), Sense::hover());
                                        paint_icon(ui.painter(), gr, IconKind::Diamond, rgb(gd.color));
                                        let gem_resp = ComboBox::from_id_salt(("gem", &m.id))
                                            .width(104.0)
                                            .selected_text(rt_bold(
                                                if it.gem == "None" {
                                                    "— Gem —"
                                                } else {
                                                    &it.gem
                                                },
                                                11.0,
                                                rgb(gd.fg),
                                            ))
                                            .show_ui(ui, |ui| {
                                                for g in GEMS {
                                                    let lbl = if g.name == "None" {
                                                        "— Không Gem —"
                                                    } else {
                                                        g.name
                                                    };
                                                    if ui
                                                        .selectable_value(
                                                            &mut it.gem,
                                                            g.name.to_string(),
                                                            RichText::new(lbl).color(rgb(g.fg)),
                                                        )
                                                        .changed()
                                                    {
                                                        changed = true;
                                                    }
                                                }
                                            });
                                        if let Some(be) = self.state.bloodless_estimate(&m, &it) {
                                            let tip = if be.no_on_hit_wiki {
                                                "Wiki: Chiêu này KHÔNG proc Deep Gem on-hit (nên dùng Blue Gem)".to_string()
                                            } else if !be.can_proc {
                                                "Chiêu hỗ trợ/di chuyển — nên ưu tiên Blue Gem".to_string()
                                            } else {
                                                format!(
                                                    "Bloodless ước tính (Lv.5, 80 stat{}): ~{:.1}/{:.0} HP (-20% dmg)\nBlue tiết kiệm: {} E → {:.2} HP/E{}",
                                                    if self.state.bloodless_gank { ", Gank 2+" } else { "" },
                                                    be.heal_hp,
                                                    be.heal_cap,
                                                    be.blue_save,
                                                    be.hp_per_ether,
                                                    if be.multi { "\n(Multi-hit/AoE: thực tế dễ chạm cap hơn)" } else { "" }
                                                )
                                            };
                                            gem_resp.response.on_hover_text(tip);
                                        }
                                    },
                                );

                                // Cost Badge (Wisp ignored -> muted Out-combat badge)
                                let is_wisp_ignored = self.state.ignore_wisp_ether && m.mtype == "Wisp";
                                let (fg, bg) = if is_wisp_ignored {
                                    (TEXT_MUTED, pal().bg_input)
                                } else {
                                    match lvl {
                                        CostLevel::Light => (ACCENT_GREEN, BG_GREEN),
                                        CostLevel::Mid => (ACCENT_AMBER, BG_AMBER),
                                        CostLevel::Heavy => (ACCENT_ROSE, BG_ROSE),
                                    }
                                };
                                ui.allocate_ui_with_layout(
                                    Vec2::new(92.0, 36.0),
                                    Layout::centered_and_justified(egui::Direction::TopDown),
                                    |ui| {
                                        let badge_resp = Frame::none()
                                            .fill(bg)
                                            .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.55)))
                                            .rounding(Rounding::same(6.0))
                                            .inner_margin(Margin::symmetric(6.0, 3.0))
                                            .show(ui, |ui| {
                                                ui.vertical_centered(|ui| {
                                                    ui.spacing_mut().item_spacing.y = 0.0;
                                                    ui.label(rt_bold(format!("{} E", cost.final_cost), 12.5, fg));
                                                    if is_wisp_ignored {
                                                        ui.label(
                                                            RichText::new("Wisp • ngoài")
                                                                .size(9.5)
                                                                .color(TEXT_DIM),
                                                        );
                                                    } else {
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "{} • {}%",
                                                                lvl_label,
                                                                (pct * 100.0).round() as i32
                                                            ))
                                                            .size(9.5)
                                                            .color(fg),
                                                        );
                                                    }
                                                });
                                            });
                                        if is_wisp_ignored {
                                            badge_resp.response.on_hover_text(
                                                "Wisp chỉ dùng 1 lần ngoài combat rồi hồi Ether ngay nên không tính vào Combo / Chiêu nặng / Auto-Tune. Tắt chip \"Bỏ qua Wisp\" nếu muốn tính.",
                                            );
                                        }
                                    },
                                );
                            });
                        });

                    // Left 3px accent bar for selected/combo rows
                    if it.selected {
                        let r = frame_resp.response.rect;
                        let bar_color = if it.combo { ACCENT_AMBER } else { ACCENT_CYAN };
                        ui.painter().rect_filled(
                            Rect::from_min_max(
                                Pos2::new(r.left() + 1.0, r.top() + 5.0),
                                Pos2::new(r.left() + 4.0, r.bottom() - 5.0),
                            ),
                            Rounding::same(2.0),
                            bar_color,
                        );
                    }

                    if changed {
                        self.state.items.insert(m.id.clone(), it);
                    }
                }
            });

        if let Some(idx) = modal_open_idx {
            let m = self.mantras[idx].clone();
            self.open_mod_modal(&m);
        }
    }

    fn draw_right_dashboard(&mut self, ui: &mut egui::Ui) {
        let max_ether = self.state.max_ether();
        let max_tempo = self.state.max_tempo();
        let reserve = self.state.reserve();
        let combo_budget = self.state.combo_budget();
        let heavy_limit = self.state.heavy_limit();
        let th_light = (max_ether as f64 * 0.15).round() as i32;
        let th_heavy = (max_ether as f64 * 0.25).round() as i32;

        let selected: Vec<Mantra> = self
            .mantras
            .iter()
            .filter(|m| self.state.get_item(m).selected)
            .cloned()
            .collect();
        let all_costs: Vec<(&Mantra, ItemState, model::CostResult)> = selected
            .iter()
            .map(|m| {
                let it = self.state.get_item(m);
                let c = self.state.calc_cost(&it);
                (m, it, c)
            })
            .collect();
        // Combat-relevant costs (skips Wisp when ignore_wisp_ether is ON)
        let costs: Vec<(&Mantra, ItemState, model::CostResult)> = all_costs
            .iter()
            .filter(|(m, _, _)| !(self.state.ignore_wisp_ether && m.mtype == "Wisp"))
            .cloned()
            .collect();
        let combat_selected: Vec<Mantra> = costs.iter().map(|(m, _, _)| (*m).clone()).collect();
        let combo: Vec<Mantra> = combat_selected
            .iter()
            .filter(|m| self.state.get_item(m).combo)
            .cloned()
            .collect();
        let active_combo: Vec<&Mantra> = if !combo.is_empty() {
            combo.iter().collect()
        } else {
            combat_selected.iter().take(4).collect()
        };

        let total_cost: i32 = costs.iter().map(|(_, _, c)| c.final_cost).sum();
        let combo_cost: i32 = active_combo
            .iter()
            .map(|m| self.state.calc_cost(&self.state.get_item(m)).final_cost)
            .sum();
        let avg_cost = if !costs.is_empty() {
            (total_cost as f64 / costs.len() as f64).round() as i32
        } else {
            0
        };
        let heavy_count = costs.iter().filter(|(_, _, c)| c.final_cost > th_heavy).count();
        let ether_left = max_ether - combo_cost;
        let pct_of_max = if max_ether > 0 {
            ((combo_cost as f64 / max_ether as f64) * 100.0).round() as i32
        } else {
            0
        };

        let inner_w = (ui.available_width() - 12.0).max(260.0);
        ScrollArea::vertical()
            .id_salt("dashboard_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                ui.spacing_mut().item_spacing.y = 12.0;

                // 1) Verdict Card
                let (v_color, v_bg, v_title, v_desc) = if selected.is_empty() {
                    (
                        ACCENT_GREEN,
                        BG_CARD,
                        "Chưa chọn Mantra",
                        "Tick chọn Mantra bên trái hoặc bấm Import .json để tự tính theo đúng build của bạn.".to_string(),
                    )
                } else if combat_selected.is_empty() {
                    (
                        TEXT_MUTED,
                        BG_CARD,
                        "Chỉ có Wisp (ngoài combat)",
                        "Wisp đang được bỏ qua vì chỉ cast 1 lần ngoài combat rồi hồi Ether ngay. Chọn thêm Mantra combat/utility hoặc tắt chip \"Bỏ qua Wisp\" để tính Ether.".to_string(),
                    )
                } else if combo_cost > max_ether
                    || heavy_count > heavy_limit + 1
                    || (combo_cost > combo_budget && heavy_count > heavy_limit)
                {
                    (
                        ACCENT_ROSE,
                        Color32::from_rgb(40, 17, 27),
                        "Quá tốn Ether!",
                        format!(
                            "Chuỗi {} tốn {} E (vượt ngân sách {} E sau khi chừa {} E thoát hiểm) và có {} chiêu nặng. Rất dễ cạn Ether sau khi Vent!",
                            if !combo.is_empty() { "combo chính" } else { "4 chiêu đầu" },
                            combo_cost, combo_budget, reserve, heavy_count
                        ),
                    )
                } else if combo_cost > combo_budget || heavy_count >= heavy_limit.max(1) {
                    (
                        ACCENT_AMBER,
                        Color32::from_rgb(40, 30, 13),
                        "Cân bằng (có đột biến)",
                        format!(
                            "Bạn có {}/{} chiêu nặng để tạo đột biến — nhớ giữ Tempo cao & hạn chế xả chiêu nặng ngay sau khi Vent.",
                            heavy_count, heavy_limit
                        ),
                    )
                } else {
                    (
                        ACCENT_GREEN,
                        Color32::from_rgb(13, 38, 33),
                        "Ổn định & tiết kiệm!",
                        format!(
                            "Chuỗi combo chỉ chiếm {}% Max Ether, vẫn dư {} E để cast Mobility hoặc phản công trong gank dài.",
                            pct_of_max, ether_left.max(0)
                        ),
                    )
                };

                card_frame(v_bg, v_color.linear_multiply(0.7)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                        ui.painter().circle_filled(dot_rect.center(), 5.5, v_color);
                        ui.label(rt_bold(v_title, 15.0, v_color));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            Frame::none()
                                .fill(BG_INPUT)
                                .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                                .rounding(Rounding::same(10.0))
                                .inner_margin(Margin::symmetric(8.0, 2.0))
                                .show(ui, |ui| {
                                    ui.label(rt_bold(self.state.tier_label(), 10.5, TEXT_MUTED));
                                });
                        });
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new(v_desc).size(11.5).color(TEXT_MAIN));
                    ui.add_space(10.0);

                    // Gauge labels
                    ui.horizontal(|ui| {
                        ui.label(rt_bold(format!("Combo: {} / {} E", combo_cost, combo_budget), 11.5, TEXT_MAIN));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(rt_bold(format!("{}%", pct_of_max), 12.0, v_color));
                        });
                    });
                    ui.add_space(2.0);

                    // Painted combo gauge with reserve zone
                    let tp_g = pal();
                    let gw = ui.available_width();
                    let (grect, _) = ui.allocate_exact_size(Vec2::new(gw, 16.0), Sense::hover());
                    let gp = ui.painter();
                    gp.rect_filled(grect, Rounding::same(8.0), tp_g.bg_input);
                    gp.rect_stroke(grect, Rounding::same(8.0), Stroke::new(1.0_f32, tp_g.border));
                    let reserve_frac = (reserve as f32 / max_ether.max(1) as f32).clamp(0.0, 0.5);
                    let res_x = grect.right() - grect.width() * reserve_frac;
                    gp.rect_filled(
                        Rect::from_min_max(Pos2::new(res_x, grect.top() + 1.0), Pos2::new(grect.right() - 1.0, grect.bottom() - 1.0)),
                        Rounding::same(7.0),
                        Color32::from_rgb(66, 44, 14),
                    );
                    let fill_frac = (combo_cost as f32 / max_ether.max(1) as f32).clamp(0.0, 1.0);
                    if fill_frac > 0.0 {
                        gp.rect_filled(
                            Rect::from_min_size(
                                Pos2::new(grect.left() + 1.0, grect.top() + 1.0),
                                Vec2::new((grect.width() - 2.0) * fill_frac, grect.height() - 2.0),
                            ),
                            Rounding::same(7.0),
                            v_color,
                        );
                    }
                    gp.line_segment(
                        [Pos2::new(res_x, grect.top() - 2.0), Pos2::new(res_x, grect.bottom() + 2.0)],
                        Stroke::new(2.0_f32, ACCENT_AMBER),
                    );

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("Nhẹ <{}E", th_light)).size(10.5).color(ACCENT_GREEN));
                        ui.label(RichText::new("•").size(10.5).color(TEXT_DIM));
                        ui.label(RichText::new(format!("Vừa {}-{}E", th_light, th_heavy)).size(10.5).color(ACCENT_AMBER));
                        ui.label(RichText::new("•").size(10.5).color(TEXT_DIM));
                        ui.label(RichText::new(format!("Nặng >{}E", th_heavy)).size(10.5).color(ACCENT_ROSE));
                    });

                    ui.add_space(8.0);
                    let kpi_col_w = ((ui.available_width() - 8.0) / 2.0).max(110.0);
                    egui::Grid::new("kpi_grid")
                        .num_columns(2)
                        .spacing([8.0, 8.0])
                        .min_col_width(kpi_col_w)
                        .max_col_width(kpi_col_w)
                        .show(ui, |ui| {
                            kpi_box(
                                ui,
                                "Chiêu nặng",
                                format!("{} / {}", heavy_count, heavy_limit),
                                if heavy_count > heavy_limit { ACCENT_ROSE } else { TEXT_MAIN },
                            );
                            kpi_box(ui, "TB / Chiêu", format!("{} E", avg_cost), TEXT_MAIN);
                            ui.end_row();
                            kpi_box(ui, "Tổng 1 lượt", format!("{} E", total_cost), TEXT_MAIN);
                            kpi_box(
                                ui,
                                "Dự phòng",
                                format!("{} E", ether_left),
                                if ether_left < reserve { ACCENT_ROSE } else { ACCENT_GREEN },
                            );
                            ui.end_row();
                        });
                });

                // 2) Tempo & Vent Simulator
                let regen = self.state.regen_per_sec();
                card_frame(BG_CARD, BORDER).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        card_header_with_icon(ui, IconKind::Bolt, ACCENT_AMBER, "Mô phỏng Tempo & Vent");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let vbtn = egui::Button::new(rt_bold("Vừa Vent (-40)", 11.0, ACCENT_ROSE))
                                .fill(BG_ROSE)
                                .stroke(Stroke::new(1.0_f32, ACCENT_ROSE.linear_multiply(0.65)))
                                .rounding(Rounding::same(5.0));
                            if ui.add(vbtn).clicked() {
                                self.state.tempo = (self.state.tempo - 40).max(0);
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [ui.available_width() - 80.0, 20.0],
                            Slider::new(&mut self.state.tempo, 0..=max_tempo).show_value(false),
                        );
                        ui.label(rt_bold(
                            format!("{} / {}", self.state.tempo, max_tempo),
                            12.0,
                            ACCENT_CYAN,
                        ));
                    });
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Hồi ước tính: ~{:.1} E/s", regen))
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let secs = if combo_cost > 0 {
                                (combo_cost as f64 / regen).ceil() as i32
                            } else {
                                0
                            };
                            ui.label(rt_bold(format!("Hồi đủ Combo: ~{}s", secs), 11.5, TEXT_MAIN));
                        });
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("Tempo Gain: +{}% ({} Erud)", self.state.tempo_gain_pct(), self.state.erud))
                                .size(10.5)
                                .color(ACCENT_GREEN),
                        );
                        if self.state.magical_resolve {
                            let mr_pct = self.state.magical_resolve_pct();
                            let mr_e = self.state.max_ether_exact() * mr_pct / 100.0;
                            ui.label(RichText::new("•").size(10.5).color(TEXT_DIM));
                            ui.label(
                                RichText::new(format!("Magical Resolve: +{:.1}% (~{:.1} E khi bị đánh)", mr_pct, mr_e))
                                    .size(10.5)
                                    .color(ACCENT_CYAN),
                            );
                        }
                    });
                    if self.state.tempo <= 0 {
                        ui.add_space(6.0);
                        Frame::none()
                            .fill(BG_ROSE)
                            .stroke(Stroke::new(1.0_f32, ACCENT_ROSE))
                            .rounding(Rounding::same(6.0))
                            .inner_margin(Margin::same(8.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("Cảnh báo: Chạm 0 Tempo -> hồi Ether tụt xuống 0.5% thanh/s! Chém M1 / parry lấy lại Tempo trước khi xả chiêu nặng.")
                                        .size(11.0)
                                        .color(ACCENT_ROSE),
                                );
                            });
                    }
                });

                // 2b) Feint -> Re-cast / Chain Simulator
                let mut feint_switch_blue: Option<(String, String)> = None;
                card_frame(BG_CARD, BORDER).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        card_header_with_icon(ui, IconKind::Bolt, ACCENT_CYAN, "Mô phỏng Feint -> Cast");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new("Feint = tốn 100% E").size(10.0).color(TEXT_DIM));
                        });
                    });
                    ui.add_space(4.0);

                    if combat_selected.is_empty() {
                        ui.label(
                            RichText::new("Chọn ít nhất 1 Mantra combat/utility bên trái để tính Ether khi feint rồi dùng lại / nối chiêu.")
                                .size(11.0)
                                .color(TEXT_DIM),
                        );
                    } else {
                        // Default A = heaviest combat/non-Wisp mantra
                        if !combat_selected.iter().any(|m| m.id == self.feint_mantra_id) {
                            if let Some((heaviest, _, _)) = costs.iter().max_by_key(|(_, _, c)| c.final_cost) {
                                self.feint_mantra_id = heaviest.id.clone();
                            }
                        }
                        if !combat_selected.iter().any(|m| m.id == self.feint_followup_id) {
                            if let Some(other) = combat_selected.iter().find(|m| m.id != self.feint_mantra_id) {
                                self.feint_followup_id = other.id.clone();
                            } else {
                                self.feint_followup_id = self.feint_mantra_id.clone();
                            }
                        }

                        let a_m = combat_selected.iter().find(|m| m.id == self.feint_mantra_id).unwrap();
                        let a_it = self.state.get_item(a_m);
                        let a_c = self.state.calc_cost(&a_it);

                        // Row 1: Mantra A + Feint count
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Feint:").size(11.0).color(TEXT_MUTED));
                            ComboBox::from_id_salt("feint_mantra_a")
                                .width((ui.available_width() - 106.0).max(110.0))
                                .selected_text(format!("{} ({}E)", a_m.name, a_c.final_cost))
                                .show_ui(ui, |ui| {
                                    for (m, _, c) in &costs {
                                        ui.selectable_value(
                                            &mut self.feint_mantra_id,
                                            m.id.clone(),
                                            format!("{} ({} E)", m.name, c.final_cost),
                                        );
                                    }
                                });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("+").clicked() && self.feint_count < 3 {
                                    self.feint_count += 1;
                                }
                                ui.label(rt_bold(format!("{}x", self.feint_count), 11.5, ACCENT_AMBER));
                                if ui.small_button("-").clicked() && self.feint_count > 1 {
                                    self.feint_count -= 1;
                                }
                            });
                        });

                        // Row 2: Follow-up target
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Rồi dùng:").size(11.0).color(TEXT_MUTED));
                            let mode_lbl = match self.feint_followup_mode {
                                0 => "Lại chính chiêu đó (A→A)",
                                1 => "Chiêu khác (A→B)",
                                _ => "Cả vòng Combo chính",
                            };
                            ComboBox::from_id_salt("feint_mode")
                                .width((ui.available_width() - 8.0).max(140.0))
                                .selected_text(mode_lbl)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.feint_followup_mode, 0, "Lại chính chiêu đó (A→A)");
                                    ui.selectable_value(&mut self.feint_followup_mode, 1, "Chiêu khác (A→B)");
                                    ui.selectable_value(&mut self.feint_followup_mode, 2, "Cả vòng Combo chính");
                                });
                        });

                        let (b_label, b_cost) = if self.feint_followup_mode == 1 {
                            let b_m = combat_selected.iter().find(|m| m.id == self.feint_followup_id).unwrap();
                            let b_c = self.state.calc_cost(&self.state.get_item(b_m)).final_cost;
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Chiêu B:").size(11.0).color(TEXT_MUTED));
                                ComboBox::from_id_salt("feint_mantra_b")
                                    .width((ui.available_width() - 8.0).max(130.0))
                                    .selected_text(format!("{} ({}E)", b_m.name, b_c))
                                    .show_ui(ui, |ui| {
                                        for (m, _, c) in &costs {
                                            ui.selectable_value(
                                                &mut self.feint_followup_id,
                                                m.id.clone(),
                                                format!("{} ({} E)", m.name, c.final_cost),
                                            );
                                        }
                                    });
                            });
                            (b_m.name.clone(), b_c)
                        } else if self.feint_followup_mode == 2 {
                            ("Combo chính".to_string(), combo_cost)
                        } else {
                            (a_m.name.clone(), a_c.final_cost)
                        };

                        // Keen Recovery M1 toggle
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(
                                &mut self.feint_land_m1,
                                RichText::new("M1 trúng sau feint").size(10.5).color(TEXT_MUTED),
                            );
                            if self.state.keen_recovery {
                                let pct_ref = if self.state.int_stat >= 55 { "hoàn 200%" } else { "hoàn 100%" };
                                ui.label(RichText::new(format!("(Keen Recovery: {})", pct_ref)).size(10.0).color(ACCENT_GREEN));
                            } else {
                                ui.label(RichText::new("(cần Keen Recovery)").size(10.0).color(TEXT_DIM));
                            }
                        });

                        let feint_net = self.state.feint_net_cost(a_c.final_cost, self.feint_count, self.feint_land_m1);
                        let raw_feint = a_c.final_cost * self.feint_count as i32;
                        let total_net = feint_net + b_cost;
                        let left_after = max_ether - total_net;
                        let pct_bar = if max_ether > 0 {
                            ((total_net.max(0) as f64 / max_ether as f64) * 100.0).round() as i32
                        } else {
                            0
                        };

                        let (res_fg, res_bg, res_tag) = if total_net > max_ether {
                            (ACCENT_ROSE, BG_ROSE, "Không đủ Ether — tạch chiêu!")
                        } else if left_after < reserve {
                            (ACCENT_AMBER, BG_AMBER, "Đủ nhưng cạn dự phòng chạy!")
                        } else {
                            (ACCENT_GREEN, BG_GREEN, "Ổn định, vẫn đủ dự phòng")
                        };

                        // 2-segment painted bar (amber = feint burn, cyan/rose = follow-up)
                        let tp_f = pal();
                        let bw = ui.available_width();
                        let (br, _) = ui.allocate_exact_size(Vec2::new(bw, 12.0), Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(br, Rounding::same(6.0), tp_f.bg_input);
                        let f_frac = (feint_net.max(0) as f32 / max_ether.max(1) as f32).clamp(0.0, 1.0);
                        let b_frac = (b_cost.max(0) as f32 / max_ether.max(1) as f32).clamp(0.0, 1.0 - f_frac);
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

                        ui.add_space(4.0);
                        Frame::none()
                            .fill(res_bg.linear_multiply(0.75))
                            .stroke(Stroke::new(1.0_f32, res_fg.linear_multiply(0.55)))
                            .rounding(Rounding::same(6.0))
                            .inner_margin(Margin::symmetric(8.0, 6.0))
                            .show(ui, |ui| {
                                let formula_line = if feint_net < 0 {
                                    format!(
                                        "Feint lãi +{} E (hoàn 200%) + {} ({} E) = ròng {} E",
                                        -feint_net, b_label, b_cost, total_net
                                    )
                                } else if feint_net == 0 {
                                    format!(
                                        "Feint 0 E (đã hoàn 100%, lúc feint vẫn cần {} E) + {} ({} E) = {} E",
                                        a_c.final_cost, b_label, b_cost, total_net
                                    )
                                } else {
                                    format!(
                                        "{}x Feint ({} E) + {} ({} E) = {} E ({}%)",
                                        self.feint_count, raw_feint, b_label, b_cost, total_net, pct_bar
                                    )
                                };
                                ui.label(rt_bold(formula_line, 11.0, TEXT_MAIN));
                                ui.label(
                                    RichText::new(format!(
                                        "{}  •  Còn lại: {} E (dự phòng {} E)",
                                        res_tag, left_after, reserve
                                    ))
                                    .size(10.5)
                                    .color(res_fg),
                                );
                                if total_net > combo_budget && a_it.gem != "Blue" && a_it.gem != "Warped Blue" {
                                    let mult = if self.state.im_blue { 0.55 } else { 0.75 };
                                    let new_a = (a_c.raw_cost as f64 * mult).round() as i32;
                                    let new_f = self.state.feint_net_cost(new_a, self.feint_count, self.feint_land_m1);
                                    let new_b = if self.feint_followup_mode == 0 { new_a } else { b_cost };
                                    let new_tot = new_f + new_b;
                                    if new_tot < total_net {
                                        ui.add_space(3.0);
                                        if ui
                                            .small_button(rt_bold(
                                                format!("Gắn Blue cho {} (còn {} E)", a_m.name, new_tot),
                                                10.5,
                                                ACCENT_CYAN,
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
                    if let Some(it) = self.state.items.get_mut(&mid) {
                        it.gem = "Blue".to_string();
                        self.show_toast(format!("Đã gắn Blue Gem cho {} để tối ưu Feint!", mname));
                    }
                }

                // 2.8) Bloodless vs Blue Analyzer Card
                card_frame(BG_CARD, BORDER).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        card_header_with_icon(ui, IconKind::Diamond, ACCENT_ROSE, "Phân tích Bloodless vs Blue");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("Cap {:.0} HP • -20% dmg", self.state.bloodless_cap()))
                                    .size(10.0)
                                    .color(TEXT_DIM),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        ui.checkbox(
                            &mut self.state.bloodless_brain,
                            RichText::new("Brain (+5 cap)").size(10.5).color(TEXT_MUTED),
                        );
                        ui.checkbox(
                            &mut self.state.bloodless_nlk,
                            RichText::new("No-Life King").size(10.5).color(TEXT_MUTED),
                        );
                        ui.checkbox(
                            &mut self.state.bloodless_gank,
                            RichText::new("Gank (2+ mục tiêu)").size(10.5).color(TEXT_MUTED),
                        );
                    });

                    let mut rows: Vec<(&Mantra, &ItemState, model::BloodlessEstimate)> = costs
                        .iter()
                        .filter_map(|(m, it, _)| {
                            let est = self.state.bloodless_estimate(m, it)?;
                            if est.can_proc || it.gem == "Bloodless" {
                                Some((*m, it, est))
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
                            RichText::new("Chọn Mantra combat để so sánh HP hồi (Bloodless) và Ether tiết kiệm (Blue).")
                                .size(11.0)
                                .color(TEXT_DIM),
                        );
                    } else {
                        ui.add_space(4.0);
                        for (m, it, est) in rows.into_iter().take(6) {
                            let (badge_txt, badge_fg) = if est.no_on_hit_wiki {
                                ("Ko proc!", ACCENT_ROSE)
                            } else if !est.can_proc {
                                ("Blue", ACCENT_CYAN)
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
                                    [122.0, 16.0],
                                    egui::Label::new(rt_bold(&m.name, 10.5, name_col)).truncate(),
                                );
                                if est.no_on_hit_wiki || !est.can_proc {
                                    ui.label(RichText::new("—").size(10.0).color(TEXT_DIM));
                                } else {
                                    ui.label(
                                        RichText::new(format!(
                                            "{:.1}HP / -{}E ({:.2})",
                                            est.heal_hp, est.blue_save, est.hp_per_ether
                                        ))
                                        .size(10.0)
                                        .color(TEXT_MUTED),
                                    );
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(rt_bold(badge_txt, 10.0, badge_fg));
                                });
                            });
                        }
                        ui.label(
                            RichText::new("Ước tính Lv.5, 80 stat (chưa Songchant). Auto-Tune giữ Bloodless nếu ≥12 HP & ≥0.75 HP/E.")
                                .size(9.5)
                                .color(TEXT_DIM),
                        );
                    }
                });

                // 3) Smart Tips
                let mut tips: Vec<SmartTip> = Vec::new();
                if !combat_selected.is_empty() {
                    if !self.state.neuro && costs.iter().any(|(_, _, c)| c.total_mods > 0) {
                        let save_total: f64 = costs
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

                    let mut expensive_no_blue: Vec<(&Mantra, &ItemState, &model::CostResult)> = costs
                        .iter()
                        .filter(|(m, it, c)| {
                            let protected_bl = it.gem == "Bloodless"
                                && self
                                    .state
                                    .bloodless_estimate(m, it)
                                    .map(|e| e.high_value)
                                    .unwrap_or(false);
                            !protected_bl
                                && it.gem != "Blue"
                                && it.gem != "Warped Blue"
                                && (c.final_cost > th_heavy
                                    || matches!(m.mtype.as_str(), "Wisp" | "Support" | "Mobility"))
                        })
                        .map(|(m, it, c)| (*m, it, c))
                        .collect();
                    expensive_no_blue.sort_by(|a, b| b.2.final_cost.cmp(&a.2.final_cost));

                    for (m, _, c) in expensive_no_blue.into_iter().take(3) {
                        let mult = if self.state.im_blue { 0.55 } else { 0.75 };
                        let new_cost = (c.raw_cost as f64 * mult).round() as i32;
                        let save = c.final_cost - new_cost;
                        if save >= 8 {
                            tips.push(SmartTip {
                                level: if c.final_cost > th_heavy { 2 } else { 1 },
                                text: format!(
                                    "Đổi {} sang Blue Gem: {} -> {} E (-{} E).",
                                    m.name, c.final_cost, new_cost, save
                                ),
                                action: Some(TipAction {
                                    kind: TipActionKind::SetBlueGem,
                                    mantra_id: m.id.clone(),
                                }),
                            });
                        }
                    }

                    if heavy_count > heavy_limit {
                        let mut heavies: Vec<(&Mantra, &model::CostResult)> = costs
                            .iter()
                            .filter(|(_, _, c)| c.final_cost > th_heavy)
                            .map(|(m, _, c)| (*m, c))
                            .collect();
                        heavies.sort_by(|a, b| b.1.final_cost.cmp(&a.1.final_cost));
                        if let Some((worst, wc)) = heavies.first() {
                            if wc.t2 > 0 {
                                tips.push(SmartTip {
                                    level: 2,
                                    text: format!(
                                        "{} quá nặng ({} E). Gọt bớt 1 viên Tier 2 ở chiêu này.",
                                        worst.name, wc.final_cost
                                    ),
                                    action: Some(TipAction {
                                        kind: TipActionKind::TrimOneTier2,
                                        mantra_id: worst.id.clone(),
                                    }),
                                });
                            }
                        }
                    }

                    let bloodless_cnt = costs.iter().filter(|(_, it, _)| it.gem == "Bloodless").count();
                    if costs.len() >= 4 && (bloodless_cnt as f64 / costs.len() as f64) > 0.55 {
                        tips.push(SmartTip {
                            level: 1,
                            text: format!(
                                "Đang gắn {}/{} Bloodless ({}%). Khuyên giữ ~50% và chia sang Blue / Blessed / Insignia.",
                                bloodless_cnt,
                                costs.len(),
                                ((bloodless_cnt as f64 / costs.len() as f64) * 100.0).round() as i32
                            ),
                            action: None,
                        });
                    }

                    if tips.is_empty() {
                        tips.push(SmartTip {
                            level: 0,
                            text: format!(
                                "Build cân bằng rất đẹp so với {} E — chưa phát hiện chiêu nào lãng phí Ether!",
                                max_ether
                            ),
                            action: None,
                        });
                    }
                }

                let mut applied_action: Option<(TipAction, String)> = None;
                card_frame(BG_CARD, BORDER).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        card_header_with_icon(ui, IconKind::Lightbulb, ACCENT_CYAN, "Gợi ý tối ưu cho build");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            Frame::none()
                                .fill(BG_INPUT)
                                .rounding(Rounding::same(10.0))
                                .inner_margin(Margin::symmetric(7.0, 1.0))
                                .show(ui, |ui| {
                                    ui.label(rt_bold(format!("{}", tips.len()), 10.5, TEXT_MUTED));
                                });
                        });
                    });
                    ui.add_space(6.0);
                    if tips.is_empty() {
                        ui.label(
                            RichText::new("Mọi thứ sẽ tự phân tích ngay khi bạn chọn Mantra.")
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
                                .fill(bg.linear_multiply(0.75))
                                .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.5)))
                                .rounding(Rounding::same(6.0))
                                .inner_margin(Margin::symmetric(9.0, 6.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let w = if tip.action.is_some() {
                                            ui.available_width() - 74.0
                                        } else {
                                            ui.available_width()
                                        };
                                        ui.add_sized(
                                            [w.max(120.0), 0.0],
                                            egui::Label::new(
                                                RichText::new(&tip.text).size(11.0).color(TEXT_MAIN),
                                            )
                                            .wrap(),
                                        );
                                        if let Some(act) = tip.action {
                                            let abtn = egui::Button::new(rt_bold("Áp dụng", 10.5, fg))
                                                .fill(BG_CARD)
                                                .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.6)))
                                                .rounding(Rounding::same(5.0));
                                            if ui.add(abtn).clicked() {
                                                let nm = self
                                                    .mantras
                                                    .iter()
                                                    .find(|m| m.id == act.mantra_id)
                                                    .map(|m| m.name.clone())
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
                    if let Some(it) = self.state.items.get_mut(&act.mantra_id) {
                        match act.kind {
                            TipActionKind::SetBlueGem => {
                                it.gem = "Blue".to_string();
                                self.show_toast(format!("Đã đổi {} sang Blue Gem", nm));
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
                                    self.show_toast(format!("Đã giảm 1 đá Tier 2 ở {}", nm));
                                }
                            }
                        }
                    }
                }

                // 4) Gem Distribution (always includes Wisps so you know every gem to farm)
                let mut gem_counts: BTreeMap<String, usize> = BTreeMap::new();
                for (_, it, _) in &all_costs {
                    let g = if it.gem.is_empty() { "None" } else { it.gem.as_str() };
                    *gem_counts.entry(g.to_string()).or_insert(0) += 1;
                }
                let mut gem_entries: Vec<(String, usize)> = gem_counts.into_iter().collect();
                gem_entries.sort_by(|a, b| b.1.cmp(&a.1));

                card_frame(BG_CARD, BORDER).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        card_header_with_icon(ui, IconKind::Gem, pal().accent, "Phân bổ Deep Gems");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{} chiêu", selected.len()))
                                    .size(11.0)
                                    .color(TEXT_DIM),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    if gem_entries.is_empty() {
                        ui.label(
                            RichText::new("Chưa có Mantra nào trong build.")
                                .size(11.5)
                                .color(TEXT_DIM),
                        );
                    } else {
                        for (gname, cnt) in gem_entries {
                            let gd = gem_def(&gname);
                            let frac = cnt as f32 / selected.len().max(1) as f32;
                            ui.horizontal(|ui| {
                                let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                                paint_icon(ui.painter(), dr, IconKind::Diamond, rgb(gd.color));
                                ui.add_sized(
                                    [82.0, 16.0],
                                    egui::Label::new(rt_bold(
                                        if gname == "None" { "Chưa gắn" } else { &gname },
                                        11.0,
                                        rgb(gd.fg),
                                    )),
                                );
                                let bw = (ui.available_width() - 30.0).max(70.0);
                                let (br, _) = ui.allocate_exact_size(Vec2::new(bw, 10.0), Sense::hover());
                                ui.painter().rect_filled(br, Rounding::same(5.0), BG_INPUT);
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

                // 5) Materials Shopping List (always includes Wisps)
                let mut mats: BTreeMap<String, u32> = BTreeMap::new();
                for (_, it, _) in &all_costs {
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
                self.last_mats_clipboard = mat_entries
                    .iter()
                    .map(|(k, v)| format!("{}x {}", v, k))
                    .collect::<Vec<_>>()
                    .join(", ");

                card_frame(BG_CARD, BORDER).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        card_header_with_icon(ui, IconKind::Box, ACCENT_GREEN, "Nguyên liệu cần gom");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(rt_bold("Copy", 10.5, TEXT_MAIN))
                                        .fill(BG_INPUT)
                                        .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                                        .rounding(Rounding::same(5.0)),
                                )
                                .clicked()
                            {
                                if self.last_mats_clipboard.is_empty() {
                                    self.show_toast("Chưa có nguyên liệu để copy.");
                                } else {
                                    ui.ctx().copy_text(self.last_mats_clipboard.clone());
                                    self.show_toast("Đã copy danh sách nguyên liệu!");
                                }
                            }
                        });
                    });
                    ui.add_space(6.0);
                    if mat_entries.is_empty() {
                        ui.label(
                            RichText::new("Chưa cần nguyên liệu nào.")
                                .size(11.5)
                                .color(TEXT_DIM),
                        );
                    } else {
                        draw_wrapped_mat_chips(ui, &mat_entries);
                    }
                });

                // 6) Equipment Stats Summary Card (from imported deepwoken.co build)
                if let Some(eq_sum) = self.state.equipment_summary.clone() {
                    card_frame(BG_CARD, BORDER_STRONG).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            card_header_with_icon(ui, IconKind::Diamond, ACCENT_CYAN, "Chỉ số Equipment");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(rt_bold("Chi tiết", 10.5, ACCENT_CYAN))
                                            .fill(ACCENT_CYAN_SOFT)
                                            .stroke(Stroke::new(1.0_f32, ACCENT_CYAN.linear_multiply(0.55)))
                                            .rounding(Rounding::same(5.0)),
                                    )
                                    .clicked()
                                {
                                    self.show_equip_modal = true;
                                }
                            });
                        });

                        if !eq_sum.weapon_label.is_empty() || !eq_sum.outfit_label.is_empty() {
                            ui.add_space(4.0);
                            if !eq_sum.weapon_label.is_empty() {
                                ui.label(
                                    RichText::new(format!("Vũ khí: {}", eq_sum.weapon_label))
                                        .size(11.0)
                                        .color(TEXT_MAIN),
                                );
                            }
                            if !eq_sum.outfit_label.is_empty() {
                                ui.label(
                                    RichText::new(format!("Outfit: {}", eq_sum.outfit_label))
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );
                            }
                        }

                        ui.add_space(6.0);
                        let mut stat_chips: Vec<(String, String)> = eq_sum
                            .totals
                            .values()
                            .map(|s| {
                                let label = equipment::format_stat_short(s);
                                let mut parts = label.splitn(2, " +");
                                let k = parts.next().unwrap_or("").to_string();
                                let v = format!("+{}", parts.next().unwrap_or(""));
                                (v, k)
                            })
                            .collect();
                        stat_chips.sort_by(|a, b| a.1.cmp(&b.1));
                        if stat_chips.is_empty() {
                            ui.label(RichText::new("Chưa có dữ liệu equipment.").size(11.0).color(TEXT_DIM));
                        } else {
                            draw_wrapped_kv_chips(ui, &stat_chips);
                        }

                        if !eq_sum.sets.is_empty() {
                            ui.add_space(6.0);
                            let set_str = eq_sum
                                .sets
                                .iter()
                                .map(|(n, c)| format!("{} ({})", n, c))
                                .collect::<Vec<_>>()
                                .join("  •  ");
                            ui.label(
                                RichText::new(format!("Set: {}", set_str))
                                    .size(10.5)
                                    .color(ACCENT_AMBER),
                            );
                        }
                        if !eq_sum.innate_talents.is_empty() {
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(format!("Talent từ đồ: {}", eq_sum.innate_talents.join(", ")))
                                    .size(10.5)
                                    .color(TEXT_MUTED),
                            );
                        }
                    });
                }
            });
    }

    fn draw_mod_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.mod_modal.take() else {
            return;
        };
        let Some(m) = self.mantras.iter().find(|x| x.id == modal.mantra_id).cloned() else {
            return;
        };
        let per_cap = self.state.mod_per_type_cap();
        let mut keep_open = true;
        let mut apply = false;

        let win_resp = Window::new(format!("Chỉnh Modifiers & Spark — {}", m.name))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(610.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!(
                        "Tối đa 18 viên tổng  •  Tối đa {} viên mỗi loại  •  {} ({})  •  Esc để đóng",
                        per_cap, m.category, m.mtype
                    ))
                    .size(11.0)
                    .color(TEXT_MUTED),
                );
                ui.add_space(8.0);

                let mut preview_it = self.state.get_item(&m);
                preview_it.mods = modal.temp_mods.clone();
                preview_it.spark = modal.temp_spark.clone();
                let preview = self.state.calc_cost(&preview_it);

                ui.horizontal(|ui| {
                    ui.label(rt_bold("Spark:", 12.0, TEXT_MAIN));
                    ComboBox::from_id_salt("modal_spark")
                        .width(200.0)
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
                            .fill(ACCENT_CYAN_SOFT)
                            .stroke(Stroke::new(1.0_f32, ACCENT_CYAN.linear_multiply(0.6)))
                            .rounding(Rounding::same(6.0))
                            .inner_margin(Margin::symmetric(10.0, 4.0))
                            .show(ui, |ui| {
                                ui.label(rt_bold(
                                    format!("{} Ether  •  {}/18 mod", preview.final_cost, preview.total_mods),
                                    12.5,
                                    ACCENT_CYAN,
                                ));
                            });
                    });
                });

                ui.add_space(10.0);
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

                ui.add_space(12.0);
                ui.separator();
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
                                egui::Button::new(rt_bold("Xong", 12.0, BG_APP))
                                    .fill(ACCENT_CYAN)
                                    .min_size(Vec2::new(72.0, 28.0)),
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
            let it = self.state.ensure_item(&m);
            it.mods = modal.temp_mods;
            it.spark = modal.temp_spark;
        } else if keep_open {
            self.mod_modal = Some(modal);
        }
    }

    fn draw_presets_modal(&mut self, ctx: &egui::Context) {
        if !self.show_presets {
            return;
        }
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
                        TextEdit::singleline(&mut self.preset_name_input)
                            .hint_text("Tên preset muốn lưu (nhấn Enter để lưu)..."),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        do_save = true;
                    }
                    if ui
                        .add(
                            egui::Button::new(rt_bold("Lưu", 12.0, BG_APP))
                                .fill(ACCENT_CYAN)
                                .min_size(Vec2::new(66.0, 28.0)),
                        )
                        .clicked()
                    {
                        do_save = true;
                    }
                });

                ui.add_space(6.0);
                if let Some(w) = &self.presets_warning {
                    Frame::none()
                        .fill(BG_ROSE)
                        .stroke(Stroke::new(1.0_f32, ACCENT_ROSE))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(Margin::symmetric(8.0, 6.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(w).size(10.5).color(ACCENT_ROSE));
                        });
                    ui.add_space(6.0);
                }
                ui.label(
                    RichText::new(format!("Lưu tại: {}", model::resolve_presets_path().display()))
                        .size(10.0)
                        .color(TEXT_DIM),
                );
                ui.separator();

                ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    if self.presets.is_empty() {
                        ui.label(RichText::new("Chưa có preset nào được lưu.").color(TEXT_DIM));
                    } else {
                        for (i, p) in self.presets.iter().enumerate() {
                            Frame::none()
                                .fill(BG_INPUT)
                                .stroke(Stroke::new(1.0_f32, BORDER))
                                .rounding(Rounding::same(6.0))
                                .inner_margin(Margin::symmetric(10.0, 7.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(rt_bold(&p.name, 12.5, TEXT_MAIN));
                                            ui.label(
                                                RichText::new(format!("{} Mantra  •  {} Ether", p.count, p.max_ether))
                                                    .size(10.5)
                                                    .color(TEXT_MUTED),
                                            );
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if ui.small_button(RichText::new("Xóa").color(ACCENT_ROSE)).clicked() {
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
            let name = if self.preset_name_input.trim().is_empty() {
                if self.state.build_name.trim().is_empty() {
                    "Preset mới".to_string()
                } else {
                    self.state.build_name.trim().to_string()
                }
            } else {
                self.preset_name_input.trim().to_string()
            };
            let count = self.mantras.iter().filter(|m| self.state.get_item(m).selected).count();
            let mut saved_state = self.state.clone();
            saved_state.build_name = name.clone();
            let entry = PresetEntry {
                name: name.clone(),
                count,
                max_ether: self.state.max_ether(),
                state: saved_state,
            };
            if let Some(pos) = self
                .presets
                .iter()
                .position(|p| p.name.eq_ignore_ascii_case(&name))
            {
                self.presets[pos] = entry;
            } else {
                self.presets.insert(0, entry);
            }
            if let Err(e) = save_presets(&self.presets) {
                self.show_toast(format!("Lỗi lưu preset: {}", e));
            } else {
                self.show_toast(format!("Đã lưu preset \"{}\"!", name));
            }
        }
        if let Some(i) = load_idx {
            let p = self.presets[i].clone();
            self.state = p.state;
            let synced = self.state.sync_base_ether_if_outdated(&self.mantras);
            self.show_presets = false;
            if synced > 0 {
                self.show_toast(format!(
                    "Đã mở preset \"{}\" (đồng bộ {} chiêu theo Wiki)",
                    p.name, synced
                ));
            } else {
                self.show_toast(format!("Đã mở preset \"{}\"", p.name));
            }
            return;
        }
        if let Some(i) = del_idx {
            self.presets.remove(i);
            let _ = save_presets(&self.presets);
        }
        if !open {
            self.show_presets = false;
        }
    }

    fn draw_reset_modal(&mut self, ctx: &egui::Context) {
        if !self.show_reset_confirm {
            return;
        }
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
                        .color(TEXT_MAIN),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(rt_bold("Xác nhận Reset", 11.5, Color32::WHITE))
                                    .fill(Color32::from_rgb(190, 38, 70))
                                    .min_size(Vec2::new(110.0, 28.0)),
                            )
                            .clicked()
                        {
                            self.state.items.clear();
                            self.state.build_name.clear();
                            self.show_toast("Đã reset toàn bộ lựa chọn.");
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
            self.show_reset_confirm = false;
        }
    }

    fn draw_update_modal(&mut self, ctx: &egui::Context) {
        if !self.show_update_modal {
            return;
        }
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
                        ACCENT_CYAN,
                        &format!("Phiên bản hiện tại: v{}", APP_VERSION),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.hyperlink_to(
                            RichText::new("Mở GitHub Repo").size(11.0).color(ACCENT_CYAN),
                            format!("https://github.com/{}", REPO_SLUG),
                        );
                    });
                });
                ui.separator();

                match &self.update_state {
                    UpdateUiState::Idle => {
                        ui.label(
                            RichText::new("Bấm \"Kiểm tra lại\" để kiểm tra bản phát hành mới.")
                                .color(TEXT_MUTED),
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
                            12.5,
                            ACCENT_GREEN,
                        ));
                    }
                    UpdateUiState::Available(info) => {
                        ui.label(rt_bold(
                            format!("Đã có bản mới: {}  (hiện tại v{})", info.tag_name, APP_VERSION),
                            14.0,
                            ACCENT_GREEN,
                        ));
                        ui.add_space(6.0);
                        ui.label(RichText::new("Ghi chú phát hành:").size(11.5).color(TEXT_MUTED));
                        Frame::none()
                            .fill(BG_INPUT)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(6.0))
                            .inner_margin(Margin::same(10.0))
                            .show(ui, |ui| {
                                ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                                    let notes = if info.notes.trim().is_empty() {
                                        "(Không có ghi chú phát hành)"
                                    } else {
                                        info.notes.trim()
                                    };
                                    ui.label(RichText::new(notes).size(11.5).color(TEXT_MAIN));
                                });
                            });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(rt_bold("Tải & Cập nhật ngay", 12.0, BG_APP))
                                        .fill(ACCENT_GREEN)
                                        .min_size(Vec2::new(150.0, 30.0)),
                                )
                                .clicked()
                            {
                                trigger_install = Some(info.clone());
                            }
                            ui.hyperlink_to(
                                RichText::new("Mở trang Release").color(ACCENT_CYAN),
                                &info.html_url,
                            );
                        });
                    }
                    UpdateUiState::Downloading { info, done, total } => {
                        ui.label(rt_bold(
                            format!("Đang tải {} ({})...", info.asset_name, info.tag_name),
                            12.5,
                            ACCENT_CYAN,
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
                        ui.label(RichText::new(detail).size(11.0).color(TEXT_MUTED));
                    }
                    UpdateUiState::Error(msg) => {
                        Frame::none()
                            .fill(BG_ROSE)
                            .stroke(Stroke::new(1.0_f32, ACCENT_ROSE))
                            .rounding(Rounding::same(6.0))
                            .inner_margin(Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.label(RichText::new(msg).size(11.5).color(ACCENT_ROSE));
                            });
                    }
                }

                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    let busy = matches!(
                        self.update_state,
                        UpdateUiState::Checking | UpdateUiState::Downloading { .. }
                    );
                    if ui.add_enabled(!busy, egui::Button::new("Kiểm tra lại")).clicked() {
                        trigger_check = true;
                    }
                    ui.label(
                        RichText::new("Presets tại %AppData% luôn được giữ nguyên.")
                            .size(10.5)
                            .color(TEXT_DIM),
                    );
                });
            });

        if let Some(ir) = win_resp {
            ctx.move_to_top(ir.response.layer_id);
        }

        if trigger_check {
            self.start_manual_update_check();
        }
        if let Some(info) = trigger_install {
            self.start_update_install(info);
        }
        if !open {
            self.show_update_modal = false;
        }
    }

    fn draw_url_modal(&mut self, ctx: &egui::Context) {
        if !self.show_url_modal {
            return;
        }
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
                    RichText::new("Dán link build hoặc mã ID (vd: https://deepwoken.co/builder?id=u8pI1nZh hoặc u8pI1nZh)")
                        .size(11.5)
                        .color(TEXT_MUTED),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let resp = ui.add_sized(
                        [340.0, 28.0],
                        TextEdit::singleline(&mut self.url_input)
                            .hint_text("https://deepwoken.co/builder?id=...")
                            .margin(Margin::symmetric(8.0, 5.0)),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !self.url_loading {
                        do_fetch = true;
                    }
                    let fetch_btn = egui::Button::new(rt_bold(
                        if self.url_loading { "Đang tải..." } else { "Nhập build" },
                        12.0,
                        BG_APP,
                    ))
                    .fill(ACCENT_CYAN)
                    .min_size(Vec2::new(92.0, 28.0));
                    if ui.add_enabled(!self.url_loading, fetch_btn).clicked() {
                        do_fetch = true;
                    }
                });

                if self.url_loading {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Đang lấy build & tính chỉ số Equipment từ deepwoken.co...");
                    });
                }

                if let Some(ref err) = self.url_error {
                    ui.add_space(8.0);
                    Frame::none()
                        .fill(BG_ROSE)
                        .stroke(Stroke::new(1.0_f32, ACCENT_ROSE))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(Margin::same(9.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(err).size(11.5).color(ACCENT_ROSE));
                        });
                }

                ui.add_space(6.0);
                ui.label(
                    RichText::new("Tự động đồng bộ: INT/WLP/Erudition, Outfit, Neuroplasticity, Neural Overload, Bluestone Boots, Mantras và toàn bộ stat Equipment (441 món nhúng sẵn).")
                        .size(10.5)
                        .color(TEXT_DIM),
                );
            });

        if let Some(ir) = win_resp {
            ctx.move_to_top(ir.response.layer_id);
        }

        if do_fetch {
            let raw = self.url_input.trim().to_string();
            if builder_fetch::extract_build_id(&raw).is_none() {
                self.url_error = Some("Link hoặc ID không hợp lệ (vd: https://deepwoken.co/builder?id=u8pI1nZh).".to_string());
            } else {
                self.url_error = None;
                self.url_loading = true;
                self.url_rx = Some(builder_fetch::spawn_fetch_build_thread(raw));
            }
        }
        if !open && !self.url_loading {
            self.show_url_modal = false;
        }
    }

    fn draw_equip_modal(&mut self, ctx: &egui::Context) {
        if !self.show_equip_modal {
            return;
        }
        let Some(eq_sum) = self.state.equipment_summary.clone() else {
            self.show_equip_modal = false;
            return;
        };
        let mut open = true;
        let win_resp = Window::new("Chi tiết chỉ số Equipment")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(640.0)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(rt_bold(format!("Tổng: {} món", eq_sum.items.len()), 12.0, ACCENT_CYAN));
                    ui.label(RichText::new("•").color(TEXT_DIM));
                    ui.label(rt_bold(format!("HP +{}", eq_sum.total_health), 12.0, ACCENT_GREEN));
                    ui.label(RichText::new("•").color(TEXT_DIM));
                    ui.label(rt_bold(format!("Ether +{}", eq_sum.total_ether), 12.0, ACCENT_CYAN));
                    ui.label(RichText::new("•").color(TEXT_DIM));
                    ui.label(rt_bold(format!("Phys +{:.0}%", eq_sum.total_phys), 12.0, ACCENT_AMBER));
                    ui.label(RichText::new("•").color(TEXT_DIM));
                    ui.label(rt_bold(format!("Elem +{:.0}%", eq_sum.total_elem), 12.0, ACCENT_INDIGO));
                    ui.label(RichText::new("•").color(TEXT_DIM));
                    ui.label(rt_bold(format!("Posture +{}", eq_sum.total_posture), 12.0, TEXT_MAIN));
                    if eq_sum.total_sanity > 0 {
                        ui.label(RichText::new("•").color(TEXT_DIM));
                        ui.label(rt_bold(format!("Sanity +{}", eq_sum.total_sanity), 12.0, TEXT_MUTED));
                    }
                });
                ui.separator();

                ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for item in &eq_sum.items {
                        Frame::none()
                            .fill(BG_INPUT)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(6.0))
                            .inner_margin(Margin::symmetric(10.0, 7.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(rt_bold(&item.slot, 11.0, ACCENT_CYAN));
                                    ui.label(rt_bold(&item.name, 12.0, TEXT_MAIN));
                                    if item.stars > 0 {
                                        ui.label(RichText::new(format!("({} sao)", item.stars)).size(10.5).color(ACCENT_AMBER));
                                    }
                                    if !item.enchant.is_empty() && item.enchant != "None" {
                                        ui.label(rt_bold(format!("[{}]", item.enchant), 10.5, ACCENT_INDIGO));
                                    }
                                    if !item.set_name.is_empty() {
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.label(RichText::new(format!("Set: {}", item.set_name)).size(10.0).color(TEXT_MUTED));
                                        });
                                    }
                                });
                                if !item.pips_summary.is_empty() {
                                    ui.label(
                                        RichText::new(format!("Pips: {}", item.pips_summary.join("  •  ")))
                                            .size(10.5)
                                            .color(TEXT_MUTED),
                                    );
                                }
                                if !item.innate_talents.is_empty() {
                                    ui.label(
                                        RichText::new(format!("Talent: {}", item.innate_talents.join(", ")))
                                            .size(10.5)
                                            .color(ACCENT_GREEN),
                                    );
                                }
                                if !item.stats.is_empty() {
                                    let st_str = item
                                        .stats
                                        .iter()
                                        .map(equipment::format_stat_short)
                                        .collect::<Vec<_>>()
                                        .join("  •  ");
                                    ui.label(rt_bold(format!("Cộng: {}", st_str), 10.5, TEXT_MAIN));
                                }
                            });
                        ui.add_space(5.0);
                    }
                });

                ui.add_space(4.0);
                ui.label(
                    RichText::new("Lưu ý: Chỉ số đồ tính theo DB deepwoken.co (innate + pips + Drowned). Một số pip hiếm có thể chênh ±1 so với roll thực tế trong game.")
                        .size(10.0)
                        .color(TEXT_DIM),
                );
            });

        if let Some(ir) = win_resp {
            ctx.move_to_top(ir.response.layer_id);
        }
        if !open {
            self.show_equip_modal = false;
        }
    }

    fn draw_theme_modal(&mut self, ctx: &egui::Context) {
        if !self.show_theme_modal {
            return;
        }
        let mut open = true;
        let mut dirty = false;
        let mut pick_media = false;
        let mut clear_media = false;
        let mut copy_ffmpeg_cmd = false;

        let win_resp = Window::new("Tùy chỉnh Giao diện & Nền (Ảnh / GIF / Video)")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(520.0)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(rt_bold("1. Bộ màu có sẵn", 12.0, pal().accent));
                ui.add_space(4.0);
                egui::Grid::new("theme_presets_grid")
                    .num_columns(3)
                    .spacing([8.0, 6.0])
                    .show(ui, |ui| {
                        for (i, pr) in THEME_PRESETS.iter().enumerate() {
                            let active = self.theme_cfg.preset_name == pr.name;
                            let ac = Color32::from_rgb(pr.accent[0], pr.accent[1], pr.accent[2]);
                            let bg = Color32::from_rgb(pr.surface[0], pr.surface[1], pr.surface[2]);
                            let btn = egui::Button::new(rt_bold(
                                format!("● {}", pr.name),
                                11.0,
                                if active { ac } else { TEXT_MAIN },
                            ))
                            .fill(bg)
                            .stroke(Stroke::new(
                                if active { 1.8_f32 } else { 1.0_f32 },
                                if active { ac } else { pal().border_strong },
                            ))
                            .rounding(Rounding::same(6.0))
                            .min_size(Vec2::new(155.0, 28.0));
                            if ui.add(btn).clicked() {
                                self.theme_cfg.apply_preset(pr.name);
                                dirty = true;
                            }
                            if i % 3 == 2 {
                                ui.end_row();
                            }
                        }
                    });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(4.0);
                ui.label(rt_bold("2. Tùy chỉnh màu sắc chi tiết", 12.0, pal().accent));
                ui.add_space(4.0);
                egui::Grid::new("theme_colors_grid")
                    .num_columns(4)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Accent chính:").size(11.5).color(TEXT_MUTED));
                        if ui.color_edit_button_srgb(&mut self.theme_cfg.accent).changed() {
                            self.theme_cfg.preset_name = "Custom".to_string();
                            dirty = true;
                        }
                        ui.label(RichText::new("Accent phụ:").size(11.5).color(TEXT_MUTED));
                        if ui.color_edit_button_srgb(&mut self.theme_cfg.accent_alt).changed() {
                            self.theme_cfg.preset_name = "Custom".to_string();
                            dirty = true;
                        }
                        ui.end_row();

                        ui.label(RichText::new("Màu nền chính:").size(11.5).color(TEXT_MUTED));
                        if ui.color_edit_button_srgb(&mut self.theme_cfg.bg_base).changed() {
                            self.theme_cfg.preset_name = "Custom".to_string();
                            dirty = true;
                        }
                        ui.label(RichText::new("Màu thẻ (Card):").size(11.5).color(TEXT_MUTED));
                        if ui.color_edit_button_srgb(&mut self.theme_cfg.surface).changed() {
                            self.theme_cfg.preset_name = "Custom".to_string();
                            dirty = true;
                        }
                        ui.end_row();
                    });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(4.0);
                ui.label(rt_bold("3. Hình nền / GIF động / Video", 12.0, pal().accent));
                ui.add_space(4.0);

                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            egui::Button::new(rt_bold("Chọn Ảnh / GIF / Video", 11.5, Color32::from_rgb(5, 8, 15)))
                                .fill(pal().accent)
                                .rounding(Rounding::same(6.0)),
                        )
                        .clicked()
                    {
                        pick_media = true;
                    }
                    if self.theme_cfg.bg_media_path.is_some() {
                        let p_lbl = if self.theme_cfg.media_paused { "Phát tiếp" } else { "Tạm dừng" };
                        if ui.button(p_lbl).clicked() {
                            self.theme_cfg.media_paused = !self.theme_cfg.media_paused;
                            dirty = true;
                        }
                        if ui.button(RichText::new("Xóa nền").color(ACCENT_ROSE)).clicked() {
                            clear_media = true;
                        }
                    }
                });

                if let Some(ref p) = self.theme_cfg.bg_media_path {
                    let fname = Path::new(p)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or(p.as_str());
                    ui.label(
                        RichText::new(format!("File: {}", fname))
                            .size(11.0)
                            .color(TEXT_MAIN),
                    );
                }
                if let Some(ref st) = self.bg_player.status_msg {
                    ui.label(
                        RichText::new(st)
                            .size(10.5)
                            .color(if st.contains("Chưa có ffmpeg") || st.contains("Lỗi") || st.contains("Không") {
                                ACCENT_AMBER
                            } else {
                                ACCENT_GREEN
                            }),
                    );
                }
                if !self.bg_player.ffmpeg_available {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("Ảnh & GIF chạy thẳng. Để phát Video (.mp4/.webm/.mov/.mkv) cần ffmpeg:")
                                .size(10.5)
                                .color(TEXT_DIM),
                        );
                        if ui.small_button("Copy lệnh cài FFmpeg").clicked() {
                            copy_ffmpeg_cmd = true;
                        }
                    });
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Chế độ khung:").size(11.0).color(TEXT_MUTED));
                    if ui.selectable_value(&mut self.theme_cfg.bg_fit, BgFit::Cover, "Cover (phủ kín)").changed() {
                        dirty = true;
                    }
                    if ui.selectable_value(&mut self.theme_cfg.bg_fit, BgFit::Contain, "Contain (vừa khung)").changed() {
                        dirty = true;
                    }
                });

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Độ tối phủ nền:").size(11.0).color(TEXT_MUTED));
                    if ui.add(Slider::new(&mut self.theme_cfg.bg_dim, 0.0..=0.90).custom_formatter(|v, _| format!("{}%", (v * 100.0).round() as i32))).changed() {
                        dirty = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Độ đặc thẻ (Glass):").size(11.0).color(TEXT_MUTED));
                    if ui.add(Slider::new(&mut self.theme_cfg.panel_opacity, 0.35..=1.0).custom_formatter(|v, _| format!("{}%", (v * 100.0).round() as i32))).changed() {
                        dirty = true;
                    }
                });
                if self.bg_player.active_kind() == Some(bg_media::MediaKind::Video) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("FPS Video:").size(11.0).color(TEXT_MUTED));
                        if ui.add(Slider::new(&mut self.theme_cfg.video_fps, 8..=30).suffix(" fps")).changed() {
                            dirty = true;
                        }
                    });
                }

                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Mặc định (Abyssal Navy)").clicked() {
                        self.theme_cfg = ThemeConfig::default();
                        self.bg_player.clear();
                        dirty = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new("Tự lưu vào %AppData%\\DeepwokenEtherBalancer\\theme.json")
                                .size(10.0)
                                .color(TEXT_DIM),
                        );
                    });
                });
            });

        if let Some(ir) = win_resp {
            ctx.move_to_top(ir.response.layer_id);
        }

        if copy_ffmpeg_cmd {
            ctx.copy_text("winget install Gyan.FFmpeg.Essentials".to_string());
            self.show_toast("Đã copy: winget install Gyan.FFmpeg.Essentials");
        }
        if clear_media {
            self.bg_player.clear();
            self.theme_cfg.bg_media_path = None;
            dirty = true;
        }
        if pick_media {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Chọn Ảnh, GIF động hoặc Video làm nền")
                .add_filter(
                    "Ảnh / GIF / Video",
                    &["png", "jpg", "jpeg", "webp", "bmp", "gif", "mp4", "webm", "mov", "mkv", "avi"],
                )
                .pick_file()
            {
                let pstr = path.to_string_lossy().to_string();
                self.theme_cfg.media_paused = false;
                match self.bg_player.load(
                    ctx,
                    &path,
                    self.theme_cfg.bg_fit,
                    self.theme_cfg.video_fps,
                    false,
                ) {
                    Ok(()) => {
                        self.theme_cfg.bg_media_path = Some(pstr);
                        dirty = true;
                    }
                    Err(e) => {
                        // Still remember path for video if user installs ffmpeg next
                        if bg_media::classify_media(&path) == Some(bg_media::MediaKind::Video) {
                            self.theme_cfg.bg_media_path = Some(pstr);
                            dirty = true;
                        }
                        self.show_toast(e);
                    }
                }
            }
        }
        if dirty {
            self.bg_player.sync_video_settings(
                self.theme_cfg.media_paused,
                self.theme_cfg.bg_fit,
                self.theme_cfg.video_fps,
            );
            let _ = theme::save_theme(&self.theme_cfg);
        }
        if !open {
            self.show_theme_modal = false;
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
                    .fill(tp_toast.accent_soft)
                    .stroke(Stroke::new(1.2_f32, tp_toast.accent))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::symmetric(14.0, 9.0))
                    .show(ui, |ui| {
                        ui.label(rt_bold(msg, 12.0, TEXT_MAIN));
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
        apply_dark_theme(ctx, &cur_pal);

        self.poll_updater(ctx);
        self.poll_url_fetch(ctx);
        self.handle_shortcuts(ctx);

        egui::TopBottomPanel::top("topbar")
            .frame(
                Frame::none()
                    .fill(cur_pal.bg_panel)
                    .stroke(Stroke::new(1.0_f32, cur_pal.border))
                    .inner_margin(Margin::symmetric(16.0, 10.0)),
            )
            .show(ctx, |ui| self.draw_topbar(ui));

        egui::TopBottomPanel::top("config_strip")
            .frame(
                Frame::none()
                    .fill(cur_pal.bg_config)
                    .stroke(Stroke::new(1.0_f32, cur_pal.border))
                    .inner_margin(Margin::symmetric(16.0, 8.0)),
            )
            .show(ctx, |ui| self.draw_config_strip(ui));

        egui::SidePanel::right("dashboard")
            .resizable(true)
            .default_width(385.0)
            .min_width(340.0)
            .max_width(500.0)
            .frame(
                Frame::none()
                    .fill(cur_pal.bg_app)
                    .stroke(Stroke::new(1.0_f32, cur_pal.border))
                    .inner_margin(Margin::same(12.0)),
            )
            .show(ctx, |ui| self.draw_right_dashboard(ui));

        egui::CentralPanel::default()
            .frame(Frame::none().fill(cur_pal.bg_app).inner_margin(Margin::same(12.0)))
            .show(ctx, |ui| self.draw_left_panel(ui));

        self.draw_modal_scrim(ctx);
        self.draw_mod_modal(ctx);
        self.draw_presets_modal(ctx);
        self.draw_reset_modal(ctx);
        self.draw_update_modal(ctx);
        self.draw_url_modal(ctx);
        self.draw_equip_modal(ctx);
        self.draw_theme_modal(ctx);
        self.draw_toast(ctx);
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
    ui.label(rt_bold(heading, 12.0, tp.accent));
    ui.add_space(4.0);
    let mods: Vec<_> = MODIFIERS.iter().filter(|m| m.tier == tier).collect();
    egui::Grid::new(("mod_grid", tier))
        .num_columns(2)
        .spacing([10.0, 6.0])
        .min_col_width(280.0)
        .show(ui, |ui| {
            for (i, md) in mods.iter().enumerate() {
                let cur = temp_mods.get(md.name).copied().unwrap_or(0);
                Frame::none()
                    .fill(if cur > 0 { tp.accent_soft } else { tp.bg_input })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if cur > 0 { tp.accent.linear_multiply(0.65) } else { tp.border },
                    ))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::symmetric(9.0, 6.0))
                    .show(ui, |ui| {
                        ui.set_width(272.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(rt_bold(md.name, 11.5, TEXT_MAIN));
                                ui.label(RichText::new(md.eff).size(10.0).color(TEXT_MUTED));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let total: u32 = temp_mods.values().sum();
                                if ui.small_button("+").clicked() && cur < per_cap && total < 18 {
                                    temp_mods.insert(md.name.to_string(), cur + 1);
                                }
                                ui.label(rt_bold(
                                    format!("{}", cur),
                                    12.5,
                                    if cur > 0 { ACCENT_CYAN } else { TEXT_DIM },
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
                    });
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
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
            .layout_no_wrap(format!("{}{}", prefix, sep), font_cnt.clone(), tp.accent);
        let g_nm = ui
            .painter()
            .layout_no_wrap(name.clone(), font_nm.clone(), TEXT_MAIN);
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
            p.rect_filled(crect, Rounding::same(6.0), tp.bg_input);
            p.rect_stroke(crect, Rounding::same(6.0), Stroke::new(1.0_f32, tp.border_strong));
            let cx = crect.left() + pad_x;
            let cy = crect.top() + pad_y;
            p.galley(Pos2::new(cx, cy), Arc::clone(&chip.g_cnt), tp.accent);
            p.galley(Pos2::new(cx + chip.g_cnt.size().x, cy), Arc::clone(&chip.g_nm), TEXT_MAIN);
            x += chip.w + gap_x;
        }
        if ri + 1 < rows.len() {
            ui.add_space(gap_y - ui.spacing().item_spacing.y.min(gap_y));
        }
    }
}

fn card_frame(bg: Color32, stroke: Color32) -> Frame {
    let tp = pal();
    let eff_bg = if bg == BG_CARD {
        tp.bg_card
    } else {
        Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), tp.bg_card.a())
    };
    let eff_stroke = if stroke == BORDER {
        tp.border
    } else if stroke == BORDER_STRONG {
        tp.border_strong
    } else {
        stroke
    };
    Frame::none()
        .fill(eff_bg)
        .stroke(Stroke::new(1.0_f32, eff_stroke))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(12.0))
}

fn kpi_box(ui: &mut egui::Ui, label: &str, value: String, color: Color32) {
    let tp = pal();
    Frame::none()
        .fill(tp.bg_input)
        .stroke(Stroke::new(1.0_f32, tp.border))
        .rounding(Rounding::same(7.0))
        .inner_margin(Margin::symmetric(10.0, 7.0))
        .show(ui, |ui| {
            ui.set_min_width(120.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(label).size(10.5).color(TEXT_DIM));
                ui.label(rt_bold(value, 16.0, color));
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
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(RichText::new(label).size(10.5).color(TEXT_DIM));
        ui.add_sized([w, 24.0], DragValue::new(val).range(range));
    });
}

fn readonly_stat(ui: &mut egui::Ui, label: &str, val: String, color: Color32) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(RichText::new(label).size(10.5).color(TEXT_DIM));
        ui.label(rt_bold(val, 15.0, color));
    });
}

fn toggle_chip(ui: &mut egui::Ui, val: &mut bool, label: &str, tip: &str) {
    let tp = pal();
    let active = *val;
    let txt = if active { format!("● {}", label) } else { format!("○ {}", label) };
    let btn = egui::Button::new(if active {
        rt_bold(txt, 11.0, tp.accent)
    } else {
        RichText::new(txt).size(11.0).color(TEXT_MUTED)
    })
    .fill(if active { tp.accent_soft } else { tp.bg_input })
    .stroke(Stroke::new(1.0_f32, if active { tp.accent } else { tp.border_strong }))
    .rounding(Rounding::same(12.0))
    .min_size(Vec2::new(0.0, 24.0));
    if ui.add(btn).on_hover_text(tip).clicked() {
        *val = !*val;
    }
}

fn view_tab(ui: &mut egui::Ui, cur: &mut ViewMode, target: ViewMode, label: String) {
    let tp = pal();
    let active = *cur == target;
    let btn = egui::Button::new(rt_bold(label, 11.5, if active { Color32::WHITE } else { TEXT_MUTED }))
        .fill(if active { tp.accent_alt } else { tp.bg_input })
        .stroke(Stroke::new(1.0_f32, if active { tp.accent_alt } else { tp.border }))
        .rounding(Rounding::same(6.0))
        .min_size(Vec2::new(0.0, 28.0));
    if ui.add(btn).clicked() {
        *cur = target;
    }
}

fn col_hdr(ui: &mut egui::Ui, w: f32, text: &str) {
    ui.add_sized([w, 16.0], egui::Label::new(rt_bold(text, 10.5, TEXT_MUTED)));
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

fn apply_dark_theme(ctx: &egui::Context, tp: &ThemePalette) {
    let mut style = (*ctx.style()).clone();
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    let mut v = egui::Visuals::dark();
    v.panel_fill = tp.bg_app;
    v.window_fill = tp.bg_panel_solid;
    v.window_stroke = Stroke::new(1.0_f32, tp.border_strong);
    v.window_rounding = Rounding::same(10.0);
    v.override_text_color = Some(TEXT_MAIN);
    v.widgets.noninteractive.bg_fill = tp.bg_card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, tp.border);
    v.widgets.inactive.bg_fill = tp.bg_input;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, tp.border);
    v.widgets.inactive.rounding = Rounding::same(6.0);
    v.widgets.hovered.bg_fill = tp.accent_soft;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, tp.accent);
    v.widgets.active.bg_fill = tp.accent_soft;
    v.selection.bg_fill = tp.accent_soft;
    v.selection.stroke = Stroke::new(1.0_f32, tp.accent);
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
            .with_title(&format!("Deepwoken Ether Balancer v{} — By Zeta (Native Rust)", APP_VERSION))
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1100.0, 680.0]),
        ..Default::default()
    };

    eframe::run_native(
        "DeepwokenEtherBalancer",
        options,
        Box::new(|cc| Ok(Box::new(BalancerApp::new(cc)))),
    )
}
