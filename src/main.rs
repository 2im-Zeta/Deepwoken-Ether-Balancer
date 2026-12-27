#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod model;
mod updater;

use eframe::egui::{
    self, Align, Align2, Color32, ComboBox, DragValue, FontData,
    FontDefinitions, FontFamily, Frame, Layout, Margin, Pos2, Rect, RichText, Rounding,
    ScrollArea, Sense, Slider, Stroke, TextEdit, Vec2, Window,
};
use model::{
    gem_def, load_mantras, load_presets, modifier_tier, save_presets, short_mod_name,
    verify_mantras, BuildState, CostLevel, ItemState, Mantra, PresetEntry, ViewMode, GEMS,
    MODIFIERS, OUTFIT_OPTIONS, SPARKS,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use updater::{ReleaseInfo, UpdateEvent, UpdateUiState, APP_VERSION, REPO_SLUG};

// Palette (deep slate-navy dark mode)
const BG_APP: Color32 = Color32::from_rgb(11, 17, 32);
const BG_PANEL: Color32 = Color32::from_rgb(15, 23, 42);
const BG_CARD: Color32 = Color32::from_rgb(19, 29, 49);
const BG_INPUT: Color32 = Color32::from_rgb(22, 34, 56);
const BG_ROW_ALT: Color32 = Color32::from_rgb(16, 25, 43);
const BG_ROW_SEL: Color32 = Color32::from_rgb(20, 42, 68);
const BG_ROW_COMBO: Color32 = Color32::from_rgb(28, 39, 72);
const BORDER: Color32 = Color32::from_rgb(35, 50, 80);
const TEXT_MAIN: Color32 = Color32::from_rgb(226, 232, 240);
const TEXT_MUTED: Color32 = Color32::from_rgb(148, 163, 184);
const TEXT_DIM: Color32 = Color32::from_rgb(100, 116, 139);

const ACCENT_CYAN: Color32 = Color32::from_rgb(56, 189, 248);
const ACCENT_INDIGO: Color32 = Color32::from_rgb(99, 102, 241);
const ACCENT_GREEN: Color32 = Color32::from_rgb(52, 211, 153);
const BG_GREEN: Color32 = Color32::from_rgb(13, 51, 38);
const ACCENT_AMBER: Color32 = Color32::from_rgb(251, 191, 36);
const BG_AMBER: Color32 = Color32::from_rgb(58, 42, 10);
const ACCENT_ROSE: Color32 = Color32::from_rgb(251, 113, 133);
const BG_ROSE: Color32 = Color32::from_rgb(63, 21, 32);

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn log_line(msg: &str) {
    let _ = writeln!(io::stdout(), "{}", msg);
    let _ = io::stdout().flush();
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
    level: u8, // 0 = ok, 1 = med, 2 = high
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

    mod_modal: Option<ModModalState>,
    show_presets: bool,
    presets: Vec<PresetEntry>,
    preset_name_input: String,
    show_reset_confirm: bool,

    toast: Option<(String, Instant)>,
    last_mats_clipboard: String,

    update_state: UpdateUiState,
    update_rx: Option<Receiver<UpdateEvent>>,
    show_update_modal: bool,
    manual_update_check: bool,
}

impl BalancerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_vietnamese_fonts(&cc.egui_ctx);
        apply_dark_theme(&cc.egui_ctx);

        let mantras = load_mantras();
        let mut categories = vec!["ALL".to_string()];
        for m in &mantras {
            if !categories.contains(&m.category) {
                categories.push(m.category.clone());
            }
        }
        let presets = load_presets();
        let update_rx = Some(updater::spawn_check_thread());

        Self {
            mantras,
            categories,
            state: BuildState::default(),
            view: ViewMode::All,
            category: "ALL".to_string(),
            type_filter: "ALL".to_string(),
            search: String::new(),
            mod_modal: None,
            show_presets: false,
            presets,
            preset_name_input: String::new(),
            show_reset_confirm: false,
            toast: None,
            last_mats_clipboard: String::new(),
            update_state: UpdateUiState::Checking,
            update_rx,
            show_update_modal: false,
            manual_update_check: false,
        }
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
                        let info_c = info.clone();
                        self.update_state = UpdateUiState::Downloading {
                            info: info_c,
                            done,
                            total,
                        };
                    }
                }
                UpdateEvent::ReadyToRestart(_) => {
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
        if matches!(self.update_state, UpdateUiState::Checking | UpdateUiState::Downloading { .. }) {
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
            // Custom vector diamond logo badge (zero emoji dependency)
            let (rect, _) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, Rounding::same(9.0), Color32::from_rgb(18, 52, 86));
            p.rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.5_f32, ACCENT_CYAN));
            let c = rect.center();
            let d = 9.0;
            let pts = vec![
                Pos2::new(c.x, c.y - d),
                Pos2::new(c.x + d, c.y),
                Pos2::new(c.x, c.y + d),
                Pos2::new(c.x - d, c.y),
            ];
            p.add(egui::Shape::convex_polygon(pts, ACCENT_CYAN, Stroke::NONE));

            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("ETHER BALANCER")
                            .size(16.0)
                            .strong()
                            .color(TEXT_MAIN),
                    );
                    Frame::none()
                        .fill(Color32::from_rgb(20, 56, 89))
                        .rounding(Rounding::same(4.0))
                        .inner_margin(Margin::symmetric(6.0, 1.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("BY ZETA • RUST")
                                    .size(10.0)
                                    .strong()
                                    .color(ACCENT_CYAN),
                            );
                        });
                });
                ui.label(
                    RichText::new("Cân bằng Modifier, Deep Gem & Tempo theo từng build Deepwoken (244 Mantra) — Native GUI")
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui
                    .button(RichText::new("Reset").color(TEXT_MUTED))
                    .on_hover_text("Xóa chọn tất cả Mantra và đưa Modifier về mặc định")
                    .clicked()
                {
                    self.show_reset_confirm = true;
                }
                let has_update = matches!(self.update_state, UpdateUiState::Available(_));
                let upd_label = match &self.update_state {
                    UpdateUiState::Available(info) => format!("● v{} mới", info.version),
                    UpdateUiState::Downloading { .. } => "Đang tải...".to_string(),
                    _ => format!("v{}", APP_VERSION),
                };
                let upd_btn = egui::Button::new(
                    RichText::new(upd_label)
                        .size(11.5)
                        .strong()
                        .color(if has_update { BG_APP } else { TEXT_MUTED }),
                )
                .fill(if has_update { ACCENT_GREEN } else { BG_INPUT })
                .stroke(Stroke::new(1.0_f32, if has_update { ACCENT_GREEN } else { BORDER }))
                .rounding(Rounding::same(5.0));
                if ui
                    .add(upd_btn)
                    .on_hover_text("Kiểm tra cập nhật từ GitHub Releases")
                    .clicked()
                {
                    self.show_update_modal = true;
                    if matches!(self.update_state, UpdateUiState::Idle | UpdateUiState::UpToDate(_) | UpdateUiState::Error(_)) {
                        self.start_manual_update_check();
                    }
                }
                if ui.button("Presets").clicked() {
                    self.presets = load_presets();
                    self.preset_name_input = self.state.build_name.clone();
                    self.show_presets = true;
                }
                let auto_btn = egui::Button::new(
                    RichText::new("Auto-Tune")
                        .strong()
                        .color(Color32::from_rgb(8, 17, 30)),
                )
                .fill(ACCENT_CYAN)
                .rounding(Rounding::same(6.0));
                if ui
                    .add(auto_btn)
                    .on_hover_text("Tự động tối ưu Mod & Gem theo đúng Max Ether của build này")
                    .clicked()
                {
                    match self.state.auto_tune(&self.mantras) {
                        Ok(me) => self.show_toast(format!("Đã Auto-Tune cho build {} Ether!", me)),
                        Err(msg) => self.show_toast(msg),
                    }
                }
                if ui
                    .button("Import .json")
                    .on_hover_text("Mở file .json xuất từ Deepwoken Builder")
                    .clicked()
                {
                    self.open_import_dialog();
                }
                ui.add(
                    TextEdit::singleline(&mut self.state.build_name)
                        .hint_text("Tên build (vd: My Build)...")
                        .desired_width(180.0),
                );
            });
        });
    }

    fn draw_config_strip(&mut self, ui: &mut egui::Ui) {
        let max_ether = self.state.max_ether();
        let max_tempo = self.state.max_tempo();
        let reserve = self.state.reserve();
        let combo_budget = self.state.combo_budget();

        // Clamp tempo to new max
        if self.state.tempo > max_tempo {
            self.state.tempo = max_tempo;
        }

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 6.0);

            stat_drag(ui, "INT", &mut self.state.int_stat, 0..=100, 48.0);
            stat_drag(ui, "WLP", &mut self.state.wlp_stat, 0..=100, 48.0);
            stat_drag(ui, "Erudition", &mut self.state.erud, 0..=6, 40.0);
            stat_drag(ui, "Equip E", &mut self.state.equip_ether, 0..=400, 52.0);

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("Outfit Regen").size(10.5).color(TEXT_MUTED));
                let cur_label = OUTFIT_OPTIONS
                    .iter()
                    .find(|(_, v)| *v == self.state.outfit_regen)
                    .map(|(l, _)| *l)
                    .unwrap_or("Khác / +0%");
                ComboBox::from_id_salt("outfit_select")
                    .width(175.0)
                    .selected_text(cur_label)
                    .show_ui(ui, |ui| {
                        for &(label, val) in OUTFIT_OPTIONS {
                            ui.selectable_value(&mut self.state.outfit_regen, val, label);
                        }
                    });
            });

            ui.separator();

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Max Ether").size(10.5).strong().color(ACCENT_CYAN));
                    let prev_manual = self.state.manual_ether;
                    ui.checkbox(&mut self.state.manual_ether, RichText::new("Tự nhập").size(10.0).color(TEXT_MUTED));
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
                    ui.label(
                        RichText::new(format!("{} E", max_ether))
                            .size(15.0)
                            .strong()
                            .color(ACCENT_CYAN),
                    );
                }
            });

            readonly_stat(ui, "Max Tempo", format!("{}", max_tempo), TEXT_MAIN);
            readonly_stat(ui, "Dự phòng", format!("{} E", reserve), ACCENT_AMBER);
            readonly_stat(ui, "Ngân sách Combo", format!("{} E", combo_budget), ACCENT_CYAN);
        });

        ui.add_space(4.0);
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
            toggle_chip(
                ui,
                &mut self.state.overload,
                "Neural Overload (Cap 4)",
                "Cho phép tối đa 4 viên cùng loại modifier thay vì 3",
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
            view_tab(ui, &mut self.view, ViewMode::All, format!("Tất cả ({})", count_all));
            view_tab(ui, &mut self.view, ViewMode::Selected, format!("Trong Build ({})", count_sel));
            view_tab(ui, &mut self.view, ViewMode::Combo, format!("Combo chính ({})", count_combo));

            ui.add_space(6.0);
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("Tìm Mantra, Mod, Gem, ghi chú...")
                    .desired_width(210.0),
            );

            ComboBox::from_id_salt("type_filter")
                .width(105.0)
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
        });

        ui.add_space(4.0);
        // Category pills
        ScrollArea::horizontal()
            .id_salt("cat_pills")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    for c in &self.categories {
                        let active = &self.category == c;
                        let label = if c == "ALL" { "Tất cả hệ" } else { c.as_str() };
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .size(11.5)
                                .color(if active { BG_APP } else { TEXT_MUTED }),
                        )
                        .fill(if active { ACCENT_CYAN } else { BG_INPUT })
                        .stroke(Stroke::new(1.0_f32, if active { ACCENT_CYAN } else { BORDER }))
                        .rounding(Rounding::same(12.0));
                        if ui.add(btn).clicked() {
                            self.category = c.clone();
                        }
                    }
                });
            });

        ui.add_space(6.0);

        // Table Header
        Frame::none()
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(8.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    col_hdr(ui, 36.0, "Chọn");
                    col_hdr(ui, 38.0, "Cmb");
                    col_hdr(ui, 195.0, "Mantra");
                    col_hdr(ui, 56.0, "Gốc");
                    let rem = (ui.available_width() - 210.0).max(160.0);
                    col_hdr(ui, rem, "Modifiers & Spark");
                    col_hdr(ui, 112.0, "Deep Gem");
                    col_hdr(ui, 88.0, "Chi phí");
                });
            });

        ui.add_space(3.0);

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
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("Không có Mantra nào phù hợp bộ lọc hiện tại.")
                        .size(13.0)
                        .color(TEXT_DIM),
                );
            });
            return;
        }

        let mut modal_open_idx: Option<usize> = None;
        let row_h = 50.0;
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

                    let row_bg = if it.selected && it.combo {
                        BG_ROW_COMBO
                    } else if it.selected {
                        BG_ROW_SEL
                    } else if pos % 2 == 1 {
                        BG_ROW_ALT
                    } else {
                        BG_PANEL
                    };
                    let row_stroke = if it.selected && it.combo {
                        Stroke::new(1.0_f32, Color32::from_rgb(76, 98, 168))
                    } else if it.selected {
                        Stroke::new(1.0_f32, Color32::from_rgb(38, 86, 138))
                    } else {
                        Stroke::new(0.5_f32, Color32::from_rgb(26, 38, 62))
                    };

                    Frame::none()
                        .fill(row_bg)
                        .stroke(row_stroke)
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(8.0, 4.0))
                        .show(ui, |ui| {
                            ui.set_height(row_h - 10.0);
                            ui.horizontal_centered(|ui| {
                                // Select checkbox
                                ui.allocate_ui_with_layout(
                                    Vec2::new(36.0, 34.0),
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
                                    Vec2::new(38.0, 30.0),
                                    Layout::centered_and_justified(egui::Direction::LeftToRight),
                                    |ui| {
                                        let on = it.selected && it.combo;
                                        let cbtn = egui::Button::new(
                                            RichText::new(if on { "ON" } else { "—" })
                                                .size(10.0)
                                                .strong()
                                                .color(if on { BG_APP } else { TEXT_DIM }),
                                        )
                                        .fill(if on { ACCENT_AMBER } else { BG_INPUT })
                                        .rounding(Rounding::same(5.0))
                                        .min_size(Vec2::new(32.0, 24.0));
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

                                // Mantra Name + Meta
                                ui.allocate_ui_with_layout(
                                    Vec2::new(195.0, 38.0),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        let name_resp = ui.add(
                                            egui::Label::new(
                                                RichText::new(&m.name)
                                                    .size(12.5)
                                                    .strong()
                                                    .color(if it.selected {
                                                        Color32::WHITE
                                                    } else {
                                                        TEXT_MAIN
                                                    }),
                                            )
                                            .truncate(),
                                        );
                                        let meta = if m.note.is_empty() {
                                            format!("{} • {}", m.category, m.mtype)
                                        } else {
                                            format!("{} • {} • {}", m.category, m.mtype, m.note)
                                        };
                                        let meta_resp = ui.add(
                                            egui::Label::new(
                                                RichText::new(&meta).size(10.0).color(TEXT_MUTED),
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

                                // Modifiers & Spark summary + edit button
                                let mod_w = (ui.available_width() - 210.0).max(160.0);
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
                                        let btn_txt = if parts.is_empty() {
                                            "+ Mod / Spark".to_string()
                                        } else {
                                            parts.join("  •  ")
                                        };
                                        let has_mods = !parts.is_empty();
                                        let mbtn = egui::Button::new(
                                            RichText::new(btn_txt)
                                                .size(10.5)
                                                .color(if has_mods {
                                                    Color32::from_rgb(186, 230, 253)
                                                } else {
                                                    TEXT_DIM
                                                }),
                                        )
                                        .fill(if has_mods {
                                            Color32::from_rgb(24, 44, 72)
                                        } else {
                                            BG_INPUT
                                        })
                                        .stroke(Stroke::new(1.0_f32, BORDER))
                                        .rounding(Rounding::same(5.0))
                                        .truncate();
                                        if ui
                                            .add_sized([mod_w - 6.0, 26.0], mbtn)
                                            .on_hover_text("Bấm để chỉnh Modifiers & Spark")
                                            .clicked()
                                        {
                                            modal_open_idx = Some(idx);
                                        }
                                    },
                                );

                                // Deep Gem colored dropdown
                                let gd = gem_def(&it.gem);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(112.0, 28.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ComboBox::from_id_salt(("gem", &m.id))
                                            .width(108.0)
                                            .selected_text(
                                                RichText::new(if it.gem == "None" {
                                                    "— Gem —"
                                                } else {
                                                    &it.gem
                                                })
                                                .size(11.0)
                                                .strong()
                                                .color(rgb(gd.fg)),
                                            )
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
                                    },
                                );

                                // Cost Badge
                                let (fg, bg) = match lvl {
                                    CostLevel::Light => (ACCENT_GREEN, BG_GREEN),
                                    CostLevel::Mid => (ACCENT_AMBER, BG_AMBER),
                                    CostLevel::Heavy => (ACCENT_ROSE, BG_ROSE),
                                };
                                ui.allocate_ui_with_layout(
                                    Vec2::new(88.0, 34.0),
                                    Layout::centered_and_justified(egui::Direction::TopDown),
                                    |ui| {
                                        Frame::none()
                                            .fill(bg)
                                            .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.55)))
                                            .rounding(Rounding::same(5.0))
                                            .inner_margin(Margin::symmetric(6.0, 3.0))
                                            .show(ui, |ui| {
                                                ui.vertical_centered(|ui| {
                                                    ui.spacing_mut().item_spacing.y = 0.0;
                                                    ui.label(
                                                        RichText::new(format!("{} E", cost.final_cost))
                                                            .size(12.0)
                                                            .strong()
                                                            .color(fg),
                                                    );
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{} ({}%)",
                                                            lvl_label,
                                                            (pct * 100.0).round() as i32
                                                        ))
                                                        .size(9.5)
                                                        .color(fg),
                                                    );
                                                });
                                            });
                                    },
                                );
                            });
                        });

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
        let combo: Vec<Mantra> = selected
            .iter()
            .filter(|m| self.state.get_item(m).combo)
            .cloned()
            .collect();
        let active_combo: Vec<&Mantra> = if !combo.is_empty() {
            combo.iter().collect()
        } else {
            selected.iter().take(4).collect()
        };

        let costs: Vec<(&Mantra, ItemState, model::CostResult)> = selected
            .iter()
            .map(|m| {
                let it = self.state.get_item(m);
                let c = self.state.calc_cost(&it);
                (m, it, c)
            })
            .collect();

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
                ui.spacing_mut().item_spacing.y = 10.0;

                // 1) Verdict Card
                let (v_color, v_bg, v_title, v_desc) = if selected.is_empty() {
                    (
                        ACCENT_GREEN,
                        BG_CARD,
                        "Chưa chọn Mantra",
                        "Tick chọn Mantra bên trái hoặc bấm Import .json để tự tính theo đúng build của bạn.".to_string(),
                    )
                } else if combo_cost > max_ether
                    || heavy_count > heavy_limit + 1
                    || (combo_cost > combo_budget && heavy_count > heavy_limit)
                {
                    (
                        ACCENT_ROSE,
                        Color32::from_rgb(38, 17, 26),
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
                        Color32::from_rgb(38, 30, 14),
                        "Cân bằng (có đột biến)",
                        format!(
                            "Bạn có {}/{} chiêu nặng để tạo đột biến — nhớ giữ Tempo cao & hạn chế xả chiêu nặng ngay sau khi Vent.",
                            heavy_count, heavy_limit
                        ),
                    )
                } else {
                    (
                        ACCENT_GREEN,
                        Color32::from_rgb(13, 35, 31),
                        "Ổn định & tiết kiệm!",
                        format!(
                            "Chuỗi combo chỉ chiếm {}% Max Ether, vẫn dư {} E để cast Mobility hoặc phản công trong gank dài.",
                            pct_of_max, ether_left.max(0)
                        ),
                    )
                };

                card_frame(v_bg, v_color.linear_multiply(0.7)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                        ui.painter().circle_filled(dot_rect.center(), 5.0, v_color);
                        ui.label(RichText::new(v_title).size(14.5).strong().color(v_color));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            Frame::none()
                                .fill(BG_INPUT)
                                .rounding(Rounding::same(10.0))
                                .inner_margin(Margin::symmetric(8.0, 2.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(self.state.tier_label())
                                            .size(10.5)
                                            .color(TEXT_MUTED),
                                    );
                                });
                        });
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new(v_desc).size(11.5).color(TEXT_MAIN));
                    ui.add_space(8.0);

                    // Gauge labels
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Combo chính: {} / {} E", combo_cost, combo_budget))
                                .size(11.5)
                                .strong()
                                .color(TEXT_MAIN),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{}%", pct_of_max))
                                    .size(11.5)
                                    .strong()
                                    .color(v_color),
                            );
                        });
                    });

                    // Painted gauge bar with reserve zone
                    let gw = ui.available_width();
                    let (grect, _) = ui.allocate_exact_size(Vec2::new(gw, 14.0), Sense::hover());
                    let gp = ui.painter();
                    gp.rect_filled(grect, Rounding::same(7.0), Color32::from_rgb(24, 34, 54));
                    let reserve_frac = (reserve as f32 / max_ether.max(1) as f32).clamp(0.0, 0.5);
                    let res_x = grect.right() - grect.width() * reserve_frac;
                    gp.rect_filled(
                        Rect::from_min_max(Pos2::new(res_x, grect.top()), grect.max),
                        Rounding::same(7.0),
                        Color32::from_rgb(66, 44, 16),
                    );
                    let fill_frac = (combo_cost as f32 / max_ether.max(1) as f32).clamp(0.0, 1.0);
                    if fill_frac > 0.0 {
                        gp.rect_filled(
                            Rect::from_min_size(grect.min, Vec2::new(grect.width() * fill_frac, grect.height())),
                            Rounding::same(7.0),
                            v_color,
                        );
                    }
                    gp.line_segment(
                        [Pos2::new(res_x, grect.top() - 2.0), Pos2::new(res_x, grect.bottom() + 2.0)],
                        Stroke::new(1.5_f32, ACCENT_AMBER),
                    );

                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("Nhẹ: <{}E", th_light)).size(10.0).color(ACCENT_GREEN));
                        ui.label(RichText::new(format!("•  Vừa: {}-{}E", th_light, th_heavy)).size(10.0).color(ACCENT_AMBER));
                        ui.label(RichText::new(format!("•  Nặng: >{}E", th_heavy)).size(10.0).color(ACCENT_ROSE));
                    });

                    ui.add_space(6.0);
                    let kpi_col_w = ((ui.available_width() - 8.0) / 2.0).max(110.0);
                    egui::Grid::new("kpi_grid")
                        .num_columns(2)
                        .spacing([8.0, 6.0])
                        .min_col_width(kpi_col_w)
                        .max_col_width(kpi_col_w)
                        .show(ui, |ui| {
                            kpi_box(ui, "Chiêu nặng", format!("{} / {}", heavy_count, heavy_limit), if heavy_count > heavy_limit { ACCENT_ROSE } else { TEXT_MAIN });
                            kpi_box(ui, "TB / Chiêu", format!("{} E", avg_cost), TEXT_MAIN);
                            ui.end_row();
                            kpi_box(ui, "Tổng 1 lượt", format!("{} E", total_cost), TEXT_MAIN);
                            kpi_box(ui, "Dự phòng", format!("{} E", ether_left), if ether_left < reserve { ACCENT_ROSE } else { ACCENT_GREEN });
                            ui.end_row();
                        });
                });

                // 2) Tempo & Vent Simulator
                let regen = self.state.regen_per_sec();
                card_frame(BG_CARD, BORDER).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Mô phỏng Tempo & Vent").size(13.0).strong().color(TEXT_MAIN));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let vbtn = egui::Button::new(RichText::new("Vừa Vent (-40)").size(11.0).strong().color(ACCENT_ROSE))
                                .fill(BG_ROSE)
                                .stroke(Stroke::new(1.0_f32, ACCENT_ROSE.linear_multiply(0.6)))
                                .rounding(Rounding::same(5.0));
                            if ui.add(vbtn).clicked() {
                                self.state.tempo = (self.state.tempo - 40).max(0);
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [ui.available_width() - 78.0, 20.0],
                            Slider::new(&mut self.state.tempo, 0..=max_tempo).show_value(false),
                        );
                        ui.label(
                            RichText::new(format!("{} / {}", self.state.tempo, max_tempo))
                                .size(12.0)
                                .strong()
                                .color(ACCENT_CYAN),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("Hồi ước tính: ~{:.1} E/s", regen)).size(11.5).color(TEXT_MUTED));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let secs = if combo_cost > 0 { (combo_cost as f64 / regen).ceil() as i32 } else { 0 };
                            ui.label(RichText::new(format!("Hồi đủ Combo: ~{}s", secs)).size(11.5).color(TEXT_MAIN));
                        });
                    });
                    if self.state.tempo <= 0 {
                        ui.add_space(4.0);
                        Frame::none()
                            .fill(BG_ROSE)
                            .stroke(Stroke::new(1.0_f32, ACCENT_ROSE))
                            .rounding(Rounding::same(5.0))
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

                // 3) Smart Tips
                let mut tips: Vec<SmartTip> = Vec::new();
                if !selected.is_empty() {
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
                            it.gem != "Blue"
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
                        ui.label(RichText::new("Gợi ý tối ưu cho build").size(13.0).strong().color(TEXT_MAIN));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(format!("{}", tips.len())).size(11.0).color(TEXT_MUTED));
                        });
                    });
                    ui.add_space(4.0);
                    if tips.is_empty() {
                        ui.label(RichText::new("Mọi thứ sẽ tự phân tích ngay khi bạn chọn Mantra.").size(11.0).color(TEXT_DIM));
                    } else {
                        for tip in tips {
                            let (fg, bg) = match tip.level {
                                2 => (ACCENT_ROSE, BG_ROSE),
                                1 => (ACCENT_AMBER, BG_AMBER),
                                _ => (ACCENT_GREEN, BG_GREEN),
                            };
                            Frame::none()
                                .fill(bg.linear_multiply(0.75))
                                .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.45)))
                                .rounding(Rounding::same(5.0))
                                .inner_margin(Margin::symmetric(8.0, 5.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let w = if tip.action.is_some() {
                                            ui.available_width() - 72.0
                                        } else {
                                            ui.available_width()
                                        };
                                        ui.add_sized(
                                            [w.max(120.0), 0.0],
                                            egui::Label::new(RichText::new(&tip.text).size(11.0).color(TEXT_MAIN)).wrap(),
                                        );
                                        if let Some(act) = tip.action {
                                            if ui.small_button("Áp dụng").clicked() {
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

                // 4) Gem Distribution
                let mut gem_counts: BTreeMap<String, usize> = BTreeMap::new();
                for (_, it, _) in &costs {
                    let g = if it.gem.is_empty() { "None" } else { it.gem.as_str() };
                    *gem_counts.entry(g.to_string()).or_insert(0) += 1;
                }
                let mut gem_entries: Vec<(String, usize)> = gem_counts.into_iter().collect();
                gem_entries.sort_by(|a, b| b.1.cmp(&a.1));

                card_frame(BG_CARD, BORDER).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Phân bổ Deep Gems").size(13.0).strong().color(TEXT_MAIN));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(format!("{} chiêu", selected.len())).size(11.0).color(TEXT_MUTED));
                        });
                    });
                    ui.add_space(4.0);
                    if gem_entries.is_empty() {
                        ui.label(RichText::new("Chưa có Mantra nào trong build.").size(11.0).color(TEXT_DIM));
                    } else {
                        for (gname, cnt) in gem_entries {
                            let gd = gem_def(&gname);
                            let frac = cnt as f32 / selected.len().max(1) as f32;
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [86.0, 16.0],
                                    egui::Label::new(
                                        RichText::new(if gname == "None" { "Chưa gắn" } else { &gname })
                                            .size(11.0)
                                            .strong()
                                            .color(rgb(gd.fg)),
                                    ),
                                );
                                let bw = (ui.available_width() - 32.0).max(80.0);
                                let (br, _) = ui.allocate_exact_size(Vec2::new(bw, 10.0), Sense::hover());
                                ui.painter().rect_filled(br, Rounding::same(5.0), BG_INPUT);
                                ui.painter().rect_filled(
                                    Rect::from_min_size(br.min, Vec2::new(br.width() * frac, br.height())),
                                    Rounding::same(5.0),
                                    rgb(gd.color),
                                );
                                ui.label(RichText::new(format!("{}", cnt)).size(11.0).color(TEXT_MAIN));
                            });
                        }
                    }
                });

                // 5) Materials Shopping List
                let mut mats: BTreeMap<String, u32> = BTreeMap::new();
                for (_, it, _) in &costs {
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
                        ui.label(RichText::new("Nguyên liệu cần gom").size(13.0).strong().color(TEXT_MAIN));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("Copy").clicked() {
                                if self.last_mats_clipboard.is_empty() {
                                    self.show_toast("Chưa có nguyên liệu để copy.");
                                } else {
                                    ui.ctx().copy_text(self.last_mats_clipboard.clone());
                                    self.show_toast("Đã copy danh sách nguyên liệu!");
                                }
                            }
                        });
                    });
                    ui.add_space(4.0);
                    if mat_entries.is_empty() {
                        ui.label(RichText::new("Chưa cần nguyên liệu nào.").size(11.0).color(TEXT_DIM));
                    } else {
                        draw_wrapped_mat_chips(ui, &mat_entries);
                    }
                });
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

        Window::new(format!("Chỉnh Modifiers & Spark — {}", m.name))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(600.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!(
                        "Tối đa 18 viên tổng • Tối đa {} viên mỗi loại ({} • {})",
                        per_cap, m.category, m.mtype
                    ))
                    .size(11.5)
                    .color(TEXT_MUTED),
                );
                ui.add_space(6.0);

                let mut preview_it = self.state.get_item(&m);
                preview_it.mods = modal.temp_mods.clone();
                preview_it.spark = modal.temp_spark.clone();
                let preview = self.state.calc_cost(&preview_it);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Spark:").strong());
                    ComboBox::from_id_salt("modal_spark")
                        .width(190.0)
                        .selected_text(if modal.temp_spark == "None" {
                            "— Không Spark —"
                        } else {
                            &modal.temp_spark
                        })
                        .show_ui(ui, |ui| {
                            for sp in SPARKS {
                                let lbl = if *sp == "None" {
                                    "— Không Spark —"
                                } else {
                                    sp
                                };
                                ui.selectable_value(&mut modal.temp_spark, sp.to_string(), lbl);
                            }
                        });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} Ether ({}/18 mod)",
                                preview.final_cost, preview.total_mods
                            ))
                            .size(13.0)
                            .strong()
                            .color(ACCENT_CYAN),
                        );
                    });
                });

                ui.add_space(8.0);
                draw_mod_tier_grid(ui, "Tier 1 Modifiers (+10 E / viên • Neuro: +8)", 1, per_cap, &mut modal.temp_mods);
                ui.add_space(8.0);
                draw_mod_tier_grid(ui, "Tier 2 Modifiers (+20 E / viên • Neuro: +16)", 2, per_cap, &mut modal.temp_mods);

                ui.add_space(10.0);
                ui.separator();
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
                                egui::Button::new(
                                    RichText::new("Xong").strong().color(BG_APP),
                                )
                                .fill(ACCENT_CYAN),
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

        Window::new("Quản lý Presets")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(420.0)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut self.preset_name_input)
                            .hint_text("Tên preset muốn lưu...")
                            .desired_width(290.0),
                    );
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Lưu").strong().color(BG_APP))
                                .fill(ACCENT_CYAN),
                        )
                        .clicked()
                    {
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
                });

                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Lưu cục bộ tại: {}", model::resolve_presets_path().display()))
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
                                .rounding(Rounding::same(5.0))
                                .inner_margin(Margin::symmetric(8.0, 6.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(&p.name).strong().color(TEXT_MAIN));
                                            ui.label(
                                                RichText::new(format!("{} Mantra • {} Ether", p.count, p.max_ether))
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

        if let Some(i) = load_idx {
            let p = self.presets[i].clone();
            self.state = p.state;
            self.show_presets = false;
            self.show_toast(format!("Đã mở preset \"{}\"", p.name));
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
        Window::new("Xác nhận Reset")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(340.0)
            .show(ctx, |ui| {
                ui.label("Xóa toàn bộ Mantra đã chọn và đưa Modifier về mặc định Sheet?");
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Xác nhận").strong().color(Color32::WHITE))
                                    .fill(Color32::from_rgb(190, 38, 70)),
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

        Window::new("Cập nhật phần mềm — GitHub Releases")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(460.0)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Phiên bản hiện tại: v{}", APP_VERSION)).strong().color(TEXT_MAIN));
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
                        ui.label(RichText::new("Bấm \"Kiểm tra lại\" để kiểm tra bản phát hành mới.").color(TEXT_MUTED));
                    }
                    UpdateUiState::Checking => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Đang kiểm tra phiên bản mới từ GitHub...");
                        });
                    }
                    UpdateUiState::UpToDate(v) => {
                        ui.label(
                            RichText::new(format!("Bạn đang dùng phiên bản mới nhất (v{}).", v))
                                .strong()
                                .color(ACCENT_GREEN),
                        );
                    }
                    UpdateUiState::Available(info) => {
                        ui.label(
                            RichText::new(format!("Đã có bản mới: {} (bạn đang ở v{})", info.tag_name, APP_VERSION))
                                .size(13.5)
                                .strong()
                                .color(ACCENT_GREEN),
                        );
                        ui.add_space(4.0);
                        ui.label(RichText::new("Ghi chú phát hành:").size(11.5).color(TEXT_MUTED));
                        Frame::none()
                            .fill(BG_INPUT)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(5.0))
                            .inner_margin(Margin::same(8.0))
                            .show(ui, |ui| {
                                ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                                    let notes = if info.notes.trim().is_empty() {
                                        "(Không có ghi chú phát hành)"
                                    } else {
                                        info.notes.trim()
                                    };
                                    ui.label(RichText::new(notes).size(11.5).color(TEXT_MAIN));
                                });
                            });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Tải & Cập nhật ngay").strong().color(BG_APP),
                                    )
                                    .fill(ACCENT_GREEN),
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
                        ui.label(
                            RichText::new(format!("Đang tải {} ({})...", info.asset_name, info.tag_name))
                                .strong()
                                .color(ACCENT_CYAN),
                        );
                        let frac = total
                            .filter(|&t| t > 0)
                            .map(|t| (*done as f32 / t as f32).clamp(0.0, 1.0))
                            .unwrap_or(0.0);
                        ui.add(egui::ProgressBar::new(frac).show_percentage());
                        let mb_done = *done as f64 / (1024.0 * 1024.0);
                        let detail = match total {
                            Some(t) => format!("{:.2} / {:.2} MB (đang xác thực SHA256 sau khi tải)", mb_done, *t as f64 / (1024.0 * 1024.0)),
                            None => format!("{:.2} MB...", mb_done),
                        };
                        ui.label(RichText::new(detail).size(11.0).color(TEXT_MUTED));
                    }
                    UpdateUiState::Error(msg) => {
                        Frame::none()
                            .fill(BG_ROSE)
                            .stroke(Stroke::new(1.0_f32, ACCENT_ROSE))
                            .rounding(Rounding::same(5.0))
                            .inner_margin(Margin::same(8.0))
                            .show(ui, |ui| {
                                ui.label(RichText::new(msg).size(11.5).color(ACCENT_ROSE));
                            });
                    }
                }

                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    let busy = matches!(self.update_state, UpdateUiState::Checking | UpdateUiState::Downloading { .. });
                    if ui.add_enabled(!busy, egui::Button::new("Kiểm tra lại")).clicked() {
                        trigger_check = true;
                    }
                    ui.label(
                        RichText::new("Presets trong %AppData% luôn được giữ nguyên.")
                            .size(10.0)
                            .color(TEXT_DIM),
                    );
                });
            });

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
            .anchor(Align2::RIGHT_BOTTOM, [-20.0, -20.0])
            .show(ctx, |ui| {
                Frame::none()
                    .fill(Color32::from_rgb(20, 42, 68))
                    .stroke(Stroke::new(1.2_f32, ACCENT_CYAN))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::symmetric(14.0, 8.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).size(12.0).strong().color(TEXT_MAIN));
                    });
            });
    }
}

