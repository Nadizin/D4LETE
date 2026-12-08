use egui::{
    pos2, vec2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, Rect,
    ResizeDirection, Sense, Stroke, StrokeKind, Style, ViewportCommand, Visuals,
};
use std::sync::Arc;

pub const BG_OBSIDIAN: Color32 = Color32::from_rgb(6, 6, 8);
pub const BG_PANEL: Color32 = Color32::from_rgb(11, 11, 14);
pub const BG_CARD: Color32 = Color32::from_rgb(16, 16, 20);
pub const BG_SELECTED: Color32 = Color32::from_rgb(30, 30, 38);

pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(30, 30, 36);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(64, 64, 78);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(245, 245, 248);
pub const TEXT_SILVER: Color32 = Color32::from_rgb(176, 176, 188);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(116, 116, 130);

pub const ACCENT_WHITE: Color32 = Color32::from_rgb(244, 244, 248);
pub const ACCENT_EMERALD: Color32 = Color32::from_rgb(52, 211, 153);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(251, 191, 36);
pub const ACCENT_RED: Color32 = Color32::from_rgb(248, 113, 113);
pub const ACCENT_SKY: Color32 = Color32::from_rgb(96, 165, 250);

pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    if let Ok(segoe_bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts.font_data.insert(
            "segoe_ui".to_owned(),
            Arc::new(FontData::from_owned(segoe_bytes)),
        );
        if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
            prop.insert(0, "segoe_ui".to_owned());
        }
    }

    if let Ok(consola_bytes) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts.font_data.insert(
            "consolas".to_owned(),
            Arc::new(FontData::from_owned(consola_bytes)),
        );
        if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
            mono.insert(0, "consolas".to_owned());
        }
    }

    ctx.set_fonts(fonts);
}

pub fn apply_obsidian_theme(ctx: &egui::Context) {
    configure_fonts(ctx);

    let mut style = Style::default();
    let mut visuals = Visuals::dark();

    visuals.panel_fill = BG_OBSIDIAN;
    visuals.window_fill = BG_PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(4, 4, 5);
    visuals.faint_bg_color = BG_CARD;
    visuals.code_bg_color = Color32::from_rgb(14, 14, 18);

    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.window_corner_radius = CornerRadius::same(12);

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.weak_bg_fill = BG_CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SILVER);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(20, 20, 25);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(18, 18, 22);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(32, 32, 40);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(28, 28, 35);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = Color32::from_rgb(44, 44, 54);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(40, 40, 48);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_WHITE);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 34);
    visuals.selection.stroke =
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 110));

    style.visuals = visuals;
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.button_padding = vec2(12.0, 7.0);
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.handle_min_length = 28.0;
    style.spacing.tooltip_width = 250.0;
    style.interaction.tooltip_delay = 0.75;
    style.interaction.show_tooltips_only_when_still = true;

    ctx.set_style(style);
}

/// Interactive 8-edge/corner resize border for frameless window.
pub fn handle_frameless_resize(ctx: &egui::Context, enabled: bool) {
    if !enabled {
        return;
    }
    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_max {
        return;
    }

    let screen = ctx.screen_rect();
    let border = 5.0_f32;
    let corner = 10.0_f32;

    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };

    let left = pos.x <= screen.left() + corner;
    let right = pos.x >= screen.right() - corner;
    let top = pos.y <= screen.top() + corner;
    let bottom = pos.y >= screen.bottom() - corner;

    let on_left = pos.x <= screen.left() + border;
    let on_right = pos.x >= screen.right() - border;
    let on_top = pos.y <= screen.top() + border;
    let on_bottom = pos.y >= screen.bottom() - border;

    let dir = if left && top && (on_left || on_top) {
        Some((ResizeDirection::NorthWest, CursorIcon::ResizeNwSe))
    } else if right && top && (on_right || on_top) {
        Some((ResizeDirection::NorthEast, CursorIcon::ResizeNeSw))
    } else if left && bottom && (on_left || on_bottom) {
        Some((ResizeDirection::SouthWest, CursorIcon::ResizeNeSw))
    } else if right && bottom && (on_right || on_bottom) {
        Some((ResizeDirection::SouthEast, CursorIcon::ResizeNwSe))
    } else if on_left {
        Some((ResizeDirection::West, CursorIcon::ResizeHorizontal))
    } else if on_right {
        Some((ResizeDirection::East, CursorIcon::ResizeHorizontal))
    } else if on_top {
        Some((ResizeDirection::North, CursorIcon::ResizeVertical))
    } else if on_bottom {
        Some((ResizeDirection::South, CursorIcon::ResizeVertical))
    } else {
        None
    };

    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(resize_dir));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Unchecked,
    Indeterminate,
    Checked,
}

