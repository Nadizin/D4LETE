use crate::bridge::{AppEntry, JunkItem};
use crate::hunter;
use crate::{
    icons, theme, BgResult, D4leteApp, JunkCleanMode, UninstallModalState, UninstallStage,
};
use egui::{
    pos2, vec2, Align, Color32, CornerRadius, FontId, Frame, Id, Label, Layout, Margin, Order,
    RichText, ScrollArea, Sense, Shape, Stroke, Vec2,
};
use serde_json::json;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

impl D4leteApp {
    fn render_mode_selector(
        ui: &mut egui::Ui,
        current: JunkCleanMode,
    ) -> Option<JunkCleanMode> {
        let mut chosen: Option<JunkCleanMode> = None;
        Frame::NONE
            .fill(theme::current().sunken)
            .stroke(Stroke::new(1.0_f32, theme::current().border))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 9.0;
                    ui.label(
                        RichText::new("Modo:")
                            .font(FontId::monospace(9.5))
                            .color(theme::current().text_faint),
                    );
                    for mode in [
                        JunkCleanMode::Seguro,
                        JunkCleanMode::Moderado,
                        JunkCleanMode::Avancado,
                    ] {
                        if theme::labeled_radio(
                            ui,
                            current == mode,
                            mode.accent(),
                            mode.label(),
                        )
                        .on_hover_text(format!("{}\n\n{}", mode.short_desc(), mode.long_desc()))
                        .clicked()
                        {
                            chosen = Some(mode);
                        }
                    }
                });
            });
        chosen
    }

    /// Re-applies a mode preset to the current step only. Manual tweaks made in the
    /// other step are preserved.
    fn apply_mode_to_step(
        modal: &mut UninstallModalState,
        mode: JunkCleanMode,
        is_registry_step: bool,
    ) {
        let mut step_ids: HashSet<String> = HashSet::new();
        let mut allowed: HashSet<String> = HashSet::new();
        for item in &modal.junk {
            let in_step = if is_registry_step {
                item.kind == "registry"
            } else {
                item.kind != "registry"
            };
            if in_step {
                step_ids.insert(item.id.clone());
                if mode.matches(item) {
                    allowed.insert(item.id.clone());
                }
            }
        }
        modal
            .selected_junk
            .retain(|id| !step_ids.contains(id) || allowed.contains(id));
        modal.selected_junk.extend(allowed);
    }

    fn select_all_in_step(
        modal: &mut UninstallModalState,
        is_registry_step: bool,
        search: &str,
        respect_search: bool,
    ) {
        let q = search.trim().to_lowercase();
        let ids: Vec<String> = modal
            .junk
            .iter()
            .filter(|j| {
                let in_step = if is_registry_step {
                    j.kind == "registry"
                } else {
                    j.kind != "registry"
                };
                if !in_step || !modal.clean_mode.matches(j) {
                    return false;
                }
                if respect_search && !q.is_empty() && !junk_matches_search(j, &q) {
                    return false;
                }
                true
            })
            .map(|j| j.id.clone())
            .collect();
        modal.selected_junk.extend(ids);
    }

    fn clear_selection_in_step(modal: &mut UninstallModalState, is_registry_step: bool) {
        let ids: Vec<String> = modal
            .junk
            .iter()
            .filter(|j| {
                if is_registry_step {
                    j.kind == "registry"
                } else {
                    j.kind != "registry"
                }
            })
            .map(|j| j.id.clone())
            .collect();
        modal.selected_junk.retain(|id| !ids.contains(id));
    }

    fn render_junk_stepper(ui: &mut egui::Ui, stage: UninstallStage, _is_junk_only: bool) {
        let step = match stage {
            UninstallStage::ReviewJunkFiles | UninstallStage::CleaningJunkFiles => 1,
            UninstallStage::ReviewJunkRegistry | UninstallStage::CleaningJunkRegistry => 2,
            UninstallStage::Done => 3,
            _ => 0,
        };
        if step == 0 {
            return;
        }

        let steps = [
            (1, "1. Arquivos"),
            (2, "2. Registro"),
            (3, "3. Concluído"),
        ];

        Frame::NONE
            .fill(theme::current().sunken)
            .stroke(Stroke::new(1.0_f32, theme::current().border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(12, 7))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    for (idx, (num, title)) in steps.iter().enumerate() {
                        let active = step == *num;
                        let completed = step > *num;
                        let pill_bg = if active {
                            theme::current().accent
                        } else if completed {
                            Color32::from_rgba_unmultiplied(52, 211, 153, 28)
                        } else {
                            theme::current().surface_subtle
                        };
                        let txt_col = if active {
                            theme::current().accent_fg
                        } else if completed {
                            theme::ACCENT_EMERALD
                        } else {
                            theme::current().text_faint
                        };

                        Frame::NONE
                            .fill(pill_bg)
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active {
                                    theme::current().text
                                } else if completed {
                                    Color32::from_rgba_unmultiplied(52, 211, 153, 85)
                                } else {
                                    theme::current().border
                                },
                            ))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(9, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    if completed {
                                        let (cr, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                                        let p = ui.painter();
                                        let st = Stroke::new(1.8_f32, theme::ACCENT_EMERALD);
                                        p.line_segment([egui::pos2(cr.left() + 1.0, cr.center().y), egui::pos2(cr.left() + 4.0, cr.bottom() - 2.0)], st);
                                        p.line_segment([egui::pos2(cr.left() + 4.0, cr.bottom() - 2.0), egui::pos2(cr.right() - 1.0, cr.top() + 2.0)], st);
                                    }
                                    ui.label(
                                        RichText::new(*title)
                                            .size(11.0)
                                            .strong()
                                            .color(txt_col),
                                    );
                                });
                            });

                        if idx < steps.len() - 1 {
                            ui.label(
                                RichText::new("──▶")
                                    .font(FontId::monospace(10.0))
                                    .color(theme::current().text_faint),
                            );
                        }
                    }
                });
            });
        ui.add_space(8.0);
    }

    fn export_junk_items(&self, ids: Vec<String>) {
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            match bridge.call(
                "pick_save_file",
                json!({
                    "title": "Exportar Lista de Resíduos",
                    "filter": "Arquivo de Texto (*.txt)|*.txt|Todos os arquivos (*.*)|*.*",
                    "defaultName": "D4LETE_Residuos.txt"
                }),
            ) {
                Ok(val) => {
                    if let Some(p) = val.get("path").and_then(|s| s.as_str()) {
                        if !p.is_empty() {
                            match bridge.call("export_junk", json!({ "path": p, "ids": ids })) {
                                Ok(_) => {
                                    let _ = tx.send(BgResult::Toast(
                                        format!("Resíduos exportados para {}.", p),
                                        false,
                                    ));
                                }
                                Err(e) => {
                                    let _ = tx.send(BgResult::Toast(e, true));
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(BgResult::Toast(e, true));
                }
            }
        });
    }

}

#[derive(Default)]
struct JunkStepAction {
    delete_ids: Option<Vec<String>>,
    finish: bool,
    back: bool,
    elevate: bool,
    force_permanent: bool,
    close_steam: bool,
    export_ids: Option<Vec<String>>,
}

fn junk_matches_search(item: &JunkItem, q: &str) -> bool {
    item.name.to_lowercase().contains(q)
        || item.category.to_lowercase().contains(q)
        || item.app_name.to_lowercase().contains(q)
}

fn confidence_badge(conf: &str) -> (&'static str, Color32) {
    match conf {
        "VeryGood" => ("ALTA", theme::ACCENT_EMERALD),
        "Good" => ("BOA", theme::current().text_muted),
        "Questionable" => ("REVISAR", theme::ACCENT_AMBER),
        "Unknown" => ("BAIXA", Color32::from_rgb(192, 132, 252)),
        _ => ("RISCO", theme::ACCENT_RED),
    }
}

fn junk_tooltip(item: &JunkItem) -> String {
    let mut text = item.name.clone();
    if !item.category.is_empty() {
        text.push_str(&format!("\nOrigem: {}", item.category));
    }
    if !item.app_name.is_empty() {
        text.push_str(&format!("\nAplicativo: {}", item.app_name));
    }
    if !item.confidence_reasons.is_empty() {
        text.push_str(&format!(
            "\nConfiança ({}):\n• {}",
            item.confidence_raw,
            item.confidence_reasons.join("\n• ")
        ));
    }
    text
}

/// Drops files/folders that are already inside another selected folder.
fn effective_file_ids(modal: &UninstallModalState, selected: &[String]) -> Vec<String> {
    let selected_items: Vec<&JunkItem> = selected
        .iter()
        .filter_map(|id| modal.junk.iter().find(|j| &j.id == id))
        .collect();
    let folders: Vec<&str> = selected_items
        .iter()
        .filter(|j| j.sub_kind == "folder")
        .map(|j| j.name.as_str())
        .collect();
    selected_items
        .iter()
        .filter(|j| {
            !folders
                .iter()
                .any(|f| j.name.as_str() != *f && crate::path_is_child_of(&j.name, f))
        })
        .map(|j| j.id.clone())
        .collect()
}

/// Drops registry entries already covered by a selected parent key.
fn effective_registry_ids(modal: &UninstallModalState, selected: &[String]) -> Vec<String> {
    let selected_items: Vec<&JunkItem> = selected
        .iter()
        .filter_map(|id| modal.junk.iter().find(|j| &j.id == id))
        .collect();
    let keys: Vec<(&str, &str)> = selected_items
        .iter()
        .filter(|j| j.sub_kind == "reg_key")
        .map(|j| (j.id.as_str(), crate::registry_key_part(&j.name).0))
        .collect();
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for item in selected_items {
        let (key_path, _) = crate::registry_key_part(&item.name);
        let norm_key = key_path.trim_end_matches(['\\', '/']).to_ascii_lowercase();
        if item.sub_kind == "reg_value" {
            if keys.iter().any(|(_, key)| {
                key.eq_ignore_ascii_case(key_path) || crate::path_is_child_of(key_path, key)
            }) {
                continue;
            }
        } else {
            if keys.iter().any(|(id, key)| {
                *id != item.id && crate::path_is_child_of(key_path, key)
            }) {
                continue;
            }
            if !seen_keys.insert(norm_key) {
                continue;
            }
        }
        if seen_ids.insert(item.id.clone()) {
            out.push(item.id.clone());
        }
    }
    out
}

#[derive(Default)]
struct RegBuild {
    label: String,
    path: String,
    item_id: Option<String>,
    confidence: String,
    is_value: bool,
    tooltip: String,
    children: BTreeMap<String, RegBuild>,
}

struct RegNode {
    label: String,
    path: String,
    item_id: Option<String>,
    confidence: String,
    is_value: bool,
    tooltip: String,
    children: Vec<RegNode>,
}

fn insert_reg_item(root: &mut BTreeMap<String, RegBuild>, item: &JunkItem) {
    let (key_path, is_value) = crate::registry_key_part(&item.name);
    let value_name = if is_value {
        item.name
            .rsplit_once(" => ")
            .map(|(_, value)| value)
            .unwrap_or("")
    } else {
        ""
    };
    let segments: Vec<&str> = key_path.split('\\').filter(|s| !s.is_empty()).collect();
    let tooltip = junk_tooltip(item);
    insert_reg_segments(
        root, &segments, "", item, is_value, value_name, &tooltip,
    );
}

fn insert_reg_segments(
    children: &mut BTreeMap<String, RegBuild>,
    segments: &[&str],
    parent_path: &str,
    item: &JunkItem,
    is_value: bool,
    value_name: &str,
    tooltip: &str,
) {
    let Some((segment, rest)) = segments.split_first() else {
        return;
    };
    let path = if parent_path.is_empty() {
        (*segment).to_string()
    } else {
        format!("{}\\{}", parent_path, segment)
    };
    let node = children
        .entry((*segment).to_string())
        .or_insert_with(|| RegBuild {
            label: (*segment).to_string(),
            path: path.clone(),
            tooltip: path.clone(),
            ..Default::default()
        });

    if rest.is_empty() {
        if is_value {
            let value_key = format!("\u{1}{}", value_name);
            let value_path = format!("{} => {}", path, value_name);
            let leaf = node
                .children
                .entry(value_key)
                .or_insert_with(|| RegBuild {
                    label: value_name.to_string(),
                    path: value_path.clone(),
                    is_value: true,
                    tooltip: value_path,
                    ..Default::default()
                });
            leaf.item_id = Some(item.id.clone());
            leaf.confidence = item.confidence.clone();
            leaf.tooltip = tooltip.to_string();
        } else {
            node.item_id = Some(item.id.clone());
            node.confidence = item.confidence.clone();
            node.tooltip = tooltip.to_string();
        }
    } else {
        insert_reg_segments(
            &mut node.children,
            rest,
            &path,
            item,
            is_value,
            value_name,
            tooltip,
        );
    }
}

fn to_reg_nodes(map: BTreeMap<String, RegBuild>) -> Vec<RegNode> {
    let mut nodes: Vec<RegNode> = map
        .into_values()
        .map(|build| RegNode {
            label: build.label,
            path: build.path,
            item_id: build.item_id,
            confidence: build.confidence,
            is_value: build.is_value,
            tooltip: build.tooltip,
            children: to_reg_nodes(build.children),
        })
        .collect();
    nodes.sort_by(|a, b| {
        (a.is_value, a.label.to_lowercase()).cmp(&(b.is_value, b.label.to_lowercase()))
    });
    nodes
}

fn reg_stats(node: &RegNode, selected: &HashSet<String>) -> (usize, usize) {
    let mut total = 0;
    let mut checked = 0;
    if let Some(id) = &node.item_id {
        total += 1;
        if selected.contains(id) {
            checked += 1;
        }
    }
    for child in &node.children {
        let (child_total, child_checked) = reg_stats(child, selected);
        total += child_total;
        checked += child_checked;
    }
    (total, checked)
}

fn reg_ids(node: &RegNode, out: &mut Vec<String>) {
    if let Some(id) = &node.item_id {
        out.push(id.clone());
    }
    for child in &node.children {
        reg_ids(child, out);
    }
}

fn render_reg_nodes(
    ui: &mut egui::Ui,
    nodes: &[RegNode],
    depth: usize,
    selected: &mut HashSet<String>,
    collapsed: &mut HashSet<String>,
    focused: &mut String,
) {
    for node in nodes {
        let expanded = !collapsed.contains(&node.path);
        let (total, checked) = reg_stats(node, selected);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add_space(depth as f32 * 13.0);

            if node.children.is_empty() {
                ui.add_space(12.0);
            } else {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(12.0, 17.0), Sense::click());
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                if ui.is_rect_visible(rect) {
                    let center = rect.center();
                    let points = if expanded {
                        vec![
                            pos2(center.x - 3.5, center.y - 2.0),
                            pos2(center.x + 3.5, center.y - 2.0),
                            pos2(center.x, center.y + 2.5),
                        ]
                    } else {
                        vec![
                            pos2(center.x - 2.0, center.y - 3.5),
                            pos2(center.x - 2.0, center.y + 3.5),
                            pos2(center.x + 2.5, center.y),
                        ]
                    };
                    ui.painter().add(Shape::convex_polygon(
                        points,
                        theme::current().text_faint,
                        Stroke::NONE,
                    ));
                }
                if response.clicked() {
                    if expanded {
                        collapsed.insert(node.path.clone());
                    } else {
                        collapsed.remove(&node.path);
                    }
                }
            }

            let state = if total > 0 && checked == total {
                theme::CheckState::Checked
            } else if checked > 0 {
                theme::CheckState::Indeterminate
            } else {
                theme::CheckState::Unchecked
            };
            if theme::tri_checkbox(ui, state).clicked() {
                let mut ids = Vec::new();
                reg_ids(node, &mut ids);
                if state == theme::CheckState::Checked {
                    for id in ids {
                        selected.remove(&id);
                    }
                } else {
                    selected.extend(ids);
                }
            }

            let (icon_rect, _) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::hover());
            if node.is_value {
                ui.painter().text(
                    icon_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "=",
                    FontId::monospace(11.0),
                    Color32::from_rgb(192, 132, 252),
                );
            } else {
                icons::draw_registry(
                    ui.painter(),
                    icon_rect,
                    if node.item_id.is_some() {
                        theme::ACCENT_AMBER
                    } else {
                        theme::current().text_faint
                    },
                );
            }

            let label_w = (ui.available_width() - 70.0).max(90.0);
            let label = if node.is_value {
                format!("= {}", node.label)
            } else {
                node.label.clone()
            };
            let color = if node.is_value {
                Color32::from_rgb(192, 132, 252)
            } else if node.item_id.is_some() {
                theme::current().text
            } else {
                theme::current().text_muted
            };
            let label_response = ui
                .allocate_ui_with_layout(
                    vec2(label_w, 17.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            Label::new(RichText::new(label).size(11.5).color(color))
                                .truncate()
                                .sense(Sense::click()),
                        )
                        .on_hover_text(&node.tooltip)
                    },
                )
                .inner;
            if label_response.clicked() {
                *focused = node.path.clone();
            }

            ui.allocate_ui_with_layout(
                vec2(62.0, 17.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    if node.item_id.is_some() {
                        let (badge, badge_color) = confidence_badge(&node.confidence);
                        ui.label(
                            RichText::new(badge)
                                .font(FontId::monospace(8.5))
                                .strong()
                                .color(badge_color),
                        );
                    } else if total > 1 {
                        ui.label(
                            RichText::new(format!("({})", total))
                                .font(FontId::monospace(8.5))
                                .color(theme::current().text_faint),
                        );
                    }
                },
            );
        });

        if expanded && !node.children.is_empty() {
            render_reg_nodes(
                ui,
                &node.children,
                depth + 1,
                selected,
                collapsed,
                focused,
            );
        }
    }
}

