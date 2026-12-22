use crate::bridge::AppEntry;
use crate::state::{effective_size, AppSourceKind, HoverSync, TreemapScale};
use crate::theme;
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Layout, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Ui,
};
use std::collections::HashMap;

pub const MAX_TILES: usize = 24;
pub const TREEMAP_HEADER_HEIGHT: f32 = 34.0;
pub const TREEMAP_MIN_HEIGHT: f32 = 64.0;
pub const TREEMAP_DEFAULT_HEIGHT: f32 = 96.0;
pub const TREEMAP_MAX_HEIGHT: f32 = 240.0;
const INSET: f32 = 1.5;
const RADIUS: f32 = 5.0;

#[derive(Clone, Debug)]
pub struct OtherGroup {
    pub count: usize,
    pub bytes: i64,
    pub samples: Vec<(String, i64)>,
}

#[derive(Clone, Debug)]
pub struct TreemapTile {
    pub app_id: Option<String>,
    pub label: String,
    pub elided_label: String,
    pub bytes: i64,
    pub tone: usize,
    pub rect: Rect,
    pub other: Option<OtherGroup>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreemapAction {
    Focus(String),
    Toggle(String),
}

#[derive(Default)]
pub struct TreemapOutput {
    pub action: Option<TreemapAction>,
    pub changed: bool,
}

#[derive(Default)]
pub struct TreemapCache {
    key_hash: u64,
    width: u32,
    height: u32,
    scale: TreemapScale,
    hide_games: bool,
    tiles: Vec<TreemapTile>,
    total_bytes: i64,
    sized_count: usize,
    hidden_games: usize,
}

fn weight(bytes: i64, scale: TreemapScale) -> f64 {
    let b = bytes.max(1) as f64;
    match scale {
        TreemapScale::Linear => b,
        TreemapScale::Balanced => b.powf(0.4),
    }
}

fn compute_hash(
    apps: &[AppEntry],
    indices: &[usize],
    sizes: &HashMap<String, i64>,
) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &idx in indices {
        if let Some(app) = apps.get(idx) {
            h ^= idx as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
            h ^= effective_size(app, sizes) as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

/// Squarified treemap layout inside `bounds`.
pub fn squarify_tiles(
    items: &[(Option<String>, String, i64, usize, Option<OtherGroup>)],
    bounds: Rect,
    scale: TreemapScale,
) -> Vec<TreemapTile> {
    if items.is_empty() || bounds.width() <= 2.0 || bounds.height() <= 2.0 {
        return Vec::new();
    }
    let weights: Vec<f64> = items.iter().map(|it| weight(it.2, scale)).collect();
    let total_w: f64 = weights.iter().sum();
    if total_w <= 0.0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(items.len());
    let mut rem_rect = bounds;
    let mut start = 0usize;
    let mut rem_weight = total_w;

    while start < items.len() {
        let w = rem_rect.width().max(1.0) as f64;
        let h = rem_rect.height().max(1.0) as f64;
        let short = w.min(h);
        let horizontal_split = w >= h; // strip is vertical column on the left when wide

        let area_scale = (w * h) / rem_weight.max(1e-9);
        let mut row_end = start + 1;
        let mut row_sum = weights[start];
        let mut best_worst = worst_ratio(&weights[start..row_end], row_sum, short, area_scale);

        while row_end < items.len() {
            let next_sum = row_sum + weights[row_end];
            let next_worst = worst_ratio(&weights[start..=row_end], next_sum, short, area_scale);
            if next_worst <= best_worst {
                row_sum = next_sum;
                best_worst = next_worst;
                row_end += 1;
            } else {
                break;
            }
        }

        let frac = (row_sum / rem_weight.max(1e-9)).clamp(0.0, 1.0) as f32;
        if horizontal_split {
            let strip_w = (rem_rect.width() * frac).max(1.0);
            let mut y = rem_rect.top();
            for i in start..row_end {
                let it_frac = (weights[i] / row_sum.max(1e-9)) as f32;
                let ih = if i + 1 == row_end {
                    (rem_rect.bottom() - y).max(0.0)
                } else {
                    (rem_rect.height() * it_frac).max(0.0)
                };
                let r = Rect::from_min_size(pos2(rem_rect.left(), y), vec2(strip_w, ih));
                out.push(TreemapTile {
                    app_id: items[i].0.clone(),
                    label: items[i].1.clone(),
                    elided_label: items[i].1.clone(),
                    bytes: items[i].2,
                    tone: items[i].3,
                    rect: r,
                    other: items[i].4.clone(),
                });
                y += ih;
            }
            rem_rect.min.x = (rem_rect.min.x + strip_w).min(rem_rect.max.x);
        } else {
            let strip_h = (rem_rect.height() * frac).max(1.0);
            let mut x = rem_rect.left();
            for i in start..row_end {
                let it_frac = (weights[i] / row_sum.max(1e-9)) as f32;
                let iw = if i + 1 == row_end {
                    (rem_rect.right() - x).max(0.0)
                } else {
                    (rem_rect.width() * it_frac).max(0.0)
                };
                let r = Rect::from_min_size(pos2(x, rem_rect.top()), vec2(iw, strip_h));
                out.push(TreemapTile {
                    app_id: items[i].0.clone(),
                    label: items[i].1.clone(),
                    elided_label: items[i].1.clone(),
                    bytes: items[i].2,
                    tone: items[i].3,
                    rect: r,
                    other: items[i].4.clone(),
                });
                x += iw;
            }
            rem_rect.min.y = (rem_rect.min.y + strip_h).min(rem_rect.max.y);
        }

        rem_weight = (rem_weight - row_sum).max(0.0);
        start = row_end;
    }

    out
}

fn worst_ratio(row: &[f64], sum: f64, short: f64, area_scale: f64) -> f64 {
    let s_area = (sum * area_scale).max(1e-6);
    let side = short.max(1e-6);
    let side2 = side * side;
    let mut worst = 0.0_f64;
    for &w in row {
        let a = (w * area_scale).max(1e-6);
        let r1 = (side2 * a) / (s_area * s_area);
        let r2 = (s_area * s_area) / (side2 * a);
        worst = worst.max(r1.max(r2));
    }
    worst
}

fn elide(ctx: &egui::Context, text: &str, font: &FontId, max_w: f32) -> String {
    if max_w <= 6.0 {
        return String::new();
    }
    let full = ctx.fonts(|f| f.layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE).size().x);
    if full <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let cand: String = chars[..mid].iter().collect::<String>() + "…";
        let w = ctx.fonts(|f| f.layout_no_wrap(cand, font.clone(), Color32::WHITE).size().x);
        if w <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        String::new()
    } else {
        chars[..lo].iter().collect::<String>() + "…"
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_treemap(
    ui: &mut Ui,
    cache: &mut TreemapCache,
    apps: &[AppEntry],
    filtered_indices: &[usize],
    sources: &HashMap<String, AppSourceKind>,
    sizes: &HashMap<String, i64>,
    focused_app_id: Option<&str>,
    hover_sync: &mut HoverSync,
    height: &mut f32,
    collapsed: &mut bool,
    scale: &mut TreemapScale,
    hide_games: &mut bool,
) -> TreemapOutput {
    let mut out = TreemapOutput::default();
    let t = theme::tokens(ui);

    // Top splitter drag handle when expanded
    if !*collapsed {
        let (split_rect, split_resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::drag());
        let split_resp = split_resp.on_hover_cursor(CursorIcon::ResizeVertical);
        if split_resp.dragged() {
            let dy = ui.input(|i| i.pointer.delta().y);
            *height = (*height - dy).clamp(TREEMAP_MIN_HEIGHT, TREEMAP_MAX_HEIGHT);
            out.changed = true;
        }
        let line_col = if split_resp.hovered() || split_resp.dragged() {
            t.accent
        } else {
            t.border
        };
        ui.painter().line_segment(
            [pos2(split_rect.left(), split_rect.center().y), pos2(split_rect.right(), split_rect.center().y)],
            Stroke::new(if split_resp.hovered() || split_resp.dragged() { 2.0 } else { 1.0 }, line_col),
        );
    }

    // Recompute summary if needed
    let key_hash = compute_hash(apps, filtered_indices, sizes);
    let body_h = if *collapsed { 0.0 } else { height.clamp(TREEMAP_MIN_HEIGHT, TREEMAP_MAX_HEIGHT) };
    let panel_right = ui.clip_rect().right();
    let cur_left = ui.cursor().left();
    let visible_w = (panel_right - cur_left - 20.0).max(60.0);
    let avail_w = ui.available_width().min(visible_w).max(60.0);
    let w_u32 = avail_w.round() as u32;
    let h_u32 = body_h.round() as u32;

    if cache.key_hash != key_hash || cache.hide_games != *hide_games || cache.scale != *scale || cache.width != w_u32 || cache.height != h_u32 {
        let mut ranked: Vec<(&AppEntry, i64, AppSourceKind)> = Vec::new();
        let mut hidden_games = 0usize;
        let mut total_bytes = 0i64;
        for &idx in filtered_indices {
            let app = &apps[idx];
            let sz = effective_size(app, sizes);
            if sz <= 0 {
                continue;
            }
            let src = sources.get(&app.id).copied().unwrap_or(AppSourceKind::Registry);
            if *hide_games && src.is_game() {
                hidden_games += 1;
                continue;
            }
            total_bytes = total_bytes.saturating_add(sz);
            ranked.push((app, sz, src));
        }
        ranked.sort_unstable_by(|a, b| b.1.cmp(&a.1));
        cache.total_bytes = total_bytes;
        cache.sized_count = ranked.len();
        cache.hidden_games = hidden_games;

        if !*collapsed && h_u32 > 0 && !ranked.is_empty() {
            let mut items: Vec<(Option<String>, String, i64, usize, Option<OtherGroup>)> = Vec::new();
            let keep = ranked.len().min(MAX_TILES);
            for &(app, sz, src) in ranked.iter().take(keep) {
                items.push((
                    Some(app.id.clone()),
                    app.display_name.clone(),
                    sz,
                    src.treemap_tone(),
                    None,
                ));
            }
            if ranked.len() > keep {
                let rest = &ranked[keep..];
                let rest_bytes: i64 = rest.iter().map(|r| r.1).sum();
                let samples = rest.iter().take(5).map(|r| (r.0.display_name.clone(), r.1)).collect();
                items.push((
                    None,
                    "Outros".to_string(),
                    rest_bytes,
                    6,
                    Some(OtherGroup {
                        count: rest.len(),
                        bytes: rest_bytes,
                        samples,
                    }),
                ));
            }
            let bounds = Rect::from_min_size(Pos2::ZERO, vec2(w_u32 as f32, h_u32 as f32));
            let mut tiles = squarify_tiles(&items, bounds, *scale);
            let font = FontId::new(11.5, theme::semibold_family());
            for tile in &mut tiles {
                let tw = (tile.rect.width() - 2.0 * INSET - 10.0).max(0.0);
                if tw >= 38.0 {
                    tile.elided_label = elide(ui.ctx(), &tile.label, &font, tw);
                } else {
                    tile.elided_label.clear();
                }
            }
            cache.tiles = tiles;
        } else {
            cache.tiles.clear();
        }
        cache.key_hash = key_hash;
        cache.width = w_u32;
        cache.height = h_u32;
        cache.scale = *scale;
        cache.hide_games = *hide_games;
    }

    // Header bar (right-aligned controls never clip; left title truncates gracefully)
    egui::Frame::NONE
        .fill(t.bg_panel)
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            let vis_w = (ui.clip_rect().right() - ui.cursor().left() - 2.0).max(120.0);
            let row_w = ui.available_width().min(vis_w).max(120.0);
            let (row_rect, _) = ui.allocate_exact_size(vec2(row_w, 24.0), Sense::hover());

            // 1. Right-side controls laid out right-to-left anchored cleanly to row_rect.right()
            let right_max_rect = Rect::from_min_max(row_rect.min, row_rect.max);
            let mut right_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_max_rect)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            right_ui.spacing_mut().item_spacing.x = 6.0;

            let g_active = *hide_games;
            let g_btn = egui::Button::new(
                RichText::new(if g_active { "Mostrar jogos" } else { "Ocultar jogos" })
                    .size(10.5)
                    .color(if g_active { t.accent_text } else { t.text_muted }),
            )
            .fill(if g_active { t.accent_soft } else { t.surface })
            .stroke(Stroke::new(1.0, if g_active { t.accent_border } else { t.border_strong }))
            .min_size(vec2(0.0, 22.0))
            .corner_radius(CornerRadius::same(5));
            let g_resp = right_ui.add(g_btn).on_hover_cursor(CursorIcon::PointingHand);
            if g_resp.clicked() {
                *hide_games = !*hide_games;
                out.changed = true;
            }

            let seg_resp = egui::Frame::NONE
                .fill(t.sunken)
                .stroke(Stroke::new(1.0, t.border))
                .corner_radius(CornerRadius::same(5))
                .inner_margin(egui::Margin::same(1))
                .show(&mut right_ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 1.0;
                    for (mode, lbl) in [(TreemapScale::Linear, "Linear"), (TreemapScale::Balanced, "Balanceado")] {
                        let act = *scale == mode;
                        let b = egui::Button::new(
                            RichText::new(lbl)
                                .font(FontId::new(10.5, if act { theme::semibold_family() } else { egui::FontFamily::Proportional }))
                                .color(if act { t.text } else { t.text_muted }),
                        )
                        .fill(if act { t.raised } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .min_size(vec2(0.0, 20.0))
                        .corner_radius(CornerRadius::same(4));
                        if ui.add(b).on_hover_cursor(CursorIcon::PointingHand).clicked() && !act {
                            *scale = mode;
                            out.changed = true;
                        }
                    }
                })
                .response;

            // 2. Left title + vector chevron bounded strictly to remaining space
            let controls_left = seg_resp.rect.left().min(g_resp.rect.left());
            let left_max_x = (controls_left - 8.0).max(row_rect.left() + 60.0);
            let left_rect = Rect::from_min_max(row_rect.min, pos2(left_max_x, row_rect.bottom()));
            let mut left_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            left_ui.spacing_mut().item_spacing.x = 4.0;
            let (chev_rect, chev_resp) = left_ui.allocate_exact_size(vec2(12.0, 14.0), Sense::click());
            crate::ui_widgets::chevron(&left_ui, chev_rect, !*collapsed, t.text_muted);
            let toggle = left_ui
                .add(
                    egui::Label::new(
                        RichText::new("Mapa de Disco")
                            .font(FontId::new(11.5, theme::semibold_family()))
                            .color(t.text),
                    )
                    .sense(Sense::click()),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            if chev_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() || toggle.clicked() {
                *collapsed = !*collapsed;
                out.changed = true;
            }
            if left_ui.available_width() > 60.0 {
                let meta_txt = if *hide_games && cache.hidden_games > 0 {
                    format!(
                        "· {} em {} apps ({} ocultos)",
                        theme::format_bytes(cache.total_bytes),
                        cache.sized_count,
                        cache.hidden_games
                    )
                } else {
                    format!(
                        "· {} em {} apps",
                        theme::format_bytes(cache.total_bytes),
                        cache.sized_count
                    )
                };
                left_ui.add(
                    egui::Label::new(RichText::new(meta_txt).size(11.0).color(t.text_muted)).truncate(),
                );
            }
        });

    if *collapsed {
        return out;
    }

    // Treemap canvas strip
    egui::Frame::NONE
        .fill(t.bg_panel)
        .inner_margin(egui::Margin { left: 10, right: 10, top: 2, bottom: 10 })
        .show(ui, |ui| {
            let strip_w = ui.available_width().max(60.0);
            let (strip_rect, strip_resp) =
                ui.allocate_exact_size(vec2(strip_w, body_h), Sense::click());
            let tints = theme::treemap_tints(t.is_dark);
            let painter = ui.painter_at(strip_rect);
            painter.rect(
                strip_rect,
                CornerRadius::same(8),
                t.sunken,
                Stroke::new(1.0, t.border),
                StrokeKind::Inside,
            );

            if cache.tiles.is_empty() {
                painter.text(
                    strip_rect.center(),
                    Align2::CENTER_CENTER,
                    "Sem tamanhos estimados para exibir no mapa.",
                    FontId::proportional(11.5),
                    t.text_faint,
                );
                return;
            }

            let pointer = strip_resp.hover_pos();
            let mut hovered_tile_idx: Option<usize> = None;

            for (i, tile) in cache.tiles.iter().enumerate() {
                let r = tile.rect.translate(strip_rect.min.to_vec2()).shrink(INSET);
                if r.width() < 2.0 || r.height() < 2.0 {
                    continue;
                }
                let is_ptr_hover = pointer.is_some_and(|p| r.contains(p));
                if is_ptr_hover {
                    hovered_tile_idx = Some(i);
                }
                let is_table_hover = tile.app_id.as_deref().is_some()
                    && hover_sync.hovered_app_id.as_deref() == tile.app_id.as_deref();
                let is_focused = tile.app_id.as_deref().is_some()
                    && focused_app_id == tile.app_id.as_deref();

                let tint = tints[tile.tone.min(tints.len() - 1)];
                let fill = if is_ptr_hover || is_table_hover {
                    theme::treemap_hover(t.is_dark, tint.background)
                } else {
                    tint.background
                };
                let border = if is_focused || is_ptr_hover || is_table_hover {
                    t.accent
                } else {
                    tint.border
                };
                let bw = if is_focused { 1.8 } else { 1.0 };
                painter.rect(r, CornerRadius::same(RADIUS as u8), fill, Stroke::new(bw, border), StrokeKind::Inside);

                if !tile.elided_label.is_empty() && r.height() >= 22.0 && r.width() >= 48.0 {
                    let tx = r.left() + 6.0;
                    let ty = r.top() + 5.0;
                    painter.text(
                        pos2(tx, ty),
                        Align2::LEFT_TOP,
                        &tile.elided_label,
                        FontId::new(11.0, theme::semibold_family()),
                        tint.foreground,
                    );
                    if r.height() >= 38.0 {
                        painter.text(
                            pos2(tx, ty + 14.0),
                            Align2::LEFT_TOP,
                            theme::format_bytes(tile.bytes),
                            FontId::proportional(10.0),
                            tint.foreground.gamma_multiply(0.78),
                        );
                    }
                }
            }

            if let Some(ti) = hovered_tile_idx {
                let tile = &cache.tiles[ti];
                ui.ctx().set_cursor_icon(if tile.app_id.is_some() {
                    CursorIcon::PointingHand
                } else {
                    CursorIcon::Default
                });
                if let Some(ref id) = tile.app_id {
                    hover_sync.hovered_app_id = Some(id.clone());
                    hover_sync.from_treemap = true;
                }

                let tip = if let Some(ref og) = tile.other {
                    let mut lines = vec![format!("{} ({} apps)", theme::format_bytes(og.bytes), og.count)];
                    for (n, b) in &og.samples {
                        lines.push(format!("• {} — {}", n, theme::format_bytes(*b)));
                    }
                    lines.join("\n")
                } else {
                    let pct = if cache.total_bytes > 0 {
                        (tile.bytes as f64 / cache.total_bytes as f64) * 100.0
                    } else {
                        0.0
                    };
                    format!(
                        "{}\n{} ({:.1}%)\nClique para inspecionar · Ctrl+Clique para selecionar",
                        tile.label,
                        theme::format_bytes(tile.bytes),
                        pct
                    )
                };
                strip_resp.clone().on_hover_text(tip);

                if strip_resp.clicked() {
                    if let Some(ref id) = tile.app_id {
                        let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                        out.action = Some(if ctrl {
                            TreemapAction::Toggle(id.clone())
                        } else {
                            TreemapAction::Focus(id.clone())
                        });
                    }
                }
            } else if hover_sync.from_treemap {
                hover_sync.hovered_app_id = None;
                hover_sync.from_treemap = false;
            }
        });

    let _ = Id::new("d4_treemap");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squarify_contains_all_tiles_inside_bounds() {
        let items = vec![
            (Some("a".into()), "Alpha".into(), 10_000, 0, None),
            (Some("b".into()), "Beta".into(), 5_000, 1, None),
            (Some("c".into()), "Gamma".into(), 1_000, 2, None),
            (None, "Outros".into(), 500, 6, None),
        ];
        let bounds = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 96.0));
        let tiles = squarify_tiles(&items, bounds, TreemapScale::Balanced);
        assert_eq!(tiles.len(), 4);
        for t in &tiles {
            assert!(t.rect.left() >= bounds.left() - 0.5);
            assert!(t.rect.right() <= bounds.right() + 0.5);
            assert!(t.rect.top() >= bounds.top() - 0.5);
            assert!(t.rect.bottom() <= bounds.bottom() + 0.5);
            assert!(t.rect.width() > 0.0 && t.rect.height() > 0.0);
        }
    }
}