impl eframe::App for BalancerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_updater(ctx);

        egui::TopBottomPanel::top("topbar")
            .frame(
                Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::symmetric(14.0, 10.0)),
            )
            .show(ctx, |ui| self.draw_topbar(ui));

        egui::TopBottomPanel::top("config_strip")
            .frame(
                Frame::none()
                    .fill(Color32::from_rgb(13, 21, 38))
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::symmetric(14.0, 8.0)),
            )
            .show(ctx, |ui| self.draw_config_strip(ui));

        egui::SidePanel::right("dashboard")
            .resizable(true)
            .default_width(370.0)
            .min_width(330.0)
            .max_width(480.0)
            .frame(
                Frame::none()
                    .fill(BG_APP)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::same(10.0)),
            )
            .show(ctx, |ui| self.draw_right_dashboard(ui));

        egui::CentralPanel::default()
            .frame(Frame::none().fill(BG_APP).inner_margin(Margin::same(10.0)))
            .show(ctx, |ui| self.draw_left_panel(ui));

        self.draw_mod_modal(ctx);
        self.draw_presets_modal(ctx);
        self.draw_reset_modal(ctx);
        self.draw_update_modal(ctx);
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
    ui.label(RichText::new(heading).size(12.0).strong().color(ACCENT_INDIGO));
    ui.add_space(3.0);
    let mods: Vec<_> = MODIFIERS.iter().filter(|m| m.tier == tier).collect();
    egui::Grid::new(("mod_grid", tier))
        .num_columns(2)
        .spacing([10.0, 6.0])
        .min_col_width(275.0)
        .show(ui, |ui| {
            for (i, md) in mods.iter().enumerate() {
                Frame::none()
                    .fill(BG_INPUT)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(5.0))
                    .inner_margin(Margin::symmetric(8.0, 5.0))
                    .show(ui, |ui| {
                        ui.set_width(268.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.label(RichText::new(md.name).size(11.5).strong().color(TEXT_MAIN));
                                ui.label(RichText::new(md.eff).size(10.0).color(TEXT_MUTED));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let cur = temp_mods.get(md.name).copied().unwrap_or(0);
                                let total: u32 = temp_mods.values().sum();
                                if ui.small_button("+").clicked() && cur < per_cap && total < 18 {
                                    temp_mods.insert(md.name.to_string(), cur + 1);
                                }
                                ui.label(
                                    RichText::new(format!("{}", cur))
                                        .size(12.0)
                                        .strong()
                                        .color(if cur > 0 { ACCENT_CYAN } else { TEXT_DIM }),
                                );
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
    let font_id = egui::FontId::proportional(11.0);
    let pad_x = 8.0;
    let pad_y = 4.0;
    let gap_x = 6.0;
    let gap_y = 6.0;
    let max_w = ui.available_width().max(80.0);

    let mut rows: Vec<Vec<(std::sync::Arc<egui::Galley>, f32, f32)>> = Vec::new();
    let mut cur_row: Vec<(std::sync::Arc<egui::Galley>, f32, f32)> = Vec::new();
    let mut cur_w = 0.0_f32;

    for (name, cnt) in entries {
        let label = format!("{}x {}", cnt, name);
        let galley = ui.painter().layout_no_wrap(label, font_id.clone(), TEXT_MAIN);
        let chip_w = galley.size().x + pad_x * 2.0;
        let chip_h = galley.size().y + pad_y * 2.0;

        let needed = if cur_row.is_empty() {
            chip_w
        } else {
            gap_x + chip_w
        };
        if !cur_row.is_empty() && cur_w + needed > max_w {
            rows.push(cur_row);
            cur_row = vec![(galley, chip_w, chip_h)];
            cur_w = chip_w;
        } else {
            cur_row.push((galley, chip_w, chip_h));
            cur_w += needed;
        }
    }
    if !cur_row.is_empty() {
        rows.push(cur_row);
    }

    for (ri, row) in rows.iter().enumerate() {
        let row_h = row.iter().map(|(_, _, h)| *h).fold(20.0_f32, f32::max);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(max_w, row_h), Sense::hover());
        let mut x = rect.left();
        let p = ui.painter();
        for (galley, cw, ch) in row {
            let crect = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(*cw, *ch));
            p.rect_filled(crect, Rounding::same(5.0), BG_INPUT);
            p.rect_stroke(crect, Rounding::same(5.0), Stroke::new(1.0_f32, BORDER));
            let text_pos = Pos2::new(crect.left() + pad_x, crect.top() + pad_y);
            p.galley(text_pos, std::sync::Arc::clone(galley), TEXT_MAIN);
            x += cw + gap_x;
        }
        if ri + 1 < rows.len() {
            ui.add_space(gap_y - ui.spacing().item_spacing.y.min(gap_y));
        }
    }
}

fn card_frame(bg: Color32, stroke: Color32) -> Frame {
    Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, stroke))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(11.0))
}