fn render_junk_step_list(
    ui: &mut egui::Ui,
    modal: &mut UninstallModalState,
    is_registry_step: bool,
    bridge: &Arc<crate::bridge::BcuBridge>,
    bg_tx: &std::sync::mpsc::Sender<BgResult>,
    ctx: &egui::Context,
    toast_out: &mut Option<(String, bool)>,
) -> JunkStepAction {
    if is_registry_step {
        D4leteApp::render_registry_step(ui, modal, bridge, bg_tx, ctx, toast_out)
    } else {
        D4leteApp::render_files_step(ui, modal, bridge, bg_tx, ctx, toast_out)
    }
}

fn render_step_mode_row(
    ui: &mut egui::Ui,
    modal: &mut UninstallModalState,
    is_registry_step: bool,
    search_id: &str,
    hint: &str,
    export_clicked: &mut bool,
) {
    let mut chosen = None;
    ui.horizontal(|ui| {
        if let Some(mode) = D4leteApp::render_mode_selector(ui, modal.clean_mode) {
            chosen = Some(mode);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            D4leteApp::search_box(ui, search_id, &mut modal.junk_search, 190.0, hint);
            if theme::secondary_button(ui, "Exportar")
                .on_hover_text("Salva a lista visível em um arquivo .txt para revisão.")
                .clicked()
            {
                *export_clicked = true;
            }
        });
    });
    if let Some(mode) = chosen {
        modal.clean_mode = mode;
        D4leteApp::apply_mode_to_step(modal, mode, is_registry_step);
    }
}

