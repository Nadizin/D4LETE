use crate::bridge::AppEntry;
use crate::state::{
    effective_size, force_uninstall_eligible, AppMetaStore, AppSourceKind, AppTag, CertStatus,
    ColumnVisibility, FlatRow, GroupBy, HoverSync, SortKey,
};
use crate::ui_widgets::{
    badge, ghost_button, monogram_tile, painted_pill, sort_chevron, status_dot_label, Tone,
};
use crate::{icons, theme};
use egui::{
    pos2, vec2, Align, Color32, CornerRadius, CursorIcon, FontId, Id, Label, Layout, Rect,
    RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use egui_extras::{Column, TableBuilder};
use std::collections::{BTreeSet, HashMap, HashSet};

const ROW_HEIGHT: f32 = 34.0;
const GROUP_HEIGHT: f32 = 30.0;

#[derive(Debug, Clone)]
pub enum TableAction {
    ToggleSidebar,
    ToggleSelectedPopover,
    ClearFilters,
    Rescan,
    UninstallSelected,
    UninstallSelectedQuietly,
    ForceUninstallSelected,
    ToggleSelection { id: String, extend: bool },
    SelectAllFiltered,
    DeselectVisible,
    Focus(String),
    ToggleGroup(String),
    Sort(SortKey),
    SetColumns(ColumnVisibility),
    UninstallOne(String),
    UninstallOneQuietly(String),
    ForceUninstallOne(String),
    ScanJunk(String),
    OpenFolder(String),
    OpenRegedit(String),
    VerifySignature(String),
    SearchWeb(String),
    ToggleProtect(String),
    ToggleHide(String),
    Copy(String),
}

#[allow(clippy::too_many_arguments)]
pub fn show_toolbar(
    ui: &mut Ui,
    sidebar_collapsed: bool,
    selected_count: usize,
    selected_bytes: i64,
    selected_popover_open: bool,
    has_active_filters: bool,
    scanning: bool,
    force_eligible_any: bool,
    is_hidden_tab: bool,
    shown_count: usize,
    shown_bytes: i64,
    store_count: usize,
    game_count: usize,
    actions: &mut Vec<TableAction>,
) -> Option<Rect> {
    let t = theme::tokens(ui);
    let _ = (shown_count, shown_bytes, store_count, game_count);
    let mut popover_rect = None;

    egui::Frame::NONE
        .fill(t.bg_panel)
        .stroke(Stroke::NONE)
        .inner_margin(egui::Margin::symmetric(12, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                // Sidebar toggle button
                let sb_tip = if sidebar_collapsed {
                    "Mostrar barra lateral de filtros"
                } else {
                    "Recolher barra lateral de filtros"
                };
                if crate::ui_widgets::icon_action_button(
                    ui, 28.0, true, !sidebar_collapsed, sb_tip,
                    |p, r, c| {
                        let st = Stroke::new(1.3, c);
                        p.rect_stroke(r, CornerRadius::same(2), st, StrokeKind::Inside);
                        let lx = r.left() + r.width() * 0.36;
                        p.line_segment([pos2(lx, r.top()), pos2(lx, r.bottom())], st);
                    },
                )
                .clicked()
                {
                    actions.push(TableAction::ToggleSidebar);
                }

                // Persistent Selected Apps popover pill (vector chevron — no tofu glyph!)
                if !is_hidden_tab && selected_count > 0 {
                    let pill_txt = format!(
                        "{} selecionado{} ({})",
                        selected_count,
                        if selected_count == 1 { "" } else { "s" },
                        theme::format_bytes(selected_bytes),
                    );
                    let g = ui.painter().layout_no_wrap(
                        pill_txt.clone(),
                        FontId::new(11.5, theme::semibold_family()),
                        t.accent_text,
                    );
                    let pw = (g.size().x + 30.0).ceil();
                    let (rect, pr) = ui.allocate_exact_size(vec2(pw, 26.0), Sense::click());
                    let pr = pr.on_hover_cursor(CursorIcon::PointingHand);
                    let fill = if pr.hovered() {
                        t.accent_soft.lerp_to_gamma(if t.is_dark { Color32::WHITE } else { Color32::BLACK }, 0.08)
                    } else {
                        t.accent_soft
                    };
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(13),
                        fill,
                        Stroke::new(1.0, t.accent_border),
                        StrokeKind::Inside,
                    );
                    ui.painter().galley(
                        pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0),
                        g,
                        t.accent_text,
                    );
                    let cr = Rect::from_center_size(pos2(rect.right() - 12.0, rect.center().y), vec2(10.0, 10.0));
                    crate::ui_widgets::chevron(ui, cr, selected_popover_open, t.accent_text);
                    crate::ui_widgets::focus_ring(ui, &pr, 13);
                    pr.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &pill_txt));
                    popover_rect = Some(rect);
                    if pr.clicked() {
                        actions.push(TableAction::ToggleSelectedPopover);
                    }
                }

                if has_active_filters {
                    if ghost_button(ui, "Limpar filtros").clicked() {
                        actions.push(TableAction::ClearFilters);
                    }
                }

                // Right action cluster (duplicate metric pills removed — totals live in status bar)
                if !is_hidden_tab {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        let has_sel = selected_count > 0;
                        if ui
                            .add_enabled_ui(has_sel, |ui| theme::primary_button(ui, "Desinstalar"))
                            .inner
                            .on_disabled_hover_text("Selecione um ou mais programas.")
                            .clicked()
                        {
                            actions.push(TableAction::UninstallSelected);
                        }

                        if ui
                            .add_enabled_ui(has_sel && force_eligible_any, |ui| {
                                theme::secondary_button(ui, "Forçar")
                            })
                            .inner
                            .on_disabled_hover_text("Selecione um programa elegível para remoção forçada.")
                            .clicked()
                        {
                            actions.push(TableAction::ForceUninstallSelected);
                        }

                        if ui
                            .add_enabled_ui(has_sel, |ui| {
                                theme::secondary_button(ui, "Silencioso")
                            })
                            .inner
                            .on_disabled_hover_text("Selecione um ou mais programas.")
                            .clicked()
                        {
                            actions.push(TableAction::UninstallSelectedQuietly);
                        }

                        // Rescan button
                        let rbtn = egui::Button::new(
                            RichText::new(if scanning { "Atualizando..." } else { "Atualizar" })
                                .size(12.0)
                                .color(if scanning { t.text_faint } else { t.text }),
                        )
                        .fill(t.surface)
                        .stroke(Stroke::new(1.0, t.border_strong))
                        .min_size(vec2(0.0, 28.0))
                        .corner_radius(CornerRadius::same(6));
                        if ui
                            .add_enabled(!scanning, rbtn)
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Reescanear programas instalados (F5)")
                            .clicked()
                        {
                            actions.push(TableAction::Rescan);
                        }
                    });
                }
            });
        });

    // Bottom border below toolbar
    let w = ui.available_width();
    let (lr, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
    ui.painter().rect_filled(lr, CornerRadius::ZERO, t.border);

    popover_rect
}

