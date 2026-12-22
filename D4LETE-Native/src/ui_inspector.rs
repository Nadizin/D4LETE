use crate::bridge::AppEntry;
use crate::state::{
    effective_size, force_uninstall_eligible, AppMetaStore, AppSourceKind, AppTag, CertStatus,
};
use crate::ui_widgets::{badge, chip_toned, icon_action_button, section_label, status_dot_label, Tone};
use crate::{icons, theme};
use egui::{
    pos2, vec2, Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Label, Layout, Margin,
    RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2,
};
use std::collections::HashMap;

pub const INSPECTOR_WIDTH: f32 = 314.0;
const CTA_HEIGHT: f32 = 32.0;

#[derive(Debug, Clone)]
pub enum InspectorAction {
    Close,
    Uninstall(String),
    UninstallQuietly(String),
    ForceUninstall(String),
    ScanJunk(String),
    Modify(String),
    OpenFolder(String),
    OpenRegedit(String),
    DeleteRegEntry(String),
    VerifySignature(String),
    SearchWeb(String),
    Copy(String),
    ToggleProtect(String),
    ToggleHide(String),
    ToggleTag(String, AppTag),
    SaveNote(String, String),
    SaveQuietOverride(String, String),
}

#[derive(Default)]
pub struct InspectorDraft {
    pub app_id: String,
    pub note: String,
    pub quiet: String,
    pub note_open: bool,
}