fn render_step_selection_row(
    ui: &mut egui::Ui,
    modal: &mut UninstallModalState,
    is_registry_step: bool,
    visible_label: &str,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(visible_label)
                .size(10.5)
                .color(theme::current().text_faint),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::secondary_button(ui, "Marcar tudo")
                .on_hover_text("Marca todos os itens deste passo, respeitando o modo escolhido.")
                .clicked()
            {
                D4leteApp::select_all_in_step(modal, is_registry_step, "", false);
            }
            if theme::secondary_button(ui, "Desmarcar")
                .on_hover_text("Desmarca todos os itens deste passo.")
                .clicked()
            {
                D4leteApp::clear_selection_in_step(modal, is_registry_step);
            }
        });
    });
}

fn render_mode_banner(
    ui: &mut egui::Ui,
    modal: &mut UninstallModalState,
    hidden: usize,
    is_registry_step: bool,
) {
    if modal.clean_mode == JunkCleanMode::Avancado {
        Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(248, 113, 113, 18))
            .stroke(Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(248, 113, 113, 65),
            ))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(9, 4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(
                        "Modo Avançado: inclui itens de baixa confiança. Revise antes de excluir.",
                    )
                    .size(10.5)
                    .color(theme::ACCENT_RED),
                );
            });
        return;
    }

    if hidden > 0 {
        let next = modal.clean_mode.next();
        let mut switch = false;
        Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(251, 191, 36, 16))
            .stroke(Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(251, 191, 36, 55),
            ))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(9, 3))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} item(ns) oculto(s) no modo {}.",
                                hidden,
                                modal.clean_mode.label()
                            ))
                            .size(10.5)
                            .color(theme::ACCENT_AMBER),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::secondary_button(
                                ui,
                                &format!("Mudar para {}", next.label()),
                            )
                            .clicked()
                            {
                                switch = true;
                            }
                        });
                    });
                    ui.label(
                        RichText::new(if is_registry_step {
                            "Chaves pai podem incluir valores/subchaves ocultos que também serão apagados."
                        } else {
                            "Pastas pai podem incluir arquivos ocultos que também serão apagados."
                        })
                        .size(9.5)
                        .color(Color32::from_rgba_unmultiplied(251, 191, 36, 190)),
                    );
                });
            });
        if switch {
            modal.clean_mode = next;
            D4leteApp::apply_mode_to_step(modal, next, is_registry_step);
        }
    }
}

fn render_step_error(ui: &mut egui::Ui, modal: &mut UninstallModalState) {
    if let Some(ref error) = modal.error {
        let error = error.clone();
        Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(248, 113, 113, 16))
            .stroke(Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(248, 113, 113, 65),
            ))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(9, 4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.add(
                        Label::new(
                            RichText::new(format!("Falha na operação: {}", error))
                                .size(10.5)
                                .color(theme::ACCENT_RED),
                        )
                        .wrap(),
                    );
                    ui.add_space(4.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::secondary_button(ui, "Dispensar").clicked() {
                            modal.error = None;
                        }
                    });
                });
            });
    }
}

fn render_files_failure(
    ui: &mut egui::Ui,
    modal: &mut UninstallModalState,
    action: &mut JunkStepAction,
) {
    if modal.files_failed.is_empty() {
        return;
    }

    let count = modal.files_failed.len();
    let first_name = modal
        .files_failed
        .first()
        .and_then(|value| value.get("name"))
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let first_error = modal
        .files_failed
        .first()
        .and_then(|value| value.get("error"))
        .and_then(|value| value.as_str())
        .unwrap_or("erro desconhecido");
    let short_name: String = if first_name.chars().count() > 82 {
        format!("{}…", first_name.chars().take(82).collect::<String>())
    } else {
        first_name.to_string()
    };
    let steam_locked = modal.files_failed.iter().any(|value| {
        value
            .get("name")
            .and_then(|name| name.as_str())
            .map(|name| name.to_ascii_lowercase().contains("\\steamapps\\"))
            .unwrap_or(false)
    });

    let mut dismiss = false;
    let mut force = false;
    let mut close_steam = false;

    Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(248, 113, 113, 14))
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(248, 113, 113, 70),
        ))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} item(ns) não puderam ser removidos.",
                        count
                    ))
                    .size(10.5)
                    .strong()
                    .color(theme::ACCENT_RED),
                );
                ui.label(
                    RichText::new(format!("Ex.: {} — {}", short_name, first_error))
                        .size(9.5)
                        .color(theme::current().text_muted),
                )
                .on_hover_text(format!("{}\n{}", first_name, first_error));
                ui.label(
                    RichText::new(
                        "Dica: feche o jogo/launcher (Steam, Epic) antes de tentar de novo. A Lixeira de outro disco também pode recusar pastas grandes.",
                    )
                    .size(9.0)
                    .color(theme::current().text_faint),
                );
                ui.horizontal(|ui| {
                    if theme::secondary_button(ui, "Dispensar").clicked() {
                        dismiss = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::danger_button(ui, "Excluir permanentemente")
                            .on_hover_text(
                                "Ignora a Lixeira e apaga diretamente, limpando atributos somente-leitura.",
                            )
                            .clicked()
                        {
                            force = true;
                        }
                        if steam_locked
                            && theme::secondary_button(ui, "Fechar Steam e tentar")
                                .on_hover_text(
                                    "Encerra steam.exe e steamwebhelper.exe e tenta remover novamente.",
                                )
                                .clicked()
                        {
                            close_steam = true;
                        }
                    });
                });
            });
        });

    if dismiss {
        modal.files_failed.clear();
    }
    if force {
        action.force_permanent = true;
    }
    if close_steam {
        action.close_steam = true;
    }
}

