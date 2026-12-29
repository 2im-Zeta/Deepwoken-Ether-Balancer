use eframe::egui::{
    self, Color32, ColorImage, Frame, Margin, Pos2, Rect, Rounding, Sense, Stroke, TextureHandle,
    TextureOptions,
};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BgFit {
    Cover,
    Contain,
}

pub const CURRENT_THEME_VERSION: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThemeConfig {
    pub preset_name: String,
    pub accent: [u8; 3],
    pub accent_alt: [u8; 3],
    pub bg_base: [u8; 3],
    pub surface: [u8; 3],
    pub bg_media_path: Option<String>,
    pub bg_fit: BgFit,
    /// Darkness scrim placed directly over the image/GIF/video (0.0 ..= 0.90)
    pub bg_dim: f32,
    /// Opacity of panels/cards when a background media is loaded (0.35 ..= 1.0)
    pub panel_opacity: f32,
    pub media_paused: bool,
    pub video_fps: u32,
    #[serde(default)]
    pub theme_version: u32,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self::preset_by_name("Deepwoken Parchment")
    }
}

pub struct ThemePreset {
    pub name: &'static str,
    pub accent: [u8; 3],
    pub accent_alt: [u8; 3],
    pub bg_base: [u8; 3],
    pub surface: [u8; 3],
    pub is_parchment: bool,
}

pub const PRESETS: &[ThemePreset] = &[
    ThemePreset {
        name: "Deepwoken Parchment",
        accent: [62, 122, 85],      // #3E7A55 Moss Emerald
        accent_alt: [23, 28, 26],   // #171C1A Deep Slate Emerald
        bg_base: [14, 19, 17],      // #0E1311 Outer Canvas
        surface: [226, 222, 201],   // #E2DEC9 Warm Parchment Card
        is_parchment: true,
    },
    ThemePreset {
        name: "Soft Charcoal",
        accent: [107, 155, 210],
        accent_alt: [78, 122, 168],
        bg_base: [19, 21, 26],
        surface: [28, 31, 38],
        is_parchment: false,
    },
    ThemePreset {
        name: "Obsidian Blue",
        accent: [96, 165, 250],
        accent_alt: [29, 78, 216],
        bg_base: [6, 8, 13],
        surface: [13, 18, 29],
        is_parchment: false,
    },
    ThemePreset {
        name: "Abyssal Navy",
        accent: [56, 189, 248],
        accent_alt: [37, 99, 235],
        bg_base: [10, 16, 29],
        surface: [20, 31, 53],
        is_parchment: false,
    },
    ThemePreset {
        name: "Deepwoken Depths",
        accent: [45, 212, 191],
        accent_alt: [52, 211, 153],
        bg_base: [8, 20, 22],
        surface: [16, 34, 38],
        is_parchment: false,
    },
    ThemePreset {
        name: "Bloodrend Crimson",
        accent: [251, 113, 133],
        accent_alt: [244, 114, 182],
        bg_base: [20, 10, 15],
        surface: [36, 18, 27],
        is_parchment: false,
    },
    ThemePreset {
        name: "Solar Gold",
        accent: [251, 191, 36],
        accent_alt: [249, 115, 22],
        bg_base: [18, 15, 11],
        surface: [33, 27, 20],
        is_parchment: false,
    },
    ThemePreset {
        name: "Frostdraw Glaze",
        accent: [125, 211, 252],
        accent_alt: [59, 130, 246],
        bg_base: [9, 17, 30],
        surface: [18, 34, 56],
        is_parchment: false,
    },
];

fn luminance(rgb: [u8; 3]) -> f32 {
    0.299 * rgb[0] as f32 + 0.587 * rgb[1] as f32 + 0.114 * rgb[2] as f32
}

impl ThemeConfig {
    pub fn preset_by_name(name: &str) -> Self {
        let p = PRESETS
            .iter()
            .find(|x| x.name.eq_ignore_ascii_case(name))
            .unwrap_or(&PRESETS[0]);
        Self {
            preset_name: p.name.to_string(),
            accent: p.accent,
            accent_alt: p.accent_alt,
            bg_base: p.bg_base,
            surface: p.surface,
            bg_media_path: None,
            bg_fit: BgFit::Cover,
            bg_dim: 0.45,
            panel_opacity: 0.92,
            media_paused: false,
            video_fps: 15,
            theme_version: CURRENT_THEME_VERSION,
        }
    }

