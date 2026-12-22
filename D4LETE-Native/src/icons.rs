use egui::{pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind};

pub fn draw_grid(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = (rect.width().min(rect.height()) * 0.36).max(4.0);
    let gap = (rect.width().min(rect.height()) * 0.08).max(1.2);
    let stroke = Stroke::new(1.35_f32, color);
    let r = CornerRadius::same(1);

    let tl = Rect::from_min_max(pos2(c.x - gap - s, c.y - gap - s), pos2(c.x - gap, c.y - gap));
    let tr = Rect::from_min_max(pos2(c.x + gap, c.y - gap - s), pos2(c.x + gap + s, c.y - gap));
    let bl = Rect::from_min_max(pos2(c.x - gap - s, c.y + gap), pos2(c.x - gap, c.y + gap + s));
    let br = Rect::from_min_max(pos2(c.x + gap, c.y + gap), pos2(c.x + gap + s, c.y + gap + s));

    for q in [tl, tr, bl, br] {
        p.rect_stroke(q, r, stroke, StrokeKind::Inside);
    }
}

pub fn draw_bolt(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let h = rect.height() * 0.44;
    let w = rect.width() * 0.30;
    let pts = vec![
        pos2(c.x + w * 0.25, c.y - h),
        pos2(c.x - w, c.y + h * 0.08),
        pos2(c.x - w * 0.05, c.y + h * 0.08),
        pos2(c.x - w * 0.25, c.y + h),
        pos2(c.x + w, c.y - h * 0.08),
        pos2(c.x + w * 0.05, c.y - h * 0.08),
    ];
    p.add(egui::Shape::closed_line(pts, Stroke::new(1.35_f32, color)));
}

pub fn draw_crosshair(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.34;
    let outer = rect.width().min(rect.height()) * 0.47;
    let inner = r * 0.52;
    let stroke = Stroke::new(1.35_f32, color);

    p.circle_stroke(c, r, stroke);
    p.circle_filled(c, 1.4_f32, color);

    p.line_segment([pos2(c.x, c.y - outer), pos2(c.x, c.y - inner)], stroke);
    p.line_segment([pos2(c.x, c.y + inner), pos2(c.x, c.y + outer)], stroke);
    p.line_segment([pos2(c.x - outer, c.y), pos2(c.x - inner, c.y)], stroke);
    p.line_segment([pos2(c.x + inner, c.y), pos2(c.x + outer, c.y)], stroke);
}

pub fn draw_sliders(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let w = rect.width() * 0.42;
    let dy = rect.height() * 0.28;
    let stroke = Stroke::new(1.35_f32, color);

    let rows = [(-dy, -0.35_f32), (0.0, 0.35_f32), (dy, -0.15_f32)];
    for (y_off, knob_t) in rows {
        let y = c.y + y_off;
        p.line_segment([pos2(c.x - w, y), pos2(c.x + w, y)], stroke);
        let kx = c.x + w * knob_t;
        p.circle_filled(pos2(kx, y), 2.3_f32, crate::theme::current().surface);
        p.circle_stroke(pos2(kx, y), 2.3_f32, stroke);
    }
}

pub fn draw_wrench(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.38;
    let stroke = Stroke::new(1.4_f32, color);
    p.line_segment([pos2(c.x - s, c.y + s), pos2(c.x + s * 0.25, c.y - s * 0.25)], stroke);
    let head = pos2(c.x + s * 0.48, c.y - s * 0.48);
    p.circle_stroke(head, s * 0.42, stroke);
    p.circle_filled(
        pos2(head.x + s * 0.16, head.y - s * 0.16),
        s * 0.20,
        crate::theme::current().surface,
    );
}

pub fn draw_spark(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.42;
    let m = r * 0.28;
    let pts = vec![
        pos2(c.x, c.y - r),
        pos2(c.x + m, c.y - m),
        pos2(c.x + r, c.y),
        pos2(c.x + m, c.y + m),
        pos2(c.x, c.y + r),
        pos2(c.x - m, c.y + m),
        pos2(c.x - r, c.y),
        pos2(c.x - m, c.y - m),
    ];
    p.add(egui::Shape::closed_line(pts, Stroke::new(1.3_f32, color)));
}

