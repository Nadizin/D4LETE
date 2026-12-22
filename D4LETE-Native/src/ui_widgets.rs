use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo, WidgetType,
};

use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

pub fn tone_color(ui: &Ui, tone: Tone) -> Color32 {
    let t = theme::tokens(ui);
    match tone {
        Tone::Neutral => t.text_muted,
        Tone::Accent => t.accent_text,
        Tone::Success => t.success,
        Tone::Warning => t.warning,
        Tone::Danger => t.danger,
    }
}

pub fn tone_soft(ui: &Ui, tone: Tone) -> Color32 {
    let t = theme::tokens(ui);
    match tone {
        Tone::Neutral => t.sunken,
        Tone::Accent => t.accent_soft,
        Tone::Success => t.success_soft,
        Tone::Warning => t.warning_soft,
        Tone::Danger => t.danger_soft,
    }
}

pub fn tone_border(ui: &Ui, tone: Tone) -> Color32 {
    let t = theme::tokens(ui);
    match tone {
        Tone::Neutral => t.border_strong,
        Tone::Accent => t.accent_border,
        Tone::Success => t.success_border,
        Tone::Warning => t.warning_border,
        Tone::Danger => t.danger_border,
    }
}

pub fn focus_ring(ui: &Ui, response: &Response, radius: u8) {
    if !response.has_focus() {
        return;
    }
    let t = theme::tokens(ui);
    ui.painter().rect_stroke(
        response.rect.expand(1.5),
        CornerRadius::same(radius.saturating_add(1)),
        Stroke::new(1.5, t.focus),
        StrokeKind::Outside,
    );
}

const PILL_HEIGHT: f32 = 20.0;
const PILL_PADDING_X: f32 = 7.0;

pub fn painted_pill(
    ui: &mut Ui,
    text: &str,
    fill: Color32,
    border: Color32,
    color: Color32,
    tooltip: &str,
) -> Response {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        FontId::new(10.5, theme::semibold_family()),
        color,
    );
    let width = (galley.size().x + 2.0 * PILL_PADDING_X).ceil();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, PILL_HEIGHT), Sense::hover());
    let radius = CornerRadius::same(9);
    ui.painter().rect_filled(rect, radius, fill);
    ui.painter()
        .rect_stroke(rect, radius, Stroke::new(1.0, border), StrokeKind::Inside);
    ui.painter().galley(
        pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        color,
    );
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

pub fn badge(ui: &mut Ui, text: &str, tone: Tone, tooltip: &str) -> Response {
    let t = theme::tokens(ui);
    if tone == Tone::Neutral {
        let r = ui.label(RichText::new(text).size(11.0).color(t.text_faint));
        return if tooltip.is_empty() { r } else { r.on_hover_text(tooltip) };
    }
    painted_pill(
        ui,
        text,
        tone_soft(ui, tone),
        tone_border(ui, tone),
        tone_color(ui, tone),
        tooltip,
    )
}

pub fn status_dot_label(ui: &mut Ui, dot_color: Color32, text: &str, tooltip: &str) -> Response {
    let t = theme::tokens(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        FontId::new(11.5, egui::FontFamily::Proportional),
        t.text_muted,
    );
    let width = (12.0 + galley.size().x + 2.0).ceil();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
    let dot_center = pos2(rect.left() + 4.0, rect.center().y);
    ui.painter().circle_filled(dot_center, 3.0, dot_color);
    ui.painter().galley(
        pos2(rect.left() + 11.0, rect.center().y - galley.size().y / 2.0),
        galley,
        t.text_muted,
    );
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

pub fn chevron(ui: &Ui, rect: Rect, expanded: bool, color: Color32) {
    let c = rect.center();
    let s = 3.2_f32;
    let st = Stroke::new(1.4, color);
    if expanded {
        ui.painter().line_segment([pos2(c.x - s, c.y - s * 0.45), pos2(c.x, c.y + s * 0.55)], st);
        ui.painter().line_segment([pos2(c.x, c.y + s * 0.55), pos2(c.x + s, c.y - s * 0.45)], st);
    } else {
        ui.painter().line_segment([pos2(c.x - s * 0.45, c.y - s), pos2(c.x + s * 0.55, c.y)], st);
        ui.painter().line_segment([pos2(c.x + s * 0.55, c.y), pos2(c.x - s * 0.45, c.y + s)], st);
    }
}

pub fn sort_chevron(ui: &Ui, rect: Rect, ascending: bool, color: Color32) {
    let center = rect.center();
    let hw = 3.5;
    let hh = 2.0;
    let (tip_y, base_y) = if ascending {
        (center.y - hh, center.y + hh)
    } else {
        (center.y + hh, center.y - hh)
    };
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            pos2(center.x - hw, base_y),
            pos2(center.x + hw, base_y),
            pos2(center.x, tip_y),
        ],
        color,
        Stroke::NONE,
    ));
}