/// Crisp high-contrast obsidian/white checkbox with vector checkmark.
pub fn tri_checkbox(ui: &mut egui::Ui, state: CheckState) -> egui::Response {
    let size = vec2(17.0, 17.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let (bg, border) = match state {
            CheckState::Checked | CheckState::Indeterminate => (ACCENT_WHITE, Color32::WHITE),
            CheckState::Unchecked => (
                if hovered {
                    Color32::from_rgb(32, 32, 42)
                } else {
                    Color32::from_rgb(18, 18, 24)
                },
                if hovered { TEXT_PRIMARY } else { BORDER_STRONG },
            ),
        };

        ui.painter().rect(
            rect,
            CornerRadius::same(4),
            bg,
            Stroke::new(1.25_f32, border),
            StrokeKind::Inside,
        );

        let p = ui.painter();
        match state {
            CheckState::Checked => {
                let p1 = pos2(rect.left() + 3.8, rect.center().y + 0.3);
                let p2 = pos2(rect.left() + 7.2, rect.bottom() - 4.0);
                let p3 = pos2(rect.right() - 3.6, rect.top() + 4.2);
                p.line_segment([p1, p2], Stroke::new(2.0_f32, BG_OBSIDIAN));
                p.line_segment([p2, p3], Stroke::new(2.0_f32, BG_OBSIDIAN));
            }
            CheckState::Indeterminate => {
                let p1 = pos2(rect.left() + 4.0, rect.center().y);
                let p2 = pos2(rect.right() - 4.0, rect.center().y);
                p.line_segment([p1, p2], Stroke::new(2.0_f32, BG_OBSIDIAN));
            }
            CheckState::Unchecked => {}
        }
    }
    response
}

pub fn checkbox(ui: &mut egui::Ui, checked: &mut bool) -> bool {
    let state = if *checked {
        CheckState::Checked
    } else {
        CheckState::Unchecked
    };
    let resp = tri_checkbox(ui, state);
    if resp.clicked() {
        *checked = !*checked;
        return true;
    }
    false
}

pub fn checkbox_tip(ui: &mut egui::Ui, checked: &mut bool, tip: &str) -> bool {
    let state = if *checked {
        CheckState::Checked
    } else {
        CheckState::Unchecked
    };
    let resp = tri_checkbox(ui, state).on_hover_text(tip);
    if resp.clicked() {
        *checked = !*checked;
        return true;
    }
    false
}

pub fn labeled_checkbox(ui: &mut egui::Ui, checked: &mut bool, label: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        if checkbox(ui, checked) {
            changed = true;
        }
        let lbl = ui
            .add(
                egui::Label::new(
                    egui::RichText::new(label)
                        .size(12.0)
                        .color(if *checked { Color32::WHITE } else { TEXT_SILVER }),
                )
                .sense(Sense::click()),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if lbl.clicked() {
            *checked = !*checked;
            changed = true;
        }
    });
    changed
}

pub fn labeled_checkbox_tip(
    ui: &mut egui::Ui,
    checked: &mut bool,
    label: &str,
    tip: &str,
) -> bool {
    let mut changed = false;
    let r = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            if checkbox(ui, checked) {
                changed = true;
            }
            let lbl = ui
                .add(
                    egui::Label::new(
                        egui::RichText::new(label)
                            .size(12.0)
                            .color(if *checked { Color32::WHITE } else { TEXT_SILVER }),
                    )
                    .sense(Sense::click()),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tip);
            if lbl.clicked() {
                *checked = !*checked;
                changed = true;
            }
        })
        .response;
    r.on_hover_text(tip);
    changed
}

