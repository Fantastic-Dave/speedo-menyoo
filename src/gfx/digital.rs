//! Digital road-vehicle styles 4..=11, inspired by 2026-era EV and hypercar instrument clusters.
use super::*;

pub const FIRST_DIGITAL: u32 = 4;
pub const LAST_DIGITAL: u32 = 11;

const DOT5X7: [[u8; 7]; 14] = [
    [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E], // 0
    [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E], // 1
    [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F], // 2
    [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E], // 3
    [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02], // 4
    [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E], // 5
    [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E], // 6
    [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08], // 7
    [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E], // 8
    [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C], // 9
    [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11], // R (10)
    [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11], // N (11)
    [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E], // D (12)
    [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10], // P (13)
];
const SEG: [u8; 10] = [0x3F, 0x06, 0x5B, 0x4F, 0x66, 0x6D, 0x7D, 0x07, 0x7F, 0x6F];

fn gear_idx(g: i32) -> usize {
    match g {
        -1 => 10,
        0 => 11,
        n => (n.clamp(1, 9)) as usize,
    }
}

impl Gfx {
    pub(super) fn digital(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        match p.style {
            4 => self.dg_ribbon(pm, tf, p, s),
            5 => self.dg_halfarc(pm, tf, p, s),
            6 => self.dg_sevenseg(pm, tf, p, s),
            7 => self.dg_led(pm, tf, p, s),
            8 => self.dg_prnd(pm, tf, p, s),
            9 => self.dg_ring(pm, tf, p, s),
            10 => self.dg_pixel(pm, tf, p, s),
            _ => self.dg_dual(pm, tf, p, s),
        }
    }