pub fn monogram_tile(ui: &mut Ui, name: &str, size: f32, dim: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let t = theme::tokens(ui);
    let (bg, fg) = if dim {
        (t.sunken, t.text_muted)
    } else {
        theme::icon_tint(t.is_dark, name)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
    let initial = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    ui.painter().text(
        rect.center() - Vec2::new(0.0, 0.5),
        Align2::CENTER_CENTER,
        initial,
        FontId::new((size * 0.50).max(9.0), theme::semibold_family()),
        fg,
    );
    response
}

pub fn nav_tab(ui: &mut Ui, selected: bool, text: &str, badge_count: Option<usize>, tooltip: &str) -> Response {
    let t = theme::tokens(ui);
    let fg = if selected { t.accent_fg } else { t.text_muted };
    let font = if selected {
        FontId::new(12.0, theme::semibold_family())
    } else {
        FontId::proportional(12.0)
    };
    let label_text = match badge_count {
        Some(n) if n > 0 => format!("{} ({})", text, n),
        _ => text.to_owned(),
    };
    let galley = ui.painter().layout_no_wrap(label_text, font, fg);
    let pad_x = 12.0;
    let width = (galley.size().x + pad_x * 2.0).ceil();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let radius = CornerRadius::same(7);
        if selected {
            let fill = if response.hovered() { t.accent_hover } else { t.accent };
            ui.painter().rect_filled(rect, radius, fill);
        } else {
            let bg = if response.is_pointer_button_down_on() {
                t.overlay_pressed
            } else if response.hovered() {
                t.overlay_hover
            } else {
                Color32::TRANSPARENT
            };
            if bg != Color32::TRANSPARENT {
                ui.painter().rect_filled(rect, radius, bg);
            }
        }
        let draw_fg = if !selected && response.hovered() { t.text } else { fg };
        ui.painter().galley(
            pos2(
                rect.center().x - galley.size().x / 2.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            draw_fg,
        );
        focus_ring(ui, &response, 7);
    }
    response.widget_info(|| WidgetInfo::labeled(WidgetType::SelectableLabel, true, text));
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

fn paint_check(ui: &Ui, center: Pos2, color: Color32, width: f32) {
    let stroke = Stroke::new(width, color);
    ui.painter().line_segment(
        [pos2(center.x - 3.2, center.y + 0.1), pos2(center.x - 0.8, center.y + 2.4)],
        stroke,
    );
    ui.painter().line_segment(
        [pos2(center.x - 0.8, center.y + 2.4), pos2(center.x + 3.4, center.y - 2.5)],
        stroke,
    );
}

pub fn chip_toned(
    ui: &mut Ui,
    text: &str,
    active: bool,
    tone: Tone,
    tooltip: &str,
) -> Response {
    let t = theme::tokens(ui);
    let (fill, hover_fill, border, hover_border, fg) = if active {
        if tone == Tone::Neutral {
            (t.chip_on_bg, t.hover, t.chip_on_border, t.control_border_hover, t.text)
        } else {
            (
                tone_soft(ui, tone),
                tone_soft(ui, tone).lerp_to_gamma(if t.is_dark { Color32::WHITE } else { Color32::BLACK }, 0.06),
                tone_border(ui, tone),
                tone_color(ui, tone),
                tone_color(ui, tone),
            )
        }
    } else {
        (t.surface_subtle, t.hover, t.border_strong, t.control_border_hover, t.text_muted)
    };
    let font = if active {
        FontId::new(11.5, theme::semibold_family())
    } else {
        FontId::proportional(11.5)
    };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    let check_w = if active { 12.0 } else { 0.0 };
    let width = (9.0 + check_w + galley.size().x + 9.0).ceil();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let radius = CornerRadius::same(12);
        ui.painter().rect_filled(rect, radius, if hovered { hover_fill } else { fill });
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, if hovered { hover_border } else { border }),
            StrokeKind::Inside,
        );
        let mut x = rect.left() + 9.0;
        if active {
            paint_check(ui, pos2(x + 3.5, rect.center().y), fg, 1.5);
            x += 12.0;
        }
        ui.painter().galley(
            pos2(x, rect.center().y - galley.size().y / 2.0),
            galley,
            fg,
        );
        focus_ring(ui, &response, 12);
    }
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