pub fn radio_circle(ui: &mut egui::Ui, selected: bool, accent: Color32) -> egui::Response {
    let size = vec2(15.0, 15.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let center = rect.center();
        let radius = rect.width() * 0.5 - 0.5;
        let fill = if selected {
            Color32::from_rgb(20, 22, 28)
        } else if hovered {
            Color32::from_rgb(30, 30, 40)
        } else {
            Color32::from_rgb(16, 16, 22)
        };
        let border = if selected {
            accent
        } else if hovered {
            TEXT_PRIMARY
        } else {
            BORDER_STRONG
        };
        let p = ui.painter();
        p.circle(center, radius, fill, Stroke::new(1.35_f32, border));
        if selected {
            p.circle_filled(center, radius * 0.48, accent);
        }
    }
    response
}

pub fn labeled_radio(
    ui: &mut egui::Ui,
    selected: bool,
    accent: Color32,
    label: &str,
) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let r1 = radio_circle(ui, selected, accent);
        let r2 = ui
            .add(
                egui::Label::new(
                    egui::RichText::new(label)
                        .size(11.5)
                        .color(if selected { accent } else { TEXT_SILVER }),
                )
                .sense(Sense::click()),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        r1.union(r2)
    })
    .inner
}

pub fn toggle_switch(ui: &mut egui::Ui, on: bool) -> egui::Response {
    let desired_size = vec2(38.0, 20.0);
    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, on);
        let radius = rect.height() * 0.5;
        let bg = if on {
            ACCENT_WHITE
        } else if response.hovered() {
            Color32::from_rgb(48, 48, 58)
        } else {
            Color32::from_rgb(36, 36, 44)
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(radius as u8),
            bg,
            Stroke::new(1.0_f32, if on { ACCENT_WHITE } else { BORDER_STRONG }),
            StrokeKind::Inside,
        );
        let circle_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let center = pos2(circle_x, rect.center().y);
        let knob_color = if on { BG_OBSIDIAN } else { TEXT_SILVER };
        ui.painter().circle_filled(center, radius - 3.0, knob_color);
    }
    response
}

pub fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .color(BG_OBSIDIAN)
            .strong()
            .size(12.5),
    )
    .fill(ACCENT_WHITE)
    .stroke(Stroke::new(1.0_f32, Color32::WHITE))
    .corner_radius(CornerRadius::same(8));
    ui.add(btn).on_hover_cursor(CursorIcon::PointingHand)
}

pub fn secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .color(TEXT_PRIMARY)
            .size(12.0),
    )
    .fill(Color32::from_rgb(22, 22, 28))
    .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
    .corner_radius(CornerRadius::same(8));
    ui.add(btn).on_hover_cursor(CursorIcon::PointingHand)
}

pub fn danger_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .color(ACCENT_RED)
            .strong()
            .size(12.0),
    )
    .fill(Color32::from_rgba_unmultiplied(248, 113, 113, 24))
    .stroke(Stroke::new(
        1.0_f32,
        Color32::from_rgba_unmultiplied(248, 113, 113, 85),
    ))
    .corner_radius(CornerRadius::same(8));
    ui.add(btn).on_hover_cursor(CursorIcon::PointingHand)
}

/// Custom drawn icon button (e.g. window controls or row actions).
pub fn icon_button(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    danger_hover: bool,
    draw_fn: impl FnOnce(&egui::Painter, Rect, Color32),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let (bg, fg) = if resp.hovered() {
            if danger_hover {
                (Color32::from_rgb(210, 46, 56), Color32::WHITE)
            } else {
                (Color32::from_rgb(36, 36, 46), Color32::WHITE)
            }
        } else {
            (Color32::TRANSPARENT, TEXT_SILVER)
        };
        if bg != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(7), bg);
        }
        let icon_rect = Rect::from_center_size(rect.center(), vec2(15.0, 15.0));
        draw_fn(ui.painter(), icon_rect, fg);
    }
    resp
}

pub fn format_bytes(bytes: i64) -> String {
    if bytes <= 0 {
        return "—".to_string();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if v >= 100.0 || i == 0 {
        format!("{:.0} {}", v, units[i])
    } else {
        format!("{:.1} {}", v, units[i])
    }
}