    pub fn apply_preset(&mut self, name: &str) {
        let p = PRESETS
            .iter()
            .find(|x| x.name.eq_ignore_ascii_case(name))
            .unwrap_or(&PRESETS[0]);
        self.preset_name = p.name.to_string();
        self.accent = p.accent;
        self.accent_alt = p.accent_alt;
        self.bg_base = p.bg_base;
        self.surface = p.surface;
    }

    pub fn palette(&self, has_media: bool) -> ThemePalette {
        let alpha = if has_media {
            (self.panel_opacity.clamp(0.35, 1.0) * 255.0).round() as u8
        } else {
            255
        };
        let canvas_alpha = if has_media {
            ((self.panel_opacity.clamp(0.35, 1.0) * 0.42) * 255.0).round() as u8
        } else {
            255
        };
        let panel_alpha = if has_media {
            ((self.panel_opacity.clamp(0.35, 1.0) * 0.94) * 255.0).round() as u8
        } else {
            255
        };

        let mix = |a: [u8; 3], b: [u8; 3], t: f32| -> [u8; 3] {
            [
                (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t).clamp(0.0, 255.0) as u8,
                (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t).clamp(0.0, 255.0) as u8,
                (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t).clamp(0.0, 255.0) as u8,
            ]
        };
        let c_a = |rgb: [u8; 3], a: u8| Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], a);
        let c = |rgb: [u8; 3]| Color32::from_rgb(rgb[0], rgb[1], rgb[2]);

        let is_parchment = PRESETS
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(&self.preset_name))
            .map(|p| p.is_parchment)
            .unwrap_or_else(|| luminance(self.surface) > 155.0);

        if is_parchment {
            let card_rgb = self.surface; // #E2DEC9 default
            let header_card_rgb = mix(self.surface, [205, 200, 180], 0.28); // ~#DCD8C8
            let input_rgb = mix(self.surface, [244, 241, 231], 0.48); // #EBE8DA
            let row_alt_rgb = mix(self.surface, [196, 191, 171], 0.32); // #D7D2BE
            let row_sel_rgb = mix(self.surface, [62, 122, 85], 0.14);
            let row_combo_rgb = mix(self.surface, [168, 120, 42], 0.16);
            let dark_bar_rgb = [23, 28, 26]; // #171C1A
            let outer_border_rgb = [26, 30, 28]; // #1A1E1C
            let inner_border_rgb = [140, 137, 122]; // #8C897A
            let divider_rgb = [181, 176, 158]; // #B5B09E
            let accent_soft_rgb = mix(self.surface, self.accent, 0.18);

            ThemePalette {
                is_light_cards: true,
                rounding: 1.5,
                bg_app: c_a(self.bg_base, canvas_alpha),
                bg_panel: c_a(header_card_rgb, panel_alpha),
                bg_panel_solid: c(card_rgb),
                bg_card: c_a(card_rgb, alpha),
                bg_input: c_a(input_rgb, if has_media { alpha.max(225) } else { 255 }),
                bg_row_alt: c_a(row_alt_rgb, alpha),
                bg_row_sel: c_a(row_sel_rgb, alpha.max(215)),
                bg_row_combo: c_a(row_combo_rgb, alpha.max(220)),
                border_strong: c(outer_border_rgb),
                border_outer: c(outer_border_rgb),
                border_inner: c(inner_border_rgb),
                divider: c(divider_rgb),
                accent_soft: c_a(accent_soft_rgb, if has_media { 235 } else { 255 }),
                header_bg: c_a(dark_bar_rgb, if has_media { alpha.max(228) } else { 255 }),
                header_text: c([236, 232, 217]),       // #ECE8D9
                header_text_muted: c([213, 208, 190]), // #D5D0BE
                canvas_text: c([236, 232, 217]),       // #ECE8D9
                canvas_text_muted: c([165, 168, 156]),
                text_main: c([31, 29, 26]),            // #1F1D1A
                text_muted: c([94, 91, 82]),           // #5E5B52
                text_dim: c([99, 95, 85]),             // #635F55 (>=4.6:1 on #E2DEC9)
                text_on_accent: c([236, 232, 217]),    // #ECE8D9
                accent_pos: c([62, 122, 85]),          // #3E7A55
                bg_pos: c_a([209, 224, 211], alpha.max(220)),
                accent_warn: c([138, 94, 30]),         // #8A5E1E
                bg_warn: c_a([232, 219, 192], alpha.max(220)),
                accent_neg: c([158, 58, 50]),          // #9E3A32
                bg_neg: c_a([235, 212, 207], alpha.max(220)),
                accent_info: c([47, 94, 133]),         // #2F5E85
            }
        } else {
            let panel_rgb = mix(self.bg_base, self.surface, 0.45);
            let config_rgb = mix(self.bg_base, self.surface, 0.25);
            let input_rgb = mix(self.surface, [226, 232, 240], 0.045);
            let alt_rgb = mix(self.bg_base, self.surface, 0.65);
            let border_rgb = mix(self.surface, [148, 163, 184], 0.14);
            let border_strong_rgb = mix(self.surface, [148, 163, 184], 0.28);
            let accent_soft_rgb = mix(self.surface, self.accent, 0.18);
            let row_sel_rgb = mix(self.surface, self.accent, 0.11);
            let row_combo_rgb = mix(self.surface, [212, 175, 106], 0.10);

            ThemePalette {
                is_light_cards: false,
                rounding: 4.0,
                bg_app: c_a(self.bg_base, canvas_alpha),
                bg_panel: c_a(panel_rgb, panel_alpha),
                bg_panel_solid: c(panel_rgb),
                bg_card: c_a(self.surface, alpha),
                bg_input: c_a(input_rgb, if has_media { alpha.max(210) } else { 255 }),
                bg_row_alt: c_a(alt_rgb, alpha),
                bg_row_sel: c_a(row_sel_rgb, alpha.max(195)),
                bg_row_combo: c_a(row_combo_rgb, alpha.max(205)),
                border_strong: c(border_strong_rgb),
                border_outer: c(border_strong_rgb),
                border_inner: c(border_rgb),
                divider: c(border_rgb),
                accent_soft: c_a(accent_soft_rgb, if has_media { 225 } else { 255 }),
                header_bg: c_a(config_rgb, if has_media { alpha.max(220) } else { 255 }),
                header_text: c([226, 232, 240]),
                header_text_muted: c([148, 163, 184]),
                canvas_text: c([226, 232, 240]),
                canvas_text_muted: c([148, 163, 184]),
                text_main: c([226, 232, 240]),
                text_muted: c([148, 163, 184]),
                text_dim: c([130, 145, 166]),
                text_on_accent: c([16, 19, 26]),
                accent_pos: c([110, 185, 152]),
                bg_pos: c_a([24, 41, 36], alpha.max(215)),
                accent_warn: c([212, 175, 106]),
                bg_warn: c_a([43, 37, 26], alpha.max(215)),
                accent_neg: c([214, 122, 130]),
                bg_neg: c_a([46, 30, 34], alpha.max(215)),
                accent_info: c([122, 149, 196]),
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub is_light_cards: bool,
    pub rounding: f32,
    pub bg_app: Color32,
    pub bg_panel: Color32,
    pub bg_panel_solid: Color32,
    pub bg_card: Color32,
    pub bg_input: Color32,
    pub bg_row_alt: Color32,
    pub bg_row_sel: Color32,
    pub bg_row_combo: Color32,
    pub border_strong: Color32,
    pub border_outer: Color32,
    pub border_inner: Color32,
    pub divider: Color32,
    pub accent_soft: Color32,
    pub header_bg: Color32,
    pub header_text: Color32,
    pub header_text_muted: Color32,
    pub canvas_text: Color32,
    pub canvas_text_muted: Color32,
    pub text_main: Color32,
    pub text_muted: Color32,
    pub text_dim: Color32,
    pub text_on_accent: Color32,
    pub accent_pos: Color32,
    pub bg_pos: Color32,
    pub accent_warn: Color32,
    pub bg_warn: Color32,
    pub accent_neg: Color32,
    pub bg_neg: Color32,
    pub accent_info: Color32,
}

#[derive(Clone)]
struct ProceduralTextures {
    dark_canvas: TextureHandle,
    parchment_grain: TextureHandle,
}

#[inline]
fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

/// Generates a seamless 128x128 dark filigree/diamond lattice overlay with subtle micro-noise.
fn build_dark_canvas_tile() -> ColorImage {
    const S: usize = 128;
    let mut pixels = Vec::with_capacity(S * S);
    for y in 0..S {
        for x in 0..S {
            let n = (hash_u32(
                (y as u32).wrapping_mul(374_761_393) ^ (x as u32).wrapping_mul(668_265_263),
            ) & 0xFF) as i32;
            let noise_a = ((n % 7) - 3).max(0) as u8; // subtle 0..3 alpha variation

            // Tileable 32x32 diamond lattice (4 repeats per 128px tile)
            let mx = (x % 32) as i32;
            let my = (y % 32) as i32;
            let dist = (mx - 16).abs() + (my - 16).abs();
            let is_line = dist == 15 || dist == 16;
            let is_inner_diamond = dist == 5;
            let is_dot = dist <= 1;

            let (r, g, b, a) = if is_line {
                (170u8, 188u8, 174u8, 12u8) // ~4.7% subtle emerald-sage lattice
            } else if is_inner_diamond {
                (180u8, 195u8, 178u8, 9u8)  // ~3.5% filigree accent
            } else if is_dot {
                (196u8, 204u8, 184u8, 14u8) // tiny center diamond dot
            } else {
                (210u8, 218u8, 205u8, noise_a)
            };
            pixels.push(Color32::from_rgba_unmultiplied(r, g, b, a));
        }
    }
    ColorImage {
        size: [S, S],
        pixels,
    }
}

/// Generates a seamless 128x128 aged parchment micro-grain overlay (+/-3..5 RGB + faint scratches).
fn build_parchment_grain_tile() -> ColorImage {
    const S: usize = 128;
    let mut pixels = Vec::with_capacity(S * S);
    for y in 0..S {
        // Horizontal fiber drift (very faint warm paper streaks)
        let streak_h = hash_u32((y as u32).wrapping_mul(92_821).wrapping_add(17)) & 0xFF;
        let streak_on = streak_h == 13 || streak_h == 77 || streak_h == 191 || streak_h == 230;
        for x in 0..S {
            let h = hash_u32(
                (y as u32).wrapping_mul(1_597_334_677) ^ (x as u32).wrapping_mul(3_812_015_801),
            );
            let grain = (h & 0x0F) as i32; // 0..15
            let dark_speck = (h >> 8) & 0xFF;

            let (r, g, b, a) = if dark_speck == 0 {
                // Rare tiny aged paper fleck
                (92u8, 82u8, 66u8, 22u8)
            } else if streak_on && ((x + (y / 2)) % 47) < 26 {
                (118u8, 108u8, 88u8, 10u8)
            } else if grain < 5 {
                // Slight dark micro-grain (~-3..-5 RGB after alpha blend)
                (76u8, 68u8, 52u8, (6 + (4 - grain) * 2) as u8)
            } else if grain > 11 {
                // Slight bright paper fiber (~+3 RGB)
                (252u8, 248u8, 232u8, (6 + (grain - 11) * 2) as u8)
            } else {
                (0u8, 0u8, 0u8, 0u8)
            };
            pixels.push(Color32::from_rgba_unmultiplied(r, g, b, a));
        }
    }
    ColorImage {
        size: [S, S],
        pixels,
    }
}

fn get_or_init_textures(ctx: &egui::Context) -> ProceduralTextures {
    if let Some(cached) = ctx.data(|d| d.get_temp::<ProceduralTextures>(egui::Id::new("deb_proc_textures"))) {
        return cached;
    }
    let dark_canvas = ctx.load_texture(
        "deb_dark_canvas_tile",
        build_dark_canvas_tile(),
        TextureOptions::LINEAR_REPEAT,
    );
    let parchment_grain = ctx.load_texture(
        "deb_parchment_grain_tile",
        build_parchment_grain_tile(),
        TextureOptions::LINEAR_REPEAT,
    );
    let bundle = ProceduralTextures {
        dark_canvas,
        parchment_grain,
    };
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::new("deb_proc_textures"), bundle.clone());
    });
    bundle
}

