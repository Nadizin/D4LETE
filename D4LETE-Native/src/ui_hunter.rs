use crate::bridge::{AppEntry, HunterResolvedTarget};
use crate::hunter::{self, HunterRawKind, HunterTargetInfo};
use crate::{icons, theme, BgResult, D4leteApp, HunterViewMode, Section};
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Label, Layout,
    Margin, RichText, Sense, Stroke, StrokeKind, Vec2, ViewportCommand,
};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const RETICLE_SIZE: f32 = 68.0;
pub const RETICLE_WITH_PILL_W: f32 = 304.0;
pub const ACTION_MENU_W: f32 = 272.0;
pub const ACTION_MENU_H: f32 = 340.0;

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

    pub(crate) fn render_hunter_hud(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            match self.hunter_view {
                HunterViewMode::ActionMenu => {
                    self.switch_hunter_view(ctx, HunterViewMode::Reticle);
                }
                HunterViewMode::Reticle => {
                    self.exit_hunter_mode(ctx);
                }
            }
            return;
        }

        // Support drag-and-drop directly onto the tiny floating reticle
        let dropped_path: Option<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .first()
                .and_then(|f| f.path.as_ref().map(|p| p.to_string_lossy().to_string()))
        });
        if let Some(dp) = dropped_path {
            self.switch_hunter_view(ctx, HunterViewMode::ActionMenu);
            self.resolve_hunter_manual_path(&dp);
        }

        match self.hunter_view {
            HunterViewMode::Reticle => self.render_floating_reticle(ctx),
            HunterViewMode::ActionMenu => self.render_floating_action_menu(ctx),
        }
    }

    /// Revo-style floating crosshair: ONLY the crisp circular reticle when idle (68×68 transparent),
    /// plus a sleek live app-name pill right beside it while hovering over an app/window/shortcut.
    fn render_floating_reticle(&mut self, ctx: &egui::Context) {
        let t = theme::tokens_ctx(ctx);
        ctx.request_repaint_after(Duration::from_millis(32));

        let mut want_pill = self.hunter_dragging && self.hunter_target.is_some();

        // Active reticle aiming while LMB is held down
        if self.hunter_dragging && self.audit.is_none() {
            if hunter::is_left_mouse_down() {
                if let Some((px, py)) = hunter::get_cursor_pos() {
                    let ppp = ctx.pixels_per_point().max(1.0);
                    let lx = px as f32 / ppp - RETICLE_SIZE * 0.5;
                    let ly = py as f32 / ppp - RETICLE_SIZE * 0.5;
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(lx, ly)));
                }
                if self.hunter_last_poll.elapsed() >= Duration::from_millis(50) {
                    self.hunter_last_poll = Instant::now();
                    self.hunter_target = hunter::inspect_window_at_cursor().ok().flatten();
                }
                want_pill = self.hunter_target.is_some();
            } else {
                // Mouse released: lock target and open compact Revo-style action menu
                self.hunter_dragging = false;
                if let Some(latest) = hunter::inspect_window_at_cursor().ok().flatten() {
                    self.hunter_target = Some(latest);
                }
                if let Some(target) = self.hunter_target.clone() {
                    self.hunter_resolved = None;
                    self.resolve_hunter_raw_target(&target);
                    self.switch_hunter_view(ctx, HunterViewMode::ActionMenu);
                    return;
                }
                want_pill = false;
            }
        }

        // Dynamically size viewport between tiny 68×68 reticle and 304×68 reticle+name-pill
        let desired_w = if want_pill { RETICLE_WITH_PILL_W } else { RETICLE_SIZE };
        let cur_w = ctx.input(|i| i.screen_rect().width());
        if (cur_w - desired_w).abs() > 4.0 {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(desired_w, RETICLE_SIZE)));
        }

        let mut start_drag = false;
        let mut close_hunter = false;

        // Completely transparent central panel — NO window box around the reticle!
        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::TRANSPARENT).inner_margin(Margin::ZERO))
            .show(ctx, |ui| {
                let scope_rect = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(RETICLE_SIZE, RETICLE_SIZE));
                let resp = ui
                    .interact(scope_rect, Id::new("d4_revo_reticle"), Sense::click_and_drag())
                    .on_hover_cursor(if self.hunter_dragging {
                        CursorIcon::Crosshair
                    } else {
                        CursorIcon::Grab
                    });

                if resp.drag_started() || (resp.hovered() && ui.input(|i| i.pointer.primary_pressed())) {
                    start_drag = true;
                }

                // Right-click tiny menu on idle reticle
                resp.context_menu(|ui| {
                    ui.set_min_width(140.0);
                    if ui.button("Voltar ao D4LETE").clicked() {
                        close_hunter = true;
                        ui.close_menu();
                    }
                });

                // Paint crisp Revo-style circular crosshair ONLY
                let c = scope_rect.center();
                let time = ctx.input(|i| i.time) as f32;
                let pulse = (time * 4.0).sin() * 0.5 + 0.5;
                let p = ui.painter();

                let reticle_col = if self.hunter_dragging {
                    if let Some(ref target) = self.hunter_target {
                        if target.is_critical_system { t.warning } else { t.success }
                    } else {
                        t.accent_text
                    }
                } else if resp.hovered() {
                    t.accent_text
                } else {
                    t.accent
                };

                // Soft outer drop ring + dark glass core
                p.circle_filled(c, 28.0, Color32::from_black_alpha(65));
                let core_bg = if t.is_dark {
                    Color32::from_rgba_unmultiplied(15, 20, 28, 228)
                } else {
                    Color32::from_rgba_unmultiplied(250, 252, 255, 238)
                };
                p.circle_filled(c, 25.0, core_bg);
                p.circle_stroke(c, 25.0, Stroke::new(2.0, reticle_col));
                p.circle_stroke(c, 13.0, Stroke::new(1.1, reticle_col.gamma_multiply(0.75)));

                // 4 crosshair ticks
                let ts = Stroke::new(1.8, reticle_col);
                p.line_segment([pos2(c.x, c.y - 29.0), pos2(c.x, c.y - 7.0)], ts);
                p.line_segment([pos2(c.x, c.y + 7.0), pos2(c.x, c.y + 29.0)], ts);
                p.line_segment([pos2(c.x - 29.0, c.y), pos2(c.x - 7.0, c.y)], ts);
                p.line_segment([pos2(c.x + 7.0, c.y), pos2(c.x + 29.0, c.y)], ts);

                // Bullseye dot
                let dot_r = if self.hunter_dragging { 2.4 + pulse * 0.9 } else { 2.4 };
                p.circle_filled(c, dot_r, reticle_col);

                // Floating live target name pill next to reticle when hovering an app
                if want_pill {
                    if let Some(ref target) = self.hunter_target {
                        let (title, sub) = target_display_labels(target);
                        let pill_rect = egui::Rect::from_min_size(
                            pos2(RETICLE_SIZE + 4.0, 12.0),
                            vec2(RETICLE_WITH_PILL_W - RETICLE_SIZE - 10.0, 44.0),
                        );
                        p.rect_filled(
                            pill_rect.translate(vec2(0.0, 2.0)),
                            CornerRadius::same(10),
                            Color32::from_black_alpha(75),
                        );
                        p.rect(
                            pill_rect,
                            CornerRadius::same(10),
                            if t.is_dark {
                                Color32::from_rgba_unmultiplied(20, 26, 36, 245)
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 248)
                            },
                            Stroke::new(1.2, reticle_col.gamma_multiply(0.85)),
                            StrokeKind::Inside,
                        );
                        p.text(
                            pos2(pill_rect.left() + 12.0, pill_rect.top() + 14.0),
                            Align2::LEFT_CENTER,
                            truncate_chars(&title, 26),
                            FontId::new(12.5, theme::semibold_family()),
                            t.text,
                        );
                        p.text(
                            pos2(pill_rect.left() + 12.0, pill_rect.top() + 30.0),
                            Align2::LEFT_CENTER,
                            truncate_chars(&sub, 30),
                            FontId::proportional(10.5),
                            t.text_muted,
                        );
                    }
                }
            });

        if start_drag {
            self.hunter_dragging = true;
            self.hunter_target = None;
            self.hunter_last_poll = Instant::now() - Duration::from_millis(100);
        }
        if close_hunter {
            self.exit_hunter_mode(ctx);
        }
    }

    /// Revo Uninstaller-style compact floating action popup menu.
    fn render_floating_action_menu(&mut self, ctx: &egui::Context) {
        let t = theme::tokens_ctx(ctx);
        if self.hunter_resolving {
            ctx.request_repaint_after(Duration::from_millis(60));
        }

        let mut go_reticle = false;
        let mut go_back = false;
        let mut pending_act: Option<HunterUiAction> = None;

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::TRANSPARENT).inner_margin(Margin::same(4)))
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(t.surface)
                    .stroke(Stroke::new(1.2, t.border_strong))
                    .corner_radius(CornerRadius::same(10))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 16,
                        spread: 0,
                        color: Color32::from_black_alpha(if t.is_dark { 140 } else { 52 }),
                    })
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        // Compact draggable header showing app name & icon
                        let (hdr_title, hdr_sub, icon_b64, icon_key) =
                            if let Some(ref res) = self.hunter_resolved {
                                let title = if res.display_title.is_empty() {
                                    "Alvo Selecionado".to_string()
                                } else {
                                    res.display_title.clone()
                                };
                                let sub = match res.origin_kind.as_str() {
                                    "shortcut_lnk" => "Atalho .lnk".to_string(),
                                    "shortcut_url" => "Atalho .url".to_string(),
                                    "folder" => "Pasta".to_string(),
                                    _ => {
                                        if !res.company_name.is_empty() {
                                            res.company_name.clone()
                                        } else {
                                            "Programa / Janela".to_string()
                                        }
                                    }
                                };
                                (title, sub, res.icon_base64.clone(), format!("h_{}", res.target_path))
                            } else if let Some(ref tgt) = self.hunter_target {
                                let (a, b) = target_display_labels(tgt);
                                (a, b, None, String::new())
                            } else {
                                ("Identificando...".to_string(), String::new(), None, String::new())
                            };

                        let tex = if !icon_key.is_empty() {
                            self.get_or_load_icon(ctx, &icon_key, &icon_b64)
                        } else {
                            None
                        };

                        ui.horizontal(|ui| {
                            if let Some(tx) = tex {
                                ui.image((tx.id(), Vec2::splat(26.0)));
                            } else {
                                crate::ui_widgets::monogram_tile(ui, &hdr_title, 26.0, false);
                            }
                            let drag_w = (ui.available_width() - 26.0).max(80.0);
                            let drag_resp = ui
                                .allocate_ui(vec2(drag_w, 30.0), |ui| {
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        ui.add(
                                            Label::new(
                                                RichText::new(&hdr_title)
                                                    .font(FontId::new(12.5, theme::semibold_family()))
                                                    .color(t.text),
                                            )
                                            .truncate(),
                                        );
                                        if !hdr_sub.is_empty() {
                                            ui.add(
                                                Label::new(
                                                    RichText::new(&hdr_sub)
                                                        .size(10.5)
                                                        .color(t.text_muted),
                                                )
                                                .truncate(),
                                            );
                                        }
                                    });
                                })
                                .response
                                .interact(Sense::click_and_drag())
                                .on_hover_cursor(CursorIcon::Grab);
                            if drag_resp.drag_started() {
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if theme::icon_button(ui, vec2(22.0, 22.0), true, |p, r, c| {
                                    icons::draw_close_x(p, r, c);
                                })
                                .on_hover_text("Voltar para a mirinha (Esc)")
                                .clicked()
                                {
                                    go_reticle = true;
                                }
                            });
                        });

                        ui.add_space(6.0);
                        let (div, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                        ui.painter().rect_filled(div, CornerRadius::ZERO, t.divider);
                        ui.add_space(4.0);

                        if self.hunter_resolving {
                            ui.horizontal(|ui| {
                                ui.add_space(4.0);
                                ui.spinner();
                                ui.label(
                                    RichText::new("Identificando opções...")
                                        .size(11.5)
                                        .color(t.text_muted),
                                );
                            });
                            ui.add_space(4.0);
                        } else if let Some(res) = self.hunter_resolved.clone() {
                            if let Some(app) = res.matched_app.clone() {
                                if menu_row(ui, "Desinstalar", t.danger, |p, r, c| icons::draw_trash(p, r, c)) {
                                    pending_act = Some(HunterUiAction::UninstallApp(app.clone(), false));
                                }
                                if menu_row(ui, "Desinstalar Silenciosamente", t.text, |p, r, c| icons::draw_bolt(p, r, c)) {
                                    pending_act = Some(HunterUiAction::UninstallApp(app.clone(), true));
                                }
                                if menu_row(ui, "Varrer Sobras", t.text, |p, r, c| icons::draw_spark(p, r, c)) {
                                    pending_act = Some(HunterUiAction::ScanAppJunk(app));
                                }
                            } else if res.can_clean_folder && !res.install_dir.is_empty() {
                                if menu_row(ui, "Limpar Pasta e Registros", t.warning, |p, r, c| icons::draw_trash(p, r, c)) {
                                    pending_act = Some(HunterUiAction::CleanFolder(res.install_dir.clone()));
                                }
                            }

                            if let Some(proc_info) = res.running_processes.first() {
                                let is_crit = self
                                    .hunter_target
                                    .as_ref()
                                    .is_some_and(|tg| tg.is_critical_system);
                                if !is_crit
                                    && menu_row(
                                        ui,
                                        &format!("Encerrar Processo ({})", proc_info.name),
                                        t.warning,
                                        |p, r, c| icons::draw_close_x(p, r, c),
                                    )
                                {
                                    pending_act = Some(HunterUiAction::KillProcess(
                                        proc_info.pid,
                                        proc_info.name.clone(),
                                    ));
                                }
                            }

                            if let Some(st) = res.startup_entries.first() {
                                if menu_row(
                                    ui,
                                    "Remover da Inicialização",
                                    t.text,
                                    |p, r, c| icons::draw_bolt(p, r, c),
                                ) {
                                    pending_act = Some(HunterUiAction::DeleteStartup(st.id.clone()));
                                }
                            }

                            if !res.shortcut_path.is_empty()
                                && menu_row(ui, "Excluir Atalho", t.text, |p, r, c| icons::draw_shortcut(p, r, c))
                            {
                                pending_act = Some(HunterUiAction::DeleteShortcut(res.shortcut_path.clone()));
                            }

                            let open_path = if !res.target_path.is_empty() {
                                res.target_path.clone()
                            } else if !res.install_dir.is_empty() {
                                res.install_dir.clone()
                            } else {
                                res.shortcut_path.clone()
                            };
                            if !open_path.is_empty() {
                                if menu_row(ui, "Abrir Local do Arquivo", t.text, |p, r, c| icons::draw_folder(p, r, c)) {
                                    pending_act = Some(HunterUiAction::OpenExplorer(open_path.clone()));
                                }
                                if menu_row(ui, "Copiar Caminho", t.text_muted, |p, r, c| icons::draw_copy(p, r, c)) {
                                    pending_act = Some(HunterUiAction::CopyText(open_path));
                                }
                            }
                        }

                        ui.add_space(3.0);
                        let (div2, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                        ui.painter().rect_filled(div2, CornerRadius::ZERO, t.divider);
                        ui.add_space(3.0);

                        if menu_row(ui, "Nova Mira", t.accent_text, |p, r, c| icons::draw_crosshair(p, r, c)) {
                            go_reticle = true;
                        }
                        if menu_row(ui, "Voltar ao D4LETE", t.text_muted, |p, r, c| icons::draw_grid(p, r, c)) {
                            go_back = true;
                        }
                    });
            });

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