#[allow(clippy::too_many_arguments)]
pub fn show_table(
    ui: &mut Ui,
    apps: &[AppEntry],
    flat_rows: &[FlatRow],
    filtered_indices: &[usize],
    sources: &HashMap<String, AppSourceKind>,
    certs: &HashMap<String, CertStatus>,
    sizes: &HashMap<String, i64>,
    meta: &AppMetaStore,
    selected_apps: &HashSet<String>,
    focused_app_id: Option<&str>,
    sort_key: SortKey,
    sort_asc: bool,
    cols: ColumnVisibility,
    classic_row_tint: bool,
    hover_sync: &mut HoverSync,
    scroll_to_app_id: Option<&str>,
    startup_names: &HashSet<String>,
    group_by: GroupBy,
    collapsed_groups: &BTreeSet<String>,
    is_hidden_tab: bool,
    icon_textures: &HashMap<String, egui::TextureHandle>,
    request_icon_ids: &mut Vec<String>,
    actions: &mut Vec<TableAction>,
) {
    let t = theme::tokens(ui);
    let _ = (group_by, collapsed_groups);

    // Header tri-state selection
    let selectable_visible = filtered_indices
        .iter()
        .filter(|&&i| !meta.is_protected(&apps[i].id))
        .count();
    let selected_visible = filtered_indices
        .iter()
        .filter(|&&i| selected_apps.contains(&apps[i].id))
        .count();
    let check_state = if selectable_visible > 0 && selected_visible == selectable_visible {
        theme::CheckState::Checked
    } else if selected_visible > 0 {
        theme::CheckState::Indeterminate
    } else {
        theme::CheckState::Unchecked
    };

    if flat_rows.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(if is_hidden_tab {
                    "Nenhum aplicativo oculto no momento."
                } else {
                    "Nenhum programa corresponde aos filtros atuais."
                })
                .size(13.0)
                .color(t.text_muted),
            );
        });
        return;
    }

    let scroll_row_idx = scroll_to_app_id.and_then(|target| {
        flat_rows.iter().position(|r| match r {
            FlatRow::App(idx) => apps[*idx].id == target,
            _ => false,
        })
    });

    let mut table_hovered_id: Option<String> = None;
    let available_h = ui.available_height().max(120.0);

    let mut builder = TableBuilder::new(ui)
        .id_salt(if is_hidden_tab { "d4_hidden_table" } else { "d4_apps_table" })
        .striped(false)
        .resizable(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .min_scrolled_height(0.0)
        .max_scroll_height(available_h)
        .column(Column::exact(48.0).resizable(false)) // Status dot + checkbox
        .column(Column::remainder().at_least(210.0).clip(true)); // Name

    if cols.publisher {
        builder = builder.column(Column::initial(160.0).at_least(90.0).clip(true));
    }
    if cols.version {
        builder = builder.column(Column::initial(92.0).at_least(60.0).clip(true));
    }
    if cols.size {
        builder = builder.column(Column::initial(88.0).at_least(64.0));
    }
    if cols.install_date {
        builder = builder.column(Column::initial(92.0).at_least(72.0));
    }
    if cols.source {
        builder = builder.column(Column::initial(78.0).at_least(60.0));
    }
    if cols.certificate {
        builder = builder.column(Column::initial(114.0).at_least(84.0));
    }
    if cols.quiet {
        builder = builder.column(Column::initial(74.0).at_least(54.0));
    }
    if cols.boot {
        builder = builder.column(Column::exact(46.0).resizable(false));
    }

    if let Some(ri) = scroll_row_idx {
        builder = builder.scroll_to_row(ri, Some(Align::Center));
    }

    let mut updated_cols = cols;
    let mut cols_changed = false;

    builder
        .header(30.0, |mut header| {
            header.col(|ui| {
                ui.add_space(9.0);
                if theme::tri_checkbox(ui, check_state).clicked() {
                    if check_state == theme::CheckState::Checked {
                        actions.push(TableAction::DeselectVisible);
                    } else {
                        actions.push(TableAction::SelectAllFiltered);
                    }
                }
            });
            header.col(|ui| {
                header_cell(ui, "Nome", SortKey::Name, sort_key, sort_asc, false, &mut updated_cols, &mut cols_changed, actions);
            });
            if cols.publisher {
                header.col(|ui| {
                    header_cell(ui, "Fabricante", SortKey::Publisher, sort_key, sort_asc, false, &mut updated_cols, &mut cols_changed, actions);
                });
            }
            if cols.version {
                header.col(|ui| {
                    header_cell(ui, "Versão", SortKey::Version, sort_key, sort_asc, false, &mut updated_cols, &mut cols_changed, actions);
                });
            }
            if cols.size {
                header.col(|ui| {
                    header_cell(ui, "Tamanho", SortKey::Size, sort_key, sort_asc, true, &mut updated_cols, &mut cols_changed, actions);
                });
            }
            if cols.install_date {
                header.col(|ui| {
                    header_cell(ui, "Instalado", SortKey::InstallDate, sort_key, sort_asc, false, &mut updated_cols, &mut cols_changed, actions);
                });
            }
            if cols.source {
                header.col(|ui| {
                    header_cell(ui, "Fonte", SortKey::Source, sort_key, sort_asc, false, &mut updated_cols, &mut cols_changed, actions);
                });
            }
            if cols.certificate {
                header.col(|ui| {
                    header_cell(ui, "Certificado", SortKey::Certificate, sort_key, sort_asc, false, &mut updated_cols, &mut cols_changed, actions);
                });
            }
            if cols.quiet {
                header.col(|ui| {
                    header_cell(ui, "Silencioso", SortKey::Quiet, sort_key, sort_asc, false, &mut updated_cols, &mut cols_changed, actions);
                });
            }
            if cols.boot {
                header.col(|ui| {
                    header_cell(ui, "Boot", SortKey::Boot, sort_key, sort_asc, false, &mut updated_cols, &mut cols_changed, actions);
                });
            }
        })
        .body(|body| {
            body.rows(ROW_HEIGHT, flat_rows.len(), |mut row| {
                let row_idx = row.index();
                match &flat_rows[row_idx] {
                    FlatRow::GroupHeader { key, label, count, total_bytes, collapsed } => {
                        let key_clone = key.clone();
                        let label_txt = format!(
                            "{}  ({}{})",
                            label,
                            count,
                            if *total_bytes > 0 {
                                format!(" · {}", theme::format_bytes(*total_bytes))
                            } else {
                                String::new()
                            }
                        );
                        row.col(|ui| {
                            let r = ui.max_rect();
                            ui.painter().rect_filled(r, CornerRadius::ZERO, t.surface_subtle);
                            let _ = GROUP_HEIGHT;
                        });
                        row.col(|ui| {
                            let r = ui.max_rect();
                            ui.painter().rect_filled(r, CornerRadius::ZERO, t.surface_subtle);
                            ui.spacing_mut().item_spacing.x = 5.0;
                            let (cr, _) = ui.allocate_exact_size(vec2(12.0, 14.0), Sense::hover());
                            crate::ui_widgets::chevron(ui, cr, !*collapsed, t.text_muted);
                            let resp = ui
                                .add(
                                    Label::new(
                                        RichText::new(&label_txt)
                                            .font(FontId::new(11.5, theme::semibold_family()))
                                            .color(t.text),
                                    )
                                    .sense(Sense::click()),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand);
                            if resp.clicked() {
                                actions.push(TableAction::ToggleGroup(key_clone.clone()));
                            }
                        });
                        let extra_cols = [
                            cols.publisher,
                            cols.version,
                            cols.size,
                            cols.install_date,
                            cols.source,
                            cols.certificate,
                            cols.quiet,
                            cols.boot,
                        ]
                        .into_iter()
                        .filter(|&b| b)
                        .count();
                        for _ in 0..extra_cols {
                            row.col(|ui| {
                                ui.painter().rect_filled(ui.max_rect(), CornerRadius::ZERO, t.surface_subtle);
                            });
                        }
                    }
                    FlatRow::App(app_idx) => {
                        let app = &apps[*app_idx];
                        let is_selected = selected_apps.contains(&app.id);
                        let is_focused = focused_app_id == Some(app.id.as_str());
                        let is_protected = meta.is_protected(&app.id);
                        let is_orphan = app.is_orphaned || !app.is_valid;
                        let source = sources.get(&app.id).copied().unwrap_or(AppSourceKind::Registry);
                        let cert = certs.get(&app.id).unwrap_or(&CertStatus::Unchecked);
                        let eff_size = effective_size(app, sizes);
                        let is_treemap_hovered = hover_sync.hovered_app_id.as_deref() == Some(app.id.as_str());
                        let has_boot = app.startup_count > 0
                            || startup_names.contains(&app.display_name.to_lowercase());

                        let base_bg = if is_focused || is_selected {
                            t.selection
                        } else if is_treemap_hovered {
                            t.hover
                        } else if classic_row_tint {
                            if is_protected {
                                t.badge_protected_bg.gamma_multiply(0.45)
                            } else if !app.is_valid {
                                t.badge_invalid_bg.gamma_multiply(0.45)
                            } else if is_orphan || matches!(cert, CertStatus::Unsigned) {
                                t.badge_unsigned_bg.gamma_multiply(0.35)
                            } else if matches!(cert, CertStatus::Signed(_)) {
                                t.badge_signed_bg.gamma_multiply(0.28)
                            } else if row_idx % 2 == 1 {
                                t.stripe
                            } else {
                                t.canvas
                            }
                        } else if row_idx % 2 == 1 {
                            t.stripe.gamma_multiply(0.55)
                        } else {
                            Color32::TRANSPARENT
                        };

                        row.set_selected(is_focused);

                        let rail_info: Option<(Color32, &'static str)> = if is_protected {
                            Some((t.badge_protected_fg, "Protegido contra remoção"))
                        } else if !app.is_valid {
                            Some((t.badge_invalid_fg, "Desinstalador inválido ou ausente"))
                        } else if is_orphan {
                            Some((t.badge_unsigned_fg, "Entrada órfã"))
                        } else if matches!(cert, CertStatus::Unsigned) {
                            Some((t.badge_unsigned_fg, "Sem assinatura digital"))
                        } else if matches!(cert, CertStatus::Signed(_)) {
                            Some((t.badge_signed_fg, "Assinado digitalmente"))
                        } else {
                            None
                        };
                        let paint_cell_bg = |ui: &mut Ui, is_first: bool| {
                            let r = ui.max_rect();
                            if base_bg != Color32::TRANSPARENT {
                                ui.painter().rect_filled(r, CornerRadius::ZERO, base_bg);
                            }
                            ui.painter().line_segment(
                                [pos2(r.left(), r.bottom() - 0.5), pos2(r.right(), r.bottom() - 0.5)],
                                Stroke::new(1.0, t.divider),
                            );
                            if is_first {
                                if let Some((dot_col, dot_tip)) = rail_info {
                                    let dot_rect = Rect::from_center_size(pos2(r.left() + 9.0, r.center().y), vec2(12.0, 12.0));
                                    ui.painter().circle_filled(dot_rect.center(), 3.0, dot_col);
                                    let _ = ui.interact(dot_rect, Id::new(("d4_dot", &app.id)), Sense::hover()).on_hover_text(dot_tip);
                                }
                            }
                        };

                        // Col 0: Status dot + Checkbox
                        row.col(|ui| {
                            paint_cell_bg(ui, true);
                            ui.add_space(18.0);
                            let state = if is_selected {
                                theme::CheckState::Checked
                            } else {
                                theme::CheckState::Unchecked
                            };
                            let cb = ui.add_enabled_ui(!is_protected || is_selected, |ui| {
                                theme::tri_checkbox(ui, state)
                            }).inner;
                            if cb.clicked() {
                                let shift = ui.input(|i| i.modifiers.shift);
                                actions.push(TableAction::ToggleSelection {
                                    id: app.id.clone(),
                                    extend: shift,
                                });
                            }
                            if cb.hovered() {
                                table_hovered_id = Some(app.id.clone());
                            }
                        });

                        // Col 1: Icon + Name + inline pills
                        row.col(|ui| {
                            paint_cell_bg(ui, false);
                            let resp = ui.interact(ui.max_rect(), Id::new(("d4_row_name", &app.id)), Sense::click());
                            ui.spacing_mut().item_spacing.x = 7.0;
                            if let Some(tex) = icon_textures.get(&app.id) {
                                ui.image((tex.id(), Vec2::splat(20.0)));
                            } else {
                                monogram_tile(ui, &app.display_name, 20.0, is_hidden_tab);
                                if app.icon_base64.is_some() {
                                    request_icon_ids.push(app.id.clone());
                                }
                            }
                            ui.add(
                                Label::new(
                                    RichText::new(&app.display_name)
                                        .font(FontId::new(12.0, theme::semibold_family()))
                                        .color(if is_hidden_tab { t.text_muted } else { t.text }),
                                )
                                .truncate(),
                            )
                            .on_hover_text(&app.display_name);
                            if is_orphan {
                                painted_pill(
                                    ui, "Órfão",
                                    t.badge_orphan_bg, t.badge_orphan_border, t.badge_orphan_fg,
                                    "Entrada órfã ou desinstalador ausente.",
                                );
                            } else if is_protected {
                                painted_pill(
                                    ui, "Protegido",
                                    t.badge_protected_bg, t.badge_protected_border, t.badge_protected_fg,
                                    "Protegido contra desinstalação em massa.",
                                );
                            }
                            if let Some(m) = meta.get(&app.id) {
                                if m.tags.contains(&AppTag::Bloatware) {
                                    badge(ui, "Bloatware", Tone::Danger, "");
                                }
                            }
                            attach_row_interactions(&resp, app, is_hidden_tab, is_protected, &mut table_hovered_id, actions);
                        });

                        if cols.publisher {
                            row.col(|ui| {
                                paint_cell_bg(ui, false);
                                let resp = ui.interact(ui.max_rect(), Id::new(("d4_row_pub", &app.id)), Sense::click());
                                let pub_txt = if app.publisher.trim().is_empty() { "—" } else { app.publisher.trim() };
                                ui.add(Label::new(RichText::new(pub_txt).size(11.5).color(t.text_muted)).truncate())
                                    .on_hover_text(pub_txt);
                                attach_row_interactions(&resp, app, is_hidden_tab, is_protected, &mut table_hovered_id, actions);
                            });
                        }
                        if cols.version {
                            row.col(|ui| {
                                paint_cell_bg(ui, false);
                                let resp = ui.interact(ui.max_rect(), Id::new(("d4_row_ver", &app.id)), Sense::click());
                                let ver_txt = if app.version.trim().is_empty() { "—" } else { app.version.trim() };
                                ui.add(Label::new(RichText::new(ver_txt).size(11.5).color(t.text_muted)).truncate())
                                    .on_hover_text(ver_txt);
                                attach_row_interactions(&resp, app, is_hidden_tab, is_protected, &mut table_hovered_id, actions);
                            });
                        }
                        if cols.size {
                            row.col(|ui| {
                                paint_cell_bg(ui, false);
                                let resp = ui.interact(ui.max_rect(), Id::new(("d4_row_sz", &app.id)), Sense::click());
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(theme::format_bytes(eff_size))
                                            .font(FontId::new(11.5, if eff_size > 0 { theme::semibold_family() } else { egui::FontFamily::Proportional }))
                                            .color(if eff_size > 0 { t.text } else { t.text_faint }),
                                    );
                                });
                                attach_row_interactions(&resp, app, is_hidden_tab, is_protected, &mut table_hovered_id, actions);
                            });
                        }
                        if cols.install_date {
                            row.col(|ui| {
                                paint_cell_bg(ui, false);
                                let resp = ui.interact(ui.max_rect(), Id::new(("d4_row_dt", &app.id)), Sense::click());
                                let dt = app.install_date.as_deref().filter(|s| !s.is_empty()).unwrap_or("—");
                                ui.label(RichText::new(dt).size(11.0).monospace().color(t.text_muted));
                                attach_row_interactions(&resp, app, is_hidden_tab, is_protected, &mut table_hovered_id, actions);
                            });
                        }
                        if cols.source {
                            row.col(|ui| {
                                paint_cell_bg(ui, false);
                                let resp = ui.interact(ui.max_rect(), Id::new(("d4_row_src", &app.id)), Sense::click());
                                ui.label(RichText::new(source.label()).size(11.5).color(t.text_muted));
                                attach_row_interactions(&resp, app, is_hidden_tab, is_protected, &mut table_hovered_id, actions);
                            });
                        }
                        if cols.certificate {
                            row.col(|ui| {
                                paint_cell_bg(ui, false);
                                let resp = ui.interact(ui.max_rect(), Id::new(("d4_row_cert", &app.id)), Sense::click());
                                match cert {
                                    CertStatus::Signed(_) => {
                                        status_dot_label(ui, t.badge_signed_fg, "Assinado", "Assinatura digital válida.");
                                    }
                                    CertStatus::Unsigned => {
                                        painted_pill(
                                            ui, "Sem assinatura",
                                            t.badge_unsigned_bg, t.badge_unsigned_border, t.badge_unsigned_fg,
                                            "Executável sem assinatura Authenticode válida.",
                                        );
                                    }
                                    CertStatus::Unchecked => {
                                        ui.label(RichText::new("Não verif.").size(11.0).color(t.text_faint));
                                    }
                                }
                                attach_row_interactions(&resp, app, is_hidden_tab, is_protected, &mut table_hovered_id, actions);
                            });
                        }
                        if cols.quiet {
                            row.col(|ui| {
                                paint_cell_bg(ui, false);
                                let resp = ui.interact(ui.max_rect(), Id::new(("d4_row_qt", &app.id)), Sense::click());
                                let (txt, col) = if app.quiet_possible {
                                    ("Sim", t.text_muted)
                                } else {
                                    ("Manual", t.text_faint)
                                };
                                ui.label(RichText::new(txt).size(11.0).color(col));
                                attach_row_interactions(&resp, app, is_hidden_tab, is_protected, &mut table_hovered_id, actions);
                            });
                        }
                        if cols.boot {
                            row.col(|ui| {
                                paint_cell_bg(ui, false);
                                let resp = ui.interact(ui.max_rect(), Id::new(("d4_row_bt", &app.id)), Sense::click());
                                ui.centered_and_justified(|ui| {
                                    if has_boot {
                                        let (ir, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                                        icons::draw_bolt(ui.painter(), ir, t.success);
                                    } else {
                                        ui.label(RichText::new("—").size(11.0).color(t.text_faint));
                                    }
                                });
                                attach_row_interactions(&resp, app, is_hidden_tab, is_protected, &mut table_hovered_id, actions);
                            });
                        }
                    }
                }
            });
        });

    if cols_changed {
        actions.push(TableAction::SetColumns(updated_cols));
    }

    if let Some(id) = table_hovered_id {
        hover_sync.hovered_app_id = Some(id);
        hover_sync.from_treemap = false;
    } else if !hover_sync.from_treemap {
        hover_sync.hovered_app_id = None;
    }
}

