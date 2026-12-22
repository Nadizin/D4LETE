use crate::bridge::AppEntry;
use crate::state::{
    AppMetaStore, AppSourceKind, AppTag, GroupBy, SearchField, SearchMode, SidebarFilters,
};
use crate::theme;
use crate::ui_widgets::{chip_toned, ghost_button, search_field, section_label, Tone};
use egui::{
    Align, CornerRadius, Id, Label, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};
use std::collections::HashMap;

pub const SIDEBAR_WIDTH_MIN: f32 = 192.0;
pub const SIDEBAR_WIDTH_DEFAULT: f32 = 216.0;
pub const SIDEBAR_WIDTH_MAX: f32 = 320.0;

#[derive(Default, Debug, Clone, Copy)]
pub struct SidebarOutput {
    pub changed: bool,
    pub layout_changed: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn show_sidebar(
    ctx: &egui::Context,
    filters: &mut SidebarFilters,
    group_by: &mut GroupBy,
    search_id: Id,
    focus_search: &mut bool,
    regex_invalid: bool,
    apps: &[AppEntry],
    sources: &HashMap<String, AppSourceKind>,
    meta: &AppMetaStore,
    show_hidden_tab: bool,
    width: &mut f32,
    collapsed: bool,
) -> SidebarOutput {
    let mut out = SidebarOutput::default();
    let t = theme::tokens_ctx(ctx);
    let clamped_w = width.clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX);
    let target_w = if collapsed { 0.0 } else { clamped_w };
    let anim_w = ctx.animate_value_with_time(Id::new("d4.sidebar.width"), target_w, 0.14);
    if anim_w <= 1.0 {
        return out;
    }
    let animating = (anim_w - target_w).abs() > 1.0;

    // Count apps per source (excluding hidden status opposite of active tab)
    let mut source_counts: HashMap<AppSourceKind, usize> = HashMap::new();
    for app in apps {
        if meta.is_hidden(&app.id) != show_hidden_tab {
            continue;
        }
        if filters.hide_system && app.is_system_component {
            continue;
        }
        let s = sources.get(&app.id).copied().unwrap_or(AppSourceKind::Registry);
        *source_counts.entry(s).or_insert(0) += 1;
    }

    let panel = egui::SidePanel::left("d4_filter_sidebar")
        .show_separator_line(false)
        .frame(
            egui::Frame::NONE
                .fill(t.bg_panel)
                .inner_margin(egui::Margin::symmetric(12, 10)),
        );

    let panel = if animating {
        panel.resizable(false).min_width(0.0).exact_width(anim_w)
    } else {
        panel
            .resizable(true)
            .min_width(SIDEBAR_WIDTH_MIN)
            .max_width(SIDEBAR_WIDTH_MAX)
            .default_width(clamped_w)
    };

    let resp = panel.show(ctx, |ui| {
        let scroll_w = (ui.available_width() - 4.0).max(120.0);
        ScrollArea::vertical()
            .id_salt("d4_sidebar_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(scroll_w);

                // Search input
                let sresp = search_field(
                    ui,
                    search_id,
                    &mut filters.query,
                    "Buscar apps, fabricantes...",
                    scroll_w,
                    Some(focus_search),
                    true,
                );
                if sresp.changed() {
                    out.changed = true;
                }
                if regex_invalid {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Expressão regex inválida")
                            .size(10.5)
                            .color(t.danger),
                    );
                }

                ui.add_space(6.0);
                // Search field selector
                egui::ComboBox::from_id_salt("d4_search_field")
                    .width(scroll_w)
                    .selected_text(filters.field.label())
                    .show_ui(ui, |ui| {
                        for f in SearchField::ALL {
                            if ui.selectable_value(&mut filters.field, f, f.label()).changed() {
                                out.changed = true;
                            }
                        }
                    });

                ui.add_space(4.0);
                // Search mode selector
                egui::ComboBox::from_id_salt("d4_search_mode")
                    .width(scroll_w)
                    .selected_text(filters.mode.label())
                    .show_ui(ui, |ui| {
                        for m in SearchMode::ALL {
                            if ui.selectable_value(&mut filters.mode, m, m.label()).changed() {
                                out.changed = true;
                            }
                        }
                    });

                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    if chip_toned(
                        ui,
                        "Inverter",
                        filters.invert,
                        Tone::Accent,
                        "Inverte o resultado da busca atual.",
                    )
                    .clicked()
                    {
                        filters.invert = !filters.invert;
                        out.changed = true;
                    }
                    if filters.has_active_narrowing() && ghost_button(ui, "Limpar").clicked() {
                        filters.reset_narrowing();
                        out.changed = true;
                    }
                });

