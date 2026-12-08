use crate::{icons, theme, BgResult, D4leteApp, Section};
use egui::{vec2, Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Label, Layout, Margin, RichText, ScrollArea, Stroke, StrokeKind};
use serde_json::json;
use std::sync::Arc;

impl D4leteApp {
    pub(crate) fn trigger_program_files_orphan_scan(&mut self) {
        self.open_junk_only_modal("Pastas Órfãs (Arquivos de Programas)");
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call("scan_program_files_junk", json!({}))
                .and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string()));
            let _ = tx.send(BgResult::JunkScanned(res));
        });
    }

    pub(crate) fn trigger_folder_junk_scan(&mut self, folder_path: String) {
        let trimmed = folder_path.trim().trim_matches('"').trim().to_string();
        if trimmed.is_empty() {
            self.show_toast("Informe ou selecione uma pasta válida.", true);
            return;
        }
        let label = std::path::Path::new(&trimmed)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| trimmed.clone());
        self.open_junk_only_modal(&format!("Limpeza: {}", label));

        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call("scan_folder_junk", json!({ "folderPath": trimmed }))
                .and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string()));
            let _ = tx.send(BgResult::JunkScanned(res));
        });
    }

    fn export_programs_via_dialog(&mut self, format: &str) {
        let fmt = format.to_string();
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let filter = if fmt == "csv" {
                "Planilha CSV (*.csv)|*.csv|Todos os arquivos (*.*)|*.*"
            } else {
                "Arquivo de Texto (*.txt)|*.txt|Todos os arquivos (*.*)|*.*"
            };
            let def_name = if fmt == "csv" {
                "D4LETE_Programas.csv"
            } else {
                "D4LETE_Programas.txt"
            };
            let picked = bridge.call(
                "pick_save_file",
                json!({ "title": "Exportar Lista de Programas", "filter": filter, "defaultName": def_name }),
            );
            match picked {
                Ok(val) => {
                    if let Some(path) = val.get("path").and_then(|p| p.as_str()) {
                        if !path.is_empty() {
                            match bridge.call("export_apps", json!({ "path": path, "format": fmt })) {
                                Ok(res) => {
                                    let cnt = res.get("exported").and_then(|v| v.as_i64()).unwrap_or(0);
                                    let _ = tx.send(BgResult::Toast(
                                        format!("{} programas exportados para {}.", cnt, path),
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

    fn tool_card(
        ui: &mut egui::Ui,
        width: f32,
        height: f32,
        tag: &str,
        title: &str,
        desc: &str,
        draw_icon: impl FnOnce(&egui::Painter, egui::Rect, Color32),
        body: impl FnOnce(&mut egui::Ui),
    ) {
        Frame::NONE
            .fill(theme::BG_PANEL)
            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_width((width - 32.0).max(160.0));
                ui.set_min_height((height - 32.0).max(130.0));
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let (icon_box, _) = ui.allocate_exact_size(vec2(34.0, 34.0), egui::Sense::hover());
                        ui.painter().rect(
                            icon_box,
                            CornerRadius::same(9),
                            theme::BG_CARD,
                            Stroke::new(1.0_f32, theme::BORDER_STRONG),
                            StrokeKind::Inside,
                        );
                        draw_icon(ui.painter(), icon_box.shrink(8.0), Color32::WHITE);

                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new(tag)
                                    .font(FontId::monospace(9.5))
                                    .color(theme::TEXT_MUTED),
                            );
                            ui.add(
                                Label::new(
                                    RichText::new(title)
                                        .size(14.5)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .wrap(),
                            );
                        });
                    });

                    ui.add_space(10.0);
                    ui.add(
                        Label::new(
                            RichText::new(desc)
                                .size(12.0)
                                .color(theme::TEXT_SILVER),
                        )
                        .wrap(),
                    );

                    ui.add_space(12.0);
                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            body(ui);
                        });
                    });
                });
            });
    }

    pub(crate) fn render_tools(&mut self, ui: &mut egui::Ui) {
        let orphan_count = self
            .apps
            .iter()
            .filter(|a| a.is_orphaned || !a.is_valid)
            .count();
        let total_size: i64 = self.apps.iter().map(|a| a.estimated_size_bytes.max(0)).sum();

        ScrollArea::vertical()
            .id_salt("tools_scroll_v2")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Ferramentas").size(20.0).strong().color(Color32::WHITE));
                    ui.label(
                        RichText::new("Limpeza profunda, remoção forçada por pasta e diagnósticos do sistema")
                            .size(12.0)
                            .color(theme::TEXT_MUTED),
                    );
                    ui.add_space(12.0);

                    let avail_w = ui.available_width();
                    let gap = 12.0_f32;
                    let card_w = ((avail_w - gap) / 2.0).max(240.0);
                    let card_h = 196.0_f32;

                    let mut trigger_pf_scan = false;
                    let mut trigger_pick_folder_clean = false;
                    let mut trigger_manual_folder_clean = false;
                    let mut trigger_open_orphans = false;
                    let mut trigger_export_fmt: Option<&'static str> = None;

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        Self::tool_card(
                            ui,
                            card_w,
                            card_h,
                            "VARREDURA DE ÓRFÃOS",
                            "Pastas Órfãs em Arquivos de Programas",
                            "Procura pastas deixadas para trás por desinstaladores antigos em Program Files e permite apagar arquivos e registros em 2 etapas.",
                            |p, r, c| icons::draw_spark(p, r, c),
                            |ui| {
                                if theme::primary_button(ui, "Escanear Pastas Órfãs").clicked() {
                                    trigger_pf_scan = true;
                                }
                            },
                        );

                        Self::tool_card(
                            ui,
                            card_w,
                            card_h,
                            "REMOÇÃO FORÇADA",
                            "Desinstalar a partir de Pasta",
                            "Aponte para a pasta de um aplicativo portátil ou quebrado. O D4LETE analisa resíduos no disco e no Registro antes de remover.",
                            |p, r, c| icons::draw_folder(p, r, c),
                            |ui| {
                                let inner_w = (card_w - 36.0).max(180.0);
                                ui.vertical(|ui| {
                                    Self::search_box(
                                        ui,
                                        "tools_folder_input",
                                        &mut self.tools_folder_input,
                                        inner_w,
                                        r"C:\Pasta\Do\Programa",
                                    );
                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        if theme::primary_button(ui, "Analisar Pasta").clicked() {
                                            trigger_manual_folder_clean = true;
                                        }
                                        if theme::secondary_button(ui, "Procurar...").clicked() {
                                            trigger_pick_folder_clean = true;
                                        }
                                    });
                                });
                            },
                        );
                    });

                    ui.add_space(12.0);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        Self::tool_card(
                            ui,
                            card_w,
                            card_h,
                            "INTEGRIDADE DO REGISTRO",
                            "Entradas Inválidas ou Órfãs",
                            &format!(
                                "{} entrada(s) detectada(s) cujo desinstalador não existe mais ou a pasta foi apagada manualmente.",
                                orphan_count
                            ),
                            |p, r, c| icons::draw_registry(p, r, c),
                            |ui| {
                                if theme::primary_button(ui, &format!("Ver Órfãos ({})", orphan_count))
                                    .clicked()
                                {
                                    trigger_open_orphans = true;
                                }
                                if theme::secondary_button(ui, "Atualizar Lista").clicked()
                                    && !self.apps_loading
                                {
                                    self.refresh_apps();
                                }
                            },
                        );

                        Self::tool_card(
                            ui,
                            card_w,
                            card_h,
                            "RELATÓRIO & INVENTÁRIO",
                            "Exportar Lista de Programas",
                            &format!(
                                "Gere um inventário completo dos {} programas ({}) com fabricante, versão, pasta de instalação e chave no Registro.",
                                self.apps.len(),
                                theme::format_bytes(total_size)
                            ),
                            |p, r, c| icons::draw_download(p, r, c),
                            |ui| {
                                if theme::primary_button(ui, "Exportar .CSV (Excel)").clicked() {
                                    trigger_export_fmt = Some("csv");
                                }
                                if theme::secondary_button(ui, "Exportar .TXT").clicked() {
                                    trigger_export_fmt = Some("txt");
                                }
                            },
                        );
                    });

                    ui.add_space(14.0);

                    // Quick Diagnostics Strip
                    Frame::NONE
                        .fill(theme::BG_PANEL)
                        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let text_max = (ui.available_width() - 310.0).max(180.0);
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width(text_max);
                                    ui.label(
                                        RichText::new("PONTO DE RESTAURAÇÃO E SEGURANÇA")
                                            .font(FontId::monospace(9.5))
                                            .color(theme::TEXT_MUTED),
                                    );
                                    ui.add(
                                        Label::new(
                                            RichText::new(
                                                "Antes de grandes remoções, crie um ponto de restauração manual ou ajuste backups do Registro em Configurações.",
                                            )
                                            .size(12.0)
                                            .color(theme::TEXT_SILVER),
                                        )
                                        .wrap(),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if theme::secondary_button(ui, "Abrir Configurações").clicked() {
                                        self.section = Section::Settings;
                                    }
                                    if self.creating_restore_point {
                                        ui.spinner();
                                    } else if theme::secondary_button(ui, "Criar Ponto Agora")
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        self.create_manual_restore_point();
                                    }
                                });
                            });
                        });

                    if trigger_pf_scan {
                        self.trigger_program_files_orphan_scan();
                    }
                    if trigger_pick_folder_clean {
                        let bridge = Arc::clone(&self.bridge);
                        let tx = self.bg_tx.clone();
                        std::thread::spawn(move || {
                            match bridge.call(
                                "pick_folder",
                                json!({ "title": "Selecionar pasta do programa para limpeza profunda" }),
                            ) {
                                Ok(v) => {
                                    if let Some(p) = v.get("path").and_then(|s| s.as_str()) {
                                        if !p.is_empty() {
                                            let _ = tx.send(BgResult::ToolsFolderPicked(p.to_string()));
                                        }
                                    }
                                }
                                Err(e) => {
                                    let _ = tx.send(BgResult::Toast(e, true));
                                }
                            }
                        });
                    }
                    if trigger_manual_folder_clean {
                        let p = self.tools_folder_input.clone();
                        self.trigger_folder_junk_scan(p);
                    }
                    if trigger_open_orphans {
                        self.app_filter = crate::AppFilter::Orphans;
                        self.section = Section::Programs;
                    }
                    if let Some(fmt) = trigger_export_fmt {
                        self.export_programs_via_dialog(fmt);
                    }
                });
            });
    }
}
