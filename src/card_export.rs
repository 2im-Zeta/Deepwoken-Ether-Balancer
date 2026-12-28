use crate::model::{gem_def, short_mod_name, BuildState, CostLevel, DefensiveBreakdown, Mantra};
use crate::ui::BuildMetrics;
use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};
use std::fs;
use std::path::Path;

const W: u32 = 1200;
const H: u32 = 760;

const C_BG: Rgba<u8> = Rgba([19, 21, 26, 255]);        // #13151A
const C_CARD: Rgba<u8> = Rgba([28, 31, 38, 255]);      // #1C1F26
const C_INPUT: Rgba<u8> = Rgba([35, 39, 48, 255]);     // #232730
const C_BORDER: Rgba<u8> = Rgba([42, 47, 58, 255]);    // #2A2F3A
const C_TEXT: Rgba<u8> = Rgba([226, 232, 240, 255]);   // #E2E8F0
const C_MUTED: Rgba<u8> = Rgba([148, 163, 184, 255]);  // #94A3B8
const C_DIM: Rgba<u8> = Rgba([130, 145, 166, 255]);    // #8291A6
const C_BLUE: Rgba<u8> = Rgba([107, 155, 210, 255]);   // #6B9BD2
const C_BLUE_BG: Rgba<u8> = Rgba([38, 49, 65, 255]);
const C_GREEN: Rgba<u8> = Rgba([110, 185, 152, 255]);  // #6EB998
const C_GREEN_BG: Rgba<u8> = Rgba([24, 41, 36, 255]);
const C_AMBER: Rgba<u8> = Rgba([212, 175, 106, 255]);  // #D4AF6A
const C_AMBER_BG: Rgba<u8> = Rgba([43, 37, 26, 255]);
const C_ROSE: Rgba<u8> = Rgba([214, 122, 130, 255]);   // #D67A82
const C_ROSE_BG: Rgba<u8> = Rgba([46, 30, 34, 255]);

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

fn draw_bar(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, frac: f32, fg: Rgba<u8>) {
    draw_rounded_rect(img, x, y, w, h, (h as f32) * 0.5, C_INPUT, Some(C_BORDER));
    let fw = ((w as f32 * frac.clamp(0.0, 1.0)).round() as i32).max(0);
    if fw > h / 2 {
        draw_rounded_rect(img, x, y, fw, h, (h as f32) * 0.5, fg, None);
    }
}