pub fn ghost_button(ui: &mut Ui, text: &str) -> Response {
    let t = theme::tokens(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        FontId::proportional(11.5),
        t.text_muted,
    );
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(galley.size().x + 10.0, 20.0),
        Sense::click(),
    );
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(4), t.overlay_hover);
        }
        let color = if response.hovered() { t.text } else { t.text_muted };
        ui.painter().galley(
            pos2(
                rect.center().x - galley.size().x / 2.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            color,
        );
    }
    response
}

pub fn search_field(
    ui: &mut Ui,
    id: egui::Id,
    text: &mut String,
    hint: &str,
    width: f32,
    focus: Option<&mut bool>,
    show_keycap: bool,
) -> Response {
    let t = theme::tokens(ui);
    let show_cap = show_keycap && width >= 220.0 && text.is_empty();
    let total_w = width.max(80.0);

    let (outer_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 30.0), Sense::hover());
    let has_focus = ui.memory(|m| m.has_focus(id));
    let ptr_hover = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| outer_rect.contains(p)));

    let (sw, border_col) = if has_focus {
        (1.5, t.focus)
    } else if ptr_hover {
        (1.0, t.control_border_hover)
    } else {
        (1.0, t.border_strong)
    };
    ui.painter().rect(
        outer_rect,
        CornerRadius::same(6),
        t.input_bg,
        Stroke::new(sw, border_col),
        StrokeKind::Inside,
    );

    // Magnifier glyph in dedicated left slot (never overlaps text!)
    let gc = if has_focus { t.accent } else { t.text_faint };
    let mc = pos2(outer_rect.left() + 13.0, outer_rect.center().y - 0.5);
    let st = Stroke::new(1.35, gc);
    ui.painter().circle_stroke(mc, 3.3, st);
    ui.painter().line_segment([pos2(mc.x + 2.5, mc.y + 2.5), pos2(mc.x + 5.2, mc.y + 5.2)], st);

    let right_slot = if !text.is_empty() {
        24.0
    } else if show_cap && !has_focus {
        48.0
    } else {
        8.0
    };

    let edit_rect = Rect::from_min_max(
        pos2(outer_rect.left() + 26.0, outer_rect.top() + 2.0),
        pos2((outer_rect.right() - right_slot).max(outer_rect.left() + 46.0), outer_rect.bottom() - 2.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(edit_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let response = child.add(
        TextEdit::singleline(text)
            .id(id)
            .frame(false)
            .font(FontId::new(12.0, egui::FontFamily::Proportional))
            .hint_text(RichText::new(hint).size(12.0).color(t.text_faint))
            .desired_width(edit_rect.width()),
    );

    if let Some(f) = focus {
        if *f {
            response.request_focus();
            *f = false;
        }
    }

    if !text.is_empty() {
        let xr = Rect::from_center_size(pos2(outer_rect.right() - 12.0, outer_rect.center().y), vec2(16.0, 16.0));
        let xresp = ui.interact(xr, id.with("clear_btn"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if xresp.hovered() {
            ui.painter().rect_filled(xr, CornerRadius::same(4), t.overlay_hover);
        }
        let xc = xr.center();
        let xst = Stroke::new(1.2, if xresp.hovered() { t.text } else { t.text_faint });
        ui.painter().line_segment([pos2(xc.x - 3.0, xc.y - 3.0), pos2(xc.x + 3.0, xc.y + 3.0)], xst);
        ui.painter().line_segment([pos2(xc.x + 3.0, xc.y - 3.0), pos2(xc.x - 3.0, xc.y + 3.0)], xst);
        if xresp.clicked() {
            text.clear();
        }
    } else if show_cap && !response.has_focus() {
        let g = ui.painter().layout_no_wrap("Ctrl+F".to_owned(), FontId::proportional(9.5), t.text_faint);
        let sz = Vec2::new(g.size().x + 8.0, 16.0);
        let kr = Rect::from_center_size(pos2(outer_rect.right() - 6.0 - sz.x / 2.0, outer_rect.center().y), sz);
        ui.painter().rect(kr, CornerRadius::same(3), t.sunken, Stroke::new(1.0, t.border), StrokeKind::Inside);
        ui.painter().galley(kr.center() - g.size() / 2.0, g, t.text_faint);
    }

    response
}

pub fn section_label(ui: &mut Ui, text: &str) {
    let t = theme::tokens(ui);
    ui.label(
        RichText::new(text)
            .font(FontId::new(10.5, theme::semibold_family()))
            .color(t.text_faint),
    );
}

pub fn icon_action_button(
    ui: &mut Ui,
    size: f32,
    enabled: bool,
    active: bool,
    tooltip: &str,
    draw_fn: impl FnOnce(&egui::Painter, Rect, Color32),
) -> Response {
    let t = theme::tokens(ui);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), sense);
    let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    if ui.is_rect_visible(rect) {
        let bg = if !enabled {
            Color32::TRANSPARENT
        } else if active {
            t.accent_soft
        } else if response.is_pointer_button_down_on() {
            t.pressed
        } else if response.hovered() {
            t.hover
        } else {
            t.surface_subtle
        };
        let border = if !enabled {
            t.border
        } else if active {
            t.accent_border
        } else if response.hovered() {
            t.control_border_hover
        } else {
            t.border
        };
        let fg = if !enabled {
            t.text_faint
        } else if active {
            t.accent_text
        } else if response.hovered() {
            t.text
        } else {
            t.text_muted
        };
        ui.painter().rect(rect, CornerRadius::same(5), bg, Stroke::new(1.0, border), StrokeKind::Inside);
        draw_fn(ui.painter(), rect.shrink(6.0), fg);
        focus_ring(ui, &response, 5);
    }
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, tooltip));
    response.on_hover_text(tooltip)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    Minimize,
    ToggleMaximize,
    Close,
}