/// Paints the subtle repeating dark filigree tile onto a panel rect when no custom media is active.
pub fn paint_canvas_texture(
    painter: &egui::Painter,
    rect: Rect,
    ctx: &egui::Context,
    has_media: bool,
) {
    if has_media || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let tex = get_or_init_textures(ctx).dark_canvas;
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(rect.width() / 128.0, rect.height() / 128.0));
    painter.image(tex.id(), rect, uv, Color32::WHITE);
}

/// Paints the subtle repeating parchment micro-grain overlay inside a light parchment card.
pub fn paint_parchment_texture(
    painter: &egui::Painter,
    rect: Rect,
    ctx: &egui::Context,
    tp: &ThemePalette,
) {
    if !tp.is_light_cards || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let tex = get_or_init_textures(ctx).parchment_grain;
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(rect.width() / 128.0, rect.height() / 128.0));
    painter.image(tex.id(), rect, uv, Color32::WHITE);
}

/// Reusable Deepwoken-style double-bordered frame (outer `#1A1E1C` + inset inner `#8C897A`).
pub fn double_border_frame(tp: &ThemePalette, fill: Color32, margin: Margin) -> Frame {
    let r = Rounding::same(tp.rounding);
    Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, tp.border_outer))
        .rounding(r)
        .inner_margin(margin)
}

