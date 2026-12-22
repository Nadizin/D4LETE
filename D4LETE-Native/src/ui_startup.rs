use crate::bridge::StartupEntry;
use crate::{icons, theme, BgResult, D4leteApp, StartupFilter};
use egui::{
    vec2, Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Label, Layout, Margin,
    RichText, ScrollArea, Sense, Stroke, Vec2,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

impl D4leteApp {
    fn open_google_search(query: &str) {
        let q = query.trim();
        if q.is_empty() {
            return;
        }
        let encoded: String = q
            .bytes()
            .flat_map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                    vec![b as char]
                }
                b' ' => vec!['+'],
                _ => format!("%{:02X}", b).chars().collect(),
            })
            .collect();
        let url = format!("https://www.google.com/search?q={}", encoded);
        let _ = std::process::Command::new("cmd")
            .args(["/c", "start", "", &url])
            .spawn();
    }

    fn spawn_toggle_startup(&self, id: String, next_disabled: bool) {
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let res = bridge
                .call(
                    "toggle_startup",
                    json!({ "id": id, "disabled": next_disabled }),
                )
                .map(|_| next_disabled);
            let _ = tx.send(BgResult::StartupToggled(id, res));
        });
    }

    fn spawn_delete_startup_ids(&self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            let mut deleted = 0usize;
            let mut last_err: Option<String> = None;
            for id in ids {
                match bridge.call("delete_startup", json!({ "id": id })) {
                    Ok(_) => {
                        deleted += 1;
                        let _ = tx.send(BgResult::StartupDeleted(id, Ok(())));
                    }
                    Err(e) => {
                        last_err = Some(e);
                    }
                }
            }
            if let Some(e) = last_err {
                let _ = tx.send(BgResult::Toast(
                    format!("Removido(s) {}, erro em item: {}", deleted, e),
                    true,
                ));
            } else if deleted > 1 {
                let _ = tx.send(BgResult::Toast(
                    format!("{} entradas de inicialização removidas.", deleted),
                    false,
                ));
            }
        });
    }

    fn spawn_run_startup(&self, id: String, name: String) {
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            match bridge.call("run_startup_item", json!({ "id": id })) {
                Ok(_) => {
                    let _ = tx.send(BgResult::Toast(format!("Iniciado: {}", name), false));
                }
                Err(e) => {
                    let _ = tx.send(BgResult::Toast(e, true));
                }
            }
        });
    }

    fn spawn_kill_startup(&self, id: String, name: String) {
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            match bridge.call("kill_startup_process", json!({ "id": id })) {
                Ok(v) => {
                    let killed = v.get("killed").and_then(|x| x.as_i64()).unwrap_or(0);
                    if killed > 0 {
                        let _ = tx.send(BgResult::Toast(
                            format!("Processo de {} encerrado ({}).", name, killed),
                            false,
                        ));
                    } else {
                        let _ = tx.send(BgResult::Toast(
                            format!("Nenhum processo ativo encontrado para {}.", name),
                            false,
                        ));
                    }
                }
                Err(e) => {
                    let _ = tx.send(BgResult::Toast(e, true));
                }
            }
        });
    }

    fn spawn_open_startup_location(&self, id: String) {
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            if let Err(e) = bridge.call("open_startup_location", json!({ "id": id })) {
                let _ = tx.send(BgResult::Toast(e, true));
            }
        });
    }

    fn spawn_open_startup_registry(&self, id: String) {
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            if let Err(e) = bridge.call("open_startup_registry", json!({ "id": id })) {
                let _ = tx.send(BgResult::Toast(e, true));
            }
        });
    }

    fn spawn_open_file_properties(&self, path: String) {
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            if let Err(e) = bridge.call("open_file_properties", json!({ "path": path })) {
                let _ = tx.send(BgResult::Toast(e, true));
            }
        });
    }

    fn spawn_open_services(&self) {
        let bridge = Arc::clone(&self.bridge);
        let tx = self.bg_tx.clone();
        std::thread::spawn(move || {
            if let Err(e) = bridge.call("open_windows_services", json!({})) {
                let _ = tx.send(BgResult::Toast(e, true));
            }
        });
    }

    pub(crate) fn render_startup(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let show_hidden = self.config.show_hidden_startup;
        if !show_hidden
            && matches!(
                self.startup_filter,
                StartupFilter::Task | StartupFilter::Service
            )
        {
            self.startup_filter = StartupFilter::All;
        }

        let visible_base: Vec<&StartupEntry> = self
            .startup_items
            .iter()
            .filter(|i| show_hidden || i.in_task_manager)
            .collect();
        let hidden_extra_count = self.startup_items.len().saturating_sub(visible_base.len());

        let all_invalid_ids: Vec<String> = visible_base
            .iter()
            .filter(|x| x.is_invalid)
            .map(|x| x.id.clone())
            .collect();
        let all_stopped_ids: Vec<String> = visible_base
            .iter()
            .filter(|x| !x.is_running)
            .map(|x| x.id.clone())
            .collect();
        let all_disabled_ids: Vec<String> = visible_base
            .iter()
            .filter(|x| x.disabled)
            .map(|x| x.id.clone())
            .collect();

        let active_count = visible_base.iter().filter(|i| !i.disabled).count();
        let running_count = visible_base.iter().filter(|i| i.is_running).count();
        let invalid_count = visible_base.iter().filter(|i| i.is_invalid).count();
        let disabled_count = visible_base.len().saturating_sub(active_count);

        let avail_w = ui.available_width();
        let gap = 8.0_f32;
        let card_w = ((avail_w - gap * 3.0) / 4.0).max(110.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            Self::stat_card(
                ui,
                card_w,
                "ATIVAS NO BOOT",
                &active_count.to_string(),
                &format!("{} desativada(s)", disabled_count),
            );
            Self::stat_card(
                ui,
                card_w,
                "EM EXECUÇÃO",
                &running_count.to_string(),
                "Rodando neste momento",
            );
            Self::stat_card(
                ui,
                card_w,
                "INVÁLIDAS",
                &invalid_count.to_string(),
                "Arquivos ausentes no disco",
            );
            if show_hidden {
                let task_svc = visible_base
                    .iter()
                    .filter(|i| i.kind == "task" || i.kind == "service")
                    .count();
                Self::stat_card(
                    ui,
                    card_w,
                    "TAREFAS & SERVIÇOS",
                    &task_svc.to_string(),
                    "Extras avançados visíveis",
                );
            } else {
                let store_count = visible_base.iter().filter(|i| i.kind == "store").count();
                Self::stat_card(
                    ui,
                    card_w,
                    "APLICATIVOS STORE",
                    &store_count.to_string(),
                    &format!("+{} ocultos nas configs", hidden_extra_count),
                );
            }
        });

        ui.add_space(8.0);

        let selected_entry = self
            .selected_startup_id
            .as_ref()
            .and_then(|sid| visible_base.iter().find(|i| &i.id == sid).copied())
            .cloned();

        // Top toolbar with filter tabs + Executar / Eliminar / Remover + Search & Refresh
        let compact_toolbar = avail_w < 860.0;
        Frame::NONE
            .fill(theme::current().surface)
            .stroke(Stroke::new(1.0_f32, theme::current().border))
            .corner_radius(CornerRadius::same(11))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let mut filter_tabs = vec![
                            (StartupFilter::All, "Todas"),
                            (StartupFilter::Registry, "Registro"),
                            (StartupFilter::Folder, "Pasta"),
                            (StartupFilter::Store, "Store"),
                        ];
                        if show_hidden {
                            filter_tabs.push((StartupFilter::Task, "Tarefas"));
                            filter_tabs.push((StartupFilter::Service, "Serviços"));
                        }
                        for (f, label) in filter_tabs {
                            let active = self.startup_filter == f;
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .size(11.5)
                                    .strong()
                                    .color(if active {
                                        theme::current().accent_fg
                                    } else {
                                        theme::current().text_muted
                                    }),
                            )
                            .fill(if active {
                                theme::current().accent
                            } else {
                                theme::current().surface_subtle
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active {
                                    theme::current().text
                                } else {
                                    theme::current().border
                                },
                            ))
                            .corner_radius(CornerRadius::same(7));
                            if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                self.startup_filter = f;
                            }
                        }

                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);

                        let has_sel = selected_entry.is_some();
                        ui.add_enabled_ui(has_sel, |ui| {
                            if theme::secondary_button(ui, "Executar")
                                .on_hover_text("Executar processo selecionado agora")
                                .clicked()
                            {
                                if let Some(ref sel) = selected_entry {
                                    self.spawn_run_startup(sel.id.clone(), sel.program_name.clone());
                                }
                            }
                            let is_run = selected_entry.as_ref().is_some_and(|s| s.is_running);
                            ui.add_enabled_ui(is_run, |ui| {
                                if theme::secondary_button(ui, "Eliminar")
                                    .on_hover_text("Encerrar processo em execução")
                                    .clicked()
                                {
                                    if let Some(ref sel) = selected_entry {
                                        self.spawn_kill_startup(
                                            sel.id.clone(),
                                            sel.program_name.clone(),
                                        );
                                    }
                                }
                            });
                            if theme::danger_button(ui, "Remover")
                                .on_hover_text("Remover entrada da inicialização")
                                .clicked()
                            {
                                if let Some(ref sel) = selected_entry {
                                    self.spawn_delete_startup_ids(vec![sel.id.clone()]);
                                }
                            }
                        });

                        if !compact_toolbar {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if theme::icon_button(ui, vec2(28.0, 28.0), false, |p, r, c| {
                                    icons::draw_refresh(p, r, c);
                                })
                                .on_hover_text("Atualizar entradas")
                                .clicked()
                                    && !self.startup_loading
                                {
                                    self.refresh_startup();
                                }
                                Self::search_box(
                                    ui,
                                    "startup_search_wide",
                                    &mut self.startup_search,
                                    170.0,
                                    "Filtrar entradas...",
                                );
                            });
                        }
                    });

                    if compact_toolbar {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let sw = (ui.available_width() - 48.0).max(140.0);
                            Self::search_box(
                                ui,
                                "startup_search_compact",
                                &mut self.startup_search,
                                sw,
                                "Filtrar entradas...",
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if theme::icon_button(ui, vec2(28.0, 28.0), false, |p, r, c| {
                                    icons::draw_refresh(p, r, c);
                                })
                                .on_hover_text("Atualizar entradas")
                                .clicked()
                                    && !self.startup_loading
                                {
                                    self.refresh_startup();
                                }
                            });
                        });
                    }
                });
            });

        ui.add_space(8.0);

        let q = self.startup_search.trim().to_lowercase();
        let filtered: Vec<StartupEntry> = self
            .startup_items
            .iter()
            .filter(|i| {
                if !show_hidden && !i.in_task_manager {
                    return false;
                }
                let kind_ok = match self.startup_filter {
                    StartupFilter::All => true,
                    StartupFilter::Registry => i.kind == "registry",
                    StartupFilter::Folder => i.kind == "folder",
                    StartupFilter::Store => i.kind == "store",
                    StartupFilter::Task => i.kind == "task",
                    StartupFilter::Service => i.kind == "service",
                };
                if !kind_ok {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                i.program_name.to_lowercase().contains(&q)
                    || i.company.to_lowercase().contains(&q)
                    || i.description.to_lowercase().contains(&q)
                    || i.command.to_lowercase().contains(&q)
                    || i.location_group.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        // Group entries by location_group in deterministic order
        let mut grouped: BTreeMap<String, Vec<StartupEntry>> = BTreeMap::new();
        for entry in &filtered {
            let grp = if entry.location_group.is_empty() {
                match entry.kind.as_str() {
                    "folder" => "Current User Startup".into(),
                    "registry" => "Registry: Run".into(),
                    "store" => "Microsoft Store".into(),
                    "task" => "Tarefas Agendadas".into(),
                    "service" => "Serviços".into(),
                    _ => "Outros".into(),
                }
            } else {
                entry.location_group.clone()
            };
            grouped.entry(grp).or_default().push(entry.clone());
        }

        // Reserve bottom space for "Painel de descrição"
        let desc_panel_h = 74.0_f32;
        let list_h = (ui.available_height() - desc_panel_h - 8.0).max(160.0);

        Frame::NONE
            .fill(theme::current().surface)
            .stroke(Stroke::new(1.0_f32, theme::current().border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(list_h);

                ui.vertical(|ui| {
                    // Column headers matching screenshot: Nome | Local de execução | Descrição | Desenvolvedor | Status
                    let row_w = ui.available_width();
                    let status_w = 96.0_f32;
                    let dev_w = if row_w > 780.0 { 135.0 } else { 100.0 };
                    let desc_w = if row_w > 860.0 { 165.0 } else { 0.0 };
                    let name_w = if row_w > 760.0 { 215.0 } else { 175.0 };
                    let cmd_w = (row_w - name_w - desc_w - dev_w - status_w - 40.0).max(110.0);

                    Frame::NONE
                        .fill(theme::current().sunken)
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.allocate_ui_with_layout(
                                    vec2(name_w, 16.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.set_min_width(name_w);
                                        ui.set_max_width(name_w);
                                        ui.label(
                                            RichText::new("Nome")
                                                .font(FontId::monospace(10.0))
                                                .color(theme::current().text_faint),
                                        );
                                    },
                                );
                                ui.allocate_ui_with_layout(
                                    vec2(cmd_w, 16.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.set_min_width(cmd_w);
                                        ui.set_max_width(cmd_w);
                                        ui.label(
                                            RichText::new("Local de execução")
                                                .font(FontId::monospace(10.0))
                                                .color(theme::current().text_faint),
                                        );
                                    },
                                );
                                if desc_w > 0.0 {
                                    ui.allocate_ui_with_layout(
                                        vec2(desc_w, 16.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            ui.set_min_width(desc_w);
                                            ui.set_max_width(desc_w);
                                            ui.label(
                                                RichText::new("Descrição")
                                                    .font(FontId::monospace(10.0))
                                                    .color(theme::current().text_faint),
                                            );
                                        },
                                    );
                                }
                                ui.allocate_ui_with_layout(
                                    vec2(dev_w, 16.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.set_min_width(dev_w);
                                        ui.set_max_width(dev_w);
                                        ui.label(
                                            RichText::new("Desenvolvedor")
                                                .font(FontId::monospace(10.0))
                                                .color(theme::current().text_faint),
                                        );
                                    },
                                );
                                ui.allocate_ui_with_layout(
                                    vec2(status_w, 16.0),
                                    Layout::right_to_left(Align::Center),
                                    |ui| {
                                        ui.set_min_width(status_w);
                                        ui.set_max_width(status_w);
                                        ui.label(
                                            RichText::new("Status")
                                                .font(FontId::monospace(10.0))
                                                .color(theme::current().text_faint),
                                        );
                                    },
                                );
                            });
                        });

                    ui.add_space(4.0);

                    if self.startup_loading && self.startup_items.is_empty() {
                        ui.add_space(60.0);
                        ui.vertical_centered(|ui| {
                            ui.spinner();
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("Carregando entradas de inicialização...")
                                    .color(theme::current().text_muted),
                            );
                        });
                    } else if let Some(ref err) = self.startup_error.clone() {
                        ui.add_space(50.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("Erro ao carregar inicialização")
                                    .strong()
                                    .color(theme::ACCENT_RED),
                            );
                            ui.label(RichText::new(err).size(11.5).color(theme::current().text_muted));
                        });
                    } else if filtered.is_empty() {
                        ui.add_space(60.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("Nenhuma entrada encontrada.")
                                    .color(theme::current().text_faint),
                            );
                        });
                    } else {
                        ScrollArea::vertical()
                            .id_salt("startup_scroll_v6")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 3.0;

                                    for (grp_name, grp_items) in &grouped {
                                        let collapsed =
                                            self.startup_collapsed_groups.contains(grp_name);
                                        let hdr_resp = Frame::NONE
                                            .fill(Color32::from_rgb(17, 17, 23))
                                            .stroke(Stroke::new(1.0_f32, theme::current().border))
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(Margin::symmetric(8, 5))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(if collapsed {
                                                            "[+]"
                                                        } else {
                                                            "[-]"
                                                        })
                                                        .font(FontId::monospace(10.0))
                                                        .color(theme::current().text_faint),
                                                    );
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "Localização : {} ({})",
                                                            grp_name,
                                                            grp_items.len()
                                                        ))
                                                        .size(11.5)
                                                        .strong()
                                                        .color(theme::current().text),
                                                    );
                                                });
                                            })
                                            .response
                                            .interact(Sense::click())
                                            .on_hover_cursor(CursorIcon::PointingHand);

                                        if hdr_resp.clicked() {
                                            if collapsed {
                                                self.startup_collapsed_groups.remove(grp_name);
                                            } else {
                                                self.startup_collapsed_groups
                                                    .insert(grp_name.clone());
                                            }
                                        }

                                        if collapsed {
                                            continue;
                                        }

                                        for item in grp_items {
                                            let tex = self.get_or_load_icon(
                                                ctx,
                                                &item.id,
                                                &item.icon_base64,
                                            );
                                            let is_sel = self.selected_startup_id.as_deref()
                                                == Some(&item.id);

                                            let row_frame = Frame::NONE
                                                .fill(if is_sel {
                                                    theme::current().sunken
                                                } else if item.disabled {
                                                    theme::current().sunken
                                                } else {
                                                    theme::current().surface_subtle
                                                })
                                                .stroke(Stroke::new(
                                                    1.0_f32,
                                                    if is_sel {
                                                        theme::current().border_strong
                                                    } else {
                                                        Color32::from_rgb(23, 23, 30)
                                                    },
                                                ))
                                                .corner_radius(CornerRadius::same(7))
                                                .inner_margin(Margin::symmetric(8, 5))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    let cur_w = ui.available_width();
                                                    ui.allocate_ui_with_layout(
                                                        vec2(cur_w, 24.0),
                                                        Layout::left_to_right(Align::Center),
                                                        |ui| {
                                                            ui.spacing_mut().item_spacing.x = 6.0;

                                                            // Checkbox = Ativar/Desativar inicialização automática
                                                            let mut enabled_chk = !item.disabled;
                                                            if theme::checkbox_tip(
                                                                ui,
                                                                &mut enabled_chk,
                                                                "Ativar ou desativar a inicialização automática com o Windows.",
                                                            ) {
                                                                self.spawn_toggle_startup(
                                                                    item.id.clone(),
                                                                    !enabled_chk,
                                                                );
                                                            }

                                                            // Nome + Ícone
                                                            ui.allocate_ui_with_layout(
                                                                vec2(name_w - 24.0, 22.0),
                                                                Layout::left_to_right(
                                                                    Align::Center,
                                                                ),
                                                                |ui| {
                                                                    ui.set_min_width(name_w - 24.0);
                                                                    ui.set_max_width(name_w - 24.0);
                                                                    ui.spacing_mut()
                                                                        .item_spacing
                                                                        .x = 6.0;
                                                                    if let Some(t) = tex {
                                                                        ui.image((
                                                                            t.id(),
                                                                            Vec2::splat(18.0),
                                                                        ));
                                                                    } else {
                                                                        let (ir, _) = ui
                                                                            .allocate_exact_size(
                                                                                vec2(18.0, 18.0),
                                                                                Sense::hover(),
                                                                            );
                                                                        icons::draw_bolt(
                                                                            ui.painter(),
                                                                            ir.shrink(2.0),
                                                                            theme::current().text_faint,
                                                                        );
                                                                    }
                                                                    ui.add(
                                                                        Label::new(
                                                                            RichText::new(
                                                                                &item.program_name,
                                                                            )
                                                                            .size(12.0)
                                                                            .color(if item.disabled
                                                                            {
                                                                                theme::current().text_faint
                                                                            } else {
                                                                                theme::current().text
                                                                            }),
                                                                        )
                                                                        .truncate(),
                                                                    );
                                                                },
                                                            );

                                                            // Local de execução
                                                            let cmd_str = if item.command.is_empty()
                                                            {
                                                                &item.full_long_name
                                                            } else {
                                                                &item.command
                                                            };
                                                            ui.allocate_ui_with_layout(
                                                                vec2(cmd_w, 22.0),
                                                                Layout::left_to_right(
                                                                    Align::Center,
                                                                ),
                                                                |ui| {
                                                                    ui.set_min_width(cmd_w);
                                                                    ui.set_max_width(cmd_w);
                                                                    ui.add(
                                                                        Label::new(
                                                                            RichText::new(cmd_str)
                                                                                .font(
                                                                                    FontId::monospace(
                                                                                        10.0,
                                                                                    ),
                                                                                )
                                                                                .color(
                                                                                    theme::current().text_faint,
                                                                                ),
                                                                        )
                                                                        .truncate(),
                                                                    )
                                                                    .on_hover_text(cmd_str);
                                                                },
                                                            );

                                                            // Descrição
                                                            if desc_w > 0.0 {
                                                                let d_txt =
                                                                    if item.description.is_empty() {
                                                                        "-"
                                                                    } else {
                                                                        &item.description
                                                                    };
                                                                ui.allocate_ui_with_layout(
                                                                    vec2(desc_w, 22.0),
                                                                    Layout::left_to_right(
                                                                        Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.set_min_width(desc_w);
                                                                        ui.set_max_width(desc_w);
                                                                        ui.add(
                                                                            Label::new(
                                                                                RichText::new(
                                                                                    d_txt,
                                                                                )
                                                                                .size(11.0)
                                                                                .color(
                                                                                    theme::current().text_muted,
                                                                                ),
                                                                            )
                                                                            .truncate(),
                                                                        );
                                                                    },
                                                                );
                                                            }

                                                            // Desenvolvedor
                                                            let comp_txt = if item.company.is_empty()
                                                            {
                                                                "-"
                                                            } else {
                                                                &item.company
                                                            };
                                                            ui.allocate_ui_with_layout(
                                                                vec2(dev_w, 22.0),
                                                                Layout::left_to_right(
                                                                    Align::Center,
                                                                ),
                                                                |ui| {
                                                                    ui.set_min_width(dev_w);
                                                                    ui.set_max_width(dev_w);
                                                                    ui.add(
                                                                        Label::new(
                                                                            RichText::new(comp_txt)
                                                                                .size(11.0)
                                                                                .color(
                                                                                    theme::current().text_muted,
                                                                                ),
                                                                        )
                                                                        .truncate(),
                                                                    );
                                                                },
                                                            );

                                                            // Status: EM EXECUÇÃO / PARADO / INVÁLIDO
                                                            let (st_lbl, st_col) =
                                                                if item.is_invalid {
                                                                    ("INVÁLIDO", theme::ACCENT_RED)
                                                                } else if item.is_running {
                                                                    (
                                                                        "EM EXECUÇÃO",
                                                                        theme::ACCENT_EMERALD,
                                                                    )
                                                                } else {
                                                                    ("PARADO", theme::current().text_faint)
                                                                };
                                                            ui.allocate_ui_with_layout(
                                                                vec2(status_w, 22.0),
                                                                Layout::right_to_left(
                                                                    Align::Center,
                                                                ),
                                                                |ui| {
                                                                    ui.set_min_width(status_w);
                                                                    ui.set_max_width(status_w);
                                                                    ui.label(
                                                                        RichText::new(st_lbl)
                                                                            .font(FontId::monospace(
                                                                                9.5,
                                                                            ))
                                                                            .strong()
                                                                            .color(st_col),
                                                                    );
                                                                },
                                                            );
                                                        },
                                                    );
                                                });

                                            let r_rect = row_frame.response.rect;
                                            let click_rect = egui::Rect::from_min_max(
                                                egui::pos2((r_rect.left() + 30.0).min(r_rect.right()), r_rect.top()),
                                                r_rect.max,
                                            );
                                            let row_click = ui
                                                .interact(
                                                    click_rect,
                                                    ui.id().with(("startup_row_click", &item.id)),
                                                    Sense::click(),
                                                )
                                                .on_hover_cursor(CursorIcon::PointingHand);
                                            if row_click.clicked() || row_click.secondary_clicked()
                                            {
                                                self.selected_startup_id = Some(item.id.clone());
                                            }

                                            let item_clone = item.clone();
                                            row_click.context_menu(|ui| {
                                                ui.set_min_width(235.0);
                                                let toggle_lbl = if item_clone.disabled {
                                                    "Ativar inicialização automática"
                                                } else {
                                                    "Desativar inicialização automática"
                                                };
                                                if ui.button(toggle_lbl).clicked() {
                                                    self.spawn_toggle_startup(
                                                        item_clone.id.clone(),
                                                        !item_clone.disabled,
                                                    );
                                                    ui.close_menu();
                                                }

                                                ui.separator();

                                                ui.add_enabled_ui(item_clone.is_running, |ui| {
                                                    if ui.button("Eliminar processo").clicked() {
                                                        self.spawn_kill_startup(
                                                            item_clone.id.clone(),
                                                            item_clone.program_name.clone(),
                                                        );
                                                        ui.close_menu();
                                                    }
                                                });
                                                if ui.button("Executar processo").clicked() {
                                                    self.spawn_run_startup(
                                                        item_clone.id.clone(),
                                                        item_clone.program_name.clone(),
                                                    );
                                                    ui.close_menu();
                                                }

                                                ui.separator();

                                                ui.menu_button("Pesquisar no Google por", |ui| {
                                                    if ui.button(&item_clone.program_name).clicked()
                                                    {
                                                        Self::open_google_search(
                                                            &item_clone.program_name,
                                                        );
                                                        ui.close_menu();
                                                    }
                                                    if !item_clone.company.is_empty()
                                                        && ui.button(&item_clone.company).clicked()
                                                    {
                                                        Self::open_google_search(
                                                            &item_clone.company,
                                                        );
                                                        ui.close_menu();
                                                    }
                                                });

                                                if ui.button("Abrir local do arquivo").clicked() {
                                                    self.spawn_open_startup_location(
                                                        item_clone.id.clone(),
                                                    );
                                                    ui.close_menu();
                                                }

                                                let has_reg = item_clone.kind == "registry"
                                                    || item_clone.kind == "store";
                                                ui.add_enabled_ui(has_reg, |ui| {
                                                    if ui.button("Acessar chave do registro").clicked()
                                                    {
                                                        self.spawn_open_startup_registry(
                                                            item_clone.id.clone(),
                                                        );
                                                        ui.close_menu();
                                                    }
                                                });

                                                let copy_path =
                                                    if !item_clone.command_file_path.is_empty() {
                                                        item_clone.command_file_path.clone()
                                                    } else {
                                                        item_clone.command.clone()
                                                    };
                                                if ui.button("Copiar caminho do programa").clicked()
                                                {
                                                    ctx.copy_text(copy_path);
                                                    self.show_toast(
                                                        "Caminho copiado.",
                                                        false,
                                                    );
                                                    ui.close_menu();
                                                }

                                                ui.separator();

                                                if ui.button("Remover selecionado").clicked() {
                                                    self.spawn_delete_startup_ids(vec![
                                                        item_clone.id.clone(),
                                                    ]);
                                                    ui.close_menu();
                                                }
                                                let inv_ids = all_invalid_ids.clone();
                                                ui.add_enabled_ui(!inv_ids.is_empty(), |ui| {
                                                    if ui
                                                        .button(format!(
                                                            "Remover todos os inválidos ({})",
                                                            inv_ids.len()
                                                        ))
                                                        .clicked()
                                                    {
                                                        self.spawn_delete_startup_ids(inv_ids);
                                                        ui.close_menu();
                                                    }
                                                });
                                                let stop_ids = all_stopped_ids.clone();
                                                ui.add_enabled_ui(!stop_ids.is_empty(), |ui| {
                                                    if ui
                                                        .button(format!(
                                                            "Remover todos os parados ({})",
                                                            stop_ids.len()
                                                        ))
                                                        .clicked()
                                                    {
                                                        self.spawn_delete_startup_ids(stop_ids);
                                                        ui.close_menu();
                                                    }
                                                });
                                                let dis_ids = all_disabled_ids.clone();
                                                ui.add_enabled_ui(!dis_ids.is_empty(), |ui| {
                                                    if ui
                                                        .button(format!(
                                                            "Remover todos os desativados ({})",
                                                            dis_ids.len()
                                                        ))
                                                        .clicked()
                                                    {
                                                        self.spawn_delete_startup_ids(dis_ids);
                                                        ui.close_menu();
                                                    }
                                                });

                                                ui.separator();

                                                ui.add_enabled_ui(
                                                    !item_clone.command_file_path.is_empty(),
                                                    |ui| {
                                                        if ui.button("Propriedades...").clicked() {
                                                            self.spawn_open_file_properties(
                                                                item_clone
                                                                    .command_file_path
                                                                    .clone(),
                                                            );
                                                            ui.close_menu();
                                                        }
                                                    },
                                                );
                                                if ui.button("Abrir Serviços do Windows").clicked() {
                                                    self.spawn_open_services();
                                                    ui.close_menu();
                                                }
                                            });
                                        }
                                    }
                                });
                            });
                    }
                });
            });

        ui.add_space(6.0);

        // Bottom "Painel de descrição" matching the screenshot
        Frame::NONE
            .fill(theme::current().surface)
            .stroke(Stroke::new(1.0_f32, theme::current().border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(desc_panel_h - 16.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("PAINEL DE DESCRIÇÃO")
                            .font(FontId::monospace(9.5))
                            .color(theme::current().text_faint),
                    );
                    ui.add_space(2.0);
                    if let Some(ref sel) = selected_entry {
                        let st = if sel.is_invalid {
                            "Inválido (arquivo ausente)"
                        } else if sel.is_running {
                            "Em execução"
                        } else {
                            "Parado"
                        };
                        let desc_part = if sel.description.is_empty() {
                            String::new()
                        } else {
                            format!(" — {}", sel.description)
                        };
                        ui.add(
                            Label::new(
                                RichText::new(format!(
                                    "{}{} • Desenvolvedor: {} • Status: {} • Localização: {}",
                                    sel.program_name,
                                    desc_part,
                                    if sel.company.is_empty() {
                                        "Desconhecido"
                                    } else {
                                        &sel.company
                                    },
                                    st,
                                    sel.location_group
                                ))
                                .size(11.5)
                                .color(theme::current().text),
                            )
                            .truncate(),
                        );
                        ui.add(
                            Label::new(
                                RichText::new(if sel.full_long_name.is_empty() {
                                    &sel.command
                                } else {
                                    &sel.full_long_name
                                })
                                .font(FontId::monospace(10.0))
                                .color(theme::current().text_faint),
                            )
                            .truncate(),
                        );
                    } else {
                        ui.label(
                            RichText::new(
                                "Com o Gerenciador de Inicialização você ativa/desativa programas no boot, encerra ou executa processos, acessa a chave do Registro e remove entradas inválidas. Clique com o botão direito em qualquer item para mais opções.",
                            )
                            .size(11.5)
                            .color(theme::current().text_muted),
                        );
                    }
                });
            });
    }
}
