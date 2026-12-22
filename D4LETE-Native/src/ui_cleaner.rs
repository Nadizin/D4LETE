use crate::{theme, BgResult, D4leteApp};
use egui::{
    vec2, Align, Color32, CornerRadius, FontId, Frame, Label, Layout, Margin, RichText,
    ScrollArea, Stroke, StrokeKind,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

impl D4leteApp {
    pub(crate) fn start_win_scan(&mut self) {
        if self.win_scanning || self.win_cleaning {
            return;
        }
        self.win_scanning = true;
        self.win_last_result = None;
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call("scan_windows_junk", json!({}))
                .and_then(|v| {
                    serde_json::from_value::<Vec<crate::bridge::WinCleanItem>>(v)
                        .map_err(|e| e.to_string())
                });
            let _ = tx.send(BgResult::WinJunkScanned(res));
        });
    }

    pub(crate) fn start_win_clean(&mut self) {
        if self.win_scanning || self.win_cleaning {
            return;
        }
        let ids: Vec<String> = self
            .win_items
            .iter()
            .filter(|i| self.win_selected.contains(&i.id))
            .map(|i| i.id.clone())
            .collect();
        if ids.is_empty() {
            self.show_toast("Selecione pelo menos uma categoria para limpar.", true);
            return;
        }
        self.win_cleaning = true;
        self.win_last_result = None;
        let rec = self.win_send_to_recycle;
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call(
                    "clean_windows_junk",
                    json!({ "ids": ids, "sendToRecycleBin": rec }),
                )
                .and_then(|v| {
                    serde_json::from_value::<crate::bridge::CleanResultSummary>(v)
                        .map_err(|e| e.to_string())
                });
            let _ = tx.send(BgResult::WinJunkCleaned(res));
        });
    }

    pub(crate) fn start_browser_scan(&mut self) {
        if self.browser_scanning || self.browser_cleaning {
            return;
        }
        self.browser_scanning = true;
        self.browser_last_result = None;
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call("scan_browsers", json!({}))
                .and_then(|v| {
                    serde_json::from_value::<Vec<crate::bridge::BrowserCleanEntry>>(v)
                        .map_err(|e| e.to_string())
                });
            let _ = tx.send(BgResult::BrowsersScanned(res));
        });
    }

    pub(crate) fn start_browser_clean(&mut self) {
        if self.browser_scanning || self.browser_cleaning {
            return;
        }
        let keys: Vec<String> = self.browser_selected.iter().cloned().collect();
        if keys.is_empty() {
            self.show_toast("Selecione pelo menos um item para limpar.", true);
            return;
        }
        self.browser_cleaning = true;
        self.browser_last_result = None;
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call("clean_browsers", json!({ "keys": keys }))
                .and_then(|v| {
                    serde_json::from_value::<crate::bridge::CleanResultSummary>(v)
                        .map_err(|e| e.to_string())
                });
            let _ = tx.send(BgResult::BrowsersCleaned(res));
        });
    }

    pub(crate) fn render_win_cleaner(&mut self, _ctx: &egui::Context, ui: &mut egui::Ui) {
        let total_found_bytes: i64 = self.win_items.iter().map(|i| i.size_bytes.max(0)).sum();
        let total_selected_bytes: i64 = self
            .win_items
            .iter()
            .filter(|i| self.win_selected.contains(&i.id))
            .map(|i| i.size_bytes.max(0))
            .sum();
        let selected_cnt = self
            .win_items
            .iter()
            .filter(|i| self.win_selected.contains(&i.id))
            .count();

        let avail_w = ui.available_width();
        let gap = 8.0_f32;
        let card_w = ((avail_w - gap * 2.0) / 3.0).max(150.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            Self::stat_card(
                ui,
                card_w,
                "ESPAÇO RECUPERÁVEL",
                &theme::format_bytes(total_found_bytes),
                &format!("{} categoria(s) analisadas", self.win_items.len()),
            );
            Self::stat_card(
                ui,
                card_w,
                "SELECIONADO PARA LIMPAR",
                &theme::format_bytes(total_selected_bytes),
                &format!("{} categoria(s) marcada(s)", selected_cnt),
            );
            let freed_str = if let Some(ref res) = self.win_last_result {
                theme::format_bytes(res.freed_bytes)
            } else {
                "—".into()
            };
            let freed_sub = if let Some(ref res) = self.win_last_result {
                format!(
                    "{} removido(s) • {} em uso",
                    res.deleted_count, res.skipped_count
                )
            } else {
                "Pronto para analisar".into()
            };
            Self::stat_card(ui, card_w, "ÚLTIMA LIMPEZA", &freed_str, &freed_sub);
        });

        ui.add_space(10.0);

        // Action toolbar
        Frame::NONE
            .fill(theme::current().surface)
            .stroke(Stroke::new(1.0_f32, theme::current().border))
            .corner_radius(CornerRadius::same(11))
            .inner_margin(Margin::symmetric(12, 9))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                    let busy = self.win_scanning || self.win_cleaning;

                    ui.add_enabled_ui(!busy, |ui| {
                        if theme::secondary_button(
                            ui,
                            if self.win_scanning {
                                "Analisando..."
                            } else {
                                "Analisar Windows"
                            },
                        )
                        .on_hover_text("Verifica pastas temporárias, caches, logs e Lixeira do Windows para calcular espaço recuperável.")
                        .clicked()
                        {
                            self.start_win_scan();
                        }

                        if theme::primary_button(
                            ui,
                            &if self.win_cleaning {
                                "Limpando...".to_string()
                            } else {
                                format!("Limpar Selecionados ({})", selected_cnt)
                            },
                        )
                        .on_hover_text("Remove os itens marcados abaixo para liberar espaço em disco.")
                        .clicked()
                        {
                            self.start_win_clean();
                        }

                        if theme::secondary_button(ui, "Limpar DNS")
                            .on_hover_text("Executa ipconfig /flushdns para renovar o cache DNS")
                            .clicked()
                        {
                            let bridge = Arc::clone(&self.bridge);
                            let tx = self.bg_tx.clone();
                            std::thread::spawn(move || match bridge.call("flush_dns", json!({})) {
                                Ok(_) => {
                                    let _ = tx.send(BgResult::Toast(
                                        "Cache DNS do Windows limpo com sucesso.".into(),
                                        false,
                                    ));
                                }
                                Err(e) => {
                                    let _ = tx.send(BgResult::Toast(e, true));
                                }
                            });
                        }
                    });

                    ui.separator();

                    if theme::secondary_button(ui, "Seguros")
                        .on_hover_text("Marca apenas categorias seguras (temporários, caches de miniaturas/shaders e logs).")
                        .clicked()
                    {
                        self.win_selected = self
                            .win_items
                            .iter()
                            .filter(|i| i.safety == "safe")
                            .map(|i| i.id.clone())
                            .collect();
                    }
                    if theme::secondary_button(ui, "Tudo")
                        .on_hover_text("Marca todas as categorias encontradas, incluindo itens avançados e Lixeira.")
                        .clicked()
                    {
                        self.win_selected = self.win_items.iter().map(|i| i.id.clone()).collect();
                    }
                    if theme::secondary_button(ui, "Nenhum")
                        .on_hover_text("Desmarca todas as categorias.")
                        .clicked()
                    {
                        self.win_selected.clear();
                    }

                    theme::labeled_checkbox_tip(
                        ui,
                        &mut self.win_send_to_recycle,
                        "Mover para Lixeira quando possível",
                        "Envia os arquivos limpos para a Lixeira em vez de apagar permanentemente quando suportado.",
                    );
                });
            });

        if let Some(ref res) = self.win_last_result {
            ui.add_space(8.0);
            Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(52, 211, 153, 18))
                .stroke(Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(52, 211, 153, 65),
                ))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 7))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(format!(
                            "Limpeza do Windows concluída: {} liberado(s) ({} arquivo(s) removido(s), {} ignorado(s) por estarem em uso).",
                            theme::format_bytes(res.freed_bytes),
                            res.deleted_count,
                            res.skipped_count
                        ))
                        .size(12.0)
                        .strong()
                        .color(theme::ACCENT_EMERALD),
                    );
                });
        }

        ui.add_space(10.0);

        Frame::NONE
            .fill(theme::current().surface)
            .stroke(Stroke::new(1.0_f32, theme::current().border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(ui.available_height());

                if self.win_scanning && self.win_items.is_empty() {
                    ui.add_space(80.0);
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Calculando arquivos temporários, caches e logs...")
                                .color(theme::current().text_muted),
                        );
                    });
                } else if self.win_items.is_empty() {
                    ui.add_space(80.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Clique em \"Analisar Windows\" para verificar espaço recuperável.")
                                .color(theme::current().text_faint),
                        );
                    });
                } else {
                    let mut grouped: BTreeMap<String, Vec<crate::bridge::WinCleanItem>> =
                        BTreeMap::new();
                    for item in &self.win_items {
                        grouped
                            .entry(item.group.clone())
                            .or_default()
                            .push(item.clone());
                    }

                    ScrollArea::vertical()
                        .id_salt("win_cleaner_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;

                                for (grp, items) in grouped {
                                    ui.label(
                                        RichText::new(grp.to_uppercase())
                                            .font(FontId::monospace(9.5))
                                            .color(theme::current().text_faint),
                                    );

                                    for item in items {
                                        let mut chk = self.win_selected.contains(&item.id);
                                        Frame::NONE
                                            .fill(if chk {
                                                theme::current().sunken
                                            } else {
                                                theme::current().surface_subtle
                                            })
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                if chk {
                                                    Color32::from_rgb(64, 68, 86)
                                                } else {
                                                    Color32::from_rgb(25, 25, 32)
                                                },
                                            ))
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(Margin::symmetric(12, 8))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                let rw = ui.available_width();
                                                ui.allocate_ui_with_layout(
                                                    vec2(rw, 32.0),
                                                    Layout::left_to_right(Align::Center),
                                                    |ui| {
                                                        ui.spacing_mut().item_spacing.x = 10.0;
                                                        if theme::checkbox(ui, &mut chk) {
                                                            if chk {
                                                                self.win_selected
                                                                    .insert(item.id.clone());
                                                            } else {
                                                                self.win_selected.remove(&item.id);
                                                            }
                                                        }

                                                        let mid_w = (rw - 260.0).max(140.0);
                                                        ui.allocate_ui_with_layout(
                                                            vec2(mid_w, 30.0),
                                                            Layout::top_down(Align::Min),
                                                            |ui| {
                                                                ui.spacing_mut().item_spacing.y =
                                                                    1.0;
                                                                ui.add(
                                                                    Label::new(
                                                                        RichText::new(&item.name)
                                                                            .size(12.5)
                                                                            .strong()
                                                                            .color(theme::current().text),
                                                                    )
                                                                    .truncate(),
                                                                )
                                                                .on_hover_text(
                                                                    item.paths.join("\n"),
                                                                );
                                                                ui.add(
                                                                    Label::new(
                                                                        RichText::new(
                                                                            &item.description,
                                                                        )
                                                                        .size(10.5)
                                                                        .color(theme::current().text_faint),
                                                                    )
                                                                    .truncate(),
                                                                );
                                                            },
                                                        );

                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                ui.spacing_mut().item_spacing.x =
                                                                    10.0;
                                                                let size_txt = if item.size_bytes
                                                                    > 0
                                                                {
                                                                    theme::format_bytes(
                                                                        item.size_bytes,
                                                                    )
                                                                } else {
                                                                    "0 B".into()
                                                                };
                                                                ui.allocate_ui_with_layout(
                                                                    vec2(72.0, 20.0),
                                                                    Layout::right_to_left(
                                                                        Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.label(
                                                                            RichText::new(size_txt)
                                                                                .font(
                                                                                    FontId::monospace(
                                                                                        11.0,
                                                                                    ),
                                                                                )
                                                                                .strong()
                                                                                .color(if item
                                                                                    .size_bytes
                                                                                    > 0
                                                                                {
                                                                                    theme::current().text
                                                                                } else {
                                                                                    theme::current().text_faint
                                                                                }),
                                                                        );
                                                                    },
                                                                );

                                                                ui.label(
                                                                    RichText::new(format!(
                                                                        "{} arq.",
                                                                        item.file_count
                                                                    ))
                                                                    .font(FontId::monospace(10.0))
                                                                    .color(theme::current().text_faint),
                                                                );

                                                                let (s_lbl, s_col) =
                                                                    match item.safety.as_str() {
                                                                        "safe" => (
                                                                            "SEGURA",
                                                                            theme::ACCENT_EMERALD,
                                                                        ),
                                                                        "moderate" => (
                                                                            "MODERADA",
                                                                            theme::ACCENT_AMBER,
                                                                        ),
                                                                        _ => (
                                                                            "PRIVACIDADE",
                                                                            theme::ACCENT_SKY,
                                                                        ),
                                                                    };
                                                                let (pr, _) = ui.allocate_exact_size(
                                                                    vec2(76.0, 18.0),
                                                                    egui::Sense::hover(),
                                                                );
                                                                ui.painter().rect(
                                                                    pr,
                                                                    CornerRadius::same(4),
                                                                    theme::current().sunken,
                                                                    Stroke::new(
                                                                        1.0_f32,
                                                                        theme::current().border,
                                                                    ),
                                                                    StrokeKind::Inside,
                                                                );
                                                                ui.painter().text(
                                                                    pr.center(),
                                                                    egui::Align2::CENTER_CENTER,
                                                                    s_lbl,
                                                                    FontId::monospace(8.5),
                                                                    s_col,
                                                                );
                                                            },
                                                        );
                                                    },
                                                );
                                            });
                                    }
                                    ui.add_space(4.0);
                                }
                            });
                        });
                }
            });
    }

    pub(crate) fn render_browser_cleaner(&mut self, _ctx: &egui::Context, ui: &mut egui::Ui) {
        let total_bytes: i64 = self
            .browser_items
            .iter()
            .map(|b| b.total_size_bytes.max(0))
            .sum();
        let selected_bytes: i64 = self
            .browser_items
            .iter()
            .flat_map(|b| b.categories.iter())
            .filter(|c| self.browser_selected.contains(&c.id))
            .map(|c| c.size_bytes.max(0))
            .sum();
        let running_cnt = self.browser_items.iter().filter(|b| b.is_running).count();

        let avail_w = ui.available_width();
        let gap = 8.0_f32;
        let card_w = ((avail_w - gap * 2.0) / 3.0).max(150.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            Self::stat_card(
                ui,
                card_w,
                "NAVEGADORES DETECTADOS",
                &self.browser_items.len().to_string(),
                &format!("{} em execução agora", running_cnt),
            );
            Self::stat_card(
                ui,
                card_w,
                "ESPAÇO TOTAL ENCONTRADO",
                &theme::format_bytes(total_bytes),
                "Caches, logs, cookies e sessões",
            );
            Self::stat_card(
                ui,
                card_w,
                "SELECIONADO PARA LIMPAR",
                &theme::format_bytes(selected_bytes),
                &format!("{} item(ns) marcados", self.browser_selected.len()),
            );
        });

        ui.add_space(10.0);

        Frame::NONE
            .fill(theme::current().surface)
            .stroke(Stroke::new(1.0_f32, theme::current().border))
            .corner_radius(CornerRadius::same(11))
            .inner_margin(Margin::symmetric(12, 9))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                    let busy = self.browser_scanning || self.browser_cleaning;

                    ui.add_enabled_ui(!busy, |ui| {
                        if theme::secondary_button(
                            ui,
                            if self.browser_scanning {
                                "Analisando..."
                            } else {
                                "Analisar Navegadores"
                            },
                        )
                        .on_hover_text("Detecta perfis instalados e calcula cache, cookies, histórico e sessões dos navegadores.")
                        .clicked()
                        {
                            self.start_browser_scan();
                        }

                        if theme::primary_button(
                            ui,
                            &if self.browser_cleaning {
                                "Limpando...".to_string()
                            } else {
                                format!("Limpar Selecionados ({})", self.browser_selected.len())
                            },
                        )
                        .on_hover_text("Apaga apenas as categorias marcadas dos navegadores selecionados.")
                        .clicked()
                        {
                            self.start_browser_clean();
                        }
                    });

                    ui.separator();

                    if theme::secondary_button(ui, "Cache Seguro")
                        .on_hover_text("Seleciona apenas caches e arquivos temporários sem apagar senhas, cookies ou histórico.")
                        .clicked()
                    {
                        self.browser_selected = self
                            .browser_items
                            .iter()
                            .flat_map(|b| b.categories.iter())
                            .filter(|c| c.safety == "safe")
                            .map(|c| c.id.clone())
                            .collect();
                    }
                    if theme::secondary_button(ui, "Tudo")
                        .on_hover_text("Marca todas as categorias de todos os navegadores (inclui cookies e histórico).")
                        .clicked()
                    {
                        self.browser_selected = self
                            .browser_items
                            .iter()
                            .flat_map(|b| b.categories.iter())
                            .map(|c| c.id.clone())
                            .collect();
                    }
                    if theme::secondary_button(ui, "Nenhum")
                        .on_hover_text("Desmarca todas as categorias de navegadores.")
                        .clicked()
                    {
                        self.browser_selected.clear();
                    }
                });
            });

        if let Some(ref res) = self.browser_last_result {
            ui.add_space(8.0);
            Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(52, 211, 153, 18))
                .stroke(Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(52, 211, 153, 65),
                ))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 7))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(format!(
                            "Limpeza de navegadores concluída: {} liberado(s) ({} removido(s), {} em uso).",
                            theme::format_bytes(res.freed_bytes),
                            res.deleted_count,
                            res.skipped_count
                        ))
                        .size(12.0)
                        .strong()
                        .color(theme::ACCENT_EMERALD),
                    );
                });
        }

        ui.add_space(10.0);

        Frame::NONE
            .fill(theme::current().surface)
            .stroke(Stroke::new(1.0_f32, theme::current().border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(ui.available_height());

                if self.browser_scanning && self.browser_items.is_empty() {
                    ui.add_space(80.0);
                    ui.vertical_centered(|ui| {
                        ui.spinner();
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Detectando perfis e caches de navegadores...")
                                .color(theme::current().text_muted),
                        );
                    });
                } else if self.browser_items.is_empty() {
                    ui.add_space(80.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Nenhum navegador suportado encontrado ou clique em \"Analisar Navegadores\".")
                                .color(theme::current().text_faint),
                        );
                    });
                } else {
                    ScrollArea::vertical()
                        .id_salt("browser_cleaner_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 10.0;
                                for b in self.browser_items.clone() {
                                    Frame::NONE
                                        .fill(theme::current().surface_subtle)
                                        .stroke(Stroke::new(1.0_f32, theme::current().border))
                                        .corner_radius(CornerRadius::same(10))
                                        .inner_margin(Margin::same(12))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(&b.name)
                                                            .size(14.0)
                                                            .strong()
                                                            .color(theme::current().text),
                                                    );
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{} perfil(is) • {}",
                                                            b.profile_count,
                                                            theme::format_bytes(b.total_size_bytes)
                                                        ))
                                                        .font(FontId::monospace(10.5))
                                                        .color(theme::current().text_faint),
                                                    );

                                                    ui.with_layout(
                                                        Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            if b.is_running {
                                                                if theme::danger_button(
                                                                    ui,
                                                                    "Fechar Navegador",
                                                                )
                                                                .on_hover_text("Encerra o navegador para liberar arquivos de cache/banco bloqueados antes da limpeza.")
                                                                .clicked()
                                                                {
                                                                    let bridge =
                                                                        Arc::clone(&self.bridge);
                                                                    let tx = self.bg_tx.clone();
                                                                    let pn = b.process_name.clone();
                                                                    let bn = b.name.clone();
                                                                    std::thread::spawn(move || {
                                                                        match bridge.call(
                                                                            "close_browser",
                                                                            json!({ "processName": pn }),
                                                                        ) {
                                                                            Ok(_) => {
                                                                                let _ = tx.send(BgResult::Toast(
                                                                                    format!("{} encerrado.", bn),
                                                                                    false,
                                                                                ));
                                                                            }
                                                                            Err(e) => {
                                                                                let _ = tx.send(BgResult::Toast(e, true));
                                                                            }
                                                                        }
                                                                    });
                                                                }
                                                                ui.label(
                                                                    RichText::new("ABERTO")
                                                                        .font(FontId::monospace(
                                                                            9.5,
                                                                        ))
                                                                        .strong()
                                                                        .color(theme::ACCENT_AMBER),
                                                                );
                                                            } else {
                                                                ui.label(
                                                                    RichText::new("FECHADO")
                                                                        .font(FontId::monospace(
                                                                            9.5,
                                                                        ))
                                                                        .color(theme::ACCENT_EMERALD),
                                                                );
                                                            }
                                                        },
                                                    );
                                                });

                                                ui.add_space(6.0);

                                                ui.columns(2, |cols| {
                                                    for (idx, cat) in b.categories.iter().enumerate() {
                                                        let col_ui = &mut cols[idx % 2];
                                                        let mut chk = self
                                                            .browser_selected
                                                            .contains(&cat.id);
                                                        col_ui.horizontal(|ui| {
                                                            if theme::checkbox(ui, &mut chk) {
                                                                if chk {
                                                                    self.browser_selected
                                                                        .insert(cat.id.clone());
                                                                } else {
                                                                    self.browser_selected
                                                                        .remove(&cat.id);
                                                                }
                                                            }
                                                            let lbl_col = if cat.safety == "safe" {
                                                                theme::current().text
                                                            } else {
                                                                theme::current().text_muted
                                                            };
                                                            ui.label(
                                                                RichText::new(&cat.name)
                                                                    .size(11.5)
                                                                    .color(lbl_col),
                                                            );
                                                            ui.with_layout(
                                                                Layout::right_to_left(Align::Center),
                                                                |ui| {
                                                                    ui.label(
                                                                        RichText::new(
                                                                            theme::format_bytes(
                                                                                cat.size_bytes,
                                                                            ),
                                                                        )
                                                                        .font(FontId::monospace(
                                                                            10.0,
                                                                        ))
                                                                        .color(if cat.size_bytes
                                                                            > 0
                                                                        {
                                                                            theme::current().text_muted
                                                                        } else {
                                                                            theme::current().text_faint
                                                                        }),
                                                                    );
                                                                },
                                                            );
                                                        });
                                                    }
                                                });
                                            });
                                        });
                                }
                            });
                        });
                }
            });
    }
}