/// Paints the engraved inner border line, optional top bevel highlight, and 4 subtle corner ticks.
pub fn paint_inner_border(painter: &egui::Painter, rect: Rect, tp: &ThemePalette) {
    let inset = rect.shrink(2.5);
    if inset.width() > 4.0 && inset.height() > 4.0 {
        // 1px soft top bevel highlight for tactile parchment depth
        if tp.is_light_cards {
            painter.line_segment(
                [
                    Pos2::new(rect.left() + 1.5, rect.top() + 1.2),
                    Pos2::new(rect.right() - 1.5, rect.top() + 1.2),
                ],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 252, 240, 105)),
            );
        }
        painter.rect_stroke(
            inset,
            Rounding::same((tp.rounding - 0.5).max(0.5)),
            Stroke::new(1.0_f32, tp.border_inner),
        );
        if tp.is_light_cards && inset.width() > 24.0 && inset.height() > 24.0 {
            paint_corner_ticks(painter, inset, Color32::from_rgb(94, 91, 82));
        }
    }
}

/// Draws a full double-bordered parchment card with cached micro-grain overlay, top bevel, and corner ticks.
pub fn show_double_border_card<R>(
    ui: &mut egui::Ui,
    tp: &ThemePalette,
    fill: Color32,
    margin: Margin,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let bg_slot = ui.painter().add(egui::Shape::Noop);
    let inner = double_border_frame(tp, fill, margin).show(ui, add_contents);
    let rect = inner.response.rect;
    // Place the parchment micro-grain BEHIND the card content (Wait: Frame::fill is drawn after bg_slot,
    // so we overlay very low-alpha grain right over the card rect — contrast stays >= 11:1 for #1F1D1A!).
    let _ = bg_slot;
    paint_parchment_texture(ui.painter(), rect.shrink(1.0), ui.ctx(), tp);
    paint_inner_border(ui.painter(), rect, tp);
    inner
}