fn target_display_labels(target: &HunterTargetInfo) -> (String, String) {
    match target.kind {
        HunterRawKind::DesktopIcon => {
            let name = target
                .desktop_icon_name
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("Atalho")
                .to_string();
            (name, "Ícone da Área de Trabalho".to_string())
        }
        HunterRawKind::Window => {
            let title = if !target.window_title.trim().is_empty() {
                target.window_title.trim().to_string()
            } else if !target.process_name.trim().is_empty() {
                target.process_name.trim().to_string()
            } else {
                "Janela".to_string()
            };
            let sub = if !target.process_name.trim().is_empty() {
                format!("{}.exe · PID {}", target.process_name, target.pid)
            } else {
                format!("PID {}", target.pid)
            };
            (title, sub)
        }
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", head.trim_end())
    } else {
        head
    }
}

fn menu_row(
    ui: &mut egui::Ui,
    label: &str,
    fg_color: Color32,
    draw_icon: impl FnOnce(&egui::Painter, egui::Rect, Color32),
) -> bool {
    let t = theme::tokens(ui);
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 27.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        if resp.is_pointer_button_down_on() {
            ui.painter().rect_filled(rect, CornerRadius::same(5), t.pressed);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(5), t.hover);
        }
        let ir = egui::Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(13.0, 13.0));
        draw_icon(ui.painter(), ir, fg_color);
        ui.painter().text(
            pos2(rect.left() + 29.0, rect.center().y),
            Align2::LEFT_CENTER,
            truncate_chars(label, 28),
            FontId::new(12.0, egui::FontFamily::Proportional),
            if resp.hovered() { t.text } else { fg_color },
        );
    }
    resp.clicked()
}
