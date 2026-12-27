use crate::bridge::AppEntry;
use crate::state::{effective_size, UninstallHistoryStore};
use crate::theme::{self, ThemeMode};
use crate::ui_widgets::{nav_tab, painted_pill, window_controls, WindowAction, TITLEBAR_HEIGHT};
use crate::{icons, D4leteApp, Section};
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Label, Layout,
    Margin, Order, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportCommand,
};
use std::collections::HashMap;

impl D4leteApp {
    pub(crate) fn render_titlebar(&mut self, ctx: &egui::Context) {
        let t = theme::tokens_ctx(ctx);
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let hidden_count = self.app_meta.hidden_count();

        egui::TopBottomPanel::top("d4_titlebar")
            .exact_height(TITLEBAR_HEIGHT)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(t.bg_panel).inner_margin(Margin::ZERO))
            .show(ctx, |ui| {
                // Bottom hairline
                let bar_rect = ui.max_rect();
                ui.painter().line_segment(
                    [pos2(bar_rect.left(), bar_rect.bottom() - 0.5), pos2(bar_rect.right(), bar_rect.bottom() - 0.5)],
                    Stroke::new(1.0, t.border),
                );

                ui.horizontal(|ui| {
                    ui.set_height(TITLEBAR_HEIGHT);
                    ui.add_space(12.0);

                    // Brand logo + name + version
                    if let Some(ref tex) = self.brand_icon {
                        ui.image((tex.id(), egui::Vec2::splat(20.0)));
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("D4LETE")
                            .font(FontId::new(13.5, theme::semibold_family()))
                            .color(t.text),
                    );
                    ui.label(
                        RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                            .font(FontId::new(10.5, egui::FontFamily::Monospace))
                            .color(t.text_faint),
                    );
                    if self.is_elevated {
                        ui.add_space(4.0);
                        painted_pill(
                            ui,
                            "ADMIN",
                            t.badge_signed_bg,
                            t.badge_signed_border,
                            t.badge_signed_fg,
                            "Executando com privilégios de Administrador.",
                        );
                    }

                    ui.add_space(8.0);
                    let (sep, _) = ui.allocate_exact_size(vec2(1.0, 20.0), Sense::hover());
                    ui.painter().rect_filled(sep, CornerRadius::ZERO, t.border);
                    ui.add_space(6.0);

                    // Clean horizontal RBU-style navigation tabs
                    let tabs = [
                        (Section::Programs, "Programas", None, "Gerenciar e desinstalar programas"),
                        (Section::Startup, "Inicialização", None, "Itens de boot, tarefas e serviços"),
                        (Section::WinCleaner, "Limpeza", None, "Limpar arquivos temporários e caches do Windows"),
                        (Section::Browsers, "Navegadores", None, "Limpar cache e dados de navegadores"),
                        (Section::Hidden, "Ocultos", if hidden_count > 0 { Some(hidden_count) } else { None }, "Aplicativos ocultos da lista principal"),
                        (Section::Tools, "Ferramentas", None, "Pastas órfãs, presets, exportação e análise manual"),
                    ];
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (sec, label, badge, tip) in tabs {
                        if nav_tab(ui, self.section == sec, label, badge, tip).clicked() {
                            self.section = sec;
                            if sec == Section::Startup && self.startup_items.is_empty() && !self.startup_loading {
                                self.refresh_startup();
                            }
                            if sec == Section::WinCleaner && self.win_items.is_empty() && !self.win_scanning {
                                self.start_win_scan();
                            }
                            if sec == Section::Browsers && self.browser_items.is_empty() && !self.browser_scanning {
                                self.start_browser_scan();
                            }
                        }
                    }

                    // Right controls: window buttons + settings + history + theme + admin
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;

                        if let Some(action) = window_controls(ui, is_max) {
                            match action {
                                WindowAction::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                                WindowAction::ToggleMaximize => ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max)),
                                WindowAction::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
                            }
                        }

                        ui.add_space(4.0);

                        // Settings gear button
                        let gear_active = self.section == Section::Settings;
                        if crate::ui_widgets::icon_action_button(
                            ui, 28.0, true, gear_active, "Configurações",
                            |p, r, c| icons::draw_sliders(p, r, c),
                        )
                        .clicked()
                        {
                            self.section = if gear_active { Section::Programs } else { Section::Settings };
                        }

                        // History clock button
                        if crate::ui_widgets::icon_action_button(
                            ui, 28.0, true, self.history_modal_open, "Histórico de Desinstalações",
                            |p, r, c| {
                                let ct = r.center();
                                let rad = r.width().min(r.height()) * 0.44;
                                let st = Stroke::new(1.3, c);
                                p.circle_stroke(ct, rad, st);
                                p.line_segment([ct, pos2(ct.x, ct.y - rad * 0.55)], st);
                                p.line_segment([ct, pos2(ct.x + rad * 0.45, ct.y + rad * 0.15)], st);
                            },
                        )
                        .clicked()
                        {
                            self.history_modal_open = !self.history_modal_open;
                        }

                        // Theme dropdown switcher
                        egui::ComboBox::from_id_salt("d4_theme_combo")
                            .width(86.0)
                            .selected_text(self.config.theme_mode.label())
                            .show_ui(ui, |ui| {
                                for mode in [
                                    ThemeMode::Obsidian,
                                    ThemeMode::Graphite,
                                    ThemeMode::SilverLight,
                                    ThemeMode::System,
                                ] {
                                    if ui
                                        .selectable_value(&mut self.config.theme_mode, mode, mode.full_label())
                                        .changed()
                                    {
                                        theme::apply_theme(ctx, mode);
                                        self.config.save();
                                    }
                                }
                            });

                        // D4LETE-signature compact Mirinha trigger in titlebar
                        let mira_btn = ui
                            .scope(|ui| {
                                let (rect, resp) = ui.allocate_exact_size(vec2(86.0, 26.0), Sense::click());
                                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                                let bg = if resp.is_pointer_button_down_on() {
                                    t.pressed
                                } else if resp.hovered() {
                                    t.hover
                                } else {
                                    t.surface
                                };
                                let br = if resp.hovered() { t.control_border_hover } else { t.border_strong };
                                ui.painter().rect(rect, CornerRadius::same(7), bg, Stroke::new(1.0, br), StrokeKind::Inside);
                                let ic = Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(13.0, 13.0));
                                icons::draw_crosshair(ui.painter(), ic, t.success);
                                ui.painter().text(
                                    pos2(rect.left() + 26.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    "Mirinha",
                                    FontId::new(11.5, theme::semibold_family()),
                                    t.text,
                                );
                                resp
                            })
                            .inner
                            .on_hover_text("Ativa a mira flutuante compacta (estilo Revo) para apontar janelas e atalhos.");
                        if mira_btn.clicked() {
                            self.enter_hunter_mode(ctx);
                        }
                        mira_btn.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Ativar Mirinha")
                        });