/// Draws a crisp 1px horizontal divider rule (`#B5B09E` on parchment).
pub fn wiki_divider(ui: &mut egui::Ui, tp: &ThemePalette) {
    let w = ui.available_width().max(8.0);
    let (r, _) = ui.allocate_exact_size(egui::Vec2::new(w, 1.0), Sense::hover());
    ui.painter().rect_filled(r, Rounding::ZERO, tp.divider);
}

/// Darkens bright gem foreground tints when displayed on warm parchment so contrast stays >= 4.5:1.
pub fn gem_text_color(fg_rgb: [u8; 3], tp: &ThemePalette) -> Color32 {
    if !tp.is_light_cards {
        return Color32::from_rgb(fg_rgb[0], fg_rgb[1], fg_rgb[2]);
    }
    let darken = |v: u8| ((v as f32 * 0.48).round() as u8).clamp(18, 165);
    Color32::from_rgb(darken(fg_rgb[0]), darken(fg_rgb[1]), darken(fg_rgb[2]))
}

pub fn resolve_theme_path() -> PathBuf {
    let mut candidates = Vec::new();
    if let Ok(appdata) = env::var("APPDATA") {
        if !appdata.is_empty() {
            candidates.push(PathBuf::from(appdata).join("DeepwokenEtherBalancer").join("theme.json"));
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("theme.json"));
        }
    }
    candidates.push(env::temp_dir().join("DeepwokenEtherBalancer_theme.json"));

    for p in candidates {
        if let Some(parent) = p.parent() {
            if fs::create_dir_all(parent).is_ok() {
                return p;
            }
        }
    }
    env::temp_dir().join("theme.json")
}

pub fn migrate_theme_if_outdated(cfg: &mut ThemeConfig) -> bool {
    if cfg.theme_version >= CURRENT_THEME_VERSION {
        return false;
    }
    // Upgrade palette once to Deepwoken Parchment & Dark Emerald/Slate,
    // strictly preserving user's wallpaper/GIF/video settings.
    cfg.apply_preset("Deepwoken Parchment");
    cfg.theme_version = CURRENT_THEME_VERSION;
    true
}

