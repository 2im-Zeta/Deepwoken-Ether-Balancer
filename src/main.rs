#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bg_media;
mod builder_fetch;
mod card_export;
mod equipment;
mod model;
mod theme;
mod ui;
mod updater;

use ui::{AppTab, WikiSelection};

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
    wiki_search: String,
    wiki_recent: Vec<WikiSelection>,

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
            wiki_search: String::new(),
            wiki_recent: Vec::new(),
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

    fn select_wiki_mantra(&mut self, id: &str) {
        let sel = WikiSelection::Mantra(id.to_string());
        self.wiki_selection = sel.clone();
        self.push_wiki_recent(sel);
        self.show_wiki_sidebar = true;
    }

    fn select_wiki_equipment(&mut self, idx: usize) {
        let sel = WikiSelection::Equipment(idx);
        self.wiki_selection = sel.clone();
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

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, Key::F)) {
            self.active_tab = AppTab::Mantras;
            self.focus_search = true;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.show_reset_confirm {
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
                        self.active_tab = AppTab::Mantras;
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
                self.active_tab = AppTab::Mantras;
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

    fn draw_mod_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.mod_modal.take() else {
            return;
        };
        let Some(m) = self.mantras.iter().find(|x| x.id == modal.mantra_id).cloned() else {
            return;
        };
        let per_cap = self.state.mod_per_type_cap();
        let tp = pal();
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
                    .color(tp.text_muted),
                );
                ui.add_space(8.0);

                let mut preview_it = self.state.get_item(&m);
                preview_it.mods = modal.temp_mods.clone();
                preview_it.spark = modal.temp_spark.clone();
                let preview = self.state.calc_cost(&preview_it);

                ui.horizontal(|ui| {
                    ui.label(rt_bold("Spark:", 12.0, tp.text_main));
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
                            .fill(tp.header_bg)
                            .stroke(Stroke::new(1.0_f32, tp.border_outer))
                            .rounding(Rounding::same(tp.rounding))
                            .inner_margin(Margin::symmetric(10.0, 4.0))
                            .show(ui, |ui| {
                                ui.label(rt_bold(
                                    format!("{} Ether  •  {}/18 mod", preview.final_cost, preview.total_mods),
                                    12.0,
                                    tp.header_text,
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

                ui.add_space(10.0);
                theme::wiki_divider(ui, &tp);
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
                        TextEdit::singleline(&mut self.preset_name_input)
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
                if let Some(w) = &self.presets_warning {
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
                theme::wiki_divider(ui, &tp);

                ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    if self.presets.is_empty() {
                        ui.label(RichText::new("Chưa có preset nào được lưu.").color(tp.text_dim));
                    } else {
                        for (i, p) in self.presets.iter().enumerate() {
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
                                                RichText::new(format!("{} Mantra  •  {} Ether", p.count, p.max_ether))
                                                    .size(10.5)
                                                    .color(tp.text_muted),
                                            );
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if ui.small_button(RichText::new("Xóa").color(tp.accent_neg)).clicked() {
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
                theme::wiki_divider(ui, &tp);

                match &self.update_state {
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
                            format!("Đã có bản mới: {}  (hiện tại v{})", info.tag_name, APP_VERSION),
                            13.5,
                            tp.accent_pos,
                        ));
                        ui.add_space(6.0);
                        ui.label(RichText::new("Ghi chú phát hành:").size(11.0).color(tp.text_muted));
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
                                    egui::Button::new(rt_bold("Tải & Cập nhật ngay", 11.5, tp.header_text))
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
                theme::wiki_divider(ui, &tp);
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
                            .color(tp.text_dim),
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
                    RichText::new("Dán link build hoặc mã ID (vd: https://deepwoken.co/builder?id=u8pI1nZh hoặc u8pI1nZh)")
                        .size(11.5)
                        .color(tp.text_muted),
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
                        11.5,
                        tp.header_text,
                    ))
                    .fill(tp.header_bg)
                    .stroke(Stroke::new(1.0_f32, tp.border_outer))
                    .rounding(Rounding::same(tp.rounding))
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
                    RichText::new("Tự động đồng bộ: INT/WLP/Erudition, Outfit, Neuroplasticity, Neural Overload, Bluestone Boots, Mantras và toàn bộ stat Equipment (441 món nhúng sẵn).")
                        .size(10.5)
                        .color(tp.text_dim),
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
                    ui.label(rt_bold(format!("Tổng: {} món", eq_sum.items.len()), 11.5, tp.text_main));
                    ui.label(RichText::new("•").color(tp.text_dim));
                    ui.label(rt_bold(format!("HP +{}", eq_sum.total_health), 11.5, tp.accent_pos));
                    ui.label(RichText::new("•").color(tp.text_dim));
                    ui.label(rt_bold(format!("Ether +{}", eq_sum.total_ether), 11.5, tp.accent_pos));
                    ui.label(RichText::new("•").color(tp.text_dim));
                    ui.label(rt_bold(format!("Phys +{:.0}%", eq_sum.total_phys), 11.5, tp.accent_warn));
                    ui.label(RichText::new("•").color(tp.text_dim));
                    ui.label(rt_bold(format!("Elem +{:.0}%", eq_sum.total_elem), 11.5, tp.accent_info));
                    ui.label(RichText::new("•").color(tp.text_dim));
                    ui.label(rt_bold(format!("Posture +{}", eq_sum.total_posture), 11.5, tp.text_main));
                    if eq_sum.total_sanity > 0 {
                        ui.label(RichText::new("•").color(tp.text_dim));
                        ui.label(rt_bold(format!("Sanity +{}", eq_sum.total_sanity), 11.5, tp.text_muted));
                    }
                });
                theme::wiki_divider(ui, &tp);

                ScrollArea::vertical().id_salt("equip_modal_scroll").max_height(500.0).show(ui, |ui| {
                    ui::draw_equipment_wiki_browser(ui, &eq_sum, &mut self.selected_equip_idx, "modal");
                });

                ui.add_space(6.0);
                ui.label(
                    RichText::new("Lưu ý: Chỉ số đồ tính theo DB deepwoken.co (innate + pips + Quality Stars + Drowned). Một số pip hiếm có thể chênh ±1 so với roll thực tế trong game.")
                        .size(10.0)
                        .color(tp.text_dim),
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
                            let active = self.theme_cfg.preset_name == pr.name;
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
                                if active && !pr.is_parchment { ac } else { txt_col },
                            ))
                            .fill(bg)
                            .stroke(Stroke::new(
                                if active { 2.0_f32 } else { 1.0_f32 },
                                if active { ac } else { tp.border_strong },
                            ))
                            .rounding(Rounding::same(tp.rounding))
                            .min_size(Vec2::new(158.0, 28.0));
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
                theme::wiki_divider(ui, &tp);
                ui.add_space(4.0);
                ui.label(rt_bold("2. Tùy chỉnh màu sắc chi tiết", 12.0, tp.accent_pos));
                ui.add_space(4.0);
                egui::Grid::new("theme_colors_grid")
                    .num_columns(4)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Accent chính:").size(11.5).color(tp.text_muted));
                        if ui.color_edit_button_srgb(&mut self.theme_cfg.accent).changed() {
                            self.theme_cfg.preset_name = "Custom".to_string();
                            dirty = true;
                        }
                        ui.label(RichText::new("Accent phụ:").size(11.5).color(tp.text_muted));
                        if ui.color_edit_button_srgb(&mut self.theme_cfg.accent_alt).changed() {
                            self.theme_cfg.preset_name = "Custom".to_string();
                            dirty = true;
                        }
                        ui.end_row();

                        ui.label(RichText::new("Màu nền chính:").size(11.5).color(tp.text_muted));
                        if ui.color_edit_button_srgb(&mut self.theme_cfg.bg_base).changed() {
                            self.theme_cfg.preset_name = "Custom".to_string();
                            dirty = true;
                        }
                        ui.label(RichText::new("Màu thẻ (Card):").size(11.5).color(tp.text_muted));
                        if ui.color_edit_button_srgb(&mut self.theme_cfg.surface).changed() {
                            self.theme_cfg.preset_name = "Custom".to_string();
                            dirty = true;
                        }
                        ui.end_row();
                    });

                ui.add_space(10.0);
                theme::wiki_divider(ui, &tp);
                ui.add_space(4.0);
                ui.label(rt_bold("3. Hình nền / GIF động / Video", 12.0, tp.accent_pos));
                ui.add_space(4.0);

                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            egui::Button::new(rt_bold("Chọn Ảnh / GIF / Video", 11.5, tp.header_text))
                                .fill(tp.header_bg)
                                .rounding(Rounding::same(tp.rounding)),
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
                        if ui.button(RichText::new("Xóa nền").color(tp.accent_neg)).clicked() {
                            clear_media = true;
                        }
                    }
                });

                if let Some(ref p) = self.theme_cfg.bg_media_path {
                    let fname = Path::new(p)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or(p.as_str());
                    ui.label(RichText::new(format!("File: {}", fname)).size(11.0).color(tp.text_main));
                }
                if let Some(ref st) = self.bg_player.status_msg {
                    ui.label(
                        RichText::new(st)
                            .size(10.5)
                            .color(if st.contains("Chưa có ffmpeg") || st.contains("Lỗi") || st.contains("Không") {
                                tp.accent_warn
                            } else {
                                tp.accent_pos
                            }),
                    );
                }
                if !self.bg_player.ffmpeg_available {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("Ảnh & GIF chạy thẳng. Để phát Video (.mp4/.webm/.mov/.mkv) cần ffmpeg:")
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
                    ui.label(RichText::new("Chế độ khung:").size(11.0).color(tp.text_muted));
                    if ui.selectable_value(&mut self.theme_cfg.bg_fit, BgFit::Cover, "Cover (phủ kín)").changed() {
                        dirty = true;
                    }
                    if ui.selectable_value(&mut self.theme_cfg.bg_fit, BgFit::Contain, "Contain (vừa khung)").changed() {
                        dirty = true;
                    }
                });

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Độ tối phủ nền:").size(11.0).color(tp.text_muted));
                    if ui.add(Slider::new(&mut self.theme_cfg.bg_dim, 0.0..=0.90).custom_formatter(|v, _| format!("{}%", (v * 100.0).round() as i32))).changed() {
                        dirty = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Độ đặc thẻ (Glass):").size(11.0).color(tp.text_muted));
                    if ui.add(Slider::new(&mut self.theme_cfg.panel_opacity, 0.35..=1.0).custom_formatter(|v, _| format!("{}%", (v * 100.0).round() as i32))).changed() {
                        dirty = true;
                    }
                });
                if self.bg_player.active_kind() == Some(bg_media::MediaKind::Video) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("FPS Video:").size(11.0).color(tp.text_muted));
                        if ui.add(Slider::new(&mut self.theme_cfg.video_fps, 8..=30).suffix(" fps")).changed() {
                            dirty = true;
                        }
                    });
                }

                ui.add_space(8.0);
                theme::wiki_divider(ui, &tp);
                ui.horizontal(|ui| {
                    if ui.button("Mặc định (Deepwoken Parchment)").clicked() {
                        self.theme_cfg = ThemeConfig::default();
                        self.bg_player.clear();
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
        self.handle_shortcuts(ctx);

        let metrics = ui::BuildMetrics::compute(self);
        let sel_count = metrics.selected.len();

        // 1) Optional Right Quick Wiki Inspector Sidebar (toggleable, full-height like deepwoken.co)
        if self.show_wiki_sidebar {
            egui::SidePanel::right("wiki_sidebar")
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
        }

        // 2) Parchment Double-Border Header (Build Name + Action Strip + Row 2 Quick Metrics)
        egui::TopBottomPanel::top("header")
            .frame(
                Frame::none()
                    .fill(cur_pal.bg_app)
                    .inner_margin(Margin::symmetric(14.0, 10.0)),
            )
            .show(ctx, |ui| ui::draw_header(self, ui, &metrics));

        // 3) Full-Width Connected 4-Tab Bar (Setup | Mantras | Simulator | Summary)
        egui::TopBottomPanel::top("tab_bar")
            .frame(
                Frame::none()
                    .fill(cur_pal.bg_app)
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
                    .fill(cur_pal.bg_app)
                    .inner_margin(Margin::symmetric(14.0, 12.0)),
            )
            .show(ctx, |ui| match self.active_tab {
                AppTab::Setup => ui::setup::draw(self, ui, &metrics),
                AppTab::Mantras => ui::mantras::draw(self, ui),
                AppTab::Simulator => ui::simulator::draw(self, ui, &metrics),
                AppTab::Summary => ui::summary::draw(self, ui, &metrics),
            });

        self.draw_modal_scrim(ctx);
        self.draw_mod_modal(ctx);
        self.draw_presets_modal(ctx);
        ui::compare::draw_modal(self, ctx);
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
                Frame::none()
                    .fill(if cur > 0 { tp.bg_warn } else { tp.bg_input })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if cur > 0 { tp.accent_warn } else { tp.border_inner },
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
                                    if cur > 0 { tp.accent_warn } else { tp.text_dim },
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