                        // Restart as admin CTA (only when not elevated)
                        if !self.is_elevated {
                            let btn = egui::Button::new(
                                RichText::new("Admin")
                                    .size(11.0)
                                    .color(t.text_muted),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, t.border_strong))
                            .min_size(vec2(0.0, 26.0))
                            .corner_radius(CornerRadius::same(6));
                            if ui
                                .add(btn)
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Reiniciar como Administrador (UAC) para remover chaves em HKLM e criar pontos de restauração.")
                                .clicked()
                            {
                                if crate::relaunch_elevated() {
                                    ctx.send_viewport_cmd(ViewportCommand::Close);
                                } else {
                                    self.show_toast("Não foi possível reiniciar como Administrador.", true);
                                }
                            }
                        }

                        // Remaining empty space acts as window drag bar
                        let drag_rect = ui.available_rect_before_wrap();
                        if drag_rect.width() > 10.0 {
                            let drag_resp = ui.interact(
                                drag_rect,
                                Id::new("d4_titlebar_drag"),
                                Sense::click_and_drag(),
                            );
                            if drag_resp.drag_started() {
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                            if drag_resp.double_clicked() {
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                            }
                        }
                    });
                });
            });
    }

    pub(crate) fn render_status_bar(&mut self, ctx: &egui::Context, shown_count: usize, shown_bytes: i64) {
        let t = theme::tokens_ctx(ctx);
        let total = self.apps.len();

        egui::TopBottomPanel::bottom("d4_status_bar")
            .exact_height(26.0)
            .show_separator_line(false)
            .frame(Frame::NONE.fill(t.bg_panel).inner_margin(Margin::symmetric(12, 0)))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                ui.painter().line_segment(
                    [pos2(r.left(), r.top() + 0.5), pos2(r.right(), r.top() + 0.5)],
                    Stroke::new(1.0, t.border),
                );
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} exibidos ({}) · {} total",
                            shown_count,
                            theme::format_bytes(shown_bytes),
                            total
                        ))
                        .size(11.0)
                        .color(t.text_muted),
                    );
                    if self.enriching_signatures || self.enriching_sizes {
                        ui.add_space(8.0);
                        ui.spinner();
                        let msg = if self.enriching_signatures {
                            "Verificando assinaturas..."
                        } else {
                            "Calculando tamanhos..."
                        };
                        ui.label(RichText::new(msg).size(10.5).color(t.text_faint));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(
                            RichText::new("F5 atualizar · Ctrl+F buscar")
                                .size(10.5)
                                .color(t.text_faint),
                        );
                        let status_err = self.apps_error.is_some();
                        ui.label(
                            RichText::new(if self.apps_loading {
                                "Escaneando..."
                            } else if status_err {
                                "Erro ao carregar"
                            } else {
                                "Pronto"
                            })
                            .size(11.0)
                            .color(if self.apps_loading {
                                t.accent_text
                            } else if status_err {
                                t.danger
                            } else {
                                t.success
                            }),
                        );
                        ui.label(RichText::new("·").color(t.text_faint));

                        // Interactive live status pills (matching RBU)
                        if status_toggle_pill(ui, "Admin", self.is_elevated, t.badge_signed_bg, t.badge_signed_border, t.badge_signed_fg)
                            .on_hover_text(if self.is_elevated { "Rodando como Administrador" } else { "Rodando sem elevação — clique para reiniciar como admin" })
                            .clicked()
                            && !self.is_elevated
                        {
                            if crate::relaunch_elevated() {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }
                        }

                        if status_toggle_pill(ui, "Restauração", self.config.auto_restore_point, t.accent_soft, t.accent_border, t.accent_text)
                            .on_hover_text("Alternar criação automática de Ponto de Restauração.")
                            .clicked()
                        {
                            self.config.auto_restore_point = !self.config.auto_restore_point;
                            self.config.save();
                        }

                        if status_toggle_pill(ui, "Silencioso", self.config.default_silent, t.accent_soft, t.accent_border, t.accent_text)
                            .on_hover_text("Alternar modo silencioso padrão.")
                            .clicked()
                        {
                            self.config.default_silent = !self.config.default_silent;
                            self.config.save();
                        }
                    });
                });
            });
    }

    pub(crate) fn render_selected_popover(&mut self, ctx: &egui::Context, anchor: Rect) {
        if !self.selected_popover_open || self.selected_apps.is_empty() {
            self.selected_popover_open = false;
            return;
        }
        let t = theme::tokens_ctx(ctx);
        let pos = pos2(anchor.left(), anchor.bottom() + 4.0);
        let mut to_remove: Option<String> = None;
        let mut clear_all = false;
        let mut close_pop = false;

        let selected_list: Vec<AppEntry> = self
            .apps
            .iter()
            .filter(|a| self.selected_apps.contains(&a.id))
            .cloned()
            .collect();
        let total_sz: i64 = selected_list
            .iter()
            .map(|a| effective_size(a, &self.extra_sizes).max(0))
            .sum();
        let extra_sizes_ref = &self.extra_sizes;
        let mut uninstall_all = false;

        let area_resp = egui::Area::new(Id::new("d4_selected_popover"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(t.raised)
                    .stroke(Stroke::new(1.0, t.border_strong))
                    .corner_radius(CornerRadius::same(8))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 0,
                        color: Color32::from_black_alpha(if t.is_dark { 130 } else { 42 }),
                    })
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(300.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("{} selecionados", selected_list.len()))
                                    .font(FontId::new(12.5, theme::semibold_family()))
                                    .color(t.text),
                            );
                            ui.label(
                                RichText::new(format!("· {}", theme::format_bytes(total_sz)))
                                    .size(11.5)
                                    .color(t.text_muted),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if theme::icon_button(ui, vec2(20.0, 20.0), false, |p, r, c| {
                                    icons::draw_close_x(p, r, c);
                                })
                                .clicked()
                                {
                                    close_pop = true;
                                }
                            });
                        });
                        ui.add_space(6.0);
                        theme::labeled_checkbox(
                            ui,
                            &mut self.filters.only_selected,
                            "Mostrar apenas selecionados na tabela",
                        );
                        ui.add_space(6.0);
                        ScrollArea::vertical()
                            .id_salt("d4_selected_pop_scroll")
                            .max_height(210.0)
                            .show(ui, |ui| {
                                for app in &selected_list {
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            Label::new(
                                                RichText::new(&app.display_name)
                                                    .size(12.0)
                                                    .color(t.text),
                                            )
                                            .truncate(),
                                        );
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if theme::icon_button(ui, vec2(18.0, 18.0), true, |p, r, c| {
                                                icons::draw_close_x(p, r, c);
                                            })
                                            .on_hover_text("Remover da seleção")
                                            .clicked()
                                            {
                                                to_remove = Some(app.id.clone());
                                            }
                                            ui.label(
                                                RichText::new(theme::format_bytes(effective_size(app, extra_sizes_ref)))
                                                    .size(10.5)
                                                    .color(t.text_faint),
                                            );
                                        });
                                    });
                                }
                            });
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if theme::secondary_button(ui, "Limpar seleção").clicked() {
                                clear_all = true;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if theme::primary_button(ui, "Desinstalar todos").clicked() {
                                    uninstall_all = true;
                                    close_pop = true;
                                }
                            });
                        });
                    });
            });

        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                if !area_resp.response.rect.contains(p) && !anchor.contains(p) {
                    close_pop = true;
                }
            }
        }
        if uninstall_all {
            self.open_uninstall_modal(selected_list, self.config.default_silent, self.config.default_clean_junk);
        }
        if let Some(id) = to_remove {
            self.selected_apps.remove(&id);
        }
        if clear_all {
            self.selected_apps.clear();
            self.filters.only_selected = false;
            close_pop = true;
        }
        if close_pop {
            self.selected_popover_open = false;
        }
    }

    pub(crate) fn render_history_modal(&mut self, ctx: &egui::Context) {
        if !self.history_modal_open {
            return;
        }
        let t = theme::tokens_ctx(ctx);
        let mut close = false;
        let mut clear = false;

        egui::Area::new(Id::new("d4_history_backdrop"))
            .order(Order::Middle)
            .fixed_pos(pos2(0.0, 0.0))
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                ui.painter().rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(if t.is_dark { 150 } else { 70 }));
                ui.allocate_rect(screen, Sense::click());
            });

        egui::Area::new(Id::new("d4_history_card"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(t.surface)
                    .stroke(Stroke::new(1.0, t.border_strong))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(18))
                    .show(ui, |ui| {
                        ui.set_width(640.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Histórico de Desinstalações")
                                        .font(FontId::new(16.0, theme::semibold_family()))
                                        .color(t.text),
                                );
                                let reclaimed = self.history.total_reclaimed_bytes();
                                ui.label(
                                    RichText::new(format!(
                                        "{} registro(s) · {} recuperados no total",
                                        self.history.entries.len(),
                                        theme::format_bytes(reclaimed)
                                    ))
                                    .size(11.5)
                                    .color(t.text_muted),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if theme::icon_button(ui, vec2(26.0, 26.0), false, |p, r, c| {
                                    icons::draw_close_x(p, r, c);
                                })
                                .clicked()
                                {
                                    close = true;
                                }
                            });
                        });
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);

                        if self.history.entries.is_empty() {
                            ui.vertical_centered(|ui| {
                                ui.add_space(28.0);
                                ui.label(
                                    RichText::new("Nenhuma desinstalação registrada ainda.")
                                        .size(12.5)
                                        .color(t.text_muted),
                                );
                                ui.add_space(28.0);
                            });
                        } else {
                            ScrollArea::vertical()
                                .id_salt("d4_history_scroll")
                                .max_height(340.0)
                                .show(ui, |ui| {
                                    for e in &self.history.entries {
                                        Frame::NONE
                                            .fill(t.surface_subtle)
                                            .stroke(Stroke::new(1.0, t.border))
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(Margin::symmetric(10, 7))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    ui.vertical(|ui| {
                                                        ui.label(
                                                            RichText::new(&e.app_name)
                                                                .font(FontId::new(12.0, theme::semibold_family()))
                                                                .color(t.text),
                                                        );
                                                        ui.label(
                                                            RichText::new(format!("{} · {} · {}", e.timestamp, e.mode, e.source))
                                                                .size(10.5)
                                                                .color(t.text_faint),
                                                        );
                                                    });
                                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                        painted_pill(
                                                            ui,
                                                            if e.success { "Concluído" } else { "Falhou" },
                                                            if e.success { t.badge_signed_bg } else { t.badge_invalid_bg },
                                                            if e.success { t.badge_signed_border } else { t.badge_invalid_border },
                                                            if e.success { t.badge_signed_fg } else { t.badge_invalid_fg },
                                                            "",
                                                        );
                                                        ui.label(
                                                            RichText::new(theme::format_bytes(e.size_bytes))
                                                                .size(11.5)
                                                                .color(t.text_muted),
                                                        );
                                                    });
                                                });
                                            });
                                        ui.add_space(4.0);
                                    }
                                });
                        }

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if !self.history.entries.is_empty() && theme::danger_button(ui, "Limpar histórico").clicked() {
                                clear = true;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if theme::secondary_button(ui, "Fechar").clicked() {
                                    close = true;
                                }
                            });
                        });
                    });
            });

        if clear {
            self.history.clear();
        }
        if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.history_modal_open = false;
        }
        let _ = (UninstallHistoryStore::load, HashMap::<String, i64>::new);
    }
}

fn status_toggle_pill(
    ui: &mut Ui,
    text: &str,
    active: bool,
    active_bg: Color32,
    active_border: Color32,
    active_fg: Color32,
) -> egui::Response {
    let t = theme::tokens(ui);
    let (bg, border, fg) = if active {
        (active_bg, active_border, active_fg)
    } else {
        (t.sunken, t.border, t.text_faint)
    };
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        FontId::new(10.0, theme::semibold_family()),
        fg,
    );
    let w = (galley.size().x + 12.0).ceil();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 18.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    ui.painter().rect(rect, CornerRadius::same(9), bg, Stroke::new(1.0, border), StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    crate::ui_widgets::focus_ring(ui, &resp, 9);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    resp
}