pub fn load_theme() -> ThemeConfig {
    let path = resolve_theme_path();
    let Ok(txt) = fs::read_to_string(path) else {
        return ThemeConfig::default();
    };
    let mut cfg: ThemeConfig = serde_json::from_str(&txt).unwrap_or_default();
    if migrate_theme_if_outdated(&mut cfg) {
        let _ = save_theme(&cfg);
    }
    cfg
}

pub fn save_theme(cfg: &ThemeConfig) -> Result<(), String> {
    let path = resolve_theme_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let data = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, &data).and_then(|_| fs::rename(&tmp, &path)).is_ok() {
        return Ok(());
    }
    let _ = fs::remove_file(&tmp);
    fs::write(&path, data).map_err(|e| e.to_string())
}

/// Subtle corner ornament ticks inside engraved parchment frames.
pub fn paint_corner_ticks(painter: &egui::Painter, rect: Rect, color: Color32) {
    let len = 5.0;
    let corners = [
        (rect.left_top(), 1.0, 1.0),
        (rect.right_top(), -1.0, 1.0),
        (rect.left_bottom(), 1.0, -1.0),
        (rect.right_bottom(), -1.0, -1.0),
    ];
    for (p, dx, dy) in corners {
        painter.line_segment([p, Pos2::new(p.x + dx * len, p.y)], Stroke::new(1.2_f32, color));
        painter.line_segment([p, Pos2::new(p.x, p.y + dy * len)], Stroke::new(1.2_f32, color));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_presets_and_palette_work() {
        let mut cfg = ThemeConfig::default();
        assert_eq!(cfg.preset_name, "Deepwoken Parchment");
        assert_eq!(cfg.bg_base, [14, 19, 17]);
        assert_eq!(cfg.surface, [226, 222, 201]);
        assert_eq!(cfg.accent, [62, 122, 85]);
        let p_solid = cfg.palette(false);
        assert!(p_solid.is_light_cards);
        assert_eq!(p_solid.bg_card.a(), 255);
        assert_eq!(p_solid.text_main, Color32::from_rgb(31, 29, 26));
        assert_eq!(p_solid.border_outer, Color32::from_rgb(26, 30, 28));
        assert_eq!(p_solid.border_inner, Color32::from_rgb(140, 137, 122));

        cfg.apply_preset("Solar Gold");
        cfg.panel_opacity = 0.7;
        let p_glass = cfg.palette(true);
        assert!(!p_glass.is_light_cards);
        assert!(p_glass.bg_card.a() < 200);
        assert!(p_glass.bg_app.a() < 120);
    }

    #[test]
    fn procedural_tiles_generate_expected_dimensions() {
        let dark = build_dark_canvas_tile();
        assert_eq!(dark.size, [128, 128]);
        assert_eq!(dark.pixels.len(), 128 * 128);
        let grain = build_parchment_grain_tile();
        assert_eq!(grain.size, [128, 128]);
        assert_eq!(grain.pixels.len(), 128 * 128);
    }

    #[test]
    fn migrate_theme_switches_to_parchment_and_preserves_media() {
        let mut old: ThemeConfig = serde_json::from_str(
            r#"{
                "presetName": "Soft Charcoal",
                "accent": [107, 155, 210],
                "accentAlt": [78, 122, 168],
                "bgBase": [19, 21, 26],
                "surface": [28, 31, 38],
                "bgMediaPath": "C:\\wall.mp4",
                "bgFit": "Cover",
                "bgDim": 0.2,
                "panelOpacity": 0.72,
                "mediaPaused": true,
                "videoFps": 24,
                "themeVersion": 2
            }"#,
        )
        .unwrap();
        assert_eq!(old.theme_version, 2);
        assert!(migrate_theme_if_outdated(&mut old));
        assert_eq!(old.preset_name, "Deepwoken Parchment");
        assert_eq!(old.bg_media_path.as_deref(), Some("C:\\wall.mp4"));
        assert!((old.panel_opacity - 0.72).abs() < 1e-6);
        assert!(old.media_paused);
        assert_eq!(old.video_fps, 24);
        assert_eq!(old.theme_version, CURRENT_THEME_VERSION);
        // Second call must NOT overwrite future user customizations
        old.apply_preset("Bloodrend Crimson");
        assert!(!migrate_theme_if_outdated(&mut old));
        assert_eq!(old.preset_name, "Bloodrend Crimson");
    }
}