#[derive(Clone, Copy)]
enum WinGlyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

pub const TITLEBAR_HEIGHT: f32 = 42.0;
pub const WIN_BTN_WIDTH: f32 = 46.0;

pub fn window_controls(ui: &mut Ui, maximized: bool) -> Option<WindowAction> {
    let mut action = None;
    let prev = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    if win_btn(ui, WinGlyph::Close, "Fechar", true).clicked() {
        action = Some(WindowAction::Close);
    }
    let (g, lbl) = if maximized {
        (WinGlyph::Restore, "Restaurar")
    } else {
        (WinGlyph::Maximize, "Maximizar")
    };
    if win_btn(ui, g, lbl, false).clicked() {
        action = Some(WindowAction::ToggleMaximize);
    }
    if win_btn(ui, WinGlyph::Minimize, "Minimizar", false).clicked() {
        action = Some(WindowAction::Minimize);
    }
    ui.spacing_mut().item_spacing = prev;
    action
}

fn win_btn(ui: &mut Ui, glyph: WinGlyph, label: &str, close: bool) -> Response {
    let t = theme::tokens(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(WIN_BTN_WIDTH, TITLEBAR_HEIGHT), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let bg = if close && hovered {
        if pressed { Color32::from_rgb(172, 30, 18) } else { Color32::from_rgb(196, 43, 28) }
    } else if pressed {
        t.pressed
    } else if hovered {
        t.hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, bg);
    }
    let color = if close && hovered { Color32::WHITE } else { t.text };
    let st = Stroke::new(1.0, color);
    let c = rect.center();
    let p = ui.painter();
    let sq = Rect::from_center_size(c, Vec2::splat(10.0));
    match glyph {
        WinGlyph::Minimize => {
            p.line_segment([pos2(c.x - 5.0, c.y + 3.0), pos2(c.x + 5.0, c.y + 3.0)], st);
        }
        WinGlyph::Maximize => {
            p.rect_stroke(sq, CornerRadius::ZERO, st, StrokeKind::Inside);
        }
        WinGlyph::Restore => {
            let back = Rect::from_min_size(sq.min, Vec2::new(8.0, 8.0));
            let front = Rect::from_min_size(pos2(sq.left() + 3.0, sq.top() + 3.0), Vec2::new(7.0, 7.0));
            p.rect_stroke(back, CornerRadius::ZERO, st, StrokeKind::Inside);
            p.rect_filled(front, CornerRadius::ZERO, if bg == Color32::TRANSPARENT { t.canvas } else { bg });
            p.rect_stroke(front, CornerRadius::ZERO, st, StrokeKind::Inside);
        }
        WinGlyph::Close => {
            let d = 4.2;
            let cst = Stroke::new(1.1, color);
            p.line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], cst);
            p.line_segment([pos2(c.x + d, c.y - d), pos2(c.x - d, c.y + d)], cst);
        }
    }
    response.on_hover_text(label)
}
