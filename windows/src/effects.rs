use crate::maths::{clamp01, V3};
use crate::pose::{Act, Animator};
use crate::rig::{RigFrame, CANVAS_H};
use crate::style::Style;
use crate::toys::{toy_at, Plaything};

/// Premultiplied BGRA pixel buffer (top row first), shared by D3D11 readback and 2D effects.
pub struct PixelBuffer<'a> {
    pub w: i32,
    pub h: i32,
    pub pixels: &'a mut [u8],
}

impl<'a> PixelBuffer<'a> {
    /// Scan non-transparent pixels (alpha >= 4) and return tight bounding box (x0, y0, cw, ch).
    /// Adapted from CatCursor-Windows tight-crop optimization to minimize DWM UpdateLayeredWindow area.
    pub fn alpha_bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let mut x0 = self.w;
        let mut y0 = self.h;
        let mut x1 = -1;
        let mut y1 = -1;
        let stride = (self.w * 4) as usize;
        for y in 0..self.h {
            let row = &self.pixels[y as usize * stride..(y as usize + 1) * stride];
            for x in 0..self.w {
                if row[(x * 4 + 3) as usize] >= 4 {
                    if x < x0 { x0 = x; }
                    if x > x1 { x1 = x; }
                    if y < y0 { y0 = y; }
                    if y > y1 { y1 = y; }
                }
            }
        }
        if x0 > x1 {
            None
        } else {
            Some((x0, y0, x1 - x0 + 1, y1 - y0 + 1))
        }
    }

    /// Blend an RGBA color (straight alpha) over a premultiplied BGRA destination pixel.
    #[inline]
    pub fn blend_px(&mut self, x: i32, y: i32, r: u8, g: u8, b: u8, a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a <= 0.002 {
            return;
        }
        let a = clamp01(a);
        let idx = ((y * self.w + x) * 4) as usize;
        let inv = 1.0 - a;
        let db = self.pixels[idx] as f32;
        let dg = self.pixels[idx + 1] as f32;
        let dr = self.pixels[idx + 2] as f32;
        let da = self.pixels[idx + 3] as f32;
        self.pixels[idx] = (b as f32 * a + db * inv).min(255.0) as u8;
        self.pixels[idx + 1] = (g as f32 * a + dg * inv).min(255.0) as u8;
        self.pixels[idx + 2] = (r as f32 * a + dr * inv).min(255.0) as u8;
        self.pixels[idx + 3] = (255.0 * a + da * inv).min(255.0) as u8;
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, col: (u8, u8, u8), alpha: f32) {
        let min_x = (cx - r - 1.5).floor() as i32;
        let max_x = (cx + r + 1.5).ceil() as i32;
        let min_y = (cy - r - 1.5).floor() as i32;
        let max_y = (cy + r + 1.5).ceil() as i32;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let d = (dx * dx + dy * dy).sqrt() - r;
                let cov = clamp01(0.5 - d);
                if cov > 0.0 {
                    self.blend_px(px, py, col.0, col.1, col.2, alpha * cov);
                }
            }
        }
    }

    pub fn fill_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, col: (u8, u8, u8), alpha: f32) {
        if rx < 0.2 || ry < 0.2 {
            return;
        }
        let min_x = (cx - rx - 1.5).floor() as i32;
        let max_x = (cx + rx + 1.5).ceil() as i32;
        let min_y = (cy - ry - 1.5).floor() as i32;
        let max_y = (cy + ry + 1.5).ceil() as i32;
        let aa = rx.min(ry).max(1.0);
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let dx = (px as f32 + 0.5 - cx) / rx;
                let dy = (py as f32 + 0.5 - cy) / ry;
                let d = ((dx * dx + dy * dy).sqrt() - 1.0) * aa;
                let cov = clamp01(0.5 - d);
                if cov > 0.0 {
                    self.blend_px(px, py, col.0, col.1, col.2, alpha * cov);
                }
            }
        }
    }

    pub fn draw_segment(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        radius: f32,
        col: (u8, u8, u8),
        alpha: f32,
    ) {
        let min_x = (x0.min(x1) - radius - 1.5).floor() as i32;
        let max_x = (x0.max(x1) + radius + 1.5).ceil() as i32;
        let min_y = (y0.min(y1) - radius - 1.5).floor() as i32;
        let max_y = (y0.max(y1) + radius + 1.5).ceil() as i32;
        let vx = x1 - x0;
        let vy = y1 - y0;
        let l2 = vx * vx + vy * vy;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let fx = px as f32 + 0.5 - x0;
                let fy = py as f32 + 0.5 - y0;
                let t = if l2 > 1e-4 { clamp01((fx * vx + fy * vy) / l2) } else { 0.0 };
                let dx = fx - vx * t;
                let dy = fy - vy * t;
                let d = (dx * dx + dy * dy).sqrt() - radius;
                let cov = clamp01(0.5 - d);
                if cov > 0.0 {
                    self.blend_px(px, py, col.0, col.1, col.2, alpha * cov);
                }
            }
        }
    }

    fn draw_z(&mut self, cx: f32, cy: f32, size: f32, alpha: f32) {
        let half = size * 0.42;
        let stroke = (size * 0.14).max(1.2);
        let halo = stroke + 1.5;
        let pts = [
            (cx - half, cy - half, cx + half, cy - half),
            (cx + half, cy - half, cx - half, cy + half),
            (cx - half, cy + half, cx + half, cy + half),
        ];
        for (x0, y0, x1, y1) in pts {
            self.draw_segment(x0, y0, x1, y1, halo, (250, 250, 247), alpha * 0.9);
        }
        for (x0, y0, x1, y1) in pts {
            self.draw_segment(x0, y0, x1, y1, stroke, (42, 46, 62), alpha);
        }
    }

    fn draw_heart(&mut self, cx: f32, cy: f32, r: f32, col: (u8, u8, u8), alpha: f32) {
        let white = (250, 250, 247);
        let hr = r + 1.6;
        // White halo then heart fill (two upper lobes + bottom triangle)
        for (rad, c, a) in [(hr, white, alpha * 0.95), (r, col, alpha)] {
            let lobe = rad * 0.52;
            self.fill_circle(cx - lobe * 0.78, cy - lobe * 0.35, lobe, c, a);
            self.fill_circle(cx + lobe * 0.78, cy - lobe * 0.35, lobe, c, a);
            self.draw_segment(cx - lobe * 1.1, cy - lobe * 0.1, cx, cy + rad * 0.95, lobe * 0.65, c, a);
            self.draw_segment(cx + lobe * 1.1, cy - lobe * 0.1, cx, cy + rad * 0.95, lobe * 0.65, c, a);
        }
    }

    fn draw_play_toy(&mut self, a: &Animator, s: &Style, scale: f32, ox: f32, oy: f32) {
        let spot = toy_at(a.toy, a.toy_time);
        let h = a.heading;
        let k = a.toy_show;
        let to_px = |v: V3| -> (f32, f32) {
            let cx = 120.0 + v.x * h.cos() - v.y * h.sin();
            let cy = 58.0 + (v.x * h.sin() + v.y * h.cos()) * 0.42 + v.z * 0.9075;
            ((cx - ox) * scale, self.h as f32 - (cy - oy) * scale)
        };
        let (px, py) = to_px(spot.p);
        let (sx, sy) = to_px(V3::new(spot.p.x, spot.p.y, 0.0));
        let far = (1.0 - spot.p.z / 90.0).max(0.4);
        let sh_rx = (if a.toy == Plaything::Fish { 13.0 } else { 9.5 }) * far * scale;
        let sh_ry = 3.2 * far * scale;
        self.fill_ellipse(sx, sy, sh_rx, sh_ry, (0, 0, 0), 0.16 * k * far);

        if a.toy == Plaything::Feather {
            let top_x = (120.0 - ox) * scale + (px - (120.0 - ox) * scale) * 0.45;
            let top_y = self.h as f32 - (CANVAS_H - 4.0 - oy) * scale;
            self.draw_segment(px, py, top_x, top_y, 0.9 * scale, (138, 106, 90), 0.75 * k);
        }

        if k < 0.02 {
            return;
        }
        let r = 8.5 * scale * k;
        let white = (250, 250, 247);
        match a.toy {
            Plaything::Yarn => {
                let col = Style::rgb(s.accent);
                self.fill_circle(px, py, r + 1.8 * scale, white, k);
                self.fill_circle(px, py, r, col, k);
                // Trailing yarn thread
                self.draw_segment(px + r * 0.7, py + r * 0.4, px + r * 1.8, py + r * 0.7, 1.3 * scale, col, k);
                // Yarn wrap lines
                let ang = spot.turn;
                let (ca, sa) = (ang.cos(), ang.sin());
                for off in [-0.45f32, 0.0, 0.45] {
                    let x0 = px + (-0.75 * ca - off * sa) * r;
                    let y0 = py + (-0.75 * sa + off * ca) * r;
                    let x1 = px + (0.75 * ca - off * sa) * r;
                    let y1 = py + (0.75 * sa + off * ca) * r;
                    self.draw_segment(x0, y0, x1, y1, 0.7 * scale, (255, 255, 255), 0.5 * k);
                }
            }
            Plaything::Mouse => {
                let dir = if spot.back { -1.0 } else { 1.0 };
                self.draw_segment(px - dir * r * 0.9, py, px - dir * r * 2.0, py - r * 0.3, 1.1 * scale, (229, 139, 152), k);
                self.fill_ellipse(px, py, r * 1.2 + 1.6 * scale, r * 0.8 + 1.6 * scale, white, k);
                self.fill_ellipse(px, py, r * 1.2, r * 0.8, (154, 166, 181), k);
                self.fill_circle(px + dir * r * 0.35, py - r * 0.65, r * 0.42, (185, 195, 207), k);
                self.fill_circle(px + dir * r * 0.35, py - r * 0.65, r * 0.22, (240, 169, 180), k);
                self.fill_circle(px + dir * r * 0.75, py - r * 0.15, r * 0.16, (29, 29, 31), k);
                self.fill_circle(px + dir * r * 1.15, py + r * 0.1, r * 0.16, (229, 139, 152), k);
            }
            Plaything::Feather => {
                let cols = [(55, 166, 160), (240, 163, 58), (224, 86, 122)];
                let turns = [-0.55f32, 0.55, 0.0];
                for i in 0..3 {
                    let ang = turns[i] + spot.turn;
                    let ex = px + ang.sin() * r * 1.8;
                    let ey = py + ang.cos() * r * 1.8;
                    self.draw_segment(px, py, ex, ey, r * 0.42 + 1.4 * scale, white, k);
                    self.draw_segment(px, py, ex, ey, r * 0.36, cols[i], k);
                }
                self.fill_circle(px, py, r * 0.32, (122, 75, 46), k);
            }
            Plaything::Fish => {
                let wag = (a.toy_time * 13.0).sin() * r * 0.25;
                self.fill_ellipse(px - r * 1.15, py + wag * 0.3, r * 0.55 + 1.4 * scale, r * 0.65 + 1.4 * scale, white, k);
                self.fill_ellipse(px - r * 1.15, py + wag * 0.3, r * 0.55, r * 0.65, (240, 138, 75), k);
                self.fill_ellipse(px, py, r * 1.35 + 1.6 * scale, r * 0.8 + 1.6 * scale, white, k);
                self.fill_ellipse(px, py, r * 1.35, r * 0.8, (79, 169, 216), k);
                self.fill_circle(px + r * 0.7, py - r * 0.15, r * 0.18, (29, 29, 31), k);
            }
        }
    }
}