                // Visibility
                ui.add_space(12.0);
                section_label(ui, "VISIBILIDADE");
                ui.add_space(4.0);
                if theme::labeled_checkbox_tip(
                    ui,
                    &mut filters.hide_system,
                    "Ocultar sistema",
                    "Esconde componentes internos do Windows.",
                ) {
                    out.changed = true;
                }
                if theme::labeled_checkbox_tip(
                    ui,
                    &mut filters.show_store,
                    "Apps da Loja",
                    "Mostra aplicativos da Microsoft Store / UWP.",
                ) {
                    out.changed = true;
                }
                if theme::labeled_checkbox_tip(
                    ui,
                    &mut filters.show_orphaned,
                    "Órfãos",
                    "Mostra entradas órfãs ou com desinstalador inválido.",
                ) {
                    out.changed = true;
                }

                // Group by
                ui.add_space(12.0);
                section_label(ui, "AGRUPAR POR");
                ui.add_space(4.0);
                egui::ComboBox::from_id_salt("d4_group_by")
                    .width(scroll_w)
                    .selected_text(group_by.label())
                    .show_ui(ui, |ui| {
                        for g in GroupBy::ALL {
                            if ui.selectable_value(group_by, g, g.label()).changed() {
                                out.changed = true;
                            }
                        }
                    });