impl D4leteApp {
    fn render_files_step(
        ui: &mut egui::Ui,
        modal: &mut UninstallModalState,
        bridge: &Arc<crate::bridge::BcuBridge>,
        bg_tx: &std::sync::mpsc::Sender<BgResult>,
        ctx: &egui::Context,
        toast_out: &mut Option<(String, bool)>,
    ) -> JunkStepAction {
        let mut action = JunkStepAction::default();
        let mut export_clicked = false;

        render_step_mode_row(
            ui,
            modal,
            false,
            "junk_search_files",
            "Filtrar caminhos, pastas ou arquivos...",
            &mut export_clicked,
        );
        ui.add_space(3.0);

        let all_files_count = modal
            .junk
            .iter()
            .filter(|j| j.kind != "registry")
            .count();
        let hidden = modal
            .junk
            .iter()
            .filter(|j| j.kind != "registry" && !modal.clean_mode.matches(j))
            .count();
        render_step_selection_row(
            ui,
            modal,
            false,
            &format!(
                "{} sobra(s) de arquivos e pastas • modo {}",
                all_files_count,
                modal.clean_mode.label()
            ),
        );
        render_mode_banner(ui, modal, hidden, false);
        render_files_failure(ui, modal, &mut action);
        render_step_error(ui, modal);
        ui.add_space(4.0);

        let q = modal.junk_search.trim().to_lowercase();
        let visible: Vec<JunkItem> = modal
            .junk
            .iter()
            .filter(|j| j.kind != "registry")
            .filter(|j| modal.clean_mode.matches(j))
            .filter(|j| q.is_empty() || junk_matches_search(j, &q))
            .cloned()
            .collect();

        if export_clicked {
            action.export_ids = Some(visible.iter().map(|j| j.id.clone()).collect());
        }

        let table_w = (ui.available_width() - 14.0).max(320.0);
        let chk_w = 20.0;
        let icon_w = 18.0;
        let size_w = 78.0;
        let date_w = 112.0;
        let conf_w = 62.0;
        let gap = 6.0;
        let path_w = (table_w
            - chk_w
            - icon_w
            - size_w
            - date_w
            - conf_w
            - gap * 5.0
            - 10.0)
            .max(100.0);

        Frame::NONE
            .fill(theme::current().sunken)
            .stroke(Stroke::new(1.0_f32, theme::current().border))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::symmetric(5, 2))
            .show(ui, |ui| {
                ui.set_width(table_w);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.add_space(chk_w);
                    ui.add_space(icon_w);
                    ui.allocate_ui_with_layout(
                        vec2(path_w, 15.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_min_width(path_w);
                            ui.label(
                                RichText::new("CAMINHO")
                                    .font(FontId::monospace(8.5))
                                    .color(theme::current().text_faint),
                            );
                        },
                    );
                    ui.allocate_ui_with_layout(
                        vec2(size_w, 15.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            ui.set_min_width(size_w);
                            ui.label(
                                RichText::new("TAMANHO")
                                    .font(FontId::monospace(8.5))
                                    .color(theme::current().text_faint),
                            );
                        },
                    );
                    ui.allocate_ui_with_layout(
                        vec2(date_w, 15.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            ui.set_min_width(date_w);
                            ui.label(
                                RichText::new("DATA")
                                    .font(FontId::monospace(8.5))
                                    .color(theme::current().text_faint),
                            );
                        },
                    );
                    ui.allocate_ui_with_layout(
                        vec2(conf_w, 15.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            ui.set_min_width(conf_w);
                            ui.label(
                                RichText::new("CONFIANÇA")
                                    .font(FontId::monospace(8.5))
                                    .color(theme::current().text_faint),
                            );
                        },
                    );
                });
            });
        ui.add_space(2.0);

        let list_h = (ui.available_height() - 66.0).max(120.0);
        let mut open_id: Option<String> = None;
        ScrollArea::vertical()
            .id_salt("modal_junk_files_scroll_v2")
            .max_height(list_h)
            .min_scrolled_height(list_h)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if visible.is_empty() {
                    ui.set_min_height((list_h - 8.0).max(80.0));
                    ui.vertical_centered(|ui| {
                        ui.add_space(30.0);
                        let message = if all_files_count == 0 {
                            "Nenhuma sobra de arquivo ou pasta encontrada."
                        } else if hidden > 0 {
                            "Nenhum item visível no modo atual. Há itens ocultos."
                        } else if !q.is_empty() {
                            "Nenhum item corresponde à busca."
                        } else {
                            "Nenhum item disponível para exclusão."
                        };
                        ui.label(
                            RichText::new(message)
                                .size(12.5)
                                .color(theme::current().text_faint),
                        );
                        ui.add_space(8.0);
                        if hidden > 0 && modal.clean_mode != JunkCleanMode::Avancado {
                            let next = modal.clean_mode.next();
                            if theme::primary_button(
                                ui,
                                &format!("Ver itens no modo {}", next.label()),
                            )
                            .clicked()
                            {
                                modal.clean_mode = next;
                                Self::apply_mode_to_step(modal, next, false);
                            }
                        } else if !q.is_empty()
                            && theme::secondary_button(ui, "Limpar busca").clicked()
                        {
                            modal.junk_search.clear();
                        }
                    });
                } else {
                    for (idx, item) in visible.iter().enumerate() {
                        let selected = modal.selected_junk.contains(&item.id);
                        let mut checked = selected;
                        let fill = if selected {
                            theme::current().selection
                        } else if idx % 2 == 0 {
                            theme::current().surface_subtle
                        } else {
                            Color32::from_rgb(13, 13, 17)
                        };
                        let tooltip = junk_tooltip(item);
                        Frame::NONE
                            .fill(fill)
                            .stroke(Stroke::new(
                                1.0_f32,
                                if selected {
                                    Color32::from_rgb(62, 66, 82)
                                } else {
                                    theme::current().sunken
                                },
                            ))
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(Margin::symmetric(5, 2))
                            .show(ui, |ui| {
                                ui.set_width(table_w);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    theme::checkbox(ui, &mut checked);
                                    let (icon_rect, _) = ui
                                        .allocate_exact_size(vec2(icon_w, 16.0), Sense::hover());
                                    if item.sub_kind == "folder" {
                                        icons::draw_folder(
                                            ui.painter(),
                                            icon_rect,
                                            theme::ACCENT_SKY,
                                        );
                                    } else {
                                        icons::draw_file(
                                            ui.painter(),
                                            icon_rect,
                                            theme::current().text_muted,
                                        );
                                    }
                                    let path_response = ui
                                        .allocate_ui_with_layout(
                                            vec2(path_w, 16.0),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.set_min_width(path_w);
                                                ui.add(
                                                    Label::new(
                                                        RichText::new(&item.name)
                                                            .font(FontId::monospace(10.0))
                                                            .color(if selected {
                                                                theme::current().text
                                                            } else {
                                                                theme::current().text_muted
                                                            }),
                                                    )
                                                    .truncate(),
                                                )
                                                .on_hover_text(&tooltip)
                                            },
                                        )
                                        .inner;
                                    if path_response.double_clicked() {
                                        open_id = Some(item.id.clone());
                                    }
                                    path_response.context_menu(|ui| {
                                        if ui.button("Copiar caminho").clicked() {
                                            ctx.copy_text(item.name.clone());
                                            *toast_out = Some((
                                                "Caminho copiado para a área de transferência."
                                                    .into(),
                                                false,
                                            ));
                                            ui.close_menu();
                                        }
                                        if ui.button("Abrir no Explorer").clicked() {
                                            open_id = Some(item.id.clone());
                                            ui.close_menu();
                                        }
                                    });
                                    ui.allocate_ui_with_layout(
                                        vec2(size_w, 16.0),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.set_min_width(size_w);
                                            ui.label(
                                                RichText::new(theme::format_bytes(
                                                    item.size_bytes.max(0),
                                                ))
                                                .font(FontId::monospace(9.5))
                                                .color(theme::current().text_faint),
                                            );
                                        },
                                    );
                                    ui.allocate_ui_with_layout(
                                        vec2(date_w, 16.0),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.set_min_width(date_w);
                                            ui.label(
                                                RichText::new(if item.modified.is_empty() {
                                                    "—"
                                                } else {
                                                    &item.modified
                                                })
                                                .font(FontId::monospace(9.0))
                                                .color(theme::current().text_faint),
                                            );
                                        },
                                    );
                                    let (badge, badge_color) =
                                        confidence_badge(&item.confidence);
                                    ui.allocate_ui_with_layout(
                                        vec2(conf_w, 16.0),
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.set_min_width(conf_w);
                                            ui.label(
                                                RichText::new(badge)
                                                    .font(FontId::monospace(8.5))
                                                    .strong()
                                                    .color(badge_color),
                                            );
                                        },
                                    );
                                });
                            });
                        ui.add_space(2.0);
                        if checked != selected {
                            if checked {
                                modal.selected_junk.insert(item.id.clone());
                            } else {
                                modal.selected_junk.remove(&item.id);
                            }
                        }
                    }
                }
            });

        if let Some(id) = open_id {
            let bridge = Arc::clone(bridge);
            let tx = bg_tx.clone();
            std::thread::spawn(move || {
                if let Err(error) = bridge.call("open_junk_item", json!({ "id": id })) {
                    let _ = tx.send(BgResult::Toast(error, true));
                }
            });
        }

        let selected_ids: Vec<String> = visible
            .iter()
            .filter(|j| modal.selected_junk.contains(&j.id))
            .map(|j| j.id.clone())
            .collect();
        let effective = effective_file_ids(modal, &selected_ids);
        let total_folders = visible.iter().filter(|j| j.sub_kind == "folder").count();
        let total_files = visible.len().saturating_sub(total_folders);
        let total_size: i64 = visible.iter().map(|j| j.size_bytes.max(0)).sum();
        let has_registry = modal.junk.iter().any(|j| j.kind == "registry");

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                theme::labeled_checkbox_tip(
                    ui,
                    &mut modal.send_to_recycle_bin,
                    "Enviar para a Lixeira (recomendado)",
                    "Move os arquivos e pastas removidos para a Lixeira em vez de excluir permanentemente.",
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if !effective.is_empty() {
                        if has_registry {
                            format!("Excluir ({}) e Abrir Registro  ->", effective.len())
                        } else {
                            format!("Excluir ({}) e Finalizar", effective.len())
                        }
                    } else if has_registry {
                        "Abrir Registro  ->".to_string()
                    } else {
                        "Finalizar".to_string()
                    };
                    let response = if effective.is_empty() {
                        theme::primary_button(ui, &label)
                    } else {
                        theme::danger_button(ui, &label)
                    };
                    if response
                        .on_hover_text(if effective.is_empty() {
                            "Avança para a etapa do Registro sem remover arquivos."
                        } else {
                            "Remove os arquivos marcados e abre a etapa do Registro do Windows."
                        })
                        .clicked()
                    {
                        action.finish = true;
                        if !effective.is_empty() {
                            action.delete_ids = Some(effective.clone());
                        }
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} selecionado(s) • {} de {} item(ns) visível(is)",
                        effective.len(),
                        visible.len(),
                        all_files_count
                    ))
                    .size(10.0)
                    .color(theme::current().text_faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "Pastas: {}   Arquivos: {}   Tamanho total: {}",
                            total_folders,
                            total_files,
                            theme::format_bytes(total_size)
                        ))
                        .font(FontId::monospace(9.5))
                        .color(theme::current().text_muted),
                    );
                });
            });
        });

        action
    }

    fn render_registry_step(
        ui: &mut egui::Ui,
        modal: &mut UninstallModalState,
        _bridge: &Arc<crate::bridge::BcuBridge>,
        _bg_tx: &std::sync::mpsc::Sender<BgResult>,
        _ctx: &egui::Context,
        _toast_out: &mut Option<(String, bool)>,
    ) -> JunkStepAction {
        let mut action = JunkStepAction::default();
        let mut export_clicked = false;

        if !modal.elevated {
            Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(248, 113, 113, 16))
                .stroke(Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(248, 113, 113, 70),
                ))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(9, 4))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(
                                "Sem Administrador: chaves em HKEY_LOCAL_MACHINE não podem ser apagadas.",
                            )
                            .size(10.5)
                            .color(theme::ACCENT_RED),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::danger_button(ui, "Reiniciar como Administrador")
                                .on_hover_text(
                                    "Reabre o D4LETE com elevação do Windows. Você precisará refazer a limpeza.",
                                )
                                .clicked()
                            {
                                action.elevate = true;
                            }
                        });
                    });
                });
            ui.add_space(4.0);
        }

        render_step_mode_row(
            ui,
            modal,
            true,
            "junk_search_reg",
            "Filtrar chaves ou valores do Registro...",
            &mut export_clicked,
        );
        ui.add_space(3.0);

        let all_reg_count = modal
            .junk
            .iter()
            .filter(|j| j.kind == "registry")
            .count();
        let hidden = modal
            .junk
            .iter()
            .filter(|j| j.kind == "registry" && !modal.clean_mode.matches(j))
            .count();
        render_step_selection_row(
            ui,
            modal,
            true,
            &format!(
                "{} chave(s)/valor(es) de Registro • modo {}",
                all_reg_count,
                modal.clean_mode.label()
            ),
        );
        render_mode_banner(ui, modal, hidden, true);
        render_step_error(ui, modal);
        ui.add_space(4.0);

        let q = modal.junk_search.trim().to_lowercase();
        let visible: Vec<JunkItem> = modal
            .junk
            .iter()
            .filter(|j| j.kind == "registry")
            .filter(|j| modal.clean_mode.matches(j))
            .filter(|j| q.is_empty() || junk_matches_search(j, &q))
            .cloned()
            .collect();

        if export_clicked {
            action.export_ids = Some(visible.iter().map(|j| j.id.clone()).collect());
        }

        let mut root: BTreeMap<String, RegBuild> = BTreeMap::new();
        for item in &visible {
            insert_reg_item(&mut root, item);
        }
        let nodes = to_reg_nodes(root);

        let list_h = (ui.available_height() - 96.0).max(120.0);
        ScrollArea::vertical()
            .id_salt("modal_junk_reg_scroll_v2")
            .max_height(list_h)
            .min_scrolled_height(list_h)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if nodes.is_empty() {
                    ui.set_min_height((list_h - 8.0).max(80.0));
                    ui.vertical_centered(|ui| {
                        ui.add_space(30.0);
                        let message = if all_reg_count == 0 {
                            "Nenhuma sobra no Registro encontrada."
                        } else if hidden > 0 {
                            "Nenhum item visível no modo atual. Há itens ocultos."
                        } else if !q.is_empty() {
                            "Nenhuma chave corresponde à busca."
                        } else {
                            "Nenhum item disponível."
                        };
                        ui.label(
                            RichText::new(message)
                                .size(12.5)
                                .color(theme::current().text_faint),
                        );
                        ui.add_space(8.0);
                        if hidden > 0 && modal.clean_mode != JunkCleanMode::Avancado {
                            let next = modal.clean_mode.next();
                            if theme::primary_button(
                                ui,
                                &format!("Ver itens no modo {}", next.label()),
                            )
                            .clicked()
                            {
                                modal.clean_mode = next;
                                Self::apply_mode_to_step(modal, next, true);
                            }
                        } else if !q.is_empty()
                            && theme::secondary_button(ui, "Limpar busca").clicked()
                        {
                            modal.junk_search.clear();
                        }
                    });
                } else {
                    render_reg_nodes(
                        ui,
                        &nodes,
                        0,
                        &mut modal.selected_junk,
                        &mut modal.reg_collapsed,
                        &mut modal.reg_focused_path,
                    );
                }
            });

        let selected_reg: Vec<String> = modal
            .junk
            .iter()
            .filter(|j| j.kind == "registry" && modal.selected_junk.contains(&j.id))
            .map(|j| j.id.clone())
            .collect();
        let effective = effective_registry_ids(modal, &selected_reg);
        let selected_keys = effective
            .iter()
            .filter(|id| {
                modal
                    .junk
                    .iter()
                    .find(|j| &j.id == *id)
                    .map(|j| j.sub_kind == "reg_key")
                    .unwrap_or(false)
            })
            .count();
        let selected_values = effective.len().saturating_sub(selected_keys);
        let total_keys = visible.iter().filter(|j| j.sub_kind == "reg_key").count();
        let total_values = visible.len().saturating_sub(total_keys);

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
                theme::labeled_checkbox_tip(
                    ui,
                    &mut modal.backup_registry,
                    "Backup (.reg) antes de apagar",
                    "Salva uma cópia .reg das chaves selecionadas antes de excluí-las.",
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if !effective.is_empty() {
                        format!("Excluir ({}) e Finalizar", effective.len())
                    } else {
                        "Finalizar sem apagar".to_string()
                    };
                    let response = if effective.is_empty() {
                        theme::primary_button(ui, &label)
                    } else {
                        theme::danger_button(ui, &label)
                    };
                    if response
                        .on_hover_text(if effective.is_empty() {
                            "Conclui a limpeza sem apagar entradas do Registro."
                        } else {
                            "Remove as chaves/valores marcados e conclui a limpeza."
                        })
                        .clicked()
                    {
                        action.finish = true;
                        if !effective.is_empty() {
                            action.delete_ids = Some(effective.clone());
                        }
                    }
                    if theme::secondary_button(ui, "<  Voltar")
                        .on_hover_text("Retorna para as sobras de arquivos e pastas.")
                        .clicked()
                    {
                        action.back = true;
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Chaves: {} de {}   Valores: {} de {}",
                        selected_keys, total_keys, selected_values, total_values
                    ))
                    .font(FontId::monospace(9.5))
                    .color(theme::current().text_muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} item(ns) oculto(s) no modo atual",
                            hidden
                        ))
                        .size(10.0)
                        .color(theme::current().text_faint),
                    );
                });
            });
            Frame::NONE
                .fill(theme::current().surface)
                .stroke(Stroke::new(1.0_f32, theme::current().border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Caminho:")
                                .font(FontId::monospace(9.0))
                                .color(theme::current().text_faint),
                        );
                        let path = modal.reg_focused_path.clone();
                        let path_w = (ui.available_width() - 28.0).max(80.0);
                        ui.allocate_ui_with_layout(
                            vec2(path_w, 15.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.add(
                                    Label::new(
                                        RichText::new(if path.is_empty() {
                                            "Clique em uma chave para ver o caminho completo"
                                        } else {
                                            path.as_str()
                                        })
                                        .font(FontId::monospace(9.5))
                                        .color(if path.is_empty() {
                                            theme::current().text_faint
                                        } else {
                                            theme::current().text_muted
                                        }),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(path.as_str());
                            },
                        );
                        if theme::icon_button(ui, vec2(20.0, 20.0), false, |p, r, c| {
                            icons::draw_copy(p, r, c);
                        })
                        .on_hover_text("Copiar caminho")
                        .clicked()
                            && !path.is_empty()
                        {
                            ui.ctx().copy_text(path);
                        }
                    });
                });
        });

        action
    }
}