pub fn draw_effects(buf: &mut PixelBuffer<'_>, a: &Animator, f: &RigFrame, s: &Style, scale: f32, ox: f32, oy: f32) {
    let bh = buf.h as f32;
    let to_px = |cx: f32, cy: f32| -> (f32, f32) {
        ((cx - ox) * scale, bh - (cy - oy) * scale)
    };

    if a.toy_show > 0.02 {
        buf.draw_play_toy(a, s, scale, ox, oy);
    }

    let t = a.t;
    let hx = f.head.x;
    let top = f.ear_top.y;
    let accent = Style::rgb(s.accent);

    match a.act {
        Act::Sleep if t > 1.1 => {
            for i in 0..3 {
                let k = ((t - 1.1) / 2.8 + i as f32 / 3.0) % 1.0;
                let cx = hx + 12.0 + 18.0 * k + (k * 7.0).sin() * 2.5;
                let cy = top + 4.0 + 38.0 * k;
                let (px, py) = to_px(cx, cy);
                let alpha = (k * 5.0).min(1.0) * (1.0 - k);
                buf.draw_z(px, py, (8.0 + 9.0 * k) * scale, alpha);
            }
        }
        Act::Purr => {
            for i in 0..4 {
                let k = t / 1.6 - i as f32 * 0.18;
                if k <= 0.0 || k >= 1.0 {
                    continue;
                }
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let cx = hx + side * (16.0 + i as f32 * 4.0) + (k * 8.0).sin() * 2.0;
                let cy = top - 6.0 + 36.0 * k;
                let (px, py) = to_px(cx, cy);
                let r = (5.2 + (i % 3) as f32 * 1.5) * scale;
                buf.draw_heart(px, py, r, accent, 1.0 - k * k);
            }
        }
        Act::Meow => {
            let pop = (t / 0.13).min(1.0);
            let fade = ((t - 0.88) / 0.25).max(0.0);
            let al = clamp01(1.0 - fade);
            if al > 0.05 {
                let side = if a.heading.cos() > 0.2 { 1.0 } else { -1.0 };
                let (bx, by) = to_px(hx + side * 24.0, top + 20.0);
                let (d1x, d1y) = to_px(hx + side * 12.0, top + 7.0);
                let (d2x, d2y) = to_px(hx + side * 8.0, top + 1.0);
                let rx = 20.0 * scale * pop;
                let ry = 12.0 * scale * pop;
                buf.fill_circle(d2x, d2y, 2.5 * scale, (40, 40, 44), al);
                buf.fill_circle(d2x, d2y, 1.6 * scale, (255, 255, 255), al);
                buf.fill_circle(d1x, d1y, 4.0 * scale, (40, 40, 44), al);
                buf.fill_circle(d1x, d1y, 2.9 * scale, (255, 255, 255), al);
                buf.fill_ellipse(bx, by, rx + 1.8 * scale, ry + 1.8 * scale, (40, 40, 44), al);
                buf.fill_ellipse(bx, by, rx, ry, (255, 255, 255), al);
                // Cute musical note / paw dots inside bubble
                buf.fill_circle(bx - rx * 0.35, by, 2.4 * scale, accent, al);
                buf.fill_circle(bx, by - ry * 0.15, 2.8 * scale, accent, al);
                buf.fill_circle(bx + rx * 0.35, by, 2.4 * scale, accent, al);
            }
        }
        Act::LeftPaw | Act::RightPaw | Act::BothPaws => {
            let k = (t - 0.09) / 0.30;
            if k > 0.0 && k < 1.0 {
                let way = (a.heading.sin() * 0.42).atan2(a.heading.cos());
                for i in -2..=2 {
                    let q = way + i as f32 * 0.5;
                    let r0 = 9.0 + 7.0 * k;
                    let r1 = r0 + 7.0 * (1.0 - k * 0.6);
                    let (ux, uy) = (q.cos(), q.sin() * 0.75);
                    let (x0, y0) = to_px(f.paw.x + ux * r0, f.paw.y + uy * r0);
                    let (x1, y1) = to_px(f.paw.x + ux * r1, f.paw.y + uy * r1);
                    buf.draw_segment(x0, y0, x1, y1, 1.4 * scale, (250, 250, 247), 0.85 * (1.0 - k));
                    buf.draw_segment(x0, y0, x1, y1, 0.8 * scale, (40, 40, 45), 1.0 - k);
                }
            }
        }
        _ => {}
    }
}

