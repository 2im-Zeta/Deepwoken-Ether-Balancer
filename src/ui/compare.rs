use crate::theme::wiki_divider;
use crate::*;

struct SnapshotStats {
    label: String,
    hp: i32,
    ehp_phys: i32,
    ehp_elem: i32,
    posture: f64,
    phys_pct: f64,
    elem_pct: f64,
    max_ether: i32,
    max_tempo: i32,
    combo_cost: i32,
    ether_left: i32,
    regen: f64,
    heavy_count: usize,
    mantras: BTreeMap<String, (String, String, i32)>,
}

impl SnapshotStats {
    fn from_state(label: String, s: &BuildState, mantras: &[Mantra]) -> Self {
        let def = s.defensive_breakdown();
        let max_ether = s.max_ether();
        let th_heavy = (max_ether as f64 * 0.25).round() as i32;
        let mut map = BTreeMap::new();
        let mut combat_costs = Vec::new();
        let mut combo_costs = Vec::new();

        for m in mantras {
            let it = s.get_item(m);
            if !it.selected {
                continue;
            }
            let c = s.mantra_cost(m, &it).final_cost;
            map.insert(m.id.clone(), (m.name.clone(), it.gem.clone(), c));
            if !(s.ignore_wisp_ether && m.mtype == "Wisp") {
                combat_costs.push(c);
                if it.combo {
                    combo_costs.push(c);
                }
            }
        }
        let combo_cost: i32 = if !combo_costs.is_empty() {
            combo_costs.iter().sum()
        } else {
            combat_costs.iter().take(4).sum()
        };
        let heavy_count = combat_costs.iter().filter(|&&c| c > th_heavy).count();

        Self {
            label,
            hp: def.total_hp,
            ehp_phys: def.phys_ehp,
            ehp_elem: def.elem_ehp,
            posture: def.total_posture,
            phys_pct: def.phys_dr_pct,
            elem_pct: def.elem_dr_pct,
            max_ether,
            max_tempo: s.max_tempo(),
            combo_cost,
            ether_left: max_ether - combo_cost,
            regen: s.regen_per_sec(),
            heavy_count,
            mantras: map,
        }
    }
}

pub fn draw_modal(app: &mut BalancerApp, ctx: &egui::Context) {
    if !app.show_compare_modal {
        return;
    }
    let tp = pal();
    let mut open = true;

    let total_choices = 1 + app.presets.len();
    if app.compare_a_idx >= total_choices {
        app.compare_a_idx = 0;
    }
    if app.compare_b_idx >= total_choices {
        app.compare_b_idx = if total_choices > 1 { 1 } else { 0 };
    }

    let choice_label = |idx: usize, presets: &[PresetEntry], cur_name: &str| -> String {
        if idx == 0 {
            if cur_name.trim().is_empty() {
                "Build hiện tại".to_string()
            } else {
                format!("Hiện tại: {}", cur_name.trim())
            }
        } else {
            presets[idx - 1].name.clone()
        }
    };

    let win_resp = Window::new("So sánh 2 Build (A vs B)")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(760.0)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(732.0);
            ui.spacing_mut().item_spacing.y = 8.0;

            ui.horizontal(|ui| {
                ui.label(rt_bold("Build A:", 11.5, tp.accent_pos));
                ComboBox::from_id_salt("compare_select_a")
                    .width(260.0)
                    .selected_text(choice_label(app.compare_a_idx, &app.presets, &app.state.build_name))
                    .show_ui(ui, |ui| {
                        for i in 0..total_choices {
                            let lbl = choice_label(i, &app.presets, &app.state.build_name);
                            ui.selectable_value(&mut app.compare_a_idx, i, lbl);
                        }
                    });
                ui.add_space(16.0);
                ui.label(rt_bold("Build B:", 11.5, tp.accent_warn));
                ComboBox::from_id_salt("compare_select_b")
                    .width(260.0)
                    .selected_text(choice_label(app.compare_b_idx, &app.presets, &app.state.build_name))
                    .show_ui(ui, |ui| {
                        for i in 0..total_choices {
                            let lbl = choice_label(i, &app.presets, &app.state.build_name);
                            ui.selectable_value(&mut app.compare_b_idx, i, lbl);
                        }
                    });
            });

            if app.presets.is_empty() {
                ui.label(
                    RichText::new("Chưa có Preset nào được lưu. Hãy lưu ít nhất 1 Preset để so sánh với build hiện tại!")
                        .size(11.5)
                        .color(tp.accent_warn),
                );
            }

            let state_a = if app.compare_a_idx == 0 {
                &app.state
            } else {
                &app.presets[app.compare_a_idx - 1].state
            };
            let state_b = if app.compare_b_idx == 0 {
                &app.state
            } else {
                &app.presets[app.compare_b_idx - 1].state
            };
            let snap_a = SnapshotStats::from_state(
                choice_label(app.compare_a_idx, &app.presets, &app.state.build_name),
                state_a,
                &app.mantras,
            );
            let snap_b = SnapshotStats::from_state(
                choice_label(app.compare_b_idx, &app.presets, &app.state.build_name),
                state_b,
                &app.mantras,
            );

            wiki_divider(ui, &tp);
            cmp_header(ui, &snap_a.label, &snap_b.label);

            ScrollArea::vertical().id_salt("cmp_scroll").max_height(420.0).show(ui, |ui| {
                cmp_row_f(ui, "Health (HP)", snap_a.hp as f64, snap_b.hp as f64, "", true, 0);
                cmp_row_f(ui, "EHP Physical", snap_a.ehp_phys as f64, snap_b.ehp_phys as f64, "", true, 0);
                cmp_row_f(ui, "EHP Attunement", snap_a.ehp_elem as f64, snap_b.ehp_elem as f64, "", true, 0);
                cmp_row_f(ui, "Posture", snap_a.posture, snap_b.posture, "", true, 1);
                cmp_row_f(ui, "vs Physical", snap_a.phys_pct, snap_b.phys_pct, "%", true, 1);
                cmp_row_f(ui, "vs Attunement", snap_a.elem_pct, snap_b.elem_pct, "%", true, 1);
                ui.add_space(4.0);
                wiki_divider(ui, &tp);
                ui.add_space(4.0);
                cmp_row_f(ui, "Max Ether", snap_a.max_ether as f64, snap_b.max_ether as f64, " E", true, 0);
                cmp_row_f(ui, "Max Tempo", snap_a.max_tempo as f64, snap_b.max_tempo as f64, "", true, 0);
                cmp_row_f(ui, "Combo Cost", snap_a.combo_cost as f64, snap_b.combo_cost as f64, " E", false, 0);
                cmp_row_f(ui, "Dự phòng còn", snap_a.ether_left as f64, snap_b.ether_left as f64, " E", true, 0);
                cmp_row_f(ui, "Hồi ước tính", snap_a.regen, snap_b.regen, " E/s", true, 1);
                cmp_row_f(ui, "Chiêu nặng", snap_a.heavy_count as f64, snap_b.heavy_count as f64, "", false, 0);

                let mut only_a = Vec::new();
                let mut only_b = Vec::new();
                let mut changed = Vec::new();

                for (id, (nm, gm, ca)) in &snap_a.mantras {
                    if let Some((_, gb, cb)) = snap_b.mantras.get(id) {
                        if gm != gb || ca != cb {
                            changed.push(format!("{}: {} ({}E) → {} ({}E)", nm, gm, ca, gb, cb));
                        }
                    } else {
                        only_a.push(format!("{} ({}, {}E)", nm, gm, ca));
                    }
                }
                for (id, (nm, gm, cb)) in &snap_b.mantras {
                    if !snap_a.mantras.contains_key(id) {
                        only_b.push(format!("{} ({}, {}E)", nm, gm, cb));
                    }
                }

                if !only_a.is_empty() || !only_b.is_empty() || !changed.is_empty() {
                    ui.add_space(10.0);
                    wiki_divider(ui, &tp);
                    ui.label(rt_bold("KHÁC BIỆT MANTRA & DEEP GEM", 10.0, tp.text_dim));
                    for line in only_a {
                        ui.label(RichText::new(format!("− Chỉ có ở A: {}", line)).size(11.0).color(tp.accent_neg));
                    }
                    for line in only_b {
                        ui.label(RichText::new(format!("+ Chỉ có ở B: {}", line)).size(11.0).color(tp.accent_pos));
                    }
                    for line in changed {
                        ui.label(RichText::new(format!("~ Đổi: {}", line)).size(11.0).color(tp.accent_warn));
                    }
                } else {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Hai build có cùng danh sách Mantra, Gem và Ether cost.").size(11.0).color(tp.text_dim));
                }
            });
        });

    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }
    if !open {
        app.show_compare_modal = false;
    }
}

