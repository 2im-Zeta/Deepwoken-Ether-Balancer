use crate::model::{gem_def, short_mod_name, BuildState, CostLevel, DefensiveBreakdown};
use crate::ui::BuildMetrics;
use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};
use std::fs;
use std::path::Path;

const W: u32 = 1200;
const H: u32 = 760;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTheme {
    Parchment,
    Dark,
}

#[derive(Clone, Copy)]
struct CardColors {
    is_parchment: bool,
    bg: Rgba<u8>,
    card: Rgba<u8>,
    input: Rgba<u8>,
    border: Rgba<u8>,
    inner_border: Option<Rgba<u8>>,
    header_text: Rgba<u8>,
    header_sub: Rgba<u8>,
    text: Rgba<u8>,
    muted: Rgba<u8>,
    dim: Rgba<u8>,
    accent: Rgba<u8>,
    accent_bg: Rgba<u8>,
    accent_fg: Rgba<u8>,
    pos: Rgba<u8>,
    pos_bg: Rgba<u8>,
    warn: Rgba<u8>,
    warn_bg: Rgba<u8>,
    neg: Rgba<u8>,
    neg_bg: Rgba<u8>,
    info: Rgba<u8>,
    section_hdr: Rgba<u8>,
}

impl CardColors {
    fn parchment() -> Self {
        Self {
            is_parchment: true,
            bg: Rgba([14, 19, 17, 255]),          // #0E1311
            card: Rgba([226, 222, 201, 255]),     // #E2DEC9
            input: Rgba([235, 232, 218, 255]),    // #EBE8DA
            border: Rgba([26, 30, 28, 255]),      // #1A1E1C
            inner_border: Some(Rgba([140, 137, 122, 255])), // #8C897A
            header_text: Rgba([236, 232, 217, 255]), // #ECE8D9 on dark emerald
            header_sub: Rgba([186, 189, 176, 255]),
            text: Rgba([31, 29, 26, 255]),        // #1F1D1A
            muted: Rgba([94, 91, 82, 255]),       // #5E5B52
            dim: Rgba([102, 98, 88, 255]),
            accent: Rgba([23, 28, 26, 255]),      // #171C1A badge fill
            accent_bg: Rgba([23, 28, 26, 255]),
            accent_fg: Rgba([236, 232, 217, 255]),
            pos: Rgba([62, 122, 85, 255]),        // #3E7A55
            pos_bg: Rgba([209, 224, 211, 255]),
            warn: Rgba([138, 94, 30, 255]),       // #8A5E1E
            warn_bg: Rgba([232, 219, 192, 255]),
            neg: Rgba([158, 58, 50, 255]),        // #9E3A32
            neg_bg: Rgba([235, 212, 207, 255]),
            info: Rgba([47, 94, 133, 255]),       // #2F5E85
            section_hdr: Rgba([23, 28, 26, 255]),
        }
    }

    fn dark() -> Self {
        Self {
            is_parchment: false,
            bg: Rgba([19, 21, 26, 255]),          // #13151A
            card: Rgba([28, 31, 38, 255]),        // #1C1F26
            input: Rgba([35, 39, 48, 255]),       // #232730
            border: Rgba([42, 47, 58, 255]),      // #2A2F3A
            inner_border: None,
            header_text: Rgba([226, 232, 240, 255]),
            header_sub: Rgba([148, 163, 184, 255]),
            text: Rgba([226, 232, 240, 255]),     // #E2E8F0
            muted: Rgba([148, 163, 184, 255]),    // #94A3B8
            dim: Rgba([130, 145, 166, 255]),      // #8291A6
            accent: Rgba([107, 155, 210, 255]),   // #6B9BD2
            accent_bg: Rgba([38, 49, 65, 255]),
            accent_fg: Rgba([107, 155, 210, 255]),
            pos: Rgba([110, 185, 152, 255]),      // #6EB998
            pos_bg: Rgba([24, 41, 36, 255]),
            warn: Rgba([212, 175, 106, 255]),     // #D4AF6A
            warn_bg: Rgba([43, 37, 26, 255]),
            neg: Rgba([214, 122, 130, 255]),      // #D67A82
            neg_bg: Rgba([46, 30, 34, 255]),
            info: Rgba([107, 155, 210, 255]),
            section_hdr: Rgba([107, 155, 210, 255]),
        }
    }