fn kpi_box(ui: &mut egui::Ui, label: &str, value: String, color: Color32) {
    egui::Frame::none()
        .fill(BG_INPUT)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(6.0))
        .inner_margin(Margin::symmetric(8.0, 6.0))
        .show(ui, |ui| {
            ui.set_min_width(120.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(label).size(10.0).color(TEXT_MUTED));
                ui.label(RichText::new(value).size(14.0).strong().color(color));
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
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(label).size(10.5).color(TEXT_MUTED));
        ui.add_sized([w, 22.0], DragValue::new(val).range(range));
    });
}

fn readonly_stat(ui: &mut egui::Ui, label: &str, val: String, color: Color32) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(label).size(10.5).color(TEXT_MUTED));
        ui.label(RichText::new(val).size(14.0).strong().color(color));
    });
}

fn toggle_chip(ui: &mut egui::Ui, val: &mut bool, label: &str, tip: &str) {
    let active = *val;
    let btn = egui::Button::new(
        RichText::new(if active { format!("● {}", label) } else { format!("○ {}", label) })
            .size(11.0)
            .color(if active { ACCENT_CYAN } else { TEXT_MUTED }),
    )
    .fill(if active { Color32::from_rgb(18, 48, 76) } else { BG_INPUT })
    .stroke(Stroke::new(1.0_f32, if active { ACCENT_CYAN } else { BORDER }))
    .rounding(Rounding::same(12.0));
    if ui.add(btn).on_hover_text(tip).clicked() {
        *val = !*val;
    }
}