pub fn draw_globe(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.44;
    let st = Stroke::new(1.35_f32, color);
    p.circle_stroke(c, r, st);
    p.line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], st);
    p.line_segment([pos2(c.x, c.y - r), pos2(c.x, c.y + r)], st);
    p.line_segment(
        [pos2(c.x - r * 0.72, c.y - r * 0.45), pos2(c.x + r * 0.72, c.y - r * 0.45)],
        Stroke::new(1.0_f32, color),
    );
    p.line_segment(
        [pos2(c.x - r * 0.72, c.y + r * 0.45), pos2(c.x + r * 0.72, c.y + r * 0.45)],
        Stroke::new(1.0_f32, color),
    );
}

pub fn draw_registry(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.22;
    let stroke = Stroke::new(1.25_f32, color);
    let b1 = Rect::from_center_size(pos2(c.x - s * 0.75, c.y + s * 0.65), vec2(s * 1.35, s * 1.35));
    let b2 = Rect::from_center_size(pos2(c.x + s * 0.75, c.y - s * 0.55), vec2(s * 1.35, s * 1.35));
    p.rect_stroke(b1, CornerRadius::same(1), stroke, StrokeKind::Inside);
    p.rect_stroke(b2, CornerRadius::same(1), stroke, StrokeKind::Inside);
    p.line_segment([b1.right_top(), b2.left_bottom()], stroke);
}

pub fn draw_copy(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let d = rect.width().min(rect.height()) * 0.28;
    let stroke = Stroke::new(1.25_f32, color);
    let front = Rect::from_center_size(pos2(c.x - d * 0.28, c.y + d * 0.28), vec2(d * 1.65, d * 1.85));
    let back = Rect::from_center_size(pos2(c.x + d * 0.35, c.y - d * 0.35), vec2(d * 1.65, d * 1.85));
    p.line_segment([back.left_top(), back.right_top()], stroke);
    p.line_segment([back.right_top(), back.right_bottom()], stroke);
    p.rect_stroke(front, CornerRadius::same(1), stroke, StrokeKind::Inside);
}

pub fn draw_shortcut(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let d = rect.width().min(rect.height()) * 0.34;
    let stroke = Stroke::new(1.3_f32, color);
    let bx = Rect::from_center_size(c, vec2(d * 2.0, d * 2.0));
    p.rect_stroke(bx, CornerRadius::same(2), stroke, StrokeKind::Inside);
    p.line_segment([pos2(c.x - d * 0.4, c.y + d * 0.4), pos2(c.x + d * 0.45, c.y - d * 0.45)], stroke);
    p.line_segment([pos2(c.x + d * 0.45, c.y - d * 0.45), pos2(c.x - d * 0.05, c.y - d * 0.45)], stroke);
    p.line_segment([pos2(c.x + d * 0.45, c.y - d * 0.45), pos2(c.x + d * 0.45, c.y + d * 0.05)], stroke);
}

pub fn draw_download(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let d = rect.width().min(rect.height()) * 0.36;
    let stroke = Stroke::new(1.35_f32, color);
    p.line_segment([pos2(c.x, c.y - d), pos2(c.x, c.y + d * 0.45)], stroke);
    p.line_segment([pos2(c.x - d * 0.45, c.y), pos2(c.x, c.y + d * 0.5)], stroke);
    p.line_segment([pos2(c.x + d * 0.45, c.y), pos2(c.x, c.y + d * 0.5)], stroke);
    p.line_segment([pos2(c.x - d * 0.85, c.y + d * 0.9), pos2(c.x + d * 0.85, c.y + d * 0.9)], stroke);
}

pub fn draw_refresh(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.35;
    let stroke = Stroke::new(1.4_f32, color);

    let steps = 18;
    let start = -std::f32::consts::FRAC_PI_4;
    let span = std::f32::consts::PI * 1.62;
    let mut pts: Vec<Pos2> = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = start + span * (i as f32 / steps as f32);
        pts.push(pos2(c.x + a.cos() * r, c.y + a.sin() * r));
    }
    p.add(egui::Shape::line(pts, stroke));

    let tip = pos2(c.x + start.cos() * r, c.y + start.sin() * r);
    p.line_segment([tip, pos2(tip.x - 3.6, tip.y - 0.5)], stroke);
    p.line_segment([tip, pos2(tip.x - 0.4, tip.y + 3.6)], stroke);
}