pub fn render_summary_card(
    state: &BuildState,
    m: &BuildMetrics,
    def: &DefensiveBreakdown,
    version: &str,
) -> Result<RgbaImage, String> {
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

    let mut img = RgbaImage::from_pixel(W, H, C_BG);

    // Subtle top accent hairline
    for x in 0..W {
        for y in 0..4 {
            img.put_pixel(x, y, C_BLUE);
        }
    }

    // Header
    draw_diamond(&mut img, 52, 54, 15, C_BLUE);
    draw_diamond(&mut img, 52, 54, 8, C_BG);
    let title = if state.build_name.trim().is_empty() {
        "Deepwoken Build Summary"
    } else {
        state.build_name.trim()
    };
    let title_fit = truncate_to_width(&bold, title, 34.0, 760.0);
    draw_text(&mut img, &bold, &title_fit, 80.0, 26.0, 34.0, C_TEXT);
    let meta = format!(
        "Power {}  •  Outfit: {}  •  {} Mantra ({} Combo chính)",
        state.power.clamp(1, 20),
        if state.outfit_name.is_empty() { "Chưa rõ" } else { state.outfit_name.as_str() },
        m.selected.len(),
        m.combo.len()
    );
    draw_text(&mut img, &reg, &meta, 80.0, 68.0, 17.0, C_MUTED);

    draw_rounded_rect(&mut img, 978, 32, 186, 36, 8.0, C_BLUE_BG, Some(C_BLUE));
    draw_text_right(&mut img, &bold, &format!("BY ZETA  •  v{}", version), 1148.0, 41.0, 14.0, C_BLUE);

    // Top 6 KPI cards
    let kpis = [
        ("HEALTH", format!("{} HP", def.total_hp), C_TEXT),
        ("EHP PHYS", format!("{}", def.phys_ehp), C_GREEN),
        ("EHP ELEM", format!("{}", def.elem_ehp), C_BLUE),
        ("POSTURE", fmt_f64(def.total_posture), C_TEXT),
        ("MAX ETHER", format!("{} E", m.max_ether), C_BLUE),
        ("MAX TEMPO", format!("{}", m.max_tempo), C_TEXT),
    ];
    let k_gap = 12i32;
    let k_w = ((W as i32 - 72 - k_gap * 5) / 6) as i32;
    for (i, (lbl, val, col)) in kpis.iter().enumerate() {
        let kx = 36 + i as i32 * (k_w + k_gap);
        draw_rounded_rect(&mut img, kx, 108, k_w, 78, 10.0, C_CARD, Some(C_BORDER));
        draw_text(&mut img, &bold, lbl, kx as f32 + 16.0, 122.0, 12.5, C_DIM);
        draw_text(&mut img, &bold, val, kx as f32 + 16.0, 144.0, 26.0, *col);
    }

    // LEFT COLUMN: Defensive + Damage Reduction + Ether & Tempo
    draw_rounded_rect(&mut img, 36, 206, 466, 232, 12.0, C_CARD, Some(C_BORDER));
    draw_text(&mut img, &bold, "DEFENSIVE & DAMAGE REDUCTION", 58.0, 224.0, 14.0, C_BLUE);

    // vs Physical bar
    draw_text(&mut img, &reg, "vs Physical (avg 2 types)", 58.0, 258.0, 15.0, C_MUTED);
    draw_text_right(&mut img, &bold, &format!("{:.1}%", def.phys_dr_pct), 480.0, 255.0, 18.0, C_GREEN);
    draw_bar(&mut img, 58, 284, 422, 12, (def.phys_dr_pct / 100.0) as f32, C_GREEN);
    let phys_sub = format!("Outfit {:.1}%  •  Equip {:.0}%  •  Exo {:.2}%", def.phys_outfit_pct, def.phys_eq_pct, def.phys_exo_pct);
    draw_text(&mut img, &reg, &phys_sub, 58.0, 302.0, 12.5, C_DIM);

    // vs Attunement bar
    draw_text(&mut img, &reg, "vs Attunement (avg 7 elements)", 58.0, 338.0, 15.0, C_MUTED);
    draw_text_right(&mut img, &bold, &format!("{:.1}%", def.elem_dr_pct), 480.0, 335.0, 18.0, C_BLUE);
    draw_bar(&mut img, 58, 364, 422, 12, (def.elem_dr_pct / 100.0) as f32, C_BLUE);
    let elem_sub = format!("Outfit {:.1}%  •  Equip {:.1}%", def.elem_outfit_pct, def.elem_eq_pct);
    draw_text(&mut img, &reg, &elem_sub, 58.0, 382.0, 12.5, C_DIM);

    let hp_sub = format!(
        "HP: Base {}  •  Pwr +{}  •  FTD +{}  •  Vit +{}  •  Eq +{}  •  Tal +{}",
        def.base_hp, def.power_hp, fmt_f64(def.ftd_hp), def.vit_hp, def.eq_hp, fmt_f64(def.talent_hp_total)
    );
    draw_text(&mut img, &reg, &truncate_to_width(&reg, &hp_sub, 12.5, 426.0), 58.0, 408.0, 12.5, C_MUTED);

    // Left bottom: Ether Pool & Evaluation
    draw_rounded_rect(&mut img, 36, 456, 466, 206, 12.0, C_CARD, Some(C_BORDER));
    draw_text(&mut img, &bold, "ETHER & TEMPO ECONOMY", 58.0, 474.0, 14.0, C_BLUE);

    let combo_frac = if m.max_ether > 0 { m.combo_cost as f32 / m.max_ether as f32 } else { 0.0 };
    let combo_col = if m.combo_cost > m.combo_budget { C_ROSE } else if combo_frac > 0.72 { C_AMBER } else { C_GREEN };
    draw_text(&mut img, &reg, "Combo / Ngân sách", 58.0, 506.0, 15.0, C_MUTED);
    draw_text_right(&mut img, &bold, &format!("{} / {} E", m.combo_cost, m.combo_budget), 480.0, 504.0, 18.0, combo_col);
    draw_bar(&mut img, 58, 532, 422, 12, combo_frac, combo_col);

    let regen = state.regen_per_sec();
    draw_text(&mut img, &reg, &format!("Dự phòng còn: {} E (mốc {} E)   •   Hồi: ~{:.1} E/s", m.ether_left, m.reserve, regen), 58.0, 554.0, 13.5, C_MUTED);
    draw_text(&mut img, &reg, &format!("Tempo Gain: +{}%   •   Chiêu nặng: {}/{}", state.tempo_gain_pct(), m.heavy_count, m.heavy_limit), 58.0, 576.0, 13.5, C_DIM);

    // Evaluation pills
    let surv_score = (if def.total_hp >= 520 { 2 } else if def.total_hp >= 460 { 1 } else { 0 })
        + (if def.total_posture >= 26.0 { 1 } else { 0 })
        + (if def.phys_dr_pct >= 45.0 { 2 } else if def.phys_dr_pct >= 35.0 { 1 } else { 0 })
        + (if def.elem_dr_pct >= 28.0 { 1 } else { 0 });
    let (surv_lbl, surv_fg, surv_bg) = if surv_score >= 5 {
        ("Sống sót: Trâu bò", C_GREEN, C_GREEN_BG)
    } else if surv_score >= 3 {
        ("Sống sót: Cân bằng", C_AMBER, C_AMBER_BG)
    } else {
        ("Sống sót: Mỏng", C_ROSE, C_ROSE_BG)
    };
    let ratio = if m.combo_budget > 0 { m.combo_cost as f64 / m.combo_budget as f64 } else { 0.0 };
    let (eth_lbl, eth_fg, eth_bg) = if m.combat_selected.is_empty() {
        ("Ether: Chưa đủ data", C_MUTED, C_INPUT)
    } else if ratio <= 0.85 && m.ether_left >= m.reserve {
        ("Ether: Dư dả", C_GREEN, C_GREEN_BG)
    } else if ratio <= 1.0 && m.ether_left >= m.reserve {
        ("Ether: Vừa đủ", C_AMBER, C_AMBER_BG)
    } else {
        ("Ether: Dễ cạn", C_ROSE, C_ROSE_BG)
    };
    draw_rounded_rect(&mut img, 58, 608, 204, 34, 6.0, surv_bg, Some(surv_fg));
    draw_text(&mut img, &bold, surv_lbl, 74.0, 616.0, 14.0, surv_fg);
    draw_rounded_rect(&mut img, 276, 608, 204, 34, 6.0, eth_bg, Some(eth_fg));
    draw_text(&mut img, &bold, eth_lbl, 292.0, 616.0, 14.0, eth_fg);

    // RIGHT COLUMN: Selected Mantras
    draw_rounded_rect(&mut img, 520, 206, 644, 456, 12.0, C_CARD, Some(C_BORDER));
    draw_text(&mut img, &bold, &format!("MANTRAS IN BUILD ({})", m.all_costs.len()), 542.0, 224.0, 14.0, C_BLUE);
    draw_text_right(&mut img, &reg, "Combo = vàng  •  Wisp ngoài combat = xám", 1142.0, 226.0, 12.0, C_DIM);

    let max_rows = 10usize;
    let mut y_row = 256i32;
    for (i, (mm, it, c)) in m.all_costs.iter().take(max_rows).enumerate() {
        let row_border = if it.combo { C_AMBER } else { C_BORDER };
        draw_rounded_rect(&mut img, 540, y_row, 604, 34, 6.0, C_INPUT, Some(row_border));

        let name_col = if it.combo { C_AMBER } else { C_TEXT };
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
            C_MUTED,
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
            Rgba([gd.fg[0], gd.fg[1], gd.fg[2], 255]),
        );

        let is_wisp_ign = state.ignore_wisp_ether && mm.mtype == "Wisp";
        let (lvl, _, _) = CostLevel::classify(c.final_cost, m.max_ether);
        let c_fg = if is_wisp_ign {
            C_DIM
        } else {
            match lvl {
                CostLevel::Light => C_GREEN,
                CostLevel::Mid => C_AMBER,
                CostLevel::Heavy => C_ROSE,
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
                C_DIM,
            );
        }
    }
    if m.all_costs.is_empty() {
        draw_text(&mut img, &reg, "Chưa chọn Mantra nào trong build.", 554.0, 270.0, 15.0, C_DIM);
    }

    // Bottom Notes & Footer bar
    draw_rounded_rect(&mut img, 36, 680, 1128, 50, 10.0, C_CARD, Some(C_BORDER));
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
        C_MUTED,
    );

    Ok(img)
}

pub fn save_summary_card_png(
    path: &Path,
    state: &BuildState,
    m: &BuildMetrics,
    def: &DefensiveBreakdown,
    version: &str,
) -> Result<(), String> {
    let img = render_summary_card(state, m, def, version)?;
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
    fn export_summary_card_png_renders_valid_dimensions() {
        let mantras = load_mantras();
        let mut s = BuildState::default();
        s.build_name = "Test Vietnamese Build — Đen & Xanh".into();
        s.notes = "Combo chuẩn gank, nhớ giữ Tempo.".into();
        let m0 = &mantras[0];
        let it = s.ensure_item(m0);
        it.selected = true;
        it.combo = true;

        // Build minimal metrics manually
        let c = s.calc_cost(&s.get_item(m0));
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
        let img = render_summary_card(&s, &metrics, &def, "3.3.0").unwrap();
        assert_eq!(img.width(), W);
        assert_eq!(img.height(), H);
    }
}