fn view_tab(ui: &mut egui::Ui, cur: &mut ViewMode, target: ViewMode, label: String) {
    let active = *cur == target;
    let btn = egui::Button::new(
        RichText::new(label)
            .size(11.5)
            .strong()
            .color(if active { Color32::WHITE } else { TEXT_MUTED }),
    )
    .fill(if active { ACCENT_INDIGO } else { BG_INPUT })
    .stroke(Stroke::new(1.0_f32, if active { ACCENT_INDIGO } else { BORDER }))
    .rounding(Rounding::same(6.0));
    if ui.add(btn).clicked() {
        *cur = target;
    }
}

fn col_hdr(ui: &mut egui::Ui, w: f32, text: &str) {
    ui.add_sized(
        [w, 16.0],
        egui::Label::new(RichText::new(text).size(10.5).strong().color(TEXT_MUTED)),
    );
}

fn install_vietnamese_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert("vn_ui".to_owned(), FontData::from_owned(bytes));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "vn_ui".to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push("vn_ui".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

fn apply_dark_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG_APP;
    v.window_fill = BG_PANEL;
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.window_rounding = Rounding::same(8.0);
    v.override_text_color = Some(TEXT_MAIN);
    v.widgets.noninteractive.bg_fill = BG_CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.inactive.bg_fill = BG_INPUT;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.inactive.rounding = Rounding::same(5.0);
    v.widgets.hovered.bg_fill = Color32::from_rgb(31, 48, 78);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_CYAN);
    v.widgets.active.bg_fill = Color32::from_rgb(36, 58, 94);
    v.selection.bg_fill = Color32::from_rgb(30, 82, 130);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT_CYAN);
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
    if (c1, c2, c3) != (98, 84, 62) {
        log_line(&format!("FAIL:math {} {} {}", c1, c2, c3));
        return 1;
    }
    log_line(&format!(
        "OK:native-rust-egui mantras={} storm_blades={}/{}/{} browser=none http=none",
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

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(&format!("Deepwoken Ether Balancer v{} — By Zeta (Native Rust)", APP_VERSION))
            .with_inner_size([1420.0, 880.0])
            .with_min_inner_size([1080.0, 680.0]),
        ..Default::default()
    };

    eframe::run_native(
        "DeepwokenEtherBalancer",
        options,
        Box::new(|cc| Ok(Box::new(BalancerApp::new(cc)))),
    )
}
