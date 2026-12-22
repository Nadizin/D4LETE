use crate::state::RbulPreset;
use crate::{icons, theme, BgResult, D4leteApp, Section};
use egui::{
    vec2, Align, CornerRadius, CursorIcon, FontId, Frame, Label, Layout, Margin, RichText,
    ScrollArea, Stroke, StrokeKind,
};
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
        if crate::state::is_system_or_drive_root(&trimmed) {
            self.show_toast("Pasta protegida ou raiz do sistema bloqueada por segurança.", true);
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
        if fmt == "json" {
            let apps_snapshot = self.apps.clone();
            let bridge = Arc::clone(&self.bridge);
            let tx = self.bg_tx.clone();
            std::thread::spawn(move || {
                let picked = bridge.call(
                    "pick_save_file",
                    json!({
                        "title": "Exportar Inventário JSON",
                        "filter": "JSON (*.json)|*.json|Todos (*.*)|*.*",
                        "defaultName": "D4LETE_Programas.json"
                    }),
                );
                if let Ok(val) = picked {
                    if let Some(path) = val.get("path").and_then(|p| p.as_str()) {
                        if !path.is_empty() {
                            match serde_json::to_string_pretty(&apps_snapshot)
                                .map_err(|e| e.to_string())
                                .and_then(|s| std::fs::write(path, s).map_err(|e| e.to_string()))
                            {
                                Ok(()) => {
                                    let _ = tx.send(BgResult::Toast(
                                        format!("{} programas exportados para {}.", apps_snapshot.len(), path),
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
            });
            return;
        }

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

    fn save_preset_dialog(&mut self) {
        if self.selected_apps.is_empty() {
            self.show_toast("Selecione ao menos um programa na aba Programas antes de salvar um preset.", true);
            return;
        }
        let preset = RbulPreset::from_selection("Preset D4LETE", &self.apps, &self.selected_apps);
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let picked = bridge.call(
                "pick_save_file",
                json!({
                    "title": "Salvar Preset (.rbul)",
                    "filter": "Preset RBU/D4LETE (*.rbul)|*.rbul|JSON (*.json)|*.json",
                    "defaultName": "limpeza.rbul"
                }),
            );
            if let Ok(val) = picked {
                if let Some(path) = val.get("path").and_then(|p| p.as_str()) {
                    if !path.is_empty() {
                        match preset.save_to(std::path::Path::new(path)) {
                            Ok(()) => {
                                let _ = tx.send(BgResult::Toast(
                                    format!("Preset salvo com {} app(s) em {}.", preset.apps.len(), path),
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
        });
    }

    fn load_preset_dialog(&mut self) {
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            match bridge.call(
                "pick_file",
                json!({
                    "title": "Carregar Preset (.rbul / .json)",
                    "filter": "Preset RBU/D4LETE (*.rbul;*.json)|*.rbul;*.json|Todos (*.*)|*.*"
                }),
            ) {
                Ok(v) => {
                    if let Some(p) = v.get("path").and_then(|s| s.as_str()) {
                        if !p.is_empty() {
                            let res = RbulPreset::load_from(std::path::Path::new(p));
                            let _ = tx.send(BgResult::PresetLoaded(res));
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
        draw_icon: impl FnOnce(&egui::Painter, egui::Rect, egui::Color32),
        body: impl FnOnce(&mut egui::Ui),
    ) {
        let t = theme::tokens(ui);
        Frame::NONE
            .fill(t.surface)
            .stroke(Stroke::new(1.0_f32, t.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_width((width - 32.0).max(160.0));
                ui.set_min_height((height - 32.0).max(126.0));
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let (icon_box, _) = ui.allocate_exact_size(vec2(32.0, 32.0), egui::Sense::hover());
                        ui.painter().rect(
                            icon_box,
                            CornerRadius::same(7),
                            t.accent_soft,
                            Stroke::new(1.0_f32, t.accent_border),
                            StrokeKind::Inside,
                        );
                        draw_icon(ui.painter(), icon_box.shrink(7.0), t.accent_text);

                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new(tag)
                                    .font(FontId::new(9.5, theme::semibold_family()))
                                    .color(t.text_faint),
                            );
                            ui.add(
                                Label::new(
                                    RichText::new(title)
                                        .font(FontId::new(13.5, theme::semibold_family()))
                                        .color(t.text),
                                )
                                .wrap(),
                            );
                        });
                    });

                    ui.add_space(8.0);
                    ui.add(
                        Label::new(RichText::new(desc).size(12.0).color(t.text_muted)).wrap(),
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
        let t = theme::tokens(ui);
        let orphan_count = self.apps.iter().filter(|a| a.is_orphaned || !a.is_valid).count();
        let total_size: i64 = self
            .apps
            .iter()
            .map(|a| crate::state::effective_size(a, &self.extra_sizes).max(0))
            .sum();
        let sel_count = self.selected_apps.len();
        let hist_count = self.history.entries.len();
        let hist_reclaimed = self.history.total_reclaimed_bytes();

        ScrollArea::vertical()
            .id_salt("tools_scroll_v3")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Ferramentas")
                            .font(FontId::new(18.0, theme::semibold_family()))
                            .color(t.text),
                    );
                    ui.label(
                        RichText::new("Limpeza profunda, remoção forçada por pasta, presets .rbul, inventário e histórico")
                            .size(12.0)
                            .color(t.text_muted),
                    );
                    ui.add_space(12.0);

                    let avail_w = ui.available_width();
                    let gap = 12.0_f32;
                    let card_w = ((avail_w - gap) / 2.0).max(240.0);
                    let card_h = 186.0_f32;

                    let mut trigger_pf_scan = false;
                    let mut trigger_pick_folder_clean = false;
                    let mut trigger_manual_folder_clean = false;
                    let mut trigger_open_orphans = false;
                    let mut trigger_export_fmt: Option<&'static str> = None;
                    let mut trigger_save_preset = false;
                    let mut trigger_load_preset = false;
                    let mut trigger_open_history = false;
                    let mut trigger_pick_target = false;

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        Self::tool_card(
                            ui, card_w, card_h,
                            "VARREDURA DE ÓRFÃOS",
                            "Pastas Órfãs em Arquivos de Programas",
                            "Procura pastas deixadas por desinstaladores antigos em Program Files e permite remover arquivos e chaves do Registro em 2 etapas.",
                            |p, r, c| icons::draw_spark(p, r, c),
                            |ui| {
                                if theme::primary_button(ui, "Escanear Pastas Órfãs").clicked() {
                                    trigger_pf_scan = true;
                                }
                            },
                        );

                        Self::tool_card(
                            ui, card_w, card_h,
                            "REMOÇÃO FORÇADA",
                            "Desinstalar a partir de Pasta",
                            "Aponte para a pasta de um app portátil ou quebrado. O D4LETE analisa resíduos no disco e no Registro antes de remover.",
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
                            ui, card_w, card_h,
                            "LISTAS REUTILIZÁVEIS",
                            "Presets de Limpeza (.rbul)",
                            &format!(
                                "Salve a seleção atual ({} app(s)) em um arquivo .rbul compatível com o RBU para repetir a mesma limpeza em outro PC ou formatação.",
                                sel_count
                            ),
                            |p, r, c| icons::draw_file(p, r, c),
                            |ui| {
                                if theme::primary_button(ui, "Carregar Preset (.rbul)").clicked() {
                                    trigger_load_preset = true;
                                }
                                if theme::secondary_button(ui, &format!("Salvar Seleção ({})", sel_count)).clicked() {
                                    trigger_save_preset = true;
                                }
                            },
                        );

                        Self::tool_card(
                            ui, card_w, card_h,
                            "RELATÓRIO & INVENTÁRIO",
                            "Exportar Lista de Programas",
                            &format!(
                                "Gere um inventário completo dos {} programas ({}) em CSV, JSON ou TXT com fabricante, versão, caminho e chave do Registro.",
                                self.apps.len(),
                                theme::format_bytes(total_size)
                            ),
                            |p, r, c| icons::draw_download(p, r, c),
                            |ui| {
                                if theme::primary_button(ui, ".CSV").clicked() {
                                    trigger_export_fmt = Some("csv");
                                }
                                if theme::secondary_button(ui, ".JSON").clicked() {
                                    trigger_export_fmt = Some("json");
                                }
                                if theme::secondary_button(ui, ".TXT").clicked() {
                                    trigger_export_fmt = Some("txt");
                                }
                            },
                        );
                    });

                    ui.add_space(12.0);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        Self::tool_card(
                            ui, card_w, card_h,
                            "INTEGRIDADE & HISTÓRICO",
                            "Órfãos & Histórico de Remoções",
                            &format!(
                                "{} entrada(s) órfã(s)/inválida(s) detectada(s). Histórico: {} remoção(ões) ({} recuperados).",
                                orphan_count,
                                hist_count,
                                theme::format_bytes(hist_reclaimed)
                            ),
                            |p, r, c| icons::draw_registry(p, r, c),
                            |ui| {
                                if theme::primary_button(ui, &format!("Ver Órfãos ({})", orphan_count)).clicked() {
                                    trigger_open_orphans = true;
                                }
                                if theme::secondary_button(ui, &format!("Histórico ({})", hist_count)).clicked() {
                                    trigger_open_history = true;
                                }
                            },
                        );

                        Self::tool_card(
                            ui, card_w, card_h,
                            "IDENTIFICAÇÃO RÁPIDA",
                            "Localizar por Atalho / Executável",
                            "Use a Mirinha compacta (estilo Revo) ou arraste qualquer .lnk, .exe ou pasta direto para a janela principal para identificar o programa.",
                            |p, r, c| icons::draw_crosshair(p, r, c),
                            |ui| {
                                if theme::primary_button(ui, "Ativar Mirinha").clicked() {
                                    self.enter_hunter_mode(ui.ctx());
                                }
                                if theme::secondary_button(ui, "Escolher Arquivo...").clicked() {
                                    trigger_pick_target = true;
                                }
                            },
                        );
                    });

                    ui.add_space(12.0);

                    // Restore point quick strip
                    Frame::NONE
                        .fill(t.surface)
                        .stroke(Stroke::new(1.0_f32, t.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width((ui.available_width() - 280.0).max(160.0));
                                    ui.label(
                                        RichText::new("PONTO DE RESTAURAÇÃO E SEGURANÇA")
                                            .font(FontId::new(9.5, theme::semibold_family()))
                                            .color(t.text_faint),
                                    );
                                    ui.add(
                                        Label::new(
                                            RichText::new("Antes de grandes remoções, crie um ponto de restauração manual ou ajuste backups do Registro em Configurações.")
                                                .size(12.0)
                                                .color(t.text_muted),
                                        )
                                        .wrap(),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if theme::secondary_button(ui, "Configurações").clicked() {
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
                            if let Ok(v) = bridge.call(
                                "pick_folder",
                                json!({ "title": "Selecionar pasta do programa para limpeza profunda" }),
                            ) {
                                if let Some(p) = v.get("path").and_then(|s| s.as_str()) {
                                    if !p.is_empty() {
                                        let _ = tx.send(BgResult::ToolsFolderPicked(p.to_string()));
                                    }
                                }
                            }
                        });
                    }
                    if trigger_pick_target {
                        let bridge = Arc::clone(&self.bridge);
                        let tx = self.bg_tx.clone();
                        std::thread::spawn(move || {
                            if let Ok(v) = bridge.call("pick_file", json!({})) {
                                if let Some(p) = v.get("path").and_then(|s| s.as_str()) {
                                    if !p.is_empty() {
                                        let _ = tx.send(BgResult::HunterFilePicked(p.to_string()));
                                    }
                                }
                            }
                        });
                    }
                    if trigger_manual_folder_clean {
                        let p = self.tools_folder_input.clone();
                        self.trigger_folder_junk_scan(p);
                    }
                    if trigger_open_orphans {
                        self.filters.reset_narrowing();
                        self.filters.show_orphaned = true;
                        self.filters.only_invalid = true;
                        self.section = Section::Programs;
                    }
                    if trigger_save_preset {
                        self.save_preset_dialog();
                    }
                    if trigger_load_preset {
                        self.load_preset_dialog();
                    }
                    if trigger_open_history {
                        self.history_modal_open = true;
                    }
                    if let Some(fmt) = trigger_export_fmt {
                        self.export_programs_via_dialog(fmt);
                    }
                });
            });
    }
}