/// Draw the interactive bouncing yarn ball onto its own pixel buffer.
pub fn draw_yarn_ball(buf: &mut PixelBuffer<'_>, spin: f32, color_hex: u32, scale: f32) {
    let cx = buf.w as f32 * 0.5;
    let cy = buf.h as f32 * 0.5;
    let r = 15.0 * scale;
    let col = Style::rgb(color_hex);
    let dark = (
        (col.0 as f32 * 0.65) as u8,
        (col.1 as f32 * 0.65) as u8,
        (col.2 as f32 * 0.65) as u8,
    );
    // Ground shadow
    buf.fill_ellipse(cx + 2.0 * scale, cy + r * 0.88, r * 0.9, r * 0.28, (0, 0, 0), 0.18);
    // White outline + yarn tail
    buf.draw_segment(cx + r * 0.6, cy + r * 0.4, cx + r * 1.45, cy + r * 0.25, 2.3 * scale, (255, 255, 255), 1.0);
    buf.fill_circle(cx, cy, r + 1.8 * scale, (255, 255, 255), 1.0);
    buf.draw_segment(cx + r * 0.6, cy + r * 0.4, cx + r * 1.45, cy + r * 0.25, 1.3 * scale, col, 1.0);
    buf.fill_circle(cx, cy, r, col, 1.0);
    // Rotating yarn strands clipped inside radius
    for band in [0.4f32, -0.9, 2.1] {
        let ang = band - spin;
        let (ca, sa) = (ang.cos(), ang.sin());
        for i in -1..=1 {
            let off = i as f32 * 0.42;
            let span = (1.0 - off * off).max(0.1).sqrt() * 0.88;
            let x0 = cx + (-span * ca - off * sa) * r;
            let y0 = cy + (-span * sa + off * ca) * r;
            let x1 = cx + (span * ca - off * sa) * r;
            let y1 = cy + (span * sa + off * ca) * r;
            buf.draw_segment(x0, y0, x1, y1, 0.85 * scale, dark, 0.55);
        }
    }
    // Soft highlight
    buf.fill_circle(cx - r * 0.3, cy - r * 0.32, r * 0.26, (255, 255, 255), 0.22);
}

pub fn effects_active(a: &Animator) -> bool {
    a.toy_show > 0.02
        || matches!(
            a.act,
            Act::Sleep | Act::Purr | Act::Meow | Act::LeftPaw | Act::RightPaw | Act::BothPaws
        )
}