fn cmp_header(ui: &mut egui::Ui, label_a: &str, label_b: &str) {
    let tp = pal();
    Frame::none()
        .fill(tp.header_bg)
        .stroke(Stroke::new(1.0_f32, tp.border_outer))
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(10.0, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_sized([170.0, 16.0], egui::Label::new(rt_bold("CHỈ SỐ", 10.0, tp.header_text_muted)));
                ui.add_sized([170.0, 16.0], egui::Label::new(rt_bold(label_a, 10.5, tp.header_text)).truncate());
                ui.add_sized([170.0, 16.0], egui::Label::new(rt_bold(label_b, 10.5, tp.header_text)).truncate());
                ui.add_sized([150.0, 16.0], egui::Label::new(rt_bold("CHÊNH (B − A)", 10.0, tp.header_text_muted)));
            });
        });
}

fn cmp_row_f(
    ui: &mut egui::Ui,
    label: &str,
    a: f64,
    b: f64,
    suffix: &str,
    higher_is_better: bool,
    decimals: usize,
) {
    let tp = pal();
    let diff = b - a;
    let is_zero = diff.abs() < 0.05;
    let good = if higher_is_better { diff > 0.0 } else { diff < 0.0 };
    let diff_col = if is_zero {
        tp.text_dim
    } else if good {
        tp.accent_pos
    } else {
        tp.accent_neg
    };
    let fmt = |v: f64| {
        if decimals == 0 || (v - v.round()).abs() < 0.05 {
            format!("{}{}", v.round() as i64, suffix)
        } else {
            format!("{:.1}{}", v, suffix)
        }
    };
    let diff_txt = if is_zero {
        "=".to_string()
    } else if diff > 0.0 {
        format!("+{}", fmt(diff))
    } else {
        fmt(diff)
    };

    Frame::none()
        .fill(tp.bg_input)
        .rounding(Rounding::same(tp.rounding))
        .inner_margin(Margin::symmetric(10.0, 5.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_sized([170.0, 16.0], egui::Label::new(RichText::new(label).size(11.5).color(tp.text_muted)));
                ui.add_sized([170.0, 16.0], egui::Label::new(rt_bold(fmt(a), 11.5, tp.text_main)));
                ui.add_sized([170.0, 16.0], egui::Label::new(rt_bold(fmt(b), 11.5, tp.text_main)));
                ui.add_sized([150.0, 16.0], egui::Label::new(rt_bold(diff_txt, 11.5, diff_col)));
            });
        });
    wiki_divider(ui, &tp);
}
