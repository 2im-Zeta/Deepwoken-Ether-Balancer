use eframe::egui::Color32;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BgFit {
    Cover,
    Contain,
}

pub const CURRENT_THEME_VERSION: u32 = 2;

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
        Self::preset_by_name("Soft Charcoal")
    }
}

pub struct ThemePreset {
    pub name: &'static str,
    pub accent: [u8; 3],
    pub accent_alt: [u8; 3],
    pub bg_base: [u8; 3],
    pub surface: [u8; 3],
}

pub const PRESETS: &[ThemePreset] = &[
    ThemePreset {
        name: "Soft Charcoal",
        accent: [107, 155, 210],    // #6B9BD2 Soft Slate Blue (5.69:1 on #1C1F26, 6.41:1 w/ dark btn text)
        accent_alt: [78, 122, 168], // #4E7AA8 Muted Steel Blue
        bg_base: [19, 21, 26],      // #13151A Soft Slate Charcoal
        surface: [28, 31, 38],      // #1C1F26 Soft Card Surface
    },
    ThemePreset {
        name: "Obsidian Blue",
        accent: [96, 165, 250],
        accent_alt: [29, 78, 216],
        bg_base: [6, 8, 13],
        surface: [13, 18, 29],
    },
    ThemePreset {
        name: "Abyssal Navy",
        accent: [56, 189, 248],
        accent_alt: [37, 99, 235],
        bg_base: [10, 16, 29],
        surface: [20, 31, 53],
    },
    ThemePreset {
        name: "Deepwoken Depths",
        accent: [45, 212, 191],
        accent_alt: [52, 211, 153],
        bg_base: [8, 20, 22],
        surface: [16, 34, 38],
    },
    ThemePreset {
        name: "Bloodrend Crimson",
        accent: [251, 113, 133],
        accent_alt: [244, 114, 182],
        bg_base: [20, 10, 15],
        surface: [36, 18, 27],
    },
    ThemePreset {
        name: "Solar Gold",
        accent: [251, 191, 36],
        accent_alt: [249, 115, 22],
        bg_base: [18, 15, 11],
        surface: [33, 27, 20],
    },
    ThemePreset {
        name: "Frostdraw Glaze",
        accent: [125, 211, 252],
        accent_alt: [59, 130, 246],
        bg_base: [9, 17, 30],
        surface: [18, 34, 56],
    },
    ThemePreset {
        name: "Void Obsidian",
        accent: [192, 132, 252],
        accent_alt: [129, 140, 248],
        bg_base: [8, 8, 12],
        surface: [20, 19, 30],
    },
];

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
            panel_opacity: 0.86,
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
            ((self.panel_opacity.clamp(0.35, 1.0) * 0.90) * 255.0).round() as u8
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

        let panel_rgb = mix(self.bg_base, self.surface, 0.45);
        let config_rgb = mix(self.bg_base, self.surface, 0.25);
        let input_rgb = mix(self.surface, [226, 232, 240], 0.045);
        let alt_rgb = mix(self.bg_base, self.surface, 0.65);
        let border_rgb = mix(self.surface, [148, 163, 184], 0.12);
        let border_strong_rgb = mix(self.surface, [148, 163, 184], 0.24);
        let accent_soft_rgb = mix(self.surface, self.accent, 0.18);
        let row_sel_rgb = mix(self.surface, self.accent, 0.11);
        let row_combo_rgb = mix(self.surface, [212, 175, 106], 0.10);

        ThemePalette {
            bg_app: c_a(self.bg_base, canvas_alpha),
            bg_panel: c_a(panel_rgb, panel_alpha),
            bg_panel_solid: c(panel_rgb),
            bg_config: c_a(config_rgb, panel_alpha),
            bg_card: c_a(self.surface, alpha),
            bg_input: c_a(input_rgb, if has_media { alpha.max(210) } else { 255 }),
            bg_row_alt: c_a(alt_rgb, alpha),
            bg_row_sel: c_a(row_sel_rgb, alpha.max(195)),
            bg_row_combo: c_a(row_combo_rgb, alpha.max(205)),
            border: c(border_rgb),
            border_strong: c(border_strong_rgb),
            accent: c(self.accent),
            accent_soft: c_a(accent_soft_rgb, if has_media { 225 } else { 255 }),
            accent_alt: c(self.accent_alt),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub bg_app: Color32,
    pub bg_panel: Color32,
    pub bg_panel_solid: Color32,
    pub bg_config: Color32,
    pub bg_card: Color32,
    pub bg_input: Color32,
    pub bg_row_alt: Color32,
    pub bg_row_sel: Color32,
    pub bg_row_combo: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    #[allow(dead_code)]
    pub accent_alt: Color32,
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
    // Switch colors to the new eye-friendly Soft Charcoal palette once,
    // while strictly preserving user's wallpaper/GIF/video settings.
    cfg.apply_preset("Soft Charcoal");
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_presets_and_palette_work() {
        let mut cfg = ThemeConfig::default();
        assert_eq!(cfg.preset_name, "Soft Charcoal");
        assert_eq!(cfg.bg_base, [19, 21, 26]);
        assert_eq!(cfg.surface, [28, 31, 38]);
        assert_eq!(cfg.accent, [107, 155, 210]);
        let p_solid = cfg.palette(false);
        assert_eq!(p_solid.bg_card.a(), 255);

        cfg.apply_preset("Solar Gold");
        cfg.panel_opacity = 0.7;
        let p_glass = cfg.palette(true);
        assert!(p_glass.bg_card.a() < 200);
        assert!(p_glass.bg_app.a() < 120);
        assert_eq!(p_glass.accent, Color32::from_rgb(251, 191, 36));
    }

    #[test]
    fn migrate_theme_switches_to_soft_charcoal_and_preserves_media() {
        let mut old: ThemeConfig = serde_json::from_str(
            r#"{
                "presetName": "Obsidian Blue",
                "accent": [96, 165, 250],
                "accentAlt": [29, 78, 216],
                "bgBase": [6, 8, 13],
                "surface": [13, 18, 29],
                "bgMediaPath": "C:\\wall.mp4",
                "bgFit": "Cover",
                "bgDim": 0.2,
                "panelOpacity": 0.72,
                "mediaPaused": true,
                "videoFps": 24,
                "themeVersion": 1
            }"#,
        )
        .unwrap();
        assert_eq!(old.theme_version, 1);
        assert!(migrate_theme_if_outdated(&mut old));
        assert_eq!(old.preset_name, "Soft Charcoal");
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
