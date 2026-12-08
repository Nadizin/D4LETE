use crate::bridge::{AppEntry, HunterResolvedTarget};
use crate::hunter::{self, HunterRawKind, HunterTargetInfo};
use crate::{icons, theme, BgResult, D4leteApp, HunterViewMode, Section};
use egui::{
    pos2, vec2, Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Label, Layout, Margin,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, Vec2, ViewportCommand,
};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};

enum HunterUiAction {
    UninstallApp(AppEntry, bool),
    ScanAppJunk(AppEntry),
    CleanFolder(String),
    KillProcess(u32, String),
    DeleteStartup(String),
    DeleteShortcut(String),
    OpenExplorer(String),
    CopyText(String),
}

impl D4leteApp {
    pub(crate) fn resolve_hunter_manual_path(&mut self, path: &str) {
        let trimmed = path.trim().trim_matches('"').trim().to_string();
        if trimmed.is_empty() {
            self.show_toast("Informe o caminho de um arquivo, atalho ou pasta.", true);
            return;
        }
        self.hunter_manual_path = trimmed.clone();
        self.hunter_target = None;
        self.hunter_resolving = true;
        let query_key = format!("manual:{}", trimmed);
        self.hunter_last_query_key = query_key.clone();

        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call("resolve_target", json!({ "filePath": trimmed }))
                .and_then(|v| {
                    serde_json::from_value::<HunterResolvedTarget>(v).map_err(|e| e.to_string())
                });
            let _ = tx.send(BgResult::HunterResolved(query_key, res));
        });
    }

    pub(crate) fn resolve_hunter_raw_target(&mut self, target: &HunterTargetInfo) {
        let key = match target.kind {
            HunterRawKind::DesktopIcon => format!(
                "icon:{}",
                target.desktop_icon_name.as_deref().unwrap_or("")
            ),
            HunterRawKind::Window => format!("win:{}:{}", target.pid, target.exe_path),
        };
        if self.hunter_last_query_key == key && (self.hunter_resolving || self.hunter_resolved.is_some()) {
            return;
        }
        self.hunter_last_query_key = key.clone();
        self.hunter_resolving = true;

        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        let desktop_icon_name = target.desktop_icon_name.clone().unwrap_or_default();
        let exe_path = target.exe_path.clone();
        let process_name = target.process_name.clone();
        let window_title = target.window_title.clone();
        let pid = target.pid;

        std::thread::spawn(move || {
            let res = bridge
                .call(
                    "resolve_target",
                    json!({
                        "desktopIconName": desktop_icon_name,
                        "exePath": exe_path,
                        "processName": process_name,
                        "windowTitle": window_title,
                        "pid": pid
                    }),
                )
                .and_then(|v| {
                    serde_json::from_value::<HunterResolvedTarget>(v).map_err(|e| e.to_string())
                });
            let _ = tx.send(BgResult::HunterResolved(key, res));
        });
    }

    fn apply_hunter_action(&mut self, ctx: &egui::Context, action: HunterUiAction) {
        match action {
            HunterUiAction::UninstallApp(app, silent) => {
                if self.hunter_active {
                    self.exit_hunter_mode(ctx);
                }
                self.section = Section::Programs;
                self.open_uninstall_modal(vec![app], silent, self.config.default_clean_junk);
            }
            HunterUiAction::ScanAppJunk(app) => {
                if self.hunter_active {
                    self.exit_hunter_mode(ctx);
                }
                self.section = Section::Programs;
                self.open_junk_only_modal(&app.display_name);
                self.start_junk_scan(vec![app.id]);
            }
            HunterUiAction::CleanFolder(dir) => {
                if self.hunter_active {
                    self.exit_hunter_mode(ctx);
                }
                self.section = Section::Tools;
                self.trigger_folder_junk_scan(dir);
            }
            HunterUiAction::KillProcess(pid, name) => match hunter::kill_process(pid) {
                Ok(()) => {
                    self.show_toast(format!("{} (PID {}) encerrado.", name, pid), false);
                    if let Some(ref mut res) = self.hunter_resolved {
                        res.running_processes.retain(|p| p.pid != pid);
                    }
                }
                Err(e) => self.show_toast(e, true),
            },
            HunterUiAction::DeleteStartup(id) => {
                let bridge = Arc::clone(&self.bridge);
                let tx = self.bg_tx.clone();
                std::thread::spawn(move || {
                    let res = bridge.call("delete_startup", json!({ "id": id })).map(|_| ());
                    let _ = tx.send(BgResult::StartupDeleted(id, res));
                });
            }
            HunterUiAction::DeleteShortcut(path) => {
                let bridge = Arc::clone(&self.bridge);
                let tx = self.bg_tx.clone();
                std::thread::spawn(move || {
                    let res = bridge.call("delete_shortcut", json!({ "path": path })).map(|_| path);
                    let _ = tx.send(BgResult::ShortcutDeleted(res));
                });
            }
            HunterUiAction::OpenExplorer(path) => {
                if let Err(e) = hunter::open_in_explorer(&path) {
                    self.show_toast(e, true);
                }
            }
            HunterUiAction::CopyText(txt) => {
                ctx.copy_text(txt);
                self.show_toast("Copiado para a área de transferência.", false);
            }
        }
    }

    fn render_resolved_details_cards(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        resolved: &HunterResolvedTarget,
        compact: bool,
    ) -> Option<HunterUiAction> {
        let mut action: Option<HunterUiAction> = None;

        // 1. Origin Card ("DE ONDE É")
        Frame::NONE
            .fill(theme::BG_CARD)
            .stroke(Stroke::new(1.0_f32, theme::BORDER_STRONG))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let tex = self.get_or_load_icon(
                            ctx,
                            &format!("hunter_{}_{}", resolved.display_title, resolved.target_path),
                            &resolved.icon_base64,
                        );
                        if let Some(t) = tex {
                            ui.image((t.id(), Vec2::splat(30.0)));
                        } else {
                            let (ir, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                            ui.painter().rect(
                                ir,
                                CornerRadius::same(7),
                                theme::BG_OBSIDIAN,
                                Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
                                StrokeKind::Inside,
                            );
                            icons::draw_crosshair(ui.painter(), ir.shrink(6.0), Color32::WHITE);
                        }

                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal_wrapped(|ui| {
                                let (badge_txt, badge_col) = match resolved.origin_kind.as_str() {
                                    "shortcut_lnk" => ("ATALHO .LNK", theme::ACCENT_SKY),
                                    "shortcut_url" => ("ATALHO .URL", theme::ACCENT_AMBER),
                                    "folder" => ("PASTA", theme::ACCENT_EMERALD),
                                    "file" => ("EXECUTÁVEL / ARQUIVO", theme::TEXT_SILVER),
                                    _ => ("JANELA ATIVA", Color32::WHITE),
                                };
                                Frame::NONE
                                    .fill(Color32::from_rgb(24, 24, 32))
                                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                                    .corner_radius(CornerRadius::same(4))
                                    .inner_margin(Margin::symmetric(6, 2))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            if resolved.origin_kind.starts_with("shortcut") {
                                                let (sr, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                                                icons::draw_shortcut(ui.painter(), sr, badge_col);
                                            }
                                            ui.label(
                                                RichText::new(badge_txt)
                                                    .font(FontId::monospace(9.0))
                                                    .strong()
                                                    .color(badge_col),
                                            );
                                        });
                                    });
                                if !resolved.shortcut_location_label.is_empty() {
                                    Frame::NONE
                                        .fill(Color32::from_rgba_unmultiplied(52, 211, 153, 20))
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            Color32::from_rgba_unmultiplied(52, 211, 153, 70),
                                        ))
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(Margin::symmetric(6, 2))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(&resolved.shortcut_location_label)
                                                    .font(FontId::monospace(9.0))
                                                    .color(theme::ACCENT_EMERALD),
                                            );
                                        });
                                }
                            });

                            let title_show = if resolved.display_title.is_empty() {
                                "Alvo Selecionado"
                            } else {
                                &resolved.display_title
                            };
                            ui.add(
                                Label::new(
                                    RichText::new(title_show)
                                        .size(14.0)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .wrap(),
                            );
                            if !resolved.company_name.is_empty() || !resolved.file_version.is_empty() {
                                let sub = if !resolved.company_name.is_empty() && !resolved.file_version.is_empty() {
                                    format!("{} • v{}", resolved.company_name, resolved.file_version)
                                } else if !resolved.company_name.is_empty() {
                                    resolved.company_name.clone()
                                } else {
                                    format!("v{}", resolved.file_version)
                                };
                                ui.label(RichText::new(sub).size(11.0).color(theme::TEXT_MUTED));
                            }
                        });
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);

                    let path_rows: Vec<(&str, &str)> = [
                        ("ATALHO", resolved.shortcut_path.as_str()),
                        ("DESTINO REAL", resolved.target_path.as_str()),
                        ("URL / PROTOCOLO", resolved.url_target.as_str()),
                        ("ARGUMENTOS", resolved.arguments.as_str()),
                        ("PASTA ORIGEM", resolved.install_dir.as_str()),
                    ]
                    .into_iter()
                    .filter(|(_, v)| !v.is_empty())
                    .collect();

                    for (lbl, val) in path_rows {
                        ui.horizontal(|ui| {
                            ui.allocate_ui(vec2(88.0, 16.0), |ui| {
                                ui.label(
                                    RichText::new(lbl)
                                        .font(FontId::monospace(9.0))
                                        .color(theme::TEXT_MUTED),
                                );
                            });
                            let text_w = (ui.available_width() - 52.0).max(90.0);
                            ui.allocate_ui(vec2(text_w, 16.0), |ui| {
                                ui.add(
                                    Label::new(
                                        RichText::new(val)
                                            .font(FontId::monospace(10.0))
                                            .color(theme::TEXT_SILVER),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(val);
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if theme::icon_button(ui, vec2(20.0, 20.0), false, |p, r, c| {
                                    icons::draw_copy(p, r, c);
                                })
                                .on_hover_text("Copiar")
                                .clicked()
                                {
                                    action = Some(HunterUiAction::CopyText(val.to_string()));
                                }
                                if lbl != "ARGUMENTOS" && lbl != "URL / PROTOCOLO" {
                                    if theme::icon_button(ui, vec2(20.0, 20.0), false, |p, r, c| {
                                        icons::draw_folder(p, r, c);
                                    })
                                    .on_hover_text("Abrir no Explorer")
                                    .clicked()
                                    {
                                        action = Some(HunterUiAction::OpenExplorer(val.to_string()));
                                    }
                                }
                            });
                        });
                        ui.add_space(2.0);
                    }
                });
            });

        ui.add_space(8.0);

        // 2. Matched Installed Application Card
        if let Some(ref app) = resolved.matched_app {
            Frame::NONE
                .fill(Color32::from_rgb(17, 21, 24))
                .stroke(Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(52, 211, 153, 80),
                ))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("PROGRAMA INSTALADO IDENTIFICADO")
                                    .font(FontId::monospace(9.5))
                                    .color(theme::ACCENT_EMERALD),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(theme::format_bytes(app.estimated_size_bytes))
                                        .font(FontId::monospace(10.5))
                                        .color(theme::TEXT_SILVER),
                                );
                            });
                        });
                        ui.add(
                            Label::new(
                                RichText::new(&app.display_name)
                                    .size(13.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .wrap(),
                        );
                        if !app.publisher.is_empty() {
                            ui.label(RichText::new(&app.publisher).size(11.0).color(theme::TEXT_MUTED));
                        }
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if theme::primary_button(ui, "Desinstalar")
                                .on_hover_text("Abre a janela de desinstalação completa deste aplicativo.")
                                .clicked()
                            {
                                action = Some(HunterUiAction::UninstallApp(
                                    app.clone(),
                                    self.config.default_silent,
                                ));
                            }
                            if ui
                                .add_enabled(
                                    app.quiet_possible,
                                    egui::Button::new("Silencioso")
                                        .corner_radius(CornerRadius::same(8)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Desinstala o aplicativo em modo silencioso quando suportado.")
                                .clicked()
                            {
                                action = Some(HunterUiAction::UninstallApp(app.clone(), true));
                            }
                            if theme::secondary_button(ui, "Varrer Sobras")
                                .on_hover_text("Procura arquivos e chaves de Registro residuais ligados a este programa.")
                                .clicked()
                            {
                                action = Some(HunterUiAction::ScanAppJunk(app.clone()));
                            }
                        });
                    });
                });
            ui.add_space(8.0);
        } else if resolved.can_clean_folder && !resolved.install_dir.is_empty() {
            Frame::NONE
                .fill(theme::BG_CARD)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("SEM ENTRADA DE DESINSTALAÇÃO FORMAL")
                                .font(FontId::monospace(9.5))
                                .color(theme::ACCENT_AMBER),
                        );
                        ui.label(
                            RichText::new(
                                "O aplicativo não está registrado como instalador padrão (ou é portátil). Você pode analisar e limpar a pasta diretamente:",
                            )
                            .size(11.5)
                            .color(theme::TEXT_SILVER),
                        );
                        ui.add_space(6.0);
                        if theme::primary_button(ui, "Limpar Pasta / Forçar Remoção")
                            .on_hover_text("Analisa e remove diretamente a pasta do aplicativo portátil ou sem desinstalador.")
                            .clicked()
                        {
                            action = Some(HunterUiAction::CleanFolder(resolved.install_dir.clone()));
                        }
                    });
                });
            ui.add_space(8.0);
        }

        // 3. Running Processes & Startup Entries & Direct Shortcut/Folder Actions
        if !resolved.running_processes.is_empty() {
            Frame::NONE
                .fill(theme::BG_CARD)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "PROCESSOS EM EXECUÇÃO ({})",
                                resolved.running_processes.len()
                            ))
                            .font(FontId::monospace(9.5))
                            .color(theme::TEXT_MUTED),
                        );
                        let limit = if compact { 3 } else { 6 };
                        for p in resolved.running_processes.iter().take(limit) {
                            let is_crit = matches!(
                                p.name.to_ascii_lowercase().as_str(),
                                "explorer" | "dwm" | "csrss" | "winlogon" | "svchost" | "lsass" | "services"
                            );
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{}  (PID {})", p.name, p.pid))
                                        .font(FontId::monospace(11.0))
                                        .color(Color32::WHITE),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if is_crit {
                                        ui.label(
                                            RichText::new("CRÍTICO")
                                                .font(FontId::monospace(9.5))
                                                .color(theme::ACCENT_AMBER),
                                        );
                                    } else if theme::danger_button(ui, "Encerrar")
                                        .on_hover_text("Finaliza imediatamente este processo em execução.")
                                        .clicked()
                                    {
                                        action =
                                            Some(HunterUiAction::KillProcess(p.pid, p.name.clone()));
                                    }
                                });
                            });
                        }
                    });
                });
            ui.add_space(6.0);
        }

        for st in &resolved.startup_entries {
            if theme::danger_button(
                ui,
                &format!("Remover da Inicialização: {}", st.program_name),
            )
            .on_hover_text("Remove esta entrada para impedir que o programa abra junto com o Windows.")
            .clicked()
            {
                action = Some(HunterUiAction::DeleteStartup(st.id.clone()));
            }
            ui.add_space(4.0);
        }

        ui.horizontal_wrapped(|ui| {
            if resolved.can_clean_folder && resolved.matched_app.is_some() {
                if theme::secondary_button(ui, "Limpar Pasta Forçado")
                    .on_hover_text("Analisa e apaga os arquivos da pasta de instalação mesmo sem desinstalador.")
                    .clicked()
                {
                    action = Some(HunterUiAction::CleanFolder(resolved.install_dir.clone()));
                }
            }
            if !resolved.target_path.is_empty()
                && theme::secondary_button(ui, "Abrir Destino")
                    .on_hover_text("Abre o Explorer destacando o executável ou pasta de destino.")
                    .clicked()
            {
                action = Some(HunterUiAction::OpenExplorer(resolved.target_path.clone()));
            }
            if !resolved.shortcut_path.is_empty() {
                if theme::secondary_button(ui, "Local do Atalho")
                    .on_hover_text("Abre a pasta onde o arquivo de atalho (.lnk) está salvo.")
                    .clicked()
                {
                    action = Some(HunterUiAction::OpenExplorer(resolved.shortcut_path.clone()));
                }
                if theme::danger_button(ui, "Excluir Atalho")
                    .on_hover_text("Remove o arquivo de atalho (.lnk) selecionado.")
                    .clicked()
                {
                    action = Some(HunterUiAction::DeleteShortcut(resolved.shortcut_path.clone()));
                }
            }
        });

        action
    }

    pub(crate) fn render_hunter_launchpad(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        // Check drag-and-drop on main Hunter screen
        let hovered_file = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let dropped_path: Option<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .first()
                .and_then(|f| f.path.as_ref().map(|p| p.to_string_lossy().to_string()))
        });
        if let Some(dp) = dropped_path {
            self.resolve_hunter_manual_path(&dp);
        }

        ScrollArea::vertical()
            .id_salt("hunter_cmd_center_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    // Top Hero Card with Reticle CTA
                    Frame::NONE
                        .fill(theme::BG_PANEL)
                        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (emb_rect, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
                                ui.painter().rect(
                                    emb_rect,
                                    CornerRadius::same(14),
                                    theme::BG_CARD,
                                    Stroke::new(1.0_f32, theme::BORDER_STRONG),
                                    StrokeKind::Inside,
                                );
                                icons::draw_crosshair(ui.painter(), emb_rect.shrink(11.0), Color32::WHITE);

                                ui.vertical(|ui| {
                                    ui.set_max_width((ui.available_width() - 255.0).max(180.0));
                                    ui.label(
                                        RichText::new("Modo de Caça")
                                            .size(18.0)
                                            .strong()
                                            .color(Color32::WHITE),
                                    );
                                    ui.add(
                                        Label::new(
                                            RichText::new(
                                                "Ative a Mirinha flutuante, clique e arraste sobre qualquer janela ou atalho da Área de Trabalho — ou analise um caminho abaixo.",
                                            )
                                            .size(12.0)
                                            .color(theme::TEXT_SILVER),
                                        )
                                        .wrap(),
                                    );
                                });

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if theme::primary_button(ui, "Ativar Mirinha Flutuante")
                                        .on_hover_text("Ativa a mira flutuante para clicar em qualquer janela ou atalho na tela e identificar o programa.")
                                        .clicked()
                                    {
                                        self.enter_hunter_mode(ctx);
                                    }
                                });
                            });
                        });

                    ui.add_space(10.0);

                    // Manual Path + Browse + Dropzone Card
                    Frame::NONE
                        .fill(theme::BG_PANEL)
                        .stroke(Stroke::new(
                            1.0_f32,
                            if hovered_file {
                                theme::ACCENT_EMERALD
                            } else {
                                theme::BORDER_SUBTLE
                            },
                        ))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("ANALISAR POR CAMINHO MANUAL OU ARRASTE UM ARQUIVO")
                                        .font(FontId::monospace(9.5))
                                        .color(theme::TEXT_MUTED),
                                );
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    let btn_reserve = 305.0_f32;
                                    let input_w = (ui.available_width() - btn_reserve).max(160.0);
                                    Self::search_box(
                                        ui,
                                        "hunter_manual_path_input",
                                        &mut self.hunter_manual_path,
                                        input_w,
                                        r"Ex: C:\Program Files\App\app.exe ou C:\...\Atalho.lnk",
                                    );
                                    if theme::primary_button(ui, "Analisar Alvo")
                                        .on_hover_text("Identifica o programa, processo e atalho a partir do caminho informado.")
                                        .clicked()
                                    {
                                        let p = self.hunter_manual_path.clone();
                                        self.resolve_hunter_manual_path(&p);
                                    }
                                    if theme::secondary_button(ui, "Arquivo...")
                                        .on_hover_text("Abre o seletor para escolher um executável (.exe) ou atalho (.lnk).")
                                        .clicked()
                                    {
                                        let bridge = Arc::clone(&self.bridge);
                                        let tx = self.bg_tx.clone();
                                        std::thread::spawn(move || {
                                            match bridge.call("pick_file", json!({})) {
                                                Ok(v) => {
                                                    if let Some(p) = v.get("path").and_then(|s| s.as_str()) {
                                                        if !p.is_empty() {
                                                            let _ = tx.send(BgResult::HunterFilePicked(p.to_string()));
                                                        }
                                                    }
                                                }
                                                Err(e) => {
                                                    let _ = tx.send(BgResult::Toast(e, true));
                                                }
                                            }
                                        });
                                    }
                                    if theme::secondary_button(ui, "Pasta...")
                                        .on_hover_text("Seleciona uma pasta de programa para inspecionar ou remover.")
                                        .clicked()
                                    {
                                        let bridge = Arc::clone(&self.bridge);
                                        let tx = self.bg_tx.clone();
                                        std::thread::spawn(move || {
                                            match bridge.call("pick_folder", json!({ "title": "Selecionar pasta de programa" })) {
                                                Ok(v) => {
                                                    if let Some(p) = v.get("path").and_then(|s| s.as_str()) {
                                                        if !p.is_empty() {
                                                            let _ = tx.send(BgResult::HunterFilePicked(p.to_string()));
                                                        }
                                                    }
                                                }
                                                Err(e) => {
                                                    let _ = tx.send(BgResult::Toast(e, true));
                                                }
                                            }
                                        });
                                    }
                                });

                                if hovered_file {
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new("Solte o atalho, executável ou pasta aqui para analisar...")
                                            .size(12.0)
                                            .strong()
                                            .color(theme::ACCENT_EMERALD),
                                    );
                                }
                            });
                        });

                    ui.add_space(10.0);

                    // Resolved Result Area
                    if self.hunter_resolving {
                        Frame::NONE
                            .fill(theme::BG_PANEL)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::same(24))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new("Inspecionando origem, atalhos e processos do alvo...")
                                            .size(13.0)
                                            .color(theme::TEXT_SILVER),
                                    );
                                });
                            });
                    } else if let Some(resolved) = self.hunter_resolved.clone() {
                        if let Some(act) = self.render_resolved_details_cards(ctx, ui, &resolved, false) {
                            self.apply_hunter_action(ctx, act);
                        }
                    } else {
                        // How-it-works mini cards when no manual target resolved yet
                        let step_gap = 10.0_f32;
                        let step_w = ((ui.available_width() - step_gap * 2.0) / 3.0).max(140.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = step_gap;
                            Self::stat_card(
                                ui,
                                step_w,
                                "MIRINHA FLUTUANTE",
                                "Arraste a Mira",
                                "Solte sobre janela ou ícone da Área de Trabalho",
                            );
                            Self::stat_card(
                                ui,
                                step_w,
                                "RASTREIO DE ATALHOS",
                                ".LNK & .URL",
                                "Mostra de onde vem e o executável real",
                            );
                            Self::stat_card(
                                ui,
                                step_w,
                                "CAMINHO MANUAL",
                                "Cole ou Arraste",
                                "Analise qualquer .exe, .lnk ou pasta",
                            );
                        });
                    }
                });
            });
    }

    pub(crate) fn render_hunter_hud(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.exit_hunter_mode(ctx);
            return;
        }

        // Support drag-and-drop directly onto the floating Reticle or HUD
        let dropped_path: Option<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .first()
                .and_then(|f| f.path.as_ref().map(|p| p.to_string_lossy().to_string()))
        });
        if let Some(dp) = dropped_path {
            self.switch_hunter_view(ctx, HunterViewMode::LockedHud);
            self.resolve_hunter_manual_path(&dp);
        }

        match self.hunter_view {
            HunterViewMode::Reticle => self.render_floating_reticle(ctx),
            HunterViewMode::LockedHud => self.render_floating_locked_hud(ctx),
        }
    }

    fn render_floating_reticle(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(Duration::from_millis(32));

        // Handle active reticle aiming while LMB is held down
        if self.hunter_dragging && self.audit.is_none() {
            if hunter::is_left_mouse_down() {
                if let Some((px, py)) = hunter::get_cursor_pos() {
                    let ppp = ctx.pixels_per_point().max(1.0);
                    let lx = px as f32 / ppp - 64.0;
                    let ly = py as f32 / ppp - 54.0;
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(lx, ly)));
                }
                if self.hunter_last_poll.elapsed() >= Duration::from_millis(65) {
                    self.hunter_last_poll = Instant::now();
                    self.hunter_target = hunter::inspect_window_at_cursor().ok().flatten();
                }
            } else {
                // Mouse released: lock target and expand to HUD!
                self.hunter_dragging = false;
                if let Some(latest) = hunter::inspect_window_at_cursor().ok().flatten() {
                    self.hunter_target = Some(latest);
                }
                if let Some(target) = self.hunter_target.clone() {
                    self.resolve_hunter_raw_target(&target);
                    self.switch_hunter_view(ctx, HunterViewMode::LockedHud);
                    return;
                }
            }
        }

        let mut start_drag = false;
        let mut open_manual = false;
        let mut close_hunter = false;

        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(theme::BG_OBSIDIAN)
                    .stroke(Stroke::new(
                        1.5_f32,
                        if self.hunter_dragging {
                            if self.hunter_target.is_some() {
                                theme::ACCENT_EMERALD
                            } else {
                                theme::ACCENT_AMBER
                            }
                        } else {
                            theme::BORDER_STRONG
                        },
                    ))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::same(6)),
            )
            .show(ctx, |ui| {
                // Tiny top controls
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("MIRA")
                            .font(FontId::monospace(9.0))
                            .strong()
                            .color(theme::TEXT_MUTED),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if theme::icon_button(ui, vec2(20.0, 18.0), true, |p, r, c| {
                            icons::draw_close_x(p, r, c);
                        })
                        .on_hover_text("Voltar (Esc)")
                        .clicked()
                        {
                            close_hunter = true;
                        }
                        let path_btn = ui
                            .add(
                                egui::Button::new(
                                    RichText::new("...").font(FontId::monospace(9.5)).color(theme::TEXT_SILVER),
                                )
                                .min_size(vec2(24.0, 18.0))
                                .corner_radius(CornerRadius::same(4)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Informar caminho manualmente");
                        if path_btn.clicked() {
                            open_manual = true;
                        }
                    });
                });

                // Interactive Crosshair Scope Canvas
                let scope_size = vec2(ui.available_width(), 80.0);
                let (scope_rect, scope_resp) = ui.allocate_exact_size(scope_size, Sense::drag());
                let scope_resp = scope_resp.on_hover_cursor(if self.hunter_dragging {
                    CursorIcon::Crosshair
                } else {
                    CursorIcon::Grab
                });

                if scope_resp.drag_started() || (scope_resp.hovered() && ui.input(|i| i.pointer.primary_pressed())) {
                    start_drag = true;
                }

                if ui.is_rect_visible(scope_rect) {
                    let c = scope_rect.center();
                    let time = ctx.input(|i| i.time) as f32;
                    let pulse = (time * 4.0).sin() * 0.5 + 0.5;

                    let reticle_col = if self.hunter_dragging {
                        if self.hunter_target.is_some() {
                            theme::ACCENT_EMERALD
                        } else {
                            theme::ACCENT_AMBER
                        }
                    } else if scope_resp.hovered() {
                        Color32::WHITE
                    } else {
                        theme::TEXT_SILVER
                    };

                    let p = ui.painter();
                    let outer_r = 28.0_f32;
                    let inner_r = 16.0_f32;

                    // Outer dark disc & subtle ring
                    p.circle_filled(c, outer_r + 3.0, Color32::from_rgb(13, 13, 18));
                    p.circle_stroke(c, outer_r, Stroke::new(1.5_f32, reticle_col));
                    p.circle_stroke(
                        c,
                        inner_r,
                        Stroke::new(
                            1.0_f32,
                            Color32::from_rgba_unmultiplied(
                                reticle_col.r(),
                                reticle_col.g(),
                                reticle_col.b(),
                                130,
                            ),
                        ),
                    );

                    // 4 tactical crosshair ticks
                    let tick_in = 7.0_f32;
                    let tick_out = 33.0_f32;
                    let t_stroke = Stroke::new(1.5_f32, reticle_col);
                    p.line_segment([pos2(c.x, c.y - tick_out), pos2(c.x, c.y - tick_in)], t_stroke);
                    p.line_segment([pos2(c.x, c.y + tick_in), pos2(c.x, c.y + tick_out)], t_stroke);
                    p.line_segment([pos2(c.x - tick_out, c.y), pos2(c.x - tick_in, c.y)], t_stroke);
                    p.line_segment([pos2(c.x + tick_in, c.y), pos2(c.x + tick_out, c.y)], t_stroke);

                    // Pulsing center bullseye
                    let dot_r = if self.hunter_dragging { 2.6 + pulse * 1.1 } else { 2.5 };
                    p.circle_filled(c, dot_r, reticle_col);
                }

                // Bottom live status strip
                ui.vertical_centered(|ui| {
                    let lbl = if self.hunter_dragging {
                        if let Some(ref t) = self.hunter_target {
                            match t.kind {
                                HunterRawKind::DesktopIcon => {
                                    t.desktop_icon_name.as_deref().unwrap_or("Atalho")
                                }
                                HunterRawKind::Window => &t.process_name,
                            }
                        } else {
                            "Arraste no alvo..."
                        }
                    } else {
                        "Segure e arraste"
                    };
                    let col = if self.hunter_dragging {
                        if let Some(ref t) = self.hunter_target {
                            if t.is_critical_system {
                                theme::ACCENT_AMBER
                            } else {
                                theme::ACCENT_EMERALD
                            }
                        } else {
                            theme::TEXT_SILVER
                        }
                    } else {
                        theme::TEXT_SILVER
                    };
                    ui.add(
                        Label::new(
                            RichText::new(lbl)
                                .font(FontId::monospace(9.5))
                                .strong()
                                .color(col),
                        )
                        .truncate(),
                    );
                });
            });

        if start_drag {
            self.hunter_dragging = true;
            self.hunter_target = None;
            self.hunter_last_poll = Instant::now() - Duration::from_millis(100);
        }
        if open_manual {
            self.switch_hunter_view(ctx, HunterViewMode::LockedHud);
        }
        if close_hunter {
            self.exit_hunter_mode(ctx);
        }
    }

    fn render_floating_locked_hud(&mut self, ctx: &egui::Context) {
        let mut go_reticle = false;
        let mut go_back = false;
        let mut trigger_manual = false;
        let mut trigger_pick = false;
        let mut pending_act: Option<HunterUiAction> = None;

        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(theme::BG_OBSIDIAN)
                    .stroke(Stroke::new(1.5_f32, theme::BORDER_STRONG))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                // Header
                ui.horizontal(|ui| {
                    let (ic_r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    icons::draw_crosshair(ui.painter(), ic_r, theme::ACCENT_EMERALD);

                    let title_resp = ui
                        .add(
                            Label::new(
                                RichText::new("MODO DE CAÇA")
                                    .font(FontId::monospace(11.5))
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .sense(Sense::click_and_drag()),
                        )
                        .on_hover_cursor(CursorIcon::Grab);
                    if title_resp.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::secondary_button(ui, "Voltar")
                            .on_hover_text("Sai do HUD flutuante e restaura a janela principal.")
                            .clicked()
                        {
                            go_back = true;
                        }
                        if theme::primary_button(ui, "Nova Mira")
                            .on_hover_text("Reativa a mirinha para selecionar outro alvo na tela.")
                            .clicked()
                        {
                            go_reticle = true;
                        }
                        let rem = ui.available_rect_before_wrap();
                        if rem.width() > 6.0 {
                            let d = ui.interact(
                                rem,
                                ui.id().with("hud_mid_drag_v2"),
                                Sense::click_and_drag(),
                            );
                            if d.drag_started() {
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                        }
                    });
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(8.0);

                // Compact manual path input bar inside HUD
                ui.horizontal(|ui| {
                    let sw = (ui.available_width() - 122.0).max(120.0);
                    Self::search_box(
                        ui,
                        "hud_manual_path",
                        &mut self.hunter_manual_path,
                        sw,
                        "Caminho (.exe, .lnk, pasta)...",
                    );
                    if theme::primary_button(ui, "Ir")
                        .on_hover_text("Analisa o caminho digitado (.exe, .lnk ou pasta).")
                        .clicked()
                    {
                        trigger_manual = true;
                    }
                    if theme::secondary_button(ui, "...")
                        .on_hover_text("Escolher um arquivo (.exe ou .lnk) no computador.")
                        .clicked()
                    {
                        trigger_pick = true;
                    }
                });

                ui.add_space(8.0);

                ScrollArea::vertical()
                    .id_salt("hunter_locked_hud_scroll_v2")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            if self.hunter_resolving {
                                Frame::NONE
                                    .fill(theme::BG_CARD)
                                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::same(16))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.spinner();
                                            ui.label(
                                                RichText::new("Identificando origem e atalho...")
                                                    .color(theme::TEXT_SILVER),
                                            );
                                        });
                                    });
                            } else if let Some(resolved) = self.hunter_resolved.clone() {
                                pending_act =
                                    self.render_resolved_details_cards(ctx, ui, &resolved, true);
                            } else {
                                Frame::NONE
                                    .fill(theme::BG_CARD)
                                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::same(14))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            RichText::new(
                                                "Clique em 'Nova Mira' e arraste a mirinha sobre um programa ou atalho, ou digite/cole um caminho acima.",
                                            )
                                            .size(12.0)
                                            .color(theme::TEXT_SILVER),
                                        );
                                    });
                            }
                        });
                    });
            });

        if trigger_manual {
            let p = self.hunter_manual_path.clone();
            self.resolve_hunter_manual_path(&p);
        }
        if trigger_pick {
            let bridge = Arc::clone(&self.bridge);
            let tx = self.bg_tx.clone();
            std::thread::spawn(move || {
                match bridge.call("pick_file", json!({})) {
                    Ok(v) => {
                        if let Some(p) = v.get("path").and_then(|s| s.as_str()) {
                            if !p.is_empty() {
                                let _ = tx.send(BgResult::HunterFilePicked(p.to_string()));
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(BgResult::Toast(e, true));
                    }
                }
            });
        }
        if let Some(act) = pending_act {
            self.apply_hunter_action(ctx, act);
        }
        if go_reticle {
            self.switch_hunter_view(ctx, HunterViewMode::Reticle);
        } else if go_back {
            self.exit_hunter_mode(ctx);
        }
    }
}