#[allow(clippy::too_many_arguments)]
fn header_cell(
    ui: &mut Ui,
    label: &str,
    key: SortKey,
    current_key: SortKey,
    asc: bool,
    align_right: bool,
    cols: &mut ColumnVisibility,
    cols_changed: &mut bool,
    actions: &mut Vec<TableAction>,
) {
    let t = theme::tokens(ui);
    let active = key == current_key;
    let layout = if align_right {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    };
    let resp = ui
        .with_layout(layout, |ui| {
            if align_right {
                ui.add_space(6.0);
            }
            if active && align_right {
                let (cr, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                sort_chevron(ui, cr, asc, t.text);
            }
            let r = ui
                .add(
                    Label::new(
                        RichText::new(label)
                            .font(FontId::new(11.0, if active { theme::semibold_family() } else { egui::FontFamily::Proportional }))
                            .color(if active { t.text } else { t.text_muted }),
                    )
                    .sense(Sense::click()),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            if active && !align_right {
                let (cr, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                sort_chevron(ui, cr, asc, t.text);
            }
            r
        })
        .inner;

    if resp.clicked() {
        actions.push(TableAction::Sort(key));
    }

    resp.context_menu(|ui| {
        ui.label(RichText::new("Colunas visíveis").size(11.0).strong());
        ui.separator();
        if ui.checkbox(&mut cols.publisher, "Fabricante").changed() { *cols_changed = true; }
        if ui.checkbox(&mut cols.version, "Versão").changed() { *cols_changed = true; }
        if ui.checkbox(&mut cols.size, "Tamanho").changed() { *cols_changed = true; }
        if ui.checkbox(&mut cols.install_date, "Instalado em").changed() { *cols_changed = true; }
        if ui.checkbox(&mut cols.source, "Fonte").changed() { *cols_changed = true; }
        if ui.checkbox(&mut cols.certificate, "Certificado").changed() { *cols_changed = true; }
        if ui.checkbox(&mut cols.quiet, "Silencioso").changed() { *cols_changed = true; }
        if ui.checkbox(&mut cols.boot, "Boot").changed() { *cols_changed = true; }
        ui.separator();
        if ui.button("Restaurar padrão").clicked() {
            *cols = ColumnVisibility::default();
            *cols_changed = true;
            ui.close_menu();
        }
    });
}

fn attach_row_interactions(
    resp: &egui::Response,
    app: &AppEntry,
    is_hidden_tab: bool,
    is_protected: bool,
    table_hovered_id: &mut Option<String>,
    actions: &mut Vec<TableAction>,
) {
    if resp.hovered() {
        *table_hovered_id = Some(app.id.clone());
    }
    if resp.clicked() {
        actions.push(TableAction::Focus(app.id.clone()));
    }
    if resp.double_clicked() && !is_hidden_tab && !is_protected {
        actions.push(TableAction::UninstallOne(app.id.clone()));
    }
    resp.context_menu(|ui| {
        ui.set_min_width(190.0);
        if !is_hidden_tab {
            if ui.add_enabled(!is_protected, egui::Button::new("Desinstalar")).clicked() {
                actions.push(TableAction::UninstallOne(app.id.clone()));
                ui.close_menu();
            }
            if ui.add_enabled(!is_protected, egui::Button::new("Desinstalar Silenciosamente")).clicked() {
                actions.push(TableAction::UninstallOneQuietly(app.id.clone()));
                ui.close_menu();
            }
            let f_ok = force_uninstall_eligible(app, is_protected).is_ok();
            if ui.add_enabled(f_ok, egui::Button::new("Forçar Remoção")).clicked() {
                actions.push(TableAction::ForceUninstallOne(app.id.clone()));
                ui.close_menu();
            }
            if ui.button("Varrer Sobras").clicked() {
                actions.push(TableAction::ScanJunk(app.id.clone()));
                ui.close_menu();
            }
            ui.separator();
        }
        if ui.add_enabled(!app.install_location.trim().is_empty(), egui::Button::new("Abrir Pasta")).clicked() {
            actions.push(TableAction::OpenFolder(app.install_location.clone()));
            ui.close_menu();
        }
        if ui.add_enabled(!app.registry_path.trim().is_empty(), egui::Button::new("Abrir no Regedit")).clicked() {
            actions.push(TableAction::OpenRegedit(app.registry_path.clone()));
            ui.close_menu();
        }
        if ui.button("Verificar Assinatura").clicked() {
            actions.push(TableAction::VerifySignature(app.id.clone()));
            ui.close_menu();
        }
        if ui.button("Pesquisar na Web").clicked() {
            actions.push(TableAction::SearchWeb(format!("{} {}", app.display_name, app.publisher)));
            ui.close_menu();
        }
        if ui.button("Copiar Nome").clicked() {
            actions.push(TableAction::Copy(app.display_name.clone()));
            ui.close_menu();
        }
        ui.separator();
        if ui.button(if is_protected { "Desproteger" } else { "Proteger" }).clicked() {
            actions.push(TableAction::ToggleProtect(app.id.clone()));
            ui.close_menu();
        }
        if ui.button(if is_hidden_tab { "Reexibir" } else { "Ocultar" }).clicked() {
            actions.push(TableAction::ToggleHide(app.id.clone()));
            ui.close_menu();
        }
    });
}