impl InspectorDraft {
    pub fn sync(&mut self, app_id: &str, meta: &AppMetaStore) {
        if self.app_id != app_id {
            self.app_id = app_id.to_owned();
            if let Some(m) = meta.get(app_id) {
                self.note = m.note.clone();
                self.quiet = m.quiet_override.clone();
            } else {
                self.note.clear();
                self.quiet.clear();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_inspector(
    ctx: &egui::Context,
    app: Option<&AppEntry>,
    sources: &HashMap<String, AppSourceKind>,
    certs: &HashMap<String, CertStatus>,
    sizes: &HashMap<String, i64>,
    meta: &AppMetaStore,
    draft: &mut InspectorDraft,
    icon_tex: Option<&egui::TextureHandle>,
    confirm_delete_reg_id: Option<&str>,
) -> Vec<InspectorAction> {
    let mut actions = Vec::new();
    let is_open = app.is_some();
    let target_w = if is_open { INSPECTOR_WIDTH } else { 0.0 };
    let anim_w = ctx.animate_value_with_time(Id::new("d4.inspector.width"), target_w, 0.16);
    if anim_w <= 1.0 || app.is_none() {
        return actions;
    }
    let app = app.unwrap();
    draft.sync(&app.id, meta);

    let t = theme::tokens_ctx(ctx);
    let protected = meta.is_protected(&app.id);
    let hidden = meta.is_hidden(&app.id);
    let source = sources.get(&app.id).copied().unwrap_or(AppSourceKind::Registry);
    let cert = certs.get(&app.id).unwrap_or(&CertStatus::Unchecked);
    let eff_size = effective_size(app, sizes);

    egui::SidePanel::right("d4_app_inspector")
        .resizable(false)
        .show_separator_line(false)
        .exact_width(anim_w)
        .frame(
            Frame::NONE
                .fill(t.bg_panel)
                .stroke(Stroke::NONE)
                .inner_margin(Margin { left: 0, right: 10, top: 8, bottom: 8 }),
        )
        .show(ctx, |ui| {
            // Left hairline divider
            let pr = ui.max_rect();
            ui.painter().line_segment(
                [pos2(pr.left(), pr.top() - 8.0), pos2(pr.left(), pr.bottom() + 8.0)],
                Stroke::new(1.0, t.border),
            );

            ui.add_space(2.0);
            Frame::NONE
                .fill(t.surface)
                .stroke(Stroke::new(1.0, t.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    let content_w = ui.available_width();
                    let scroll_h = (ui.available_height() - (CTA_HEIGHT + 22.0)).max(120.0);

                    ScrollArea::vertical()
                        .id_salt("d4_inspector_scroll")
                        .auto_shrink([false, false])
                        .max_height(scroll_h)
                        .show(ui, |ui| {
                            ui.set_min_width(content_w);
                            ui.set_max_width(content_w);

                            // Header: icon + title + close
                            ui.horizontal(|ui| {
                                if let Some(tex) = icon_tex {
                                    ui.image((tex.id(), Vec2::splat(34.0)));
                                } else {
                                    crate::ui_widgets::monogram_tile(ui, &app.display_name, 34.0, false);
                                }
                                ui.vertical(|ui| {
                                    ui.set_max_width((content_w - 72.0).max(80.0));
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.add(
                                        Label::new(
                                            RichText::new(&app.display_name)
                                                .font(FontId::new(14.0, theme::semibold_family()))
                                                .color(t.text),
                                        )
                                        .wrap(),
                                    );
                                    if !app.publisher.trim().is_empty() {
                                        ui.add(
                                            Label::new(
                                                RichText::new(&app.publisher)
                                                    .size(11.5)
                                                    .color(t.text_muted),
                                            )
                                            .truncate(),
                                        );
                                    }
                                });
                                ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                                    if theme::icon_button(ui, vec2(22.0, 22.0), false, |p, r, c| {
                                        icons::draw_close_x(p, r, c);
                                    })
                                    .on_hover_text("Fechar Inspector (Esc)")
                                    .clicked()
                                    {
                                        actions.push(InspectorAction::Close);
                                    }
                                });
                            });

                            ui.add_space(8.0);
                            // Status badges row
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                badge(ui, source.label(), Tone::Accent, "Fonte de descoberta");
                                badge(
                                    ui,
                                    if app.is64_bit { "64-bit" } else { "32-bit" },
                                    Tone::Neutral,
                                    "",
                                );
                                if app.is_orphaned || !app.is_valid {
                                    badge(ui, "Órfão", Tone::Warning, "Entrada inválida ou desinstalador ausente.");
                                }
                                if protected {
                                    badge(ui, "Protegido", Tone::Accent, "Bloqueado contra desinstalação em massa.");
                                }
                                if hidden {
                                    badge(ui, "Oculto", Tone::Neutral, "Movido para a aba Ocultos.");
                                }
                            });

                            ui.add_space(10.0);
                            // Pinned quick icon actions bar (matching RBU)
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                let has_folder = !app.install_location.trim().is_empty();
                                if icon_action_button(
                                    ui, 28.0, has_folder, false, "Abrir pasta de instalação",
                                    |p, r, c| icons::draw_folder(p, r, c),
                                ).clicked() {
                                    actions.push(InspectorAction::OpenFolder(app.install_location.clone()));
                                }
                                let has_reg = !app.registry_path.trim().is_empty();
                                if icon_action_button(
                                    ui, 28.0, has_reg, false, "Abrir chave no Regedit",
                                    |p, r, c| icons::draw_registry(p, r, c),
                                ).clicked() {
                                    actions.push(InspectorAction::OpenRegedit(app.registry_path.clone()));
                                }
                                if icon_action_button(
                                    ui, 28.0, true, matches!(cert, CertStatus::Signed(_)), "Verificar assinatura digital",
                                    |p, r, c| icons::draw_spark(p, r, c),
                                ).clicked() {
                                    actions.push(InspectorAction::VerifySignature(app.id.clone()));
                                }
                                if icon_action_button(
                                    ui, 28.0, true, false, "Pesquisar na Web",
                                    |p, r, c| icons::draw_globe(p, r, c),
                                ).clicked() {
                                    actions.push(InspectorAction::SearchWeb(format!("{} {}", app.display_name, app.publisher)));
                                }
                                if icon_action_button(
                                    ui, 28.0, true, protected,
                                    if protected { "Remover proteção" } else { "Proteger contra remoção" },
                                    |p, r, c| icons::draw_bolt(p, r, c),
                                ).clicked() {
                                    actions.push(InspectorAction::ToggleProtect(app.id.clone()));
                                }
                                if icon_action_button(
                                    ui, 28.0, true, hidden,
                                    if hidden { "Reexibir na lista principal" } else { "Ocultar da lista principal" },
                                    |p, r, c| icons::draw_sliders(p, r, c),
                                ).clicked() {
                                    actions.push(InspectorAction::ToggleHide(app.id.clone()));
                                }
                            });

                            ui.add_space(10.0);
                            divider(ui, t.divider);
                            ui.add_space(8.0);

                            // Tags + collapsible note
                            section_label(ui, "TAGS LOCAIS");
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                for tag in AppTag::ALL {
                                    let active = meta.has_tag(&app.id, tag);
                                    let tone = match tag {
                                        AppTag::Safe => Tone::Success,
                                        AppTag::Bloatware => Tone::Danger,
                                        AppTag::Caution => Tone::Warning,
                                    };
                                    if chip_toned(ui, tag.label(), active, tone, "Marcar este programa").clicked() {
                                        actions.push(InspectorAction::ToggleTag(app.id.clone(), tag));
                                    }
                                }
                            });

                            ui.add_space(6.0);
                            let note_expanded = draft.note_open || !draft.note.is_empty();
                            let note_txt = if note_expanded { "Nota" } else { "Adicionar nota" };
                            let note_row = ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let (cr, _) = ui.allocate_exact_size(vec2(12.0, 14.0), Sense::hover());
                                crate::ui_widgets::chevron(ui, cr, draft.note_open, t.text_muted);
                                ui.add(
                                    Label::new(RichText::new(note_txt).size(11.5).color(t.text_muted))
                                        .sense(Sense::click()),
                                )
                            }).inner;
                            if note_row.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                draft.note_open = !draft.note_open;
                            }
                            if draft.note_open {
                                let te = ui.add(
                                    TextEdit::multiline(&mut draft.note)
                                        .desired_rows(2)
                                        .desired_width(content_w)
                                        .hint_text("Escreva uma anotação pessoal..."),
                                );
                                if te.lost_focus() {
                                    actions.push(InspectorAction::SaveNote(app.id.clone(), draft.note.clone()));
                                }
                            }

                            ui.add_space(10.0);
                            divider(ui, t.divider);
                            ui.add_space(8.0);

                            // Metadata grid
                            section_label(ui, "DETALHES");
                            ui.add_space(5.0);
                            kv_row(ui, "Tamanho", &theme::format_bytes(eff_size));
                            kv_row(ui, "Instalador", if app.uninstaller_kind.is_empty() { "—" } else { &app.uninstaller_kind });
                            kv_row(ui, "Versão", if app.version.is_empty() { "—" } else { &app.version });
                            kv_row(
                                ui,
                                "Instalado em",
                                app.install_date.as_deref().filter(|s| !s.is_empty()).unwrap_or("—"),
                            );
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Certificado").size(11.5).color(t.text_muted));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    match cert {
                                        CertStatus::Signed(_) => {
                                            status_dot_label(ui, t.badge_signed_fg, "Assinado", "Assinatura digital Authenticode válida.");
                                        }
                                        CertStatus::Unsigned => {
                                            badge(ui, "Sem assinatura", Tone::Warning, "Nenhuma assinatura digital válida encontrada.");
                                        }
                                        CertStatus::Unchecked => {
                                            ui.label(RichText::new("Não verificado").size(11.5).color(t.text_faint));
                                        }
                                    }
                                });
                            });
                            kv_row(
                                ui,
                                "Silencioso",
                                if app.quiet_possible { "Suportado" } else { "Interativo / Desconhecido" },
                            );
                            kv_row(
                                ui,
                                "Inicialização",
                                if app.startup_count > 0 {
                                    "Presente no Boot"
                                } else {
                                    "Não"
                                },
                            );

                            // Copyable paths
                            if !app.install_location.trim().is_empty() {
                                ui.add_space(10.0);
                                copy_block(ui, "LOCAL DE INSTALAÇÃO", &app.install_location, &mut actions);
                            }
                            if !app.uninstall_string.trim().is_empty() {
                                ui.add_space(8.0);
                                copy_block(ui, "COMANDO DE DESINSTALAÇÃO", &app.uninstall_string, &mut actions);
                            }
                            if !app.registry_path.trim().is_empty() {
                                ui.add_space(8.0);
                                copy_block(ui, "CHAVE DO REGISTRO", &app.registry_path, &mut actions);
                            }

                            // Custom Quiet Flags override
                            ui.add_space(10.0);
                            divider(ui, t.divider);
                            ui.add_space(8.0);
                            section_label(ui, "FLAGS SILENCIOSAS PERSONALIZADAS");
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                let w = (content_w - 64.0).max(80.0);
                                ui.add(
                                    TextEdit::singleline(&mut draft.quiet)
                                        .desired_width(w)
                                        .hint_text("Ex: /S /quiet /norestart"),
                                );
                                if theme::secondary_button(ui, "Salvar").clicked() {
                                    actions.push(InspectorAction::SaveQuietOverride(
                                        app.id.clone(),
                                        draft.quiet.clone(),
                                    ));
                                }
                            });

                            // Secondary actions
                            ui.add_space(10.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                if theme::secondary_button(ui, "Varrer Sobras").clicked() {
                                    actions.push(InspectorAction::ScanJunk(app.id.clone()));
                                }
                                if app.modify_possible && theme::secondary_button(ui, "Modificar").clicked() {
                                    actions.push(InspectorAction::Modify(app.id.clone()));
                                }
                            });

                            if (app.is_orphaned || !app.is_valid) && !app.registry_path.trim().is_empty() {
                                ui.add_space(6.0);
                                let confirming = confirm_delete_reg_id == Some(app.id.as_str());
                                let lbl = if confirming {
                                    "Confirmar Remoção da Chave"
                                } else {
                                    "Remover Entrada Órfã do Registro"
                                };
                                if theme::danger_button(ui, lbl).clicked() {
                                    actions.push(InspectorAction::DeleteRegEntry(app.id.clone()));
                                }
                            }
                        });

                    // Pinned Split Primary CTA Footer (RBU style)
                    ui.add_space(8.0);
                    divider(ui, t.divider);
                    ui.add_space(8.0);

                    let enabled = !hidden && !protected;
                    let tip = if hidden {
                        "Reexiba o app para desinstalar."
                    } else if protected {
                        "Remova a proteção para desinstalar."
                    } else {
                        "Abrir assistente de desinstalação"
                    };

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let cta_w = (content_w - 30.0).max(80.0);
                        let (cta_rect, cta_resp) =
                            ui.allocate_exact_size(vec2(cta_w, CTA_HEIGHT), if enabled { Sense::click() } else { Sense::hover() });
                        let (bg, fg) = if !enabled {
                            (t.sunken, t.text_faint)
                        } else if cta_resp.is_pointer_button_down_on() {
                            (t.accent_pressed, t.accent_fg)
                        } else if cta_resp.hovered() {
                            (t.accent_hover, t.accent_fg)
                        } else {
                            (t.accent, t.accent_fg)
                        };
                        ui.painter().rect_filled(cta_rect, CornerRadius { nw: 6, sw: 6, ne: 2, se: 2 }, bg);
                        ui.painter().text(
                            cta_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "Desinstalar",
                            FontId::new(12.5, theme::semibold_family()),
                            fg,
                        );
                        crate::ui_widgets::focus_ring(ui, &cta_resp, 6);
                        cta_resp.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, "Desinstalar")
                        });
                        if enabled {
                            if cta_resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                                actions.push(InspectorAction::Uninstall(app.id.clone()));
                            }
                        } else {
                            cta_resp.on_hover_text(tip);
                        }

                        // Split dropdown arrow
                        let (arr_rect, arr_resp) =
                            ui.allocate_exact_size(vec2(28.0, CTA_HEIGHT), if enabled { Sense::click() } else { Sense::hover() });
                        let (abg, afg) = if !enabled {
                            (t.sunken, t.text_faint)
                        } else if arr_resp.is_pointer_button_down_on() {
                            (t.accent_pressed, t.accent_fg)
                        } else if arr_resp.hovered() {
                            (t.accent_hover, t.accent_fg)
                        } else {
                            (t.accent, t.accent_fg)
                        };
                        ui.painter().rect_filled(arr_rect, CornerRadius { nw: 2, sw: 2, ne: 6, se: 6 }, abg);
                        let c = arr_rect.center();
                        ui.painter().line_segment([pos2(c.x - 4.0, c.y - 2.0), pos2(c.x, c.y + 2.0)], Stroke::new(1.5, afg));
                        ui.painter().line_segment([pos2(c.x, c.y + 2.0), pos2(c.x + 4.0, c.y - 2.0)], Stroke::new(1.5, afg));
                        crate::ui_widgets::focus_ring(ui, &arr_resp, 6);
                        arr_resp.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, "Mais opções de desinstalação")
                        });

                        if enabled {
                            let arr_resp = arr_resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Mais opções de desinstalação");
                            let popup_id = Id::new("d4_inspector_split_menu");
                            if arr_resp.clicked() {
                                ui.memory_mut(|m| m.toggle_popup(popup_id));
                            }
                            egui::popup::popup_above_or_below_widget(
                                ui,
                                popup_id,
                                &arr_resp,
                                egui::AboveOrBelow::Above,
                                egui::popup::PopupCloseBehavior::CloseOnClick,
                                |ui| {
                                    ui.set_min_width(190.0);
                                    if ui.button("Desinstalar Silenciosamente").clicked() {
                                        actions.push(InspectorAction::UninstallQuietly(app.id.clone()));
                                    }
                                    let force_res = force_uninstall_eligible(app, protected);
                                    let fbtn = ui.add_enabled(
                                        force_res.is_ok(),
                                        egui::Button::new(RichText::new("Forçar Remoção").color(if force_res.is_ok() { t.danger } else { t.text_faint })),
                                    );
                                    let fbtn = if let Err(reason) = force_res {
                                        fbtn.on_disabled_hover_text(reason)
                                    } else {
                                        fbtn.on_hover_text("Ignora o desinstalador oficial e varre arquivos + registro com backup .reg obrigatório.")
                                    };
                                    if fbtn.clicked() {
                                        actions.push(InspectorAction::ForceUninstall(app.id.clone()));
                                    }
                                    ui.separator();
                                    if ui.button("Apenas Varrer Sobras").clicked() {
                                        actions.push(InspectorAction::ScanJunk(app.id.clone()));
                                    }
                                },
                            );
                        }
                    });
                });
        });

    actions
}

fn divider(ui: &mut Ui, color: Color32) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::ZERO, color);
}

fn kv_row(ui: &mut Ui, key: &str, val: &str) {
    let t = theme::tokens(ui);
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).size(11.5).color(t.text_muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(
                Label::new(RichText::new(val).size(11.5).color(t.text))
                    .truncate(),
            )
            .on_hover_text(val);
        });
    });
}

fn copy_block(ui: &mut Ui, title: &str, value: &str, actions: &mut Vec<InspectorAction>) {
    let t = theme::tokens(ui);
    ui.horizontal(|ui| {
        section_label(ui, title);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::icon_button(ui, vec2(20.0, 20.0), false, |p, r, c| icons::draw_copy(p, r, c))
                .on_hover_text("Copiar")
                .clicked()
            {
                actions.push(InspectorAction::Copy(value.to_string()));
            }
        });
    });
    Frame::NONE
        .fill(t.sunken)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                Label::new(
                    RichText::new(value)
                        .font(FontId::new(10.5, egui::FontFamily::Monospace))
                        .color(t.text_muted),
                )
                .wrap(),
            );
        });
}