pub fn draw_trash(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let w = rect.width() * 0.34;
    let h = rect.height() * 0.38;
    let stroke = Stroke::new(1.3_f32, color);

    let lid_y = c.y - h * 0.55;
    p.line_segment([pos2(c.x - w * 1.15, lid_y), pos2(c.x + w * 1.15, lid_y)], stroke);
    p.line_segment([pos2(c.x - w * 0.45, lid_y - 2.0), pos2(c.x + w * 0.45, lid_y - 2.0)], stroke);
    let body = vec![
        pos2(c.x - w * 0.9, lid_y + 1.5),
        pos2(c.x - w * 0.75, c.y + h),
        pos2(c.x + w * 0.75, c.y + h),
        pos2(c.x + w * 0.9, lid_y + 1.5),
    ];
    p.add(egui::Shape::line(body, stroke));
}

pub fn draw_folder(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let w = rect.width() * 0.40;
    let h = rect.height() * 0.32;
    let stroke = Stroke::new(1.3_f32, color);

    let pts = vec![
        pos2(c.x - w, c.y - h * 0.9),
        pos2(c.x - w * 0.2, c.y - h * 0.9),
        pos2(c.x + w * 0.05, c.y - h * 0.45),
        pos2(c.x + w, c.y - h * 0.45),
        pos2(c.x + w, c.y + h),
        pos2(c.x - w, c.y + h),
    ];
    p.add(egui::Shape::closed_line(pts, stroke));
}

pub fn draw_file(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let w = rect.width() * 0.27;
    let h = rect.height() * 0.36;
    let left = c.x - w;
    let right = c.x + w;
    let top = c.y - h;
    let bottom = c.y + h;
    let fold = w * 0.5;
    let stroke = Stroke::new(1.25_f32, color);

    let pts = vec![
        pos2(left, top),
        pos2(right - fold, top),
        pos2(right, top + fold),
        pos2(right, bottom),
        pos2(left, bottom),
    ];
    p.add(egui::Shape::closed_line(pts, stroke));
    p.line_segment([pos2(right - fold, top), pos2(right - fold, top + fold)], stroke);
    p.line_segment([pos2(right - fold, top + fold), pos2(right, top + fold)], stroke);
}

pub fn draw_search(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center() - vec2(1.2, 1.2);
    let r = rect.width().min(rect.height()) * 0.28;
    let stroke = Stroke::new(1.4_f32, color);
    p.circle_stroke(c, r, stroke);
    let s = c + vec2(r * 0.72, r * 0.72);
    let e = c + vec2(r * 1.65, r * 1.65);
    p.line_segment([s, e], stroke);
}

pub fn draw_close_x(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let d = (rect.width().min(rect.height()) * 0.24).max(3.5);
    let stroke = Stroke::new(1.4_f32, color);
    p.line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], stroke);
    p.line_segment([pos2(c.x + d, c.y - d), pos2(c.x - d, c.y + d)], stroke);
}

pub fn draw_minimize(p: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let d = (rect.width() * 0.22).max(4.5);
    p.line_segment([pos2(c.x - d, c.y), pos2(c.x + d, c.y)], Stroke::new(1.4_f32, color));
}

pub fn draw_maximize(p: &Painter, rect: Rect, color: Color32, is_maximized: bool) {
    let c = rect.center();
    let stroke = Stroke::new(1.3_f32, color);
    if is_maximized {
        let d = 3.8_f32;
        let front = Rect::from_center_size(pos2(c.x - 1.0, c.y + 1.0), vec2(d * 2.0, d * 2.0));
        let back = Rect::from_center_size(pos2(c.x + 1.2, c.y - 1.2), vec2(d * 2.0, d * 2.0));
        p.line_segment([pos2(back.left(), back.top()), pos2(back.right(), back.top())], stroke);
        p.line_segment([pos2(back.right(), back.top()), pos2(back.right(), back.bottom())], stroke);
        p.rect_stroke(front, CornerRadius::same(1), stroke, StrokeKind::Inside);
    } else {
        let d = 4.5_f32;
        let r = Rect::from_center_size(c, vec2(d * 2.0, d * 2.0));
        p.rect_stroke(r, CornerRadius::same(1), stroke, StrokeKind::Inside);
    }
}