impl D4leteApp {

    pub(crate) fn render_uninstall_modal(&mut self, ctx: &egui::Context) {
        let Some(stage) = self.modal.as_ref().map(|m| m.stage) else {
            return;
        };

        let can_close = matches!(
            stage,
            UninstallStage::Confirm
                | UninstallStage::WaitingToScan
                | UninstallStage::ReviewJunkFiles
                | UninstallStage::ReviewJunkRegistry
                | UninstallStage::Done
        );

        let screen = ctx.screen_rect();
        egui::Area::new(Id::new("modal_backdrop"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, _resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 195),
                );
            });

        let modal_w = (screen.width() - 32.0).clamp(640.0, 880.0);
        let modal_h = if stage == UninstallStage::Confirm {
            let apps_len = self.modal.as_ref().map(|m| m.apps.len()).unwrap_or(1);
            let (has_running, has_related) = self
                .modal
                .as_ref()
                .and_then(|m| m.preflight.as_ref())
                .map(|p| (!p.running_processes.is_empty(), !p.related_apps.is_empty()))
                .unwrap_or((false, false));
            let preflight_h = if has_running || has_related {
                24.0 + if has_running { 36.0 } else { 0.0 } + if has_related { 38.0 } else { 0.0 }
            } else {
                0.0
            };
            let apps_extra = ((apps_len.saturating_sub(1)) as f32 * 34.0).min(80.0);
            (412.0 + preflight_h + apps_extra).min(screen.height() - 32.0)
        } else if stage == UninstallStage::WaitingToScan {
            430.0_f32.min(screen.height() - 32.0)
        } else {
            (screen.height() - 32.0).clamp(560.0, 720.0)
        };

        let mut close_modal = false;
        let mut trigger_start = false;
        let mut trigger_scan_ids: Option<Vec<String>> = None;
        let mut files_action = JunkStepAction::default();
        let mut registry_action = JunkStepAction::default();
        let mut finish_and_refresh = false;
        let mut add_related_app: Option<AppEntry> = None;
        let mut kill_preflight_pids: Vec<u32> = Vec::new();
        let mut pending_toast: Option<(String, bool)> = None;
        let mut open_backup_dir: Option<String> = None;

        egui::Window::new("modal_uninstall_window")
            .title_bar(false)
            .order(Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(vec2(modal_w, modal_h))
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(10, 10, 13))
                    .stroke(Stroke::new(1.0_f32, theme::current().border_strong))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::same(18)),
            )
            .show(ctx, |ui| {
                ui.set_width(modal_w - 36.0);
                ui.set_height(modal_h - 36.0);

                let bridge_arc = Arc::clone(&self.bridge);
                let bg_tx_clone = self.bg_tx.clone();
                let progress_ref = self.progress.clone();

                let Some(ref mut modal) = self.modal else {
                    return;
                };

                // Header
                ui.horizontal(|ui| {
                    let header_title = match stage {
                        UninstallStage::Confirm => "Desinstalar Programas",
                        UninstallStage::Uninstalling => "Executando Desinstaladores",
                        UninstallStage::WaitingToScan => "Aguardando Desinstalação",
                        UninstallStage::ScanningJunk => "Analisando Sobras e Resíduos",
                        UninstallStage::ReviewJunkFiles => "Sobras de arquivos e pastas",
                        UninstallStage::CleaningJunkFiles => "Removendo Arquivos e Pastas",
                        UninstallStage::ReviewJunkRegistry => "Sobras de itens no Registro",
                        UninstallStage::CleaningJunkRegistry => "Limpando Entradas de Registro",
                        UninstallStage::Done => "Limpeza Concluída",
                    };
                    ui.label(
                        RichText::new(header_title)
                            .size(15.5)
                            .strong()
                            .color(theme::current().text),
                    );
                    if !modal.title_override.is_empty() {
                        ui.label(
                            RichText::new(format!("•  {}", modal.title_override))
                                .size(12.0)
                                .color(theme::current().text_faint),
                        );
                    }

                    if can_close {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::icon_button(ui, vec2(28.0, 28.0), false, |p, r, c| {
                                icons::draw_close_x(p, r, c);
                            })
                            .clicked()
                            {
                                if matches!(stage, UninstallStage::Done | UninstallStage::WaitingToScan) {
                                    finish_and_refresh = true;
                                } else {
                                    close_modal = true;
                                }
                            }
                        });
                    }
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(8.0);

                let subtitle = match stage {
                    UninstallStage::Confirm => {
                        "Escolha o modo de limpeza. As sobras serão revisadas em duas etapas: arquivos e depois Registro."
                    }
                    UninstallStage::WaitingToScan => {
                        "Conclua o desinstalador do programa antes de verificar as sobras."
                    }
                    UninstallStage::ReviewJunkFiles => {
                        "Etapa 1 de 2 — revise e exclua as sobras de arquivos e pastas. O Registro vem em seguida."
                    }
                    UninstallStage::ReviewJunkRegistry => {
                        "Etapa 2 de 2 — revise as chaves e valores restantes e finalize a limpeza."
                    }
                    _ => "",
                };
                if !subtitle.is_empty() {
                    ui.label(
                        RichText::new(subtitle)
                            .size(10.5)
                            .color(theme::current().text_faint),
                    );
                    ui.add_space(4.0);
                }

                Self::render_junk_stepper(ui, stage, modal.is_junk_only);

                match stage {
                    UninstallStage::Confirm => {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} programa(s) na fila de desinstalação:",
                                    modal.apps.len()
                                ))
                                .size(12.0)
                                .strong()
                                .color(theme::current().text),
                            );
                            if modal.preflight_loading {
                                ui.add_space(8.0);
                                ui.spinner();
                                ui.label(
                                    RichText::new("Verificando processos e relacionados...")
                                        .size(11.0)
                                        .color(theme::current().text_faint),
                                );
                            }
                        });
                        ui.add_space(5.0);

                        ScrollArea::vertical()
                            .id_salt("modal_confirm_apps_v2")
                            .max_height(112.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    for app in &modal.apps {
                                        Frame::NONE
                                            .fill(theme::current().surface_subtle)
                                            .stroke(Stroke::new(1.0_f32, theme::current().border))
                                            .corner_radius(CornerRadius::same(7))
                                            .inner_margin(Margin::symmetric(10, 5))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    let name_max = (ui.available_width() - 180.0).max(160.0);
                                                    ui.allocate_ui(vec2(name_max, 18.0), |ui| {
                                                        ui.add(
                                                            Label::new(
                                                                RichText::new(&app.display_name)
                                                                    .size(12.0)
                                                                    .color(theme::current().text),
                                                            )
                                                            .truncate(),
                                                        );
                                                    });
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            ui.label(
                                                                RichText::new(theme::format_bytes(app.estimated_size_bytes))
                                                                    .font(FontId::monospace(10.0))
                                                                    .color(theme::current().text_faint),
                                                            );
                                                            if app.is_protected {
                                                                ui.label(
                                                                    RichText::new("PROTEGIDO")
                                                                        .font(FontId::monospace(9.0))
                                                                        .color(theme::ACCENT_AMBER),
                                                                );
                                                            }
                                                            if app.quiet_possible {
                                                                ui.label(
                                                                    RichText::new("SILENCIOSO OK")
                                                                        .font(FontId::monospace(9.0))
                                                                        .color(theme::ACCENT_EMERALD),
                                                                );
                                                            }
                                                        },
                                                    );
                                                });
                                            });
                                        ui.add_space(2.0);
                                    }
                                });
                            });

                        // Preflight alert strip (Running processes & Related apps)
                        if let Some(ref pre) = modal.preflight {
                            if !pre.running_processes.is_empty() || !pre.related_apps.is_empty() {
                                ui.add_space(6.0);
                                Frame::NONE
                                    .fill(theme::current().sunken)
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(251, 191, 36, 95),
                                    ))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(10, 7))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.vertical(|ui| {
                                            if !pre.running_processes.is_empty() {
                                                let proc_names: Vec<String> = pre
                                                    .running_processes
                                                    .iter()
                                                    .take(3)
                                                    .map(|p| format!("{} ({})", p.name, p.pid))
                                                    .collect();
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{} processo(s) ativo(s): {}",
                                                            pre.running_processes.len(),
                                                            proc_names.join(", ")
                                                        ))
                                                        .size(11.0)
                                                        .color(theme::ACCENT_AMBER),
                                                    );
                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            if theme::danger_button(ui, "Encerrar Agora")
                                                                .on_hover_text("Fecha imediatamente os processos em execução do programa antes de desinstalar.")
                                                                .clicked()
                                                            {
                                                                kill_preflight_pids = pre
                                                                    .running_processes
                                                                    .iter()
                                                                    .map(|p| p.pid)
                                                                    .collect();
                                                            }
                                                        },
                                                    );
                                                });
                                            }
                                            if !pre.related_apps.is_empty() {
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(
                                                        RichText::new("Relacionados:")
                                                            .size(11.0)
                                                            .color(theme::current().text_muted),
                                                    );
                                                    for rel in pre.related_apps.iter().take(4) {
                                                        if theme::secondary_button(
                                                            ui,
                                                            &format!("+ {}", rel.display_name),
                                                        )
                                                        .clicked()
                                                        {
                                                            add_related_app = Some(rel.clone());
                                                        }
                                                    }
                                                });
                                            }
                                        });
                                    });
                            }
                        }

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new("OPÇÕES DE DESINSTALAÇÃO")
                                .font(FontId::monospace(9.5))
                                .color(theme::current().text_faint),
                        );
                        ui.add_space(5.0);

                        Frame::NONE
                            .fill(theme::current().surface_subtle)
                            .stroke(Stroke::new(1.0_f32, theme::current().border))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.columns(2, |cols| {
                                    cols[0].vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 8.0;
                                        theme::labeled_checkbox_tip(
                                            ui,
                                            &mut modal.silent,
                                            "Modo Silencioso (quando suportado)",
                                            "Executa o desinstalador sem janelas ou assistentes interativos quando houver suporte.",
                                        );
                                        theme::labeled_checkbox_tip(
                                            ui,
                                            &mut modal.send_to_recycle_bin,
                                            "Enviar arquivos residuais para a Lixeira",
                                            "Move os arquivos e pastas restantes para a Lixeira em vez de apagar permanentemente.",
                                        );
                                        theme::labeled_checkbox_tip(
                                            ui,
                                            &mut modal.create_restore_point,
                                            "Criar Ponto de Restauração (opcional)",
                                            "Cria um ponto de restauração do Windows antes de iniciar a remoção.",
                                        );
                                        theme::labeled_checkbox_tip(
                                            ui,
                                            &mut modal.backup_registry,
                                            "Criar backup (.reg) antes de limpar Registro",
                                            "Exporta um arquivo .reg com as chaves removidas para permitir restauração manual.",
                                        );
                                    });
                                    cols[1].vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 8.0;
                                        theme::labeled_checkbox_tip(
                                            ui,
                                            &mut modal.auto_kill_processes,
                                            "Encerrar processos do programa automaticamente",
                                            "Fecha processos ativos do programa automaticamente antes da desinstalação para evitar arquivos bloqueados.",
                                        );
                                        theme::labeled_checkbox_tip(
                                            ui,
                                            &mut modal.simulate,
                                            "Modo Simulação (apenas teste sem apagar)",
                                            "Simula todo o processo sem remover arquivos, programas ou chaves do Registro.",
                                        );
                                        theme::labeled_checkbox_tip(
                                            ui,
                                            &mut modal.concurrent,
                                            "Desinstalação simultânea (silenciosos)",
                                            "Executa múltiplos desinstaladores silenciosos em paralelo quando houver vários itens na fila.",
                                        );
                                        if modal.apps.iter().any(|a| a.is_protected) {
                                            theme::labeled_checkbox_tip(
                                                ui,
                                                &mut modal.ignore_protection,
                                                "Ignorar proteção de itens protegidos",
                                                "Permite prosseguir mesmo com itens marcados como protegidos pelo sistema.",
                                            );
                                        }
                                    });
                                });
                            });

                        ui.add_space(5.0);
                        ui.label(
                            RichText::new(
                                "O modo escolhido define quais sobras aparecem e já vêm marcadas nas etapas seguintes.",
                            )
                            .size(10.0)
                            .color(theme::current().text_faint),
                        );

                        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                            ui.horizontal(|ui| {
                                if modal.clean_junk {
                                    if let Some(mode) =
                                        Self::render_mode_selector(ui, modal.clean_mode)
                                    {
                                        modal.clean_mode = mode;
                                    }
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let start_lbl = if modal.simulate {
                                        "Simular Desinstalação"
                                    } else {
                                        "Iniciar Desinstalação"
                                    };
                                    if theme::primary_button(ui, start_lbl)
                                        .on_hover_text("Inicia a desinstalação com as opções e o nível de limpeza selecionados.")
                                        .clicked()
                                    {
                                        trigger_start = true;
                                    }
                                    if theme::secondary_button(ui, "Cancelar")
                                        .on_hover_text("Fecha esta janela sem desinstalar nenhum programa.")
                                        .clicked()
                                    {
                                        close_modal = true;
                                    }
                                });
                            });
                        });
                    }
                    UninstallStage::WaitingToScan => {
                        ui.add_space(4.0);
                        Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(251, 191, 36, 16))
                            .stroke(Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(251, 191, 36, 70),
                            ))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(14))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new("Termine a desinstalação na janela do programa antes de avançar")
                                            .size(13.0)
                                            .strong()
                                            .color(theme::ACCENT_AMBER),
                                    );
                                    ui.add_space(5.0);
                                    ui.label(
                                        RichText::new(
                                            "Alguns instaladores abrem janelas próprias ou removem arquivos e chaves em segundo plano. Só clique em \"Verificar Sobras\" depois que o programa terminar completamente de desinstalar para evitar erros com registros que ele mesmo apagou.",
                                        )
                                        .size(11.5)
                                        .color(theme::current().text_muted),
                                    );
                                });
                            });

                        ui.add_space(10.0);
                        if let Some(ref r) = modal.result {
                            Frame::NONE
                                .fill(theme::current().surface_subtle)
                                .stroke(Stroke::new(1.0_f32, theme::current().border))
                                .corner_radius(CornerRadius::same(9))
                                .inner_margin(Margin::same(12))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{} de {} desinstalador(es) iniciado(s) / concluído(s):",
                                                r.succeeded_ids.len(),
                                                r.results.len()
                                            ))
                                            .size(12.0)
                                            .strong()
                                            .color(theme::current().text),
                                        );
                                        ui.add_space(6.0);
                                        ScrollArea::vertical()
                                            .id_salt("modal_waiting_scan_apps")
                                            .max_height(110.0)
                                            .auto_shrink([false, true])
                                            .show(ui, |ui| {
                                                for item in &r.results {
                                                    ui.horizontal(|ui| {
                                                        let (tag, col) = if item.success {
                                                            ("OK", theme::ACCENT_EMERALD)
                                                        } else {
                                                            ("FALHA", theme::ACCENT_RED)
                                                        };
                                                        ui.label(
                                                            RichText::new(tag)
                                                                .font(FontId::monospace(9.5))
                                                                .strong()
                                                                .color(col),
                                                        );
                                                        ui.label(
                                                            RichText::new(&item.name)
                                                                .size(11.5)
                                                                .color(theme::current().text),
                                                        );
                                                        if let Some(ref err) = item.error {
                                                            ui.label(
                                                                RichText::new(format!("— {}", err))
                                                                    .size(10.5)
                                                                    .color(theme::ACCENT_RED),
                                                            );
                                                        }
                                                    });
                                                }
                                            });
                                        if r.restore_point_created {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new("Ponto de restauração criado antes da remoção.")
                                                    .size(11.0)
                                                    .color(theme::ACCENT_EMERALD),
                                            );
                                        } else if let Some(ref rp_err) = r.restore_point_error {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(format!("Aviso (Ponto de Restauração): {}", rp_err))
                                                    .size(11.0)
                                                    .color(theme::ACCENT_AMBER),
                                            );
                                        }
                                    });
                                });
                        }

                        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                            ui.horizontal(|ui| {
                                if let Some(mode) = Self::render_mode_selector(ui, modal.clean_mode) {
                                    modal.clean_mode = mode;
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let succ = modal
                                        .result
                                        .as_ref()
                                        .map(|r| r.succeeded_ids.clone())
                                        .unwrap_or_default();
                                    if theme::primary_button(ui, "Verificar Sobras")
                                        .on_hover_text("Procura arquivos, pastas e registros restantes após o desinstalador terminar.")
                                        .clicked()
                                        && !succ.is_empty()
                                    {
                                        modal.stage = UninstallStage::ScanningJunk;
                                        trigger_scan_ids = Some(succ);
                                    }
                                    if theme::secondary_button(ui, "Pular e Concluir")
                                        .on_hover_text("Conclui sem procurar arquivos ou chaves residuais.")
                                        .clicked()
                                    {
                                        modal.stage = UninstallStage::Done;
                                    }
                                });
                            });
                        });
                    }
                    UninstallStage::Uninstalling
                    | UninstallStage::ScanningJunk
                    | UninstallStage::CleaningJunkFiles
                    | UninstallStage::CleaningJunkRegistry => {
                        ui.add_space(100.0);
                        ui.vertical_centered(|ui| {
                            ui.spinner();
                            ui.add_space(14.0);
                            let fallback = match stage {
                                UninstallStage::Uninstalling => "Executando desinstalador(es)...",
                                UninstallStage::ScanningJunk => {
                                    "Procurando arquivos, pastas e chaves de Registro..."
                                }
                                UninstallStage::CleaningJunkFiles => {
                                    "Removendo arquivos e pastas selecionadas..."
                                }
                                _ => "Limpando entradas selecionadas do Registro...",
                            };
                            let msg = progress_ref
                                .as_ref()
                                .map(|p| p.message.as_str())
                                .unwrap_or(fallback);
                            ui.label(RichText::new(msg).size(13.5).strong().color(theme::current().text));

                            if let Some(ref p) = progress_ref {
                                if p.total > 0 {
                                    ui.add_space(10.0);
                                    let frac = (p.current as f32 / p.total as f32).clamp(0.05, 1.0);
                                    ui.add(
                                        egui::ProgressBar::new(frac)
                                            .desired_width(380.0)
                                            .desired_height(6.0),
                                    );
                                }
                            }
                        });
                    }
                    UninstallStage::ReviewJunkFiles => {
                        files_action = render_junk_step_list(
                            ui,
                            modal,
                            false,
                            &bridge_arc,
                            &bg_tx_clone,
                            ctx,
                            &mut pending_toast,
                        );
                    }
                    UninstallStage::ReviewJunkRegistry => {
                        if modal.files_deleted_count > 0 || !modal.files_failed.is_empty() {
                            Frame::NONE
                                .fill(Color32::from_rgba_unmultiplied(52, 211, 153, 18))
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    Color32::from_rgba_unmultiplied(52, 211, 153, 65),
                                ))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(Margin::symmetric(10, 4))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        RichText::new(format!(
                                            "Etapa 1 concluída: {} arquivo(s)/pasta(s) removido(s){}",
                                            modal.files_deleted_count,
                                            if modal.files_failed.is_empty() {
                                                String::new()
                                            } else {
                                                format!(" ({} falha(s))", modal.files_failed.len())
                                            }
                                        ))
                                        .size(11.0)
                                        .strong()
                                        .color(theme::ACCENT_EMERALD),
                                    );
                                });
                            ui.add_space(5.0);
                        }

                        registry_action = render_junk_step_list(
                            ui,
                            modal,
                            true,
                            &bridge_arc,
                            &bg_tx_clone,
                            ctx,
                            &mut pending_toast,
                        );
                    }

                    UninstallStage::Done => {
                        ui.add_space(8.0);
                        Frame::NONE
                            .fill(theme::current().surface_subtle)
                            .stroke(Stroke::new(1.0_f32, theme::current().border))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(14))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.vertical(|ui| {
                                    if let Some(ref r) = modal.result {
                                        ui.label(
                                            RichText::new(format!(
                                                "{} de {} programa(s) processado(s).",
                                                r.succeeded_ids.len(),
                                                r.results.len()
                                            ))
                                            .size(14.0)
                                            .strong()
                                            .color(theme::current().text),
                                        );
                                        if r.restore_point_created {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new("Ponto de restauração criado antes da remoção.")
                                                    .color(theme::ACCENT_EMERALD),
                                            );
                                        } else if let Some(ref rp_err) = r.restore_point_error {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(format!("Aviso (Ponto de Restauração): {}", rp_err))
                                                    .color(theme::ACCENT_AMBER),
                                            );
                                        }
                                        for fail in r.results.iter().filter(|x| !x.success) {
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(format!(
                                                    "Falha em {}: {}",
                                                    fail.name,
                                                    fail.error.as_deref().unwrap_or("erro desconhecido")
                                                ))
                                                .color(theme::ACCENT_RED),
                                            );
                                        }
                                    }

                                    if modal.simulate {
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new(
                                                "Modo Simulação: nada foi removido de verdade.",
                                            )
                                            .strong()
                                            .color(theme::ACCENT_AMBER),
                                        );
                                    }

                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "Modo de limpeza utilizado: {}.",
                                            modal.clean_mode.label()
                                        ))
                                        .size(11.5)
                                        .color(theme::current().text_faint),
                                    );

                                    let remaining = modal.junk.len();
                                    if remaining > 0 {
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(format!(
                                                "{} sobra(s) permaneceram no sistema (não selecionadas ou ocultas pelo modo).",
                                                remaining
                                            ))
                                            .size(11.5)
                                            .color(theme::ACCENT_AMBER),
                                        );
                                    }

                                    if modal.files_deleted_count > 0 || modal.registry_deleted_count > 0 {
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new(format!(
                                                "Etapa 1 (Arquivos/Pastas): {} removido(s) ({})",
                                                modal.files_deleted_count,
                                                if modal.send_to_recycle_bin {
                                                    "enviados para a Lixeira"
                                                } else {
                                                    "exclusão permanente"
                                                }
                                            ))
                                            .color(theme::ACCENT_EMERALD),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "Etapa 2 (Registro): {} chave(s)/valor(es) removida(s)",
                                                modal.registry_deleted_count
                                            ))
                                            .color(theme::ACCENT_EMERALD),
                                        );
                                    } else if modal.clean_junk && modal.junk.is_empty() && modal.error.is_none() {
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new("Nenhum resíduo adicional foi detectado.")
                                                .color(theme::current().text_muted),
                                        );
                                    }

                                    if let Some(ref bp) = modal.backup_path {
                                        ui.add_space(8.0);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!("Backup .reg salvo em: {}", bp))
                                                    .font(FontId::monospace(10.5))
                                                    .color(theme::current().text_muted),
                                            );
                                            if theme::secondary_button(ui, "Abrir Pasta").clicked() {
                                                open_backup_dir = Some(bp.clone());
                                            }
                                        });
                                    }

                                    if let Some(ref err) = modal.error {
                                        ui.add_space(6.0);
                                        ui.label(RichText::new(err).color(theme::ACCENT_RED));
                                    }
                                });
                            });

                        ui.with_layout(Layout::bottom_up(Align::RIGHT), |ui| {
                            if theme::primary_button(ui, "Concluir e Atualizar")
                                .on_hover_text("Fecha este resumo e atualiza a lista de programas instalados.")
                                .clicked()
                            {
                                finish_and_refresh = true;
                            }
                        });
                    }
                }
            });

        if let Some((msg, is_err)) = pending_toast {
            self.show_toast(msg, is_err);
        }
        if files_action.elevate || registry_action.elevate {
            if crate::relaunch_elevated() {
                std::process::exit(0);
            } else {
                self.show_toast(
                    "Elevação cancelada. As chaves de HKEY_LOCAL_MACHINE não serão alteradas.",
                    true,
                );
            }
            return;
        }
        if let Some(ids) = files_action.export_ids.take() {
            self.export_junk_items(ids);
        }
        if let Some(ids) = registry_action.export_ids.take() {
            self.export_junk_items(ids);
        }
        if let Some(bp) = open_backup_dir {
            if let Err(e) = hunter::open_in_explorer(&bp) {
                self.show_toast(e, true);
            }
        }
        if let Some(rel) = add_related_app {
            if let Some(ref mut m) = self.modal {
                if !m.apps.iter().any(|a| a.id == rel.id) {
                    m.apps.push(rel);
                    if let Some(ref mut pre) = m.preflight {
                        let existing_ids: HashSet<String> =
                            m.apps.iter().map(|a| a.id.clone()).collect();
                        pre.related_apps.retain(|r| !existing_ids.contains(&r.id));
                    }
                }
            }
        }
        if !kill_preflight_pids.is_empty() {
            let mut killed = 0;
            for pid in kill_preflight_pids {
                if hunter::kill_process(pid).is_ok() {
                    killed += 1;
                }
            }
            self.show_toast(format!("{} processo(s) encerrado(s).", killed), killed == 0);
            self.trigger_preflight_check();
        }
        let failed_file_ids: Vec<String> = self
            .modal
            .as_ref()
            .map(|modal| {
                modal
                    .files_failed
                    .iter()
                    .filter_map(|value| {
                        value
                            .get("id")
                            .and_then(|id| id.as_str())
                            .map(|id| id.to_string())
                    })
                    .collect()
            })
            .unwrap_or_default();
        if (files_action.force_permanent || files_action.close_steam)
            && !failed_file_ids.is_empty()
        {
            let recycle = self
                .modal
                .as_ref()
                .map(|modal| modal.send_to_recycle_bin)
                .unwrap_or(true);
            let (kill_steam, clear_readonly, permanent) = if files_action.close_steam {
                (true, false, !recycle)
            } else {
                (false, true, true)
            };
            if let Some(ref mut modal) = self.modal {
                modal.stage = UninstallStage::CleaningJunkFiles;
                modal.advance_after_files_delete = false;
            }
            self.start_junk_delete_with(
                failed_file_ids,
                permanent,
                false,
                kill_steam,
                clear_readonly,
            );
            return;
        }

        if close_modal {
            self.modal = None;
        }
        if trigger_start {
            self.start_uninstall_job();
        }
        if let Some(ids) = trigger_scan_ids {
            self.start_junk_scan(ids);
        }
        if let Some(ids) = files_action.delete_ids.take() {
            let permanent = if let Some(ref mut m) = self.modal {
                m.stage = UninstallStage::CleaningJunkFiles;
                m.advance_after_files_delete = files_action.finish;
                !m.send_to_recycle_bin
            } else {
                false
            };
            self.start_junk_delete(ids, permanent, false);
        } else if files_action.finish {
            if let Some(ref mut m) = self.modal {
                m.junk_search.clear();
                let has_reg = m.junk.iter().any(|j| j.kind == "registry");
                if has_reg {
                    let mode = m.clean_mode;
                    D4leteApp::apply_mode_to_step(m, mode, true);
                    m.stage = UninstallStage::ReviewJunkRegistry;
                } else {
                    m.stage = UninstallStage::Done;
                }
            }
        }
        if registry_action.back {
            if let Some(ref mut m) = self.modal {
                m.junk_search.clear();
                let mode = m.clean_mode;
                D4leteApp::apply_mode_to_step(m, mode, false);
                m.stage = UninstallStage::ReviewJunkFiles;
            }
        } else if let Some(ids) = registry_action.delete_ids.take() {
            if let Some(ref mut m) = self.modal {
                m.stage = UninstallStage::CleaningJunkRegistry;
                m.finish_after_registry_delete = registry_action.finish;
            }
            self.start_junk_delete(ids, true, true);
        } else if registry_action.finish {
            if let Some(ref mut m) = self.modal {
                m.stage = UninstallStage::Done;
            }
        }
        if finish_and_refresh {
            self.modal = None;
            self.selected_apps.clear();
            self.refresh_apps();
            self.refresh_startup();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reg_item(id: &str, name: &str, sub_kind: &str) -> JunkItem {
        JunkItem {
            id: id.to_string(),
            name: name.to_string(),
            category: "Registro".to_string(),
            kind: "registry".to_string(),
            sub_kind: sub_kind.to_string(),
            confidence: "VeryGood".to_string(),
            confidence_raw: 10,
            confidence_reasons: Vec::new(),
            size_bytes: 0,
            modified: String::new(),
            app_name: "TestApp".to_string(),
            details: String::new(),
            recommended: true,
        }
    }

    fn modal_with(items: Vec<JunkItem>) -> UninstallModalState {
        UninstallModalState {
            apps: Vec::new(),
            stage: UninstallStage::ReviewJunkRegistry,
            is_junk_only: false,
            elevated: true,
            title_override: String::new(),
            silent: false,
            clean_junk: true,
            create_restore_point: false,
            intelligent_sort: true,
            simulate: false,
            send_to_recycle_bin: true,
            backup_registry: false,
            auto_kill_processes: false,
            retry_failed_quiet: false,
            concurrent: false,
            ignore_protection: false,
            preflight_loading: false,
            preflight: None,
            result: None,
            junk: items,
            selected_junk: HashSet::new(),
            clean_mode: JunkCleanMode::Moderado,
            junk_search: String::new(),
            reg_focused_path: String::new(),
            reg_collapsed: HashSet::new(),
            advance_after_files_delete: false,
            finish_after_registry_delete: false,
            pending_delete_ids: Vec::new(),
            files_deleted_count: 0,
            files_failed: Vec::new(),
            registry_deleted_count: 0,
            backup_path: None,
            error: None,
        }
    }

    #[test]
    fn effective_registry_ids_keeps_one_duplicate_key() {
        let modal = modal_with(vec![
            reg_item("j1", r"HKCU\Software\TestApp", "reg_key"),
            reg_item("j2", r"hkcu\software\testapp\", "reg_key"),
        ]);
        let res = effective_registry_ids(&modal, &["j1".into(), "j2".into()]);
        assert_eq!(res, vec!["j1".to_string()]);
    }

    #[test]
    fn effective_registry_ids_collapses_children_and_values() {
        let modal = modal_with(vec![
            reg_item("parent", r"HKLM\SOFTWARE\TestApp", "reg_key"),
            reg_item("child", r"HKLM\SOFTWARE\TestApp\Sub", "reg_key"),
            reg_item("val_parent", r"HKLM\SOFTWARE\TestApp => InstallPath", "reg_value"),
            reg_item("val_child", r"HKLM\SOFTWARE\TestApp\Sub => Version", "reg_value"),
        ]);
        let res = effective_registry_ids(
            &modal,
            &[
                "parent".into(),
                "child".into(),
                "val_parent".into(),
                "val_child".into(),
            ],
        );
        assert_eq!(res, vec!["parent".to_string()]);
    }

    #[test]
    fn effective_registry_ids_keeps_independent_items() {
        let modal = modal_with(vec![
            reg_item("k1", r"HKCU\Software\AppA", "reg_key"),
            reg_item("v1", r"HKCU\Software\AppB => LastRun", "reg_value"),
            reg_item("v2", r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run => AppA", "reg_value"),
        ]);
        let res = effective_registry_ids(&modal, &["k1".into(), "v1".into(), "v2".into()]);
        assert_eq!(res, vec!["k1".to_string(), "v1".to_string(), "v2".to_string()]);
    }
}