    fn for_theme(t: ExportTheme) -> Self {
        match t {
            ExportTheme::Parchment => Self::parchment(),
            ExportTheme::Dark => Self::dark(),
        }
    }

    fn gem_fg(&self, fg_rgb: [u8; 3]) -> Rgba<u8> {
        if !self.is_parchment {
            return Rgba([fg_rgb[0], fg_rgb[1], fg_rgb[2], 255]);
        }
        let d = |v: u8| ((v as f32 * 0.48).round() as u8).clamp(18, 165);
        Rgba([d(fg_rgb[0]), d(fg_rgb[1]), d(fg_rgb[2]), 255])
    }
}

fn load_font(candidates: &[&str]) -> Option<FontArc> {
    for p in candidates {
        if let Ok(bytes) = fs::read(p) {
            if let Ok(f) = FontArc::try_from_vec(bytes) {
                return Some(f);
            }
        }
    }
    None
}

fn blend_pixel(img: &mut RgbaImage, x: i32, y: i32, color: Rgba<u8>, cov: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let a = (cov.clamp(0.0, 1.0) * (color[3] as f32 / 255.0)).clamp(0.0, 1.0);
    if a <= 0.001 {
        return;
    }
    let p = img.get_pixel_mut(x as u32, y as u32);
    let inv = 1.0 - a;
    p[0] = (color[0] as f32 * a + p[0] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    p[1] = (color[1] as f32 * a + p[1] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    p[2] = (color[2] as f32 * a + p[2] as f32 * inv).round().clamp(0.0, 255.0) as u8;
    p[3] = 255;
}

fn draw_rounded_rect(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    r: f32,
    fill: Rgba<u8>,
    border: Option<Rgba<u8>>,
) {
    let x1 = x + w;
    let y1 = y + h;
    for py in y..y1 {
        for px in x..x1 {
            let cx = if (px as f32) < x as f32 + r {
                x as f32 + r
            } else if (px as f32) > x1 as f32 - 1.0 - r {
                x1 as f32 - 1.0 - r
            } else {
                px as f32
            };
            let cy = if (py as f32) < y as f32 + r {
                y as f32 + r
            } else if (py as f32) > y1 as f32 - 1.0 - r {
                y1 as f32 - 1.0 - r
            } else {
                py as f32
            };
            let dx = px as f32 - cx;
            let dy = py as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= r + 0.5 {
                let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
                if let Some(bc) = border {
                    let is_edge = px == x
                        || py == y
                        || px == x1 - 1
                        || py == y1 - 1
                        || dist >= r - 1.0;
                    blend_pixel(img, px, py, if is_edge { bc } else { fill }, cov);
                } else {
                    blend_pixel(img, px, py, fill, cov);
                }
            }
        }
    }
}

fn draw_card(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, cc: &CardColors) {
    let r = if cc.is_parchment { 2.0 } else { 10.0 };
    draw_rounded_rect(img, x, y, w, h, r, cc.card, Some(cc.border));
    if cc.is_parchment {
        // Subtle parchment grain noise inside card
        for py in (y + 3)..(y + h - 3) {
            for px in (x + 3)..(x + w - 3) {
                let mut hsh = (py as u32).wrapping_mul(1_597_334_677) ^ (px as u32).wrapping_mul(3_812_015_801);
                hsh ^= hsh >> 16;
                hsh = hsh.wrapping_mul(0x7feb_352d);
                let g = (hsh & 0x0F) as i32;
                if g < 4 {
                    blend_pixel(img, px, py, Rgba([78, 70, 54, 10]), 1.0);
                } else if g > 12 {
                    blend_pixel(img, px, py, Rgba([252, 248, 232, 10]), 1.0);
                }
            }
        }
        if let Some(ib) = cc.inner_border {
            draw_rounded_rect(img, x + 3, y + 3, w - 6, h - 6, 1.0, Rgba([0, 0, 0, 0]), Some(ib));
            // Subtle corner ticks
            let t = 5;
            let tick_c = Rgba([94, 91, 82, 255]);
            for i in 0..t {
                blend_pixel(img, x + 3 + i, y + 3, tick_c, 1.0);
                blend_pixel(img, x + 3, y + 3 + i, tick_c, 1.0);
                blend_pixel(img, x + w - 4 - i, y + 3, tick_c, 1.0);
                blend_pixel(img, x + w - 4, y + 3 + i, tick_c, 1.0);
                blend_pixel(img, x + 3 + i, y + h - 4, tick_c, 1.0);
                blend_pixel(img, x + 3, y + h - 4 - i, tick_c, 1.0);
                blend_pixel(img, x + w - 4 - i, y + h - 4, tick_c, 1.0);
                blend_pixel(img, x + w - 4, y + h - 4 - i, tick_c, 1.0);
            }
        }
    }
}

fn draw_diamond(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, color: Rgba<u8>) {
    for dy in -r..=r {
        for dx in -r..=r {
            if dx.abs() + dy.abs() <= r {
                blend_pixel(img, cx + dx, cy + dy, color, 1.0);
            }
        }
    }
}

fn measure_text(font: &FontArc, text: &str, size: f32) -> f32 {
    let scaled = font.as_scaled(PxScale::from(size));
    let mut w = 0.0f32;
    let mut prev = None;
    for ch in text.chars() {
        let gid = scaled.glyph_id(ch);
        if let Some(pg) = prev {
            w += scaled.kern(pg, gid);
        }
        w += scaled.h_advance(gid);
        prev = Some(gid);
    }
    w
}

fn truncate_to_width(font: &FontArc, text: &str, size: f32, max_w: f32) -> String {
    if measure_text(font, text, size) <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut next = out.clone();
        next.push(ch);
        next.push_str("...");
        if measure_text(font, &next, size) > max_w {
            break;
        }
        out.push(ch);
    }
    out.push_str("...");
    out
}

fn draw_text(img: &mut RgbaImage, font: &FontArc, text: &str, x: f32, y_top: f32, size: f32, color: Rgba<u8>) {
    let scaled = font.as_scaled(PxScale::from(size));
    let baseline = y_top + scaled.ascent();
    let mut pen_x = x;
    let mut prev = None;
    for ch in text.chars() {
        let gid = scaled.glyph_id(ch);
        if let Some(pg) = prev {
            pen_x += scaled.kern(pg, gid);
        }
        let glyph = gid.with_scale_and_position(PxScale::from(size), ab_glyph::point(pen_x, baseline));
        if let Some(og) = font.outline_glyph(glyph) {
            let bounds = og.px_bounds();
            og.draw(|gx, gy, cov| {
                blend_pixel(
                    img,
                    bounds.min.x as i32 + gx as i32,
                    bounds.min.y as i32 + gy as i32,
                    color,
                    cov,
                );
            });
        }
        pen_x += scaled.h_advance(gid);
        prev = Some(gid);
    }
}

fn draw_text_right(img: &mut RgbaImage, font: &FontArc, text: &str, x_right: f32, y_top: f32, size: f32, color: Rgba<u8>) {
    let w = measure_text(font, text, size);
    draw_text(img, font, text, x_right - w, y_top, size, color);
}

fn draw_bar(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, frac: f32, fg: Rgba<u8>, cc: &CardColors) {
    let r = if cc.is_parchment { 1.5 } else { (h as f32) * 0.5 };
    draw_rounded_rect(img, x, y, w, h, r, cc.input, Some(cc.border));
    let fw = ((w as f32 * frac.clamp(0.0, 1.0)).round() as i32).max(0);
    if fw > 2 {
        draw_rounded_rect(img, x, y, fw, h, r, fg, None);
    }
}

pub fn render_summary_card(
    state: &BuildState,
    m: &BuildMetrics,
    def: &DefensiveBreakdown,
    version: &str,
    theme: ExportTheme,
) -> Result<RgbaImage, String> {
    let cc = CardColors::for_theme(theme);
    let reg = load_font(&[
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
    ])
    .ok_or_else(|| "Không tìm thấy font hệ thống Windows (Segoe UI / Arial).".to_string())?;
    let bold = load_font(&[
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\arialbd.ttf",
        r"C:\Windows\Fonts\tahomabd.ttf",
    ])
    .unwrap_or_else(|| reg.clone());

    let mut img = RgbaImage::from_pixel(W, H, cc.bg);

    // Subtle diamond lattice watermark on dark emerald canvas (matches Parchment UI!)
    if cc.is_parchment {
        for py in 0..H as i32 {
            for px in 0..W as i32 {
                let mx = px % 32;
                let my = py % 32;
                let dist = (mx - 16).abs() + (my - 16).abs();
                if dist == 15 || dist == 16 || dist <= 1 {
                    blend_pixel(&mut img, px, py, Rgba([170, 188, 174, 11]), 1.0);
                }
            }
        }
    }

    // Subtle top accent stripe
    let top_stripe = if cc.is_parchment { cc.pos } else { cc.accent };
    for x in 0..W {
        for y in 0..4 {
            img.put_pixel(x, y, top_stripe);
        }
    }

    // Header
    draw_diamond(&mut img, 52, 54, 15, if cc.is_parchment { cc.pos } else { cc.accent });
    draw_diamond(&mut img, 52, 54, 8, cc.bg);
    let title = if state.build_name.trim().is_empty() {
        "Deepwoken Build Summary"
    } else {
        state.build_name.trim()
    };
    let title_fit = truncate_to_width(&bold, title, 34.0, 760.0);
    draw_text(&mut img, &bold, &title_fit, 80.0, 26.0, 34.0, cc.header_text);
    let meta = format!(
        "Power {}  •  Outfit: {}  •  {} Mantra ({} Combo chính)",
        state.power.clamp(1, 20),
        if state.outfit_name.is_empty() { "Chưa rõ" } else { state.outfit_name.as_str() },
        m.selected.len(),
        m.combo.len()
    );
    draw_text(&mut img, &reg, &meta, 80.0, 68.0, 17.0, cc.header_sub);

    let badge_r = if cc.is_parchment { 2.0 } else { 8.0 };
    let badge_border = if cc.is_parchment { cc.pos } else { cc.accent };
    draw_rounded_rect(&mut img, 978, 32, 186, 36, badge_r, cc.accent_bg, Some(badge_border));
    draw_text_right(&mut img, &bold, &format!("BY ZETA  •  v{}", version), 1148.0, 41.0, 14.0, cc.accent_fg);

    // Top 6 KPI cards
    let kpis = [
        ("HEALTH", format!("{} HP", def.total_hp), cc.text),
        ("EHP PHYS", format!("{}", def.phys_ehp), cc.pos),
        ("EHP ELEM", format!("{}", def.elem_ehp), cc.info),
        ("POSTURE", fmt_f64(def.total_posture), cc.text),
        ("MAX ETHER", format!("{} E", m.max_ether), cc.pos),
        ("MAX TEMPO", format!("{}", m.max_tempo), cc.text),
    ];
    let k_gap = 12i32;
    let k_w = (W as i32 - 72 - k_gap * 5) / 6;
    for (i, (lbl, val, col)) in kpis.iter().enumerate() {
        let kx = 36 + i as i32 * (k_w + k_gap);
        draw_card(&mut img, kx, 108, k_w, 78, &cc);
        draw_text(&mut img, &bold, lbl, kx as f32 + 16.0, 122.0, 12.0, cc.dim);
        draw_text(&mut img, &bold, val, kx as f32 + 16.0, 144.0, 26.0, *col);
    }

    // LEFT COLUMN: Defensive + Damage Reduction
    draw_card(&mut img, 36, 206, 466, 232, &cc);
    draw_text(&mut img, &bold, "DEFENSIVE & DAMAGE REDUCTION", 58.0, 224.0, 13.5, cc.section_hdr);

    draw_text(&mut img, &reg, "vs Physical (avg 2 types)", 58.0, 258.0, 15.0, cc.muted);
    draw_text_right(&mut img, &bold, &format!("{:.1}%", def.phys_dr_pct), 480.0, 255.0, 18.0, cc.pos);
    draw_bar(&mut img, 58, 284, 422, 12, (def.phys_dr_pct / 100.0) as f32, cc.pos, &cc);
    let ps_tag = match (def.has_padded_armor, def.has_steel_scales) {
        (true, true) => "  •  Pad+Steel",
        (true, false) => "  •  Padded",
        (false, true) => "  •  Steel",
        _ => "",
    };
    let phys_sub = format!("Outfit {:.1}%  •  Equip {:.0}%  •  Exo {:.2}%{}", def.phys_outfit_pct, def.phys_eq_pct, def.phys_exo_pct, ps_tag);
    draw_text(&mut img, &reg, &truncate_to_width(&reg, &phys_sub, 12.0, 422.0), 58.0, 302.0, 12.0, cc.dim);

    draw_text(&mut img, &reg, "vs Attunement (avg 7 elements)", 58.0, 338.0, 15.0, cc.muted);
    draw_text_right(&mut img, &bold, &format!("{:.1}%", def.elem_dr_pct), 480.0, 335.0, 18.0, cc.info);
    draw_bar(&mut img, 58, 364, 422, 12, (def.elem_dr_pct / 100.0) as f32, cc.info, &cc);
    let elem_sub = format!("Outfit {:.1}%  •  Equip {:.1}%", def.elem_outfit_pct, def.elem_eq_pct);
    draw_text(&mut img, &reg, &elem_sub, 58.0, 382.0, 12.5, cc.dim);

    let hp_sub = format!(
        "HP: Base {}  •  Pwr +{}  •  FTD +{}  •  Vit +{}  •  Eq +{}  •  Tal +{}",
        def.base_hp, def.power_hp, fmt_f64(def.ftd_hp), def.vit_hp, def.eq_hp, fmt_f64(def.talent_hp_total)
    );
    draw_text(&mut img, &reg, &truncate_to_width(&reg, &hp_sub, 12.5, 426.0), 58.0, 408.0, 12.5, cc.muted);

    // Left bottom: Ether Pool & Evaluation
    draw_card(&mut img, 36, 456, 466, 206, &cc);
    draw_text(&mut img, &bold, "ETHER & TEMPO ECONOMY", 58.0, 474.0, 13.5, cc.section_hdr);

    let combo_frac = if m.max_ether > 0 { m.combo_cost as f32 / m.max_ether as f32 } else { 0.0 };
    let combo_col = if m.combo_cost > m.combo_budget { cc.neg } else if combo_frac > 0.72 { cc.warn } else { cc.pos };
    draw_text(&mut img, &reg, "Combo / Ngân sách", 58.0, 506.0, 15.0, cc.muted);
    draw_text_right(&mut img, &bold, &format!("{} / {} E", m.combo_cost, m.combo_budget), 480.0, 504.0, 18.0, combo_col);
    draw_bar(&mut img, 58, 532, 422, 12, combo_frac, combo_col, &cc);

    let regen = state.regen_per_sec();
    draw_text(&mut img, &reg, &format!("Dự phòng còn: {} E (mốc {} E)   •   Hồi: ~{:.1} E/s", m.ether_left, m.reserve, regen), 58.0, 554.0, 13.5, cc.muted);
    draw_text(&mut img, &reg, &format!("Tempo Gain: +{}%   •   Chiêu nặng: {}/{}", state.tempo_gain_pct(), m.heavy_count, m.heavy_limit), 58.0, 576.0, 13.5, cc.dim);

    let surv_score = (if def.total_hp >= 520 { 2 } else if def.total_hp >= 460 { 1 } else { 0 })
        + (if def.total_posture >= 26.0 { 1 } else { 0 })
        + (if def.phys_dr_pct >= 45.0 { 2 } else if def.phys_dr_pct >= 35.0 { 1 } else { 0 })
        + (if def.elem_dr_pct >= 28.0 { 1 } else { 0 });
    let (surv_lbl, surv_fg, surv_bg) = if surv_score >= 5 {
        ("Sống sót: Trâu bò", cc.pos, cc.pos_bg)
    } else if surv_score >= 3 {
        ("Sống sót: Cân bằng", cc.warn, cc.warn_bg)
    } else {
        ("Sống sót: Mỏng", cc.neg, cc.neg_bg)
    };
    let ratio = if m.combo_budget > 0 { m.combo_cost as f64 / m.combo_budget as f64 } else { 0.0 };
    let (eth_lbl, eth_fg, eth_bg) = if m.combat_selected.is_empty() {
        ("Ether: Chưa đủ data", cc.muted, cc.input)
    } else if ratio <= 0.85 && m.ether_left >= m.reserve {
        ("Ether: Dư dả", cc.pos, cc.pos_bg)
    } else if ratio <= 1.0 && m.ether_left >= m.reserve {
        ("Ether: Vừa đủ", cc.warn, cc.warn_bg)
    } else {
        ("Ether: Dễ cạn", cc.neg, cc.neg_bg)
    };
    let pill_r = if cc.is_parchment { 2.0 } else { 6.0 };
    draw_rounded_rect(&mut img, 58, 608, 204, 34, pill_r, surv_bg, Some(surv_fg));
    draw_text(&mut img, &bold, surv_lbl, 74.0, 616.0, 14.0, surv_fg);
    draw_rounded_rect(&mut img, 276, 608, 204, 34, pill_r, eth_bg, Some(eth_fg));
    draw_text(&mut img, &bold, eth_lbl, 292.0, 616.0, 14.0, eth_fg);

    // RIGHT COLUMN: Selected Mantras
    draw_card(&mut img, 520, 206, 644, 456, &cc);
    draw_text(&mut img, &bold, &format!("MANTRAS IN BUILD ({})", m.all_costs.len()), 542.0, 224.0, 13.5, cc.section_hdr);
    draw_text_right(&mut img, &reg, "Combo = vàng  •  Wisp ngoài combat = xám", 1142.0, 226.0, 12.0, cc.dim);

    let max_rows = 10usize;
    let mut y_row = 256i32;
    let row_r = if cc.is_parchment { 1.5 } else { 6.0 };
    for (i, (mm, it, c)) in m.all_costs.iter().take(max_rows).enumerate() {
        let row_bg = if it.combo { cc.warn_bg } else { cc.input };
        let row_border = if it.combo { cc.warn } else { cc.inner_border.unwrap_or(cc.border) };
        draw_rounded_rect(&mut img, 540, y_row, 604, 34, row_r, row_bg, Some(row_border));

        let name_col = if it.combo && !cc.is_parchment { cc.warn } else { cc.text };
        let disp_name = truncate_to_width(&bold, &mm.name, 14.5, 220.0);
        draw_text(&mut img, &bold, &disp_name, 554.0, y_row as f32 + 8.0, 14.5, name_col);

        let mut mod_parts: Vec<String> = it
            .mods
            .iter()
            .filter(|(_, &cnt)| cnt > 0)
            .map(|(k, cnt)| format!("{} {}", cnt, short_mod_name(k)))
            .collect();
        if !it.spark.is_empty() && it.spark != "None" {
            mod_parts.push(it.spark.clone());
        }
        let mod_str = if mod_parts.is_empty() { "—".to_string() } else { mod_parts.join(" • ") };
        draw_text(
            &mut img,
            &reg,
            &truncate_to_width(&reg, &mod_str, 12.0, 175.0),
            780.0,
            y_row as f32 + 10.0,
            12.0,
            cc.muted,
        );

        let gd = gem_def(&it.gem);
        draw_diamond(&mut img, 976, y_row + 17, 6, Rgba([gd.color[0], gd.color[1], gd.color[2], 255]));
        draw_text(
            &mut img,
            &reg,
            if it.gem == "None" { "—" } else { &it.gem },
            988.0,
            y_row as f32 + 9.0,
            12.5,
            cc.gem_fg(gd.fg),
        );

        let is_wisp_ign = state.ignore_wisp_ether && mm.mtype == "Wisp";
        let (lvl, _, _) = CostLevel::classify(c.final_cost, m.max_ether);
        let c_fg = if is_wisp_ign {
            cc.dim
        } else {
            match lvl {
                CostLevel::Light => cc.pos,
                CostLevel::Mid => cc.warn,
                CostLevel::Heavy => cc.neg,
            }
        };
        let c_txt = if is_wisp_ign { format!("{}E (W)", c.final_cost) } else { format!("{} E", c.final_cost) };
        draw_text_right(&mut img, &bold, &c_txt, 1130.0, y_row as f32 + 9.0, 14.0, c_fg);

        y_row += 39;
        if i + 1 == max_rows && m.all_costs.len() > max_rows {
            draw_text(
                &mut img,
                &reg,
                &format!("+{} Mantra khác trong build...", m.all_costs.len() - max_rows),
                554.0,
                y_row as f32,
                12.5,
                cc.dim,
            );
        }
    }
    if m.all_costs.is_empty() {
        draw_text(&mut img, &reg, "Chưa chọn Mantra nào trong build.", 554.0, 270.0, 15.0, cc.dim);
    }

    // Bottom Notes & Footer bar
    draw_card(&mut img, 36, 680, 1128, 50, &cc);
    let notes_line = if state.notes.trim().is_empty() {
        "Generated by Deepwoken Ether Balancer (Native Rust)  •  github.com/2im-Zeta/Deepwoken-Ether-Balancer".to_string()
    } else {
        format!("Notes: {}", state.notes.trim().replace('\n', "  |  "))
    };
    draw_text(
        &mut img,
        &reg,
        &truncate_to_width(&reg, &notes_line, 14.0, 1084.0),
        58.0,
        696.0,
        14.0,
        cc.muted,
    );

    Ok(img)
}

pub fn save_summary_card_png(
    path: &Path,
    state: &BuildState,
    m: &BuildMetrics,
    def: &DefensiveBreakdown,
    version: &str,
    theme: ExportTheme,
) -> Result<(), String> {
    let img = render_summary_card(state, m, def, version, theme)?;
    img.save(path).map_err(|e| format!("Không lưu được file PNG: {}", e))
}

fn fmt_f64(v: f64) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{}", v.round() as i64)
    } else {
        format!("{:.1}", v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::load_mantras;

    #[test]
    fn export_summary_card_png_renders_parchment_and_dark() {
        let mantras = load_mantras();
        let mut s = BuildState::default();
        s.build_name = "Test Vietnamese Build — Giấy Da & Tối".into();
        s.notes = "Combo chuẩn gank, nhớ giữ Tempo.".into();
        let m0 = &mantras[0];
        let it = s.ensure_item(m0);
        it.selected = true;
        it.combo = true;

        let c = s.mantra_cost(m0, &s.get_item(m0));
        let max_ether = s.max_ether();
        let reserve = s.reserve();
        let metrics = BuildMetrics {
            max_ether,
            max_ether_exact: s.max_ether_exact(),
            max_tempo: s.max_tempo(),
            reserve,
            combo_budget: s.combo_budget(),
            heavy_limit: s.heavy_limit(),
            th_light: (max_ether as f64 * 0.15).round() as i32,
            th_heavy: (max_ether as f64 * 0.25).round() as i32,
            selected: vec![m0.clone()],
            all_costs: vec![(m0.clone(), s.get_item(m0), c)],
            costs: vec![(m0.clone(), s.get_item(m0), c)],
            combat_selected: vec![m0.clone()],
            combo: vec![m0.clone()],
            total_cost: c.final_cost,
            combo_cost: c.final_cost,
            avg_cost: c.final_cost,
            heavy_count: 0,
            ether_left: max_ether - c.final_cost,
            pct_of_max: 20,
            using_fallback_combo: false,
        };
        let def = s.defensive_breakdown();
        let img_p = render_summary_card(&s, &metrics, &def, "3.5.0", ExportTheme::Parchment).unwrap();
        assert_eq!((img_p.width(), img_p.height()), (W, H));
        let img_d = render_summary_card(&s, &metrics, &def, "3.5.0", ExportTheme::Dark).unwrap();
        assert_eq!((img_d.width(), img_d.height()), (W, H));
        // Confirm the two exported themes visibly differ on the card background
        assert_ne!(img_p.get_pixel(60, 120), img_d.get_pixel(60, 120));
    }
}
