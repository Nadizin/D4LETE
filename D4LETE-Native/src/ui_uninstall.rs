use crate::bridge::{AppEntry, JunkItem};
use crate::hunter;
use crate::{
    icons, theme, BgResult, D4leteApp, JunkCleanMode, UninstallModalState, UninstallStage,
};
use egui::{
    vec2, Align, Color32, CornerRadius, FontId, Frame, Id, Label, Layout, Margin,
    Order, RichText, ScrollArea, Sense, Stroke, StrokeKind, Vec2,
};
use serde_json::json;
use std::collections::HashSet;
use std::sync::Arc;

impl D4leteApp {
    fn render_clean_mode_radios(
        ui: &mut egui::Ui,
        modal: &mut UninstallModalState,
        apply_to_junk: bool,
    ) {
        let mut chosen: Option<JunkCleanMode> = None;
        Frame::NONE
            .fill(Color32::from_rgb(15, 15, 20))
            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 9.0;
                    ui.label(
                        RichText::new("Nível:")
                            .font(FontId::monospace(9.5))
                            .color(theme::TEXT_MUTED),
                    );
                    if theme::labeled_radio(
                        ui,
                        modal.clean_mode == Some(JunkCleanMode::Leve),
                        theme::ACCENT_EMERALD,
                        "Leve",
                    )
                    .on_hover_text(
                        "Seleciona apenas resíduos seguros (alta confiança, sem risco).",
                    )
                    .clicked()
                    {
                        chosen = Some(JunkCleanMode::Leve);
                    }
                    if theme::labeled_radio(
                        ui,
                        modal.clean_mode == Some(JunkCleanMode::Moderado),
                        theme::ACCENT_AMBER,
                        "Moderado",
                    )
                    .on_hover_text(
                        "Seleciona resíduos seguros e moderados (inclui itens compartilhados para revisar).",
                    )
                    .clicked()
                    {
                        chosen = Some(JunkCleanMode::Moderado);
                    }
                    if theme::labeled_radio(
                        ui,
                        modal.clean_mode == Some(JunkCleanMode::Agressivo),
                        theme::ACCENT_RED,
                        "Agressivo",
                    )
                    .on_hover_text(
                        "Seleciona TUDO encontrado, incluindo itens de baixa confiança (pode apagar dados ou ajustes compartilhados).",
                    )
                    .clicked()
                    {
                        chosen = Some(JunkCleanMode::Agressivo);
                    }
                });
            });

        if let Some(mode) = chosen {
            modal.clean_mode = Some(mode);
            if mode == JunkCleanMode::Agressivo {
                modal.hide_low_confidence = false;
            }
            if apply_to_junk {
                modal.selected_junk = modal
                    .junk
                    .iter()
                    .filter(|j| mode.matches(j))
                    .map(|j| j.id.clone())
                    .collect();
            }
        }
    }

    fn render_junk_stepper(ui: &mut egui::Ui, stage: UninstallStage, is_junk_only: bool) {
        let step = match stage {
            UninstallStage::ReviewJunkFiles | UninstallStage::CleaningJunkFiles => 1,
            UninstallStage::ReviewJunkRegistry | UninstallStage::CleaningJunkRegistry => 2,
            UninstallStage::Done => 3,
            _ => 0,
        };
        if step == 0 {
            return;
        }

        let steps = if is_junk_only {
            vec![
                (1, "1. Arquivos e Pastas"),
                (2, "2. Registro do Windows"),
                (3, "3. Concluído"),
            ]
        } else {
            vec![
                (1, "1. Arquivos Restantes"),
                (2, "2. Registro do Windows"),
                (3, "3. Concluído"),
            ]
        };

        Frame::NONE
            .fill(Color32::from_rgb(13, 13, 18))
            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(12, 7))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    for (idx, (num, title)) in steps.iter().enumerate() {
                        let active = step == *num;
                        let completed = step > *num;
                        let pill_bg = if active {
                            theme::ACCENT_WHITE
                        } else if completed {
                            Color32::from_rgba_unmultiplied(52, 211, 153, 28)
                        } else {
                            theme::BG_CARD
                        };
                        let txt_col = if active {
                            theme::BG_OBSIDIAN
                        } else if completed {
                            theme::ACCENT_EMERALD
                        } else {
                            theme::TEXT_MUTED
                        };

                        Frame::NONE
                            .fill(pill_bg)
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active {
                                    Color32::WHITE
                                } else if completed {
                                    Color32::from_rgba_unmultiplied(52, 211, 153, 85)
                                } else {
                                    theme::BORDER_SUBTLE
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
                                    .color(theme::TEXT_MUTED),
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

    fn render_junk_step_list(
        ui: &mut egui::Ui,
        modal: &mut UninstallModalState,
        is_registry_step: bool,
        bridge: &Arc<crate::bridge::BcuBridge>,
        bg_tx: &std::sync::mpsc::Sender<BgResult>,
        ctx: &egui::Context,
        toast_out: &mut Option<(String, bool)>,
    ) -> Option<Vec<String>> {
        let mut export_ids: Option<Vec<String>> = None;
        let q = modal.junk_search.trim().to_lowercase();

        let step_items: Vec<JunkItem> = modal
            .junk
            .iter()
            .filter(|j| {
                let kind_match = if is_registry_step {
                    j.kind == "registry"
                } else {
                    j.kind != "registry"
                };
                if !kind_match {
                    return false;
                }
                if modal.hide_low_confidence && j.confidence_raw < 0 {
                    return false;
                }
                if !q.is_empty()
                    && !j.name.to_lowercase().contains(&q)
                    && !j.category.to_lowercase().contains(&q)
                    && !j.app_name.to_lowercase().contains(&q)
                {
                    return false;
                }
                true
            })
            .cloned()
            .collect();

        let total_step_count = modal
            .junk
            .iter()
            .filter(|j| {
                if is_registry_step {
                    j.kind == "registry"
                } else {
                    j.kind != "registry"
                }
            })
            .count();

        let step_size_total: i64 = step_items.iter().map(|j| j.size_bytes.max(0)).sum();

        // Top controls bar: summary + search + confidence presets + export
        ui.horizontal(|ui| {
            let title_str = if is_registry_step {
                format!("{} chave(s)/valor(es) de Registro", total_step_count)
            } else {
                format!(
                    "{} arquivo(s)/pasta(s) ({})",
                    total_step_count,
                    if step_size_total > 0 {
                        theme::format_bytes(step_size_total)
                    } else {
                        "tamanho variável".into()
                    }
                )
            };
            ui.label(
                RichText::new(title_str)
                    .size(12.0)
                    .strong()
                    .color(Color32::WHITE),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::secondary_button(ui, "Exportar")
                    .on_hover_text("Salva a lista atual de resíduos em um arquivo .txt para revisão.")
                    .clicked()
                {
                    export_ids = Some(step_items.iter().map(|i| i.id.clone()).collect());
                }
                if theme::secondary_button(ui, "Nenhum")
                    .on_hover_text("Desmarca todos os itens visíveis nesta etapa.")
                    .clicked()
                {
                    for j in &step_items {
                        modal.selected_junk.remove(&j.id);
                    }
                    modal.clean_mode = None;
                }
                Self::render_clean_mode_radios(ui, modal, true);
            });
        });

        ui.add_space(6.0);

        // Search & hide low confidence filter
        ui.horizontal(|ui| {
            let sw = (ui.available_width() - 210.0).max(160.0);
            Self::search_box(
                ui,
                if is_registry_step {
                    "junk_search_reg"
                } else {
                    "junk_search_files"
                },
                &mut modal.junk_search,
                sw,
                if is_registry_step {
                    "Filtrar chaves ou valores do Registro..."
                } else {
                    "Filtrar caminhos, pastas ou arquivos..."
                },
            );
            ui.add_space(8.0);
            theme::labeled_checkbox_tip(
                ui,
                &mut modal.hide_low_confidence,
                "Ocultar baixa confiança",
                "Esconde itens com menor certeza de vínculo ao aplicativo para evitar exclusões acidentais.",
            );
        });

        if modal.clean_mode == Some(JunkCleanMode::Agressivo) {
            ui.add_space(4.0);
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
                            "Modo Agressivo: todos os itens foram selecionados, incluindo baixa confiança. Revise antes de apagar — pode haver risco para outros apps.",
                        )
                        .size(10.5)
                        .color(theme::ACCENT_RED),
                    );
                });
        }

        ui.add_space(6.0);

        let mut scroll_h = if is_registry_step && modal.files_deleted_count > 0 {
            215.0
        } else {
            245.0
        };
        if modal.clean_mode == Some(JunkCleanMode::Agressivo) {
            scroll_h -= 28.0;
        }

        if step_items.is_empty() {
            Frame::NONE
                .fill(theme::BG_CARD)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(scroll_h - 36.0);
                    ui.vertical_centered(|ui| {
                        ui.add_space(45.0);
                        ui.label(
                            RichText::new(if total_step_count == 0 {
                                if is_registry_step {
                                    "Nenhum resíduo de Registro encontrado."
                                } else {
                                    "Nenhum arquivo ou pasta restante encontrado."
                                }
                            } else {
                                "Nenhum item visível para os filtros atuais (desmarque 'Ocultar baixa confiança' ou limpe a busca)."
                            })
                            .size(12.5)
                            .color(theme::TEXT_MUTED),
                        );
                    });
                });
        } else {
            ScrollArea::vertical()
                .id_salt(if is_registry_step {
                    "modal_junk_reg_scroll"
                } else {
                    "modal_junk_files_scroll"
                })
                .max_height(scroll_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        for j in &step_items {
                            let mut chk = modal.selected_junk.contains(&j.id);
                            Frame::NONE
                                .fill(if chk {
                                    Color32::from_rgb(20, 22, 30)
                                } else {
                                    theme::BG_CARD
                                })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if chk {
                                        Color32::from_rgb(66, 70, 88)
                                    } else {
                                        Color32::from_rgb(24, 24, 30)
                                    },
                                ))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(Margin::symmetric(9, 5))
                                .show(ui, |ui| {
                                    let row_w = ui.available_width();
                                    ui.allocate_ui_with_layout(
                                        vec2(row_w, 28.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            if theme::checkbox(ui, &mut chk) {
                                                if chk {
                                                    modal.selected_junk.insert(j.id.clone());
                                                } else {
                                                    modal.selected_junk.remove(&j.id);
                                                }
                                                modal.clean_mode = None;
                                            }

                                            // Type pill
                                            let (type_lbl, type_col) = match j.sub_kind.as_str() {
                                                "folder" => ("PASTA", theme::ACCENT_SKY),
                                                "file" => ("ARQUIVO", theme::TEXT_SILVER),
                                                "reg_key" => ("CHAVE", theme::ACCENT_AMBER),
                                                "reg_value" => ("VALOR", Color32::from_rgb(192, 132, 252)),
                                                "startup" => ("INÍCIO", theme::ACCENT_EMERALD),
                                                "process" => ("CMD", theme::ACCENT_RED),
                                                _ => ("ITEM", theme::TEXT_MUTED),
                                            };
                                            let (tp_rect, _) = ui.allocate_exact_size(
                                                vec2(52.0, 18.0),
                                                Sense::hover(),
                                            );
                                            ui.painter().rect(
                                                tp_rect,
                                                CornerRadius::same(4),
                                                Color32::from_rgb(24, 24, 32),
                                                Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
                                                StrokeKind::Inside,
                                            );
                                            ui.painter().text(
                                                tp_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                type_lbl,
                                                FontId::monospace(8.5),
                                                type_col,
                                            );

                                            // Name + Category subtitle
                                            let right_reserve = if is_registry_step { 142.0 } else { 196.0 };
                                            let mid_w = (ui.available_width() - right_reserve).max(110.0);
                                            let tooltip_text = if j.confidence_reasons.is_empty() {
                                                format!("{}\nOrigem: {}", j.name, j.category)
                                            } else {
                                                format!(
                                                    "{}\nOrigem: {}\nPontuação ({}):\n• {}",
                                                    j.name,
                                                    j.category,
                                                    j.confidence_raw,
                                                    j.confidence_reasons.join("\n• ")
                                                )
                                            };

                                            ui.allocate_ui_with_layout(
                                                vec2(mid_w, 26.0),
                                                Layout::top_down(Align::Min),
                                                |ui| {
                                                    ui.spacing_mut().item_spacing.y = 0.0;
                                                    ui.add(
                                                        Label::new(
                                                            RichText::new(&j.name)
                                                                .font(FontId::monospace(10.5))
                                                                .color(Color32::WHITE),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(&tooltip_text);
                                                    let sub = if j.app_name.is_empty() {
                                                        j.category.clone()
                                                    } else {
                                                        format!("{} • {}", j.app_name, j.category)
                                                    };
                                                    ui.add(
                                                        Label::new(
                                                            RichText::new(sub)
                                                                .size(10.0)
                                                                .color(theme::TEXT_MUTED),
                                                        )
                                                        .truncate(),
                                                    );
                                                },
                                            );

                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    ui.spacing_mut().item_spacing.x = 4.0;

                                                    if theme::icon_button(
                                                        ui,
                                                        vec2(22.0, 22.0),
                                                        false,
                                                        |p, r, c| icons::draw_copy(p, r, c),
                                                    )
                                                    .on_hover_text("Copiar caminho")
                                                    .clicked()
                                                    {
                                                        ctx.copy_text(j.name.clone());
                                                        *toast_out = Some((
                                                            "Caminho copiado para a área de transferência.".into(),
                                                            false,
                                                        ));
                                                    }

                                                    if theme::icon_button(
                                                        ui,
                                                        vec2(22.0, 22.0),
                                                        false,
                                                        |p, r, c| {
                                                            if is_registry_step {
                                                                icons::draw_registry(p, r, c);
                                                            } else {
                                                                icons::draw_folder(p, r, c);
                                                            }
                                                        },
                                                    )
                                                    .on_hover_text(if is_registry_step {
                                                        "Abrir no Editor de Registro"
                                                    } else {
                                                        "Abrir no Explorer"
                                                    })
                                                    .clicked()
                                                    {
                                                        let b = Arc::clone(bridge);
                                                        let tx = bg_tx.clone();
                                                        let jid = j.id.clone();
                                                        std::thread::spawn(move || {
                                                            if let Err(e) = b.call(
                                                                "open_junk_item",
                                                                json!({ "id": jid }),
                                                            ) {
                                                                let _ = tx.send(BgResult::Toast(e, true));
                                                            }
                                                        });
                                                    }

                                                    let (conf_lbl, conf_col) = match j.confidence.as_str() {
                                                        "VeryGood" => ("M. SEGURA", theme::ACCENT_EMERALD),
                                                        "Good" => ("SEGURA", theme::TEXT_SILVER),
                                                        "Questionable" => ("REVISAR", theme::ACCENT_AMBER),
                                                        _ => ("BAIXA", theme::ACCENT_RED),
                                                    };
                                                    ui.allocate_ui_with_layout(
                                                        vec2(62.0, 18.0),
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            ui.label(
                                                                RichText::new(conf_lbl)
                                                                    .font(FontId::monospace(9.0))
                                                                    .strong()
                                                                    .color(conf_col),
                                                            );
                                                        },
                                                    );

                                                    if !is_registry_step {
                                                        ui.allocate_ui_with_layout(
                                                            vec2(52.0, 18.0),
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                ui.label(
                                                                    RichText::new(theme::format_bytes(j.size_bytes))
                                                                        .font(FontId::monospace(9.5))
                                                                        .color(theme::TEXT_MUTED),
                                                                );
                                                            },
                                                        );
                                                    }
                                                },
                                            );
                                        },
                                    );
                                });
                            ui.add_space(2.0);
                        }
                    });
                });
        }

        export_ids
    }

    pub(crate) fn render_uninstall_modal(&mut self, ctx: &egui::Context) {
        let Some(stage) = self.modal.as_ref().map(|m| m.stage) else {
            return;
        };

        let can_close = matches!(
            stage,
            UninstallStage::Confirm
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

        let modal_w = (screen.width() - 32.0).clamp(520.0, 740.0);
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
            (388.0 + preflight_h + apps_extra).min(screen.height() - 32.0)
        } else {
            (screen.height() - 32.0).clamp(440.0, 560.0)
        };

        let mut close_modal = false;
        let mut trigger_start = false;
        let mut trigger_clean_files: Option<Vec<String>> = None;
        let mut skip_files = false;
        let mut back_to_files = false;
        let mut trigger_clean_registry: Option<Vec<String>> = None;
        let mut skip_registry = false;
        let mut finish_and_refresh = false;
        let mut add_related_app: Option<AppEntry> = None;
        let mut kill_preflight_pids: Vec<u32> = Vec::new();
        let mut export_junk_req: Option<Vec<String>> = None;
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
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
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
                        UninstallStage::ScanningJunk => "Analisando Sobras e Resíduos",
                        UninstallStage::ReviewJunkFiles => {
                            if modal.is_junk_only {
                                "Limpeza — Etapa 1: Arquivos e Pastas"
                            } else {
                                "Etapa 1 de 2: Limpar Arquivos Restantes"
                            }
                        }
                        UninstallStage::CleaningJunkFiles => "Removendo Arquivos e Pastas",
                        UninstallStage::ReviewJunkRegistry => {
                            if modal.is_junk_only {
                                "Limpeza — Etapa 2: Chaves de Registro"
                            } else {
                                "Etapa 2 de 2: Limpar Registro do Windows"
                            }
                        }
                        UninstallStage::CleaningJunkRegistry => "Limpando Entradas de Registro",
                        UninstallStage::Done => "Operação Concluída",
                    };
                    ui.label(
                        RichText::new(header_title)
                            .size(15.5)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    if !modal.title_override.is_empty() {
                        ui.label(
                            RichText::new(format!("•  {}", modal.title_override))
                                .size(12.0)
                                .color(theme::TEXT_MUTED),
                        );
                    }

                    if can_close {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::icon_button(ui, vec2(28.0, 28.0), false, |p, r, c| {
                                icons::draw_close_x(p, r, c);
                            })
                            .clicked()
                            {
                                if stage == UninstallStage::Done {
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
                                .color(Color32::WHITE),
                            );
                            if modal.preflight_loading {
                                ui.add_space(8.0);
                                ui.spinner();
                                ui.label(
                                    RichText::new("Verificando processos e relacionados...")
                                        .size(11.0)
                                        .color(theme::TEXT_MUTED),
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
                                            .fill(theme::BG_CARD)
                                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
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
                                                                    .color(Color32::WHITE),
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
                                                                    .color(theme::TEXT_MUTED),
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
                                    .fill(Color32::from_rgb(24, 19, 14))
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
                                                            .color(theme::TEXT_SILVER),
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
                                .color(theme::TEXT_MUTED),
                        );
                        ui.add_space(5.0);

                        Frame::NONE
                            .fill(theme::BG_CARD)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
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

                        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                            ui.horizontal(|ui| {
                                if modal.clean_junk {
                                    Self::render_clean_mode_radios(ui, modal, false);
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
                            ui.label(RichText::new(msg).size(13.5).strong().color(Color32::WHITE));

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
                        export_junk_req = Self::render_junk_step_list(
                            ui,
                            modal,
                            false,
                            &bridge_arc,
                            &bg_tx_clone,
                            ctx,
                            &mut pending_toast,
                        );

                        let sel_files: Vec<String> = modal
                            .junk
                            .iter()
                            .filter(|j| j.kind != "registry" && modal.selected_junk.contains(&j.id))
                            .map(|j| j.id.clone())
                            .collect();

                        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                            ui.horizontal(|ui| {
                                theme::labeled_checkbox_tip(
                                    ui,
                                    &mut modal.send_to_recycle_bin,
                                    "Enviar para a Lixeira (recomendado)",
                                    "Envia os arquivos e pastas removidos para a Lixeira em vez de excluir permanentemente.",
                                );

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if sel_files.is_empty() {
                                        if theme::primary_button(ui, "Avançar para Registro  ->")
                                            .on_hover_text("Avança para a etapa 2 (chaves de Registro) sem remover arquivos.")
                                            .clicked()
                                        {
                                            skip_files = true;
                                        }
                                    } else {
                                        if theme::primary_button(
                                            ui,
                                            &format!(
                                                "Limpar ({}) Arquivos e Avançar  ->",
                                                sel_files.len()
                                            ),
                                        )
                                        .on_hover_text("Remove os arquivos/pastas marcados e avança para a revisão do Registro.")
                                        .clicked()
                                        {
                                            trigger_clean_files = Some(sel_files);
                                        }
                                        if theme::secondary_button(ui, "Pular Arquivos  ->")
                                            .on_hover_text("Ignora a limpeza de arquivos e avança direto para o Registro.")
                                            .clicked()
                                        {
                                            skip_files = true;
                                        }
                                    }
                                });
                            });
                        });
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
                                .inner_margin(Margin::symmetric(10, 5))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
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
                                            .size(11.5)
                                            .strong()
                                            .color(theme::ACCENT_EMERALD),
                                        );
                                    });
                                });
                            ui.add_space(6.0);
                        }

                        export_junk_req = Self::render_junk_step_list(
                            ui,
                            modal,
                            true,
                            &bridge_arc,
                            &bg_tx_clone,
                            ctx,
                            &mut pending_toast,
                        );

                        let sel_reg: Vec<String> = modal
                            .junk
                            .iter()
                            .filter(|j| j.kind == "registry" && modal.selected_junk.contains(&j.id))
                            .map(|j| j.id.clone())
                            .collect();

                        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                            ui.horizontal(|ui| {
                                theme::labeled_checkbox_tip(
                                    ui,
                                    &mut modal.backup_registry,
                                    "Backup (.reg) antes de apagar",
                                    "Salva uma cópia .reg das chaves selecionadas antes de excluí-las.",
                                );

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if sel_reg.is_empty() {
                                        if theme::primary_button(ui, "Concluir")
                                            .on_hover_text("Finaliza o processo sem alterar o Registro.")
                                            .clicked()
                                        {
                                            skip_registry = true;
                                        }
                                    } else {
                                        if theme::primary_button(
                                            ui,
                                            &format!("Limpar ({}) Registro e Concluir", sel_reg.len()),
                                        )
                                        .on_hover_text("Remove as chaves/valores de Registro selecionados e finaliza a limpeza.")
                                        .clicked()
                                        {
                                            trigger_clean_registry = Some(sel_reg);
                                        }
                                        if theme::secondary_button(ui, "Pular Registro")
                                            .on_hover_text("Conclui sem apagar entradas do Registro.")
                                            .clicked()
                                        {
                                            skip_registry = true;
                                        }
                                    }
                                    if theme::secondary_button(ui, "<-  Voltar")
                                        .on_hover_text("Retorna para a etapa 1 (Arquivos e Pastas).")
                                        .clicked()
                                    {
                                        back_to_files = true;
                                    }
                                });
                            });
                        });
                    }
                    UninstallStage::Done => {
                        ui.add_space(8.0);
                        Frame::NONE
                            .fill(theme::BG_CARD)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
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
                                            .color(Color32::WHITE),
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
                                                .color(theme::TEXT_SILVER),
                                        );
                                    }

                                    if let Some(ref bp) = modal.backup_path {
                                        ui.add_space(8.0);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!("Backup .reg salvo em: {}", bp))
                                                    .font(FontId::monospace(10.5))
                                                    .color(theme::TEXT_SILVER),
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
        if let Some(ids) = export_junk_req {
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
        if close_modal {
            self.modal = None;
        }
        if trigger_start {
            self.start_uninstall_job();
        }
        if let Some(ids) = trigger_clean_files {
            let permanent = if let Some(ref mut m) = self.modal {
                m.stage = UninstallStage::CleaningJunkFiles;
                !m.send_to_recycle_bin
            } else {
                false
            };
            self.start_junk_delete(ids, permanent, false);
        }
        if skip_files {
            if let Some(ref mut m) = self.modal {
                m.junk_search.clear();
                let has_reg = m.junk.iter().any(|j| j.kind == "registry");
                if has_reg {
                    m.stage = UninstallStage::ReviewJunkRegistry;
                } else {
                    m.stage = UninstallStage::Done;
                }
            }
        }
        if back_to_files {
            if let Some(ref mut m) = self.modal {
                m.junk_search.clear();
                m.stage = UninstallStage::ReviewJunkFiles;
            }
        }
        if let Some(ids) = trigger_clean_registry {
            let backup = if let Some(ref mut m) = self.modal {
                m.stage = UninstallStage::CleaningJunkRegistry;
                m.backup_registry
            } else {
                true
            };
            self.start_junk_delete(ids, true, backup);
        }
        if skip_registry {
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