                // Quick filters
                ui.add_space(12.0);
                section_label(ui, "FILTROS RÁPIDOS");
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                    if chip_toned(
                        ui,
                        "Inválidos",
                        filters.only_invalid,
                        Tone::Danger,
                        "Mostra apenas desinstaladores quebrados ou ausentes.",
                    )
                    .clicked()
                    {
                        filters.only_invalid = !filters.only_invalid;
                        out.changed = true;
                    }
                    if chip_toned(
                        ui,
                        "Sem assinatura",
                        filters.only_unsigned,
                        Tone::Warning,
                        "Mostra apenas apps sem assinatura digital Authenticode.",
                    )
                    .clicked()
                    {
                        filters.only_unsigned = !filters.only_unsigned;
                        out.changed = true;
                    }
                    if chip_toned(
                        ui,
                        "Protegidos",
                        filters.only_protected,
                        Tone::Accent,
                        "Mostra apenas apps marcados como protegidos.",
                    )
                    .clicked()
                    {
                        filters.only_protected = !filters.only_protected;
                        out.changed = true;
                    }
                    if chip_toned(
                        ui,
                        "Silenciosos",
                        filters.only_quiet,
                        Tone::Success,
                        "Mostra apenas apps com suporte a desinstalação silenciosa.",
                    )
                    .clicked()
                    {
                        filters.only_quiet = !filters.only_quiet;
                        out.changed = true;
                    }
                });

                // Tags
                ui.add_space(12.0);
                section_label(ui, "TAGS");
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                    for tag in AppTag::ALL {
                        let active = filters.active_tags.contains(&tag);
                        let tone = match tag {
                            AppTag::Safe => Tone::Success,
                            AppTag::Bloatware => Tone::Danger,
                            AppTag::Caution => Tone::Warning,
                        };
                        if chip_toned(ui, tag.label(), active, tone, "Filtrar por tag local").clicked() {
                            if active {
                                filters.active_tags.remove(&tag);
                            } else {
                                filters.active_tags.insert(tag);
                            }
                            out.changed = true;
                        }
                    }
                });

                // Sources
                ui.add_space(12.0);
                section_label(ui, "FONTES");
                ui.add_space(3.0);

                let groups: [(&str, &[AppSourceKind]); 3] = [
                    ("Desktop & Gerenciadores", &AppSourceKind::DESKTOP_GROUP),
                    ("Loja & Jogos", &AppSourceKind::STORE_GAME_GROUP),
                    ("Órfãos", &AppSourceKind::ORPHAN_GROUP),
                ];

                for (group_title, kinds) in groups {
                    let any_present = kinds.iter().any(|k| source_counts.get(k).copied().unwrap_or(0) > 0 || filters.active_sources.contains(k));
                    if !any_present {
                        continue;
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(group_title).size(10.5).color(t.text_faint));
                    for &kind in kinds {
                        let count = source_counts.get(&kind).copied().unwrap_or(0);
                        let active = filters.active_sources.contains(&kind);
                        if count == 0 && !active {
                            continue;
                        }
                        let (toggled, only) = source_row(ui, kind.label(), count, active);
                        if only {
                            if active && filters.active_sources.len() == 1 {
                                filters.active_sources.clear();
                            } else {
                                filters.active_sources.clear();
                                filters.active_sources.insert(kind);
                            }
                            out.changed = true;
                        } else if toggled {
                            if active {
                                filters.active_sources.remove(&kind);
                            } else {
                                filters.active_sources.insert(kind);
                            }
                            out.changed = true;
                        }
                    }
                }

                // Status Legend
                ui.add_space(14.0);
                section_label(ui, "LEGENDA");
                ui.add_space(4.0);
                legend_row(ui, "Assinado", t.badge_signed_fg, "Assinatura digital válida.");
                legend_row(ui, "Sem assinatura / Órfão", t.badge_unsigned_fg, "Sem assinatura ou registro órfão.");
                legend_row(ui, "Inválido", t.badge_invalid_fg, "Desinstalador ausente ou quebrado.");
                legend_row(ui, "Protegido", t.badge_protected_fg, "Protegido contra desinstalação acidental.");
                ui.add_space(8.0);
            });
    });

    // Draw subtle right border hairline on the sidebar
    let r = resp.response.rect;
    ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, Id::new("d4_sidebar_line")))
        .line_segment(
            [Pos2::new(r.right(), r.top()), Pos2::new(r.right(), r.bottom())],
            Stroke::new(1.0, t.border),
        );

    if !animating {
        let new_w = r.width().clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX);
        if (new_w - *width).abs() > 1.5 {
            *width = new_w;
            out.layout_changed = true;
        }
    }

    let _ = StrokeKind::Inside;
    out
}

fn source_row(ui: &mut Ui, label: &str, count: usize, active: bool) -> (bool, bool) {
    let t = theme::tokens(ui);
    let mut toggled = false;
    let mut only = false;
    ui.horizontal(|ui| {
        let lr = ui
            .add(
                Label::new(
                    RichText::new(label)
                        .size(12.0)
                        .color(if active { t.accent_text } else { t.text }),
                )
                .sense(Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if lr.clicked() {
            toggled = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ghost_button(ui, "Só")
                .on_hover_text(format!("Mostrar apenas {}", label))
                .clicked()
            {
                only = true;
            }
            ui.label(
                RichText::new(count.to_string())
                    .size(11.0)
                    .monospace()
                    .color(t.text_muted),
            );
        });
    });
    (toggled, only)
}

fn legend_row(ui: &mut Ui, label: &str, swatch: egui::Color32, tip: &str) {
    let t = theme::tokens(ui);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 3.2, swatch);
        ui.label(RichText::new(label).size(11.0).color(t.text_muted))
            .on_hover_text(tip);
    });
}