    // 4: panoramic ribbon - thin full-width rev ribbon, gear left, speed centre
    fn dg_ribbon(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let (x, y, w, h) = (0.0, 168.0, BASE_W, 108.0);
        let rv = p.rev.clamp(0.0, 1.0);
        let key = self.layer_key(pm, p, s, 4);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                bg_panel(&mut cv, x, y, w, h, 20.0, p.bg);
                self.layer_save(cv.pm, key);
            }
            let n = 60;
            let (bx, bw) = (22.0, w - 44.0);
            for i in 0..n {
                let t = i as f32 / n as f32;
                let xx = bx + bw * t;
                let lit = t < rv;
                let col = if t > 0.82 { RED } else { mix(c0, c1, t / 0.82) };
                let hh = 10.0 + 6.0 * (t * PI).sin();
                cv.line(xx, y + 24.0 - hh * 0.5, xx, y + 24.0 + hh * 0.5, &solid(if lit { col } else { WHITE }, if lit { 1.0 } else { 0.10 }), 3.0);
            }
            cv.line(bx, y + 44.0, bx + bw, y + 44.0, &solid(WHITE, 0.10), 1.0);
        }
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, w * 0.5 + 10.0, y + 100.0, 66.0, WHITE, 1.0, 0.14, 1, true);
        self.tx(pm, s, p.unit, w - 24.0, y + 98.0, 14.0, WHITE, 0.7, 0.0, 2, false);
        if p.gear != i32::MIN {
            self.tx(pm, s, &Self::gear_str(p.gear), 38.0, y + 92.0, 46.0, mix(c0, c1, rv), 1.0, 0.14, 1, false);
        }
    }

    // 5: half arc - speed arc over the top, big number inside
    fn dg_halfarc(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let (cx, cy, r) = (BASE_W * 0.5, 192.0, 140.0);
        let fr = (p.speed / p.gmax).clamp(0.0, 1.0);
        let key = self.layer_key(pm, p, s, 5);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                let mut pb = PathBuilder::new();
                pb.move_to(cx - r - 14.0, cy + 70.0);
                pb.line_to(cx - r - 14.0, cy);
                for i in 0..=60 {
                    let a = PI + PI * i as f32 / 60.0;
                    pb.line_to(cx + a.cos() * (r + 14.0), cy + a.sin() * (r + 14.0));
                }
                pb.line_to(cx + r + 14.0, cy + 70.0);
                pb.close();
                let path = pb.finish();
                cv.fill(&path, &lin(0.0, cy - r, 0.0, cy + 70.0, vec![(0.0, color((6, 8, 12), 0.35 + 0.5 * p.bg)), (1.0, color((14, 18, 26), 0.55 + 0.45 * p.bg))]));
                let track = arc(cx, cy, r - 12.0, PI, 2.0 * PI);
                cv.stroke(&track, &solid(WHITE, 0.10), 12.0, true);
                self.layer_save(cv.pm, key);
            }
            if fr > 0.005 {
                let fill = arc(cx, cy, r - 12.0, PI, PI + PI * fr);
                cv.stroke(&fill, &lin(cx - r, 0.0, cx + r, 0.0, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]), 12.0, true);
            }
            for i in 0..=10 {
                let a = PI + PI * i as f32 / 10.0;
                cv.line(cx + a.cos() * (r - 26.0), cy + a.sin() * (r - 26.0), cx + a.cos() * (r - 31.0), cy + a.sin() * (r - 31.0), &solid(WHITE, 0.5), 1.5);
            }
        }
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, cx, cy - 12.0, 96.0, WHITE, 1.0, 0.14, 1, true);
        self.tx(pm, s, p.unit, cx, cy + 14.0, 15.0, WHITE, 0.75, 0.0, 1, false);
        if p.gear != i32::MIN {
            self.tx(pm, s, &Self::gear_str(p.gear), cx, cy + 56.0, 34.0, mix(c0, c1, fr), 1.0, 0.14, 1, false);
        }
    }

    fn seg_digit(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, x: f32, y: f32, w: f32, h: f32, t: f32, d: Option<usize>, col: Rgb) {
        let g = t * 0.85;
        let ym = y + h * 0.5;
        let sl = |px: f32, py: f32| (px + (y + h - py) * 0.10, py);
        let segs: [((f32, f32), (f32, f32)); 7] = [
            ((x + g, y), (x + w - g, y)),
            ((x + w, y + g), (x + w, ym - g * 0.6)),
            ((x + w, ym + g * 0.6), (x + w, y + h - g)),
            ((x + g, y + h), (x + w - g, y + h)),
            ((x, ym + g * 0.6), (x, y + h - g)),
            ((x, y + g), (x, ym - g * 0.6)),
            ((x + g, ym), (x + w - g, ym)),
        ];
        let mask = d.map_or(0, |d| SEG[d.min(9)]);
        let mut cv = Cv { pm, tf };
        for (i, (a, b)) in segs.iter().enumerate() {
            let on = mask & (1 << i) != 0;
            let (a, b) = (sl(a.0, a.1), sl(b.0, b.1));
            let mut pb = PathBuilder::new();
            pb.move_to(a.0, a.1);
            pb.line_to(b.0, b.1);
            let path = pb.finish();
            if on {
                cv.stroke(&path, &solid(col, 0.25), t + 5.0, true);
                cv.stroke(&path, &solid(col, 1.0), t, true);
            } else {
                cv.stroke(&path, &solid(WHITE, 0.06), t, true);
            }
        }
    }

    // 6: seven-segment LCD with ghost segments
    fn dg_sevenseg(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let (x, y, w, h) = (0.0, 100.0, BASE_W, 176.0);
        let fr = (p.speed / p.gmax).clamp(0.0, 1.0);
        let key = self.layer_key(pm, p, s, 6);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                bg_panel(&mut cv, x, y, w, h, 18.0, p.bg);
                self.layer_save(cv.pm, key);
            }
            let (bx, by, bw) = (22.0, y + h - 26.0, w - 44.0);
            for i in 0..24 {
                let t = i as f32 / 24.0;
                let col = if t > 0.8 { RED } else { mix(c0, c1, t) };
                let lit = t < fr;
                if let Some(r) = rrect(bx + bw * t, by, bw / 24.0 - 3.0, 8.0, 2.0) {
                    cv.fill(&Some(r), &solid(if lit { col } else { WHITE }, if lit { 1.0 } else { 0.10 }));
                }
            }
        }
        let v = p.speed.round().max(0.0) as u32;
        let digs: Vec<usize> = format!("{:3}", v.min(999)).chars().map(|c| c.to_digit(10).map_or(usize::MAX, |d| d as usize)).collect();
        for (i, d) in digs.iter().enumerate() {
            let dx = 92.0 + i as f32 * 76.0;
            let col = mix(c0, c1, fr);
            let dd = if *d == usize::MAX { None } else { Some(*d) };
            self.seg_digit(pm, tf, dx, y + 26.0, 52.0, 92.0, 9.0, dd, col);
        }
        self.tx(pm, s, p.unit, w - 24.0, y + 140.0, 14.0, WHITE, 0.75, 0.0, 2, false);
        if p.gear != i32::MIN {
            let gd = match p.gear { n if n > 0 => Some(n.min(9) as usize), 0 => None, _ => None };
            if p.gear > 0 {
                self.seg_digit(pm, tf, 30.0, y + 44.0, 24.0, 44.0, 5.0, gd, mix(c0, c1, fr));
            } else {
                self.tx(pm, s, &Self::gear_str(p.gear), 42.0, y + 86.0, 44.0, mix(c0, c1, fr), 1.0, 0.14, 1, false);
            }
        }
    }

    // 7: hyper LED - shift-light dots, big gear box, huge speed
    fn dg_led(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, _c1) = p.accent;
        let (x, y, w, h) = (0.0, 96.0, BASE_W, 180.0);
        let rv = p.rev.clamp(0.0, 1.0);
        let key = self.layer_key(pm, p, s, 7);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                bg_panel(&mut cv, x, y, w, h, 20.0, p.bg);
                if p.gear != i32::MIN {
                    let gb = rrect(22.0, y + 58.0, 74.0, 96.0, 14.0);
                    cv.fill(&gb, &solid((0, 0, 0), 0.4));
                    cv.stroke(&gb, &solid(c0, 0.9), 2.0, false);
                }
                self.layer_save(cv.pm, key);
            }
            let n = 15;
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let col = if t < 0.45 { (40, 230, 90) } else if t < 0.8 { (255, 60, 50) } else { (70, 120, 255) };
                let lit = (i as f32 + 0.5) / n as f32 <= rv;
                let xx = 36.0 + (w - 72.0) * t;
                let yy = y + 26.0 - 6.0 * (1.0 - (2.0 * t - 1.0).abs());
                if lit {
                    cv.circle(xx, yy, 11.0, &solid(col, 0.25));
                }
                cv.circle(xx, yy, 6.5, &solid(if lit { col } else { WHITE }, if lit { 1.0 } else { 0.10 }));
            }
        }
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, w - 20.0, y + 134.0, 100.0, WHITE, 1.0, 0.14, 2, true);
        self.tx(pm, s, p.unit, w - 22.0, y + 154.0, 14.0, WHITE, 0.7, 0.0, 2, false);
        if p.gear != i32::MIN {
            self.tx(pm, s, &Self::gear_str(p.gear), 59.0, y + 128.0, 76.0, c0, 1.0, 0.14, 1, false);
        }
    }

    // 8: floating speed + PRND strip (EV minimal)
    fn dg_prnd(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let (x, y, w, h) = (30.0, 90.0, BASE_W - 60.0, 186.0);
        let fr = (p.speed / p.gmax).clamp(0.0, 1.0);
        let key = self.layer_key(pm, p, s, 8);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            let (bx, bw, by) = (x + 40.0, w - 80.0, y + h - 34.0);
            if !hit {
                let panel = rrect(x, y, w, h, 40.0);
                cv.fill(&panel, &lin(0.0, y, 0.0, y + h, vec![(0.0, color((10, 12, 18), 0.25 + 0.5 * p.bg)), (1.0, color((10, 12, 18), 0.55 + 0.4 * p.bg))]));
                cv.line(bx, by, bx + bw, by, &solid(WHITE, 0.14), 3.0);
                self.layer_save(cv.pm, key);
            }
            if fr > 0.005 {
                cv.line(bx, by, bx + bw * fr, by, &lin(bx, 0.0, bx + bw, 0.0, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]), 3.0);
            }
        }
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, BASE_W * 0.5, y + 100.0, 104.0, WHITE, 1.0, 0.0, 1, true);
        let cur = if p.gear == i32::MIN { None } else if p.gear < 0 { Some(1) } else if p.gear == 0 { Some(2) } else { Some(3) };
        for (i, l) in ["P", "R", "N", "D"].iter().enumerate() {
            let on = cur == Some(i);
            let col = if on { c0 } else { WHITE };
            self.tx(pm, s, l, BASE_W * 0.5 - 51.0 + i as f32 * 34.0, y + 138.0, 22.0, col, if on { 1.0 } else { 0.30 }, 0.0, 1, false);
        }
        self.tx(pm, s, p.unit, BASE_W - x - 36.0, y + 138.0, 13.0, WHITE, 0.6, 0.0, 2, false);
    }

    // 9: full rev ring with giant speed inside
    fn dg_ring(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let (cx, cy, r) = (BASE_W * 0.5, BASE_H * 0.5, 128.0);
        let rv = p.rev.clamp(0.0, 1.0);
        let (a0, sweep) = (0.75 * PI, 1.5 * PI);
        let key = self.layer_key(pm, p, s, 9);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                cv.circle(cx, cy, r + 6.0, &solid((0, 0, 0), 0.25 + 0.3 * p.bg));
                let mut face = Paint::default();
                face.anti_alias = true;
                if let Some(sh) = RadialGradient::new(pt(cx, cy), pt(cx, cy), r, vec![GradientStop::new(0.0, color((20, 24, 34), 0.5 + 0.5 * p.bg)), GradientStop::new(1.0, color((4, 5, 8), 0.7 + 0.3 * p.bg))], SpreadMode::Pad, Transform::identity()) {
                    face.shader = sh;
                }
                cv.circle(cx, cy, r, &face);
                let track = arc(cx, cy, r - 12.0, a0, a0 + sweep);
                cv.stroke(&track, &solid(WHITE, 0.09), 14.0, true);
                self.layer_save(cv.pm, key);
            }
            if rv > 0.004 {
                let fill = arc(cx, cy, r - 12.0, a0, a0 + sweep * rv);
                cv.stroke(&fill, &lin(cx - r, 0.0, cx + r, 0.0, vec![(0.0, color(c0, 1.0)), (0.8, color(c1, 1.0)), (0.85, color(RED, 1.0)), (1.0, color(RED, 1.0))]), 14.0, true);
            }
            for i in 0..=36 {
                let a = a0 + sweep * i as f32 / 36.0;
                let major = i % 4 == 0;
                let (ri, ro) = (r - 28.0, r - if major { 36.0 } else { 33.0 });
                cv.line(cx + a.cos() * ri, cy + a.sin() * ri, cx + a.cos() * ro, cy + a.sin() * ro, &solid(WHITE, if major { 0.55 } else { 0.25 }), 1.4);
            }
        }
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, cx, cy + 14.0, 86.0, WHITE, 1.0, 0.14, 1, true);
        self.tx(pm, s, p.unit, cx, cy + 38.0, 14.0, WHITE, 0.7, 0.0, 1, false);
        if p.gear != i32::MIN {
            self.tx(pm, s, &Self::gear_str(p.gear), cx, cy + 86.0, 34.0, mix(c0, c1, rv), 1.0, 0.14, 1, false);
        }
    }

    fn dot_glyph(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, x: f32, y: f32, pitch: f32, idx: usize, col: Rgb) {
        let mut cv = Cv { pm, tf };
        let rows = DOT5X7[idx.min(13)];
        for (ry, row) in rows.iter().enumerate() {
            for cx in 0..5 {
                let on = row & (1 << (4 - cx)) != 0;
                let (px_, py_) = (x + cx as f32 * pitch, y + ry as f32 * pitch);
                if on {
                    cv.circle(px_, py_, pitch * 0.46, &solid(col, 0.22));
                    cv.circle(px_, py_, pitch * 0.36, &solid(col, 1.0));
                } else {
                    cv.circle(px_, py_, pitch * 0.30, &solid(WHITE, 0.07));
                }
            }
        }
    }

    // 10: dot-matrix display
    fn dg_pixel(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let (x, y, w, h) = (0.0, 112.0, BASE_W, 164.0);
        let rv = p.rev.clamp(0.0, 1.0);
        let key = self.layer_key(pm, p, s, 10);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                bg_panel(&mut cv, x, y, w, h, 16.0, p.bg);
                self.layer_save(cv.pm, key);
            }
            let n = 38;
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let lit = (i as f32 + 0.5) / n as f32 <= rv;
                let col = if t > 0.82 { RED } else { mix(c0, c1, t) };
                cv.circle(22.0 + (w - 44.0) * t, y + h - 20.0, 3.0, &solid(if lit { col } else { WHITE }, if lit { 1.0 } else { 0.09 }));
            }
        }
        let v = p.speed.round().max(0.0) as u32;
        let txt = format!("{:3}", v.min(999));
        let pitch = 11.0;
        for (i, ch) in txt.chars().enumerate() {
            let gx = 64.0 + i as f32 * (5.0 * pitch + 11.0) + 6.0;
            if let Some(d) = ch.to_digit(10) {
                self.dot_glyph(pm, tf, gx + 6.0, y + 24.0, pitch, d as usize, c0);
            } else {
                self.dot_glyph(pm, tf, gx + 6.0, y + 24.0, pitch, 15, c0);
            }
        }
        self.tx(pm, s, p.unit, w - 20.0, y + 126.0, 13.0, WHITE, 0.7, 0.0, 2, false);
        if p.gear != i32::MIN {
            self.dot_glyph(pm, tf, 24.0, y + 24.0, 5.0, gear_idx(p.gear), mix(c0, c1, rv));
        }
    }

    // 11: dual pane - speed pane + vertical rev bar with gear
    fn dg_dual(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let rv = p.rev.clamp(0.0, 1.0);
        let (y, h) = (60.0, 216.0);
        let key = self.layer_key(pm, p, s, 11);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            let (bx, by, bw, bh) = (278.0, y + 62.0, 22.0, h - 84.0);
            if !hit {
                bg_panel(&mut cv, 0.0, y, 232.0, h, 18.0, p.bg);
                bg_panel(&mut cv, 244.0, y, 116.0, h, 18.0, p.bg);
                if let Some(r) = rrect(bx, by, bw, bh, 6.0) {
                    cv.fill(&Some(r), &solid(WHITE, 0.10));
                }
                cv.line(0.0 + 20.0, y + h - 42.0, 212.0, y + h - 42.0, &solid(WHITE, 0.12), 1.0);
                self.layer_save(cv.pm, key);
            }
            let fh = bh * rv;
            if fh > 1.0 {
                cv.fill(&rrect(bx, by + bh - fh, bw, fh, 6.0), &lin(0.0, by + bh, 0.0, by, vec![(0.0, color(c0, 1.0)), (0.8, color(c1, 1.0)), (0.82, color(RED, 1.0)), (1.0, color(RED, 1.0))]));
            }
            for i in 1..10 {
                let yy = by + bh * i as f32 / 10.0;
                cv.line(bx, yy, bx + bw, yy, &solid((0, 0, 0), 0.5), 1.4);
            }
            let ry = by + bh * (1.0 - 0.82);
            cv.line(bx - 8.0, ry, bx + bw + 8.0, ry, &solid(RED, 0.9), 2.0);
        }
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, 212.0, y + 118.0, 100.0, WHITE, 1.0, 0.14, 2, true);
        self.tx(pm, s, p.unit, 214.0, y + h - 14.0, 15.0, WHITE, 0.75, 0.0, 2, false);
        if p.gear != i32::MIN {
            self.tx(pm, s, &Self::gear_str(p.gear), 289.0, y + 48.0, 44.0, mix(c0, c1, rv), 1.0, 0.14, 1, false);
        }
    }
}