/// Generates a 64x64 anti-aliased RGBA app icon:
/// dark obsidian rounded square with a minimalist sans-serif 'D' + trash can.
pub fn build_app_icon() -> egui::IconData {
    const SIZE: usize = 64;
    const SS: usize = 4; // 4x4 supersampling

    fn dist_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        let vx = bx - ax;
        let vy = by - ay;
        let wx = px - ax;
        let wy = py - ay;
        let len2 = vx * vx + vy * vy;
        let t = if len2 > 1e-6 {
            ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dx = px - (ax + t * vx);
        let dy = py - (ay + t * vy);
        (dx * dx + dy * dy).sqrt()
    }

    fn dist_rounded_box(px: f32, py: f32, half_w: f32, half_h: f32, radius: f32) -> f32 {
        let qx = px.abs() - (half_w - radius);
        let qy = py.abs() - (half_h - radius);
        let out_x = qx.max(0.0);
        let out_y = qy.max(0.0);
        (out_x * out_x + out_y * out_y).sqrt() + qx.max(qy).min(0.0) - radius
    }

    fn dist_d_arc(px: f32, py: f32, cx: f32, cy: f32, r: f32) -> f32 {
        if px >= cx {
            let dx = px - cx;
            let dy = py - cy;
            ((dx * dx + dy * dy).sqrt() - r).abs()
        } else {
            let d_top = ((px - cx).powi(2) + (py - (cy - r)).powi(2)).sqrt();
            let d_bot = ((px - cx).powi(2) + (py - (cy + r)).powi(2)).sqrt();
            d_top.min(d_bot)
        }
    }

    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut r_acc = 0.0_f32;
            let mut g_acc = 0.0_f32;
            let mut b_acc = 0.0_f32;
            let mut a_acc = 0.0_f32;

            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = (x as f32 + (sx as f32 + 0.5) / SS as f32) / SIZE as f32;
                    let fy = (y as f32 + (sy as f32 + 0.5) / SS as f32) / SIZE as f32;
                    let nx = fx * 2.0 - 1.0;
                    let ny = fy * 2.0 - 1.0;

                    let box_d = dist_rounded_box(nx, ny, 0.94, 0.94, 0.36);
                    if box_d > 0.02 {
                        continue;
                    }
                    let bg_alpha = (1.0 - (box_d / 0.02).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                    // Subtle silver border inside rounded square
                    let is_border = box_d > -0.055;
                    let mut cr = if is_border { 48.0 } else { 18.0 };
                    let mut cg = if is_border { 50.0 } else { 19.0 };
                    let mut cb = if is_border { 62.0 } else { 25.0 };

                    // Minimalist sans-serif 'D' on the left
                    let d_stem = dist_seg(nx, ny, -0.52, -0.35, -0.52, 0.35);
                    let d_top = dist_seg(nx, ny, -0.52, -0.35, -0.34, -0.35);
                    let d_bot = dist_seg(nx, ny, -0.52, 0.35, -0.34, 0.35);
                    let d_arc = dist_d_arc(nx, ny, -0.34, 0.0, 0.35);
                    let d_min = d_stem.min(d_top).min(d_bot).min(d_arc);

                    // Minimalist trash can on the right
                    let t_handle = dist_seg(nx, ny, 0.26, -0.35, 0.44, -0.35);
                    let t_lid = dist_seg(nx, ny, 0.11, -0.22, 0.59, -0.22);
                    let t_left = dist_seg(nx, ny, 0.17, -0.20, 0.22, 0.35);
                    let t_bot = dist_seg(nx, ny, 0.22, 0.35, 0.48, 0.35);
                    let t_right = dist_seg(nx, ny, 0.48, 0.35, 0.53, -0.20);
                    let t_rib1 = dist_seg(nx, ny, 0.295, -0.07, 0.305, 0.22);
                    let t_rib2 = dist_seg(nx, ny, 0.405, -0.07, 0.395, 0.22);

                    let d_cov = ((0.072 - d_min) / 0.024).clamp(0.0, 1.0);
                    let t_main = t_handle.min(t_lid).min(t_left).min(t_bot).min(t_right);
                    let t_cov = ((0.056 - t_main) / 0.024).clamp(0.0, 1.0);
                    let rib_cov = ((0.042 - t_rib1.min(t_rib2)) / 0.024).clamp(0.0, 1.0);
                    let fg_cov = d_cov.max(t_cov).max(rib_cov * 0.9);

                    cr = cr + (255.0 - cr) * fg_cov;
                    cg = cg + (255.0 - cg) * fg_cov;
                    cb = cb + (255.0 - cb) * fg_cov;

                    r_acc += cr * bg_alpha;
                    g_acc += cg * bg_alpha;
                    b_acc += cb * bg_alpha;
                    a_acc += bg_alpha;
                }
            }

            let samples = (SS * SS) as f32;
            let idx = (y * SIZE + x) * 4;
            if a_acc > 0.001 {
                rgba[idx] = (r_acc / a_acc).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = (g_acc / a_acc).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = (b_acc / a_acc).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 3] = ((a_acc / samples) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    egui::IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}
