//! Smooth anti-aliased renderer (tiny-skia + fontdue). Platform independent so it can be
//! previewed offline; `win.rs` presents the result in a transparent overlay window.

use std::collections::HashMap;
use std::f32::consts::PI;

use tiny_skia::*;

pub mod skins;
pub mod digital;

pub const BASE_W: f32 = 360.0;
pub const BASE_H: f32 = 300.0;
pub const PAD: f32 = 28.0;

type Rgb = (u8, u8, u8);

#[derive(Clone, Copy)]
pub struct Params {
    pub style: u32,
    pub speed: f32, // already in display unit
    pub gmax: f32,
    pub rev: f32,
    pub gear: i32, // i32::MIN = hidden
    pub unit: &'static str,
    pub accent: (Rgb, Rgb),
    pub bg: f32, // 0..1
    pub skin: bool, // use PNG face/needle in the dial style
    pub kind: u8,   // 0 ground vehicle (uses `style`), 1 plane, 2 helicopter, 3 boat
    pub alt: f32,   // altitude in `alt_unit`
    pub alt_unit: &'static str,
    pub vs: f32, // vertical speed in `vs_unit`
    pub vs_full: f32, // full-scale vertical speed (display units)
    pub vs_unit: &'static str,
    pub heading: f32, // degrees, 0 = north
    pub pitch: f32,   // degrees, + = nose up
    pub roll: f32,    // degrees, + = right bank
    pub att: bool,    // pitch/roll valid
    pub variant: u8,  // layout variant for the aircraft/boat kind (0..=2)
}

pub struct Gfx {
    font: Option<fontdue::Font>,
    cache: HashMap<(char, u32), (fontdue::Metrics, Vec<u8>)>,
    pub face: Option<Pixmap>,
    pub needle: Option<Pixmap>,
    /// The needle cropped to its visible pixels, with its offset in and size of the original image (drawing a
    /// rotated pixmap costs per pixel of its whole rectangle, and a needle is a thin strip in a square image).
    needle_crop: Option<(Pixmap, f32, f32, f32, f32)>,
    /// Bumped by `set_skin`, so cached layers built from the old skin are rebuilt.
    skin_gen: u32,
    /// The dial style's static layer (face / rim / ticks / numbers), drawn once and copied in every frame.
    stat: Option<(StatKey, Pixmap)>,
}

/// What the cached static layer depends on.
#[derive(PartialEq, Clone, Copy)]
struct StatKey {
    /// which style / layout drew it
    id: u32,
    /// gear shown (some styles draw a gear box)
    gear: bool,
    w: u32,
    h: u32,
    s: u32,
    accent: (Rgb, Rgb),
    bg: u32,
    skin: bool,
    skin_gen: u32,
}

/// Glyph cache bound: a few sizes of the ~40 characters the HUD uses; cleared when it grows past this
/// (e.g. after many HUD size changes) so it can't grow without limit.
const GLYPH_CACHE_MAX: usize = 600;

const RED: Rgb = (255, 52, 52);
const WHITE: Rgb = (244, 246, 250);

fn color(c: Rgb, a: f32) -> Color {
    Color::from_rgba8(c.0, c.1, c.2, (a.clamp(0.0, 1.0) * 255.0) as u8)
}
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}
fn solid(c: Rgb, a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(c, a));
    p.anti_alias = true;
    p
}
fn pt(x: f32, y: f32) -> Point {
    Point::from_xy(x, y)
}
fn lin(x0: f32, y0: f32, x1: f32, y1: f32, stops: Vec<(f32, Color)>) -> Paint<'static> {
    let mut p = Paint::default();
    p.anti_alias = true;
    let st: Vec<GradientStop> = stops.into_iter().map(|(o, c)| GradientStop::new(o, c)).collect();
    if let Some(sh) = LinearGradient::new(pt(x0, y0), pt(x1, y1), st, SpreadMode::Pad, Transform::identity()) {
        p.shader = sh;
    }
    p
}
fn stroke(w: f32, round: bool) -> Stroke {
    Stroke { width: w, line_cap: if round { LineCap::Round } else { LineCap::Butt }, line_join: LineJoin::Round, ..Stroke::default() }
}
fn arc(cx: f32, cy: f32, r: f32, a0: f32, a1: f32) -> Option<Path> {
    let n = (((a1 - a0).abs() / (PI / 90.0)).ceil() as usize).max(2);
    let mut pb = PathBuilder::new();
    for i in 0..=n {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        let (x, y) = (cx + a.cos() * r, cy + a.sin() * r);
        if i == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
    }
    pb.finish()
}
fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w * 0.5).min(h * 0.5);
    let k = r * 0.5523;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn thousands(v: f32) -> String {
    let n = v.round() as i64;
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{out}") } else { out }
}
fn compass_pt(b: f32) -> &'static str {
    const N: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    N[(((b.rem_euclid(360.0)) / 45.0).round() as usize) % 8]
}
fn bg_panel(cv: &mut Cv, x: f32, y: f32, w: f32, h: f32, r: f32, bg: f32) {
    let panel = rrect(x, y, w, h, r);
    cv.fill(&rrect(x + 2.0, y + 4.0, w, h, r), &solid((0, 0, 0), 0.22));
    cv.fill(&panel, &lin(0.0, y, 0.0, y + h, vec![(0.0, color((24, 28, 38), 0.55 + 0.45 * bg)), (1.0, color((6, 8, 12), 0.70 + 0.30 * bg))]));
    cv.stroke(&panel, &solid(WHITE, 0.12), 1.2, false);
}
/// Artificial horizon ball (sky/ground split rotated by roll, shifted by pitch).
fn attitude(cv: &mut Cv, cx: f32, cy: f32, r: f32, pitch: f32, roll: f32, accent: Rgb) {
    cv.circle(cx, cy, r + 3.0, &solid((0, 0, 0), 0.45));
    cv.circle(cx, cy, r, &solid((58, 138, 224), 1.0));
    if let Some(mut mask) = Mask::new(cv.pm.width(), cv.pm.height()) {
        if let Some(cp) = PathBuilder::from_circle(cx, cy, r) {
            mask.fill_path(&cp, FillRule::Winding, true, cv.tf);
            let off = (pitch / 30.0).clamp(-1.4, 1.4) * r;
            let th = -roll.to_radians();
            let rot = |x: f32, y: f32| (cx + x * th.cos() - y * th.sin(), cy + x * th.sin() + y * th.cos());
            let big = r * 3.0;
            let mut pb = PathBuilder::new();
            let (a, b, c, d) = (rot(-big, off), rot(big, off), rot(big, big), rot(-big, big));
            pb.move_to(a.0, a.1);
            pb.line_to(b.0, b.1);
            pb.line_to(c.0, c.1);
            pb.line_to(d.0, d.1);
            pb.close();
            if let Some(gp) = pb.finish() {
                cv.pm.fill_path(&gp, &solid((140, 92, 46), 1.0), FillRule::Winding, cv.tf, Some(&mask));
            }
            let (l0, l1) = (rot(-big, off), rot(big, off));
            let mut lb = PathBuilder::new();
            lb.move_to(l0.0, l0.1);
            lb.line_to(l1.0, l1.1);
            if let Some(lp) = lb.finish() {
                cv.pm.stroke_path(&lp, &solid(WHITE, 0.95), &stroke(1.6, false), cv.tf, Some(&mask));
            }
        }
    }
    let ring = arc(cx, cy, r, 0.0, 2.0 * PI);
    cv.stroke(&ring, &solid(accent, 1.0), 2.0, false);
    // fixed aircraft symbol
    cv.line(cx - r * 0.7, cy, cx - r * 0.22, cy, &solid((255, 190, 40), 1.0), 2.4);
    cv.line(cx + r * 0.22, cy, cx + r * 0.7, cy, &solid((255, 190, 40), 1.0), 2.4);
    cv.circle(cx, cy, 2.4, &solid((255, 190, 40), 1.0));
}
fn needle(cv: &mut Cv, cx: f32, cy: f32, len: f32, ang: f32, col: Rgb) {
    let (ca, sa) = (ang.cos(), ang.sin());
    let (nx, ny) = (-sa, ca);
    let tip = (cx + ca * len, cy + sa * len);
    let tail = (cx - ca * len * 0.16, cy - sa * len * 0.16);
    let mut pb = PathBuilder::new();
    pb.move_to(tip.0, tip.1);
    pb.line_to(cx + nx * 4.5, cy + ny * 4.5);
    pb.line_to(tail.0 + nx * 2.5, tail.1 + ny * 2.5);
    pb.line_to(tail.0 - nx * 2.5, tail.1 - ny * 2.5);
    pb.line_to(cx - nx * 4.5, cy - ny * 4.5);
    pb.close();
    let path = pb.finish();
    cv.line(cx, cy, tip.0, tip.1, &solid(col, 0.18), 12.0);
    cv.fill(&path, &solid(col, 1.0));
    cv.circle(cx, cy, 10.0, &solid((14, 16, 20), 1.0));
    let ring = arc(cx, cy, 10.0, 0.0, 2.0 * PI);
    cv.stroke(&ring, &solid(col, 1.0), 2.2, false);
}

/// Drawing surface in logical units (scaled + padded onto the pixmap).
/// `pm` cut down to the rectangle of its non-transparent pixels: (crop, x, y, full width, full height).
fn crop_to_alpha(pm: &Pixmap) -> Option<(Pixmap, f32, f32, f32, f32)> {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let d = pm.data();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if d[(y * w + x) * 4 + 3] != 0 {
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x0 >= x1 || y0 >= y1 {
        return None; // fully transparent: nothing to draw
    }
    let mut c = Pixmap::new((x1 - x0) as u32, (y1 - y0) as u32)?;
    let cw = x1 - x0;
    for y in y0..y1 {
        let src = &d[(y * w + x0) * 4..(y * w + x1) * 4];
        c.data_mut()[(y - y0) * cw * 4..(y - y0 + 1) * cw * 4].copy_from_slice(src);
    }
    Some((c, x0 as f32, y0 as f32, w as f32, h as f32))
}

/// Every character the HUD draws: printable ASCII and the degree sign (heading readouts).
pub fn hud_chars() -> impl Iterator<Item = char> {
    (' '..='~').chain(['\u{b0}'])
}

/// The font cut down to `hud_chars()` (glyph outlines and metrics unchanged), as TrueType/OpenType bytes. None if
/// the font can't be parsed or cut down; the caller then loads the whole font.
pub fn subset_font(data: &[u8]) -> Option<Vec<u8>> {
    let face = ttf_parser::Face::parse(data, 0).ok()?;
    let mut remap = subsetter::GlyphRemapper::new();
    remap.remap(0); // .notdef stays glyph 0
    let mut orig: Vec<(char, u16)> = Vec::new();
    for ch in hud_chars() {
        if let Some(g) = face.glyph_index(ch) {
            remap.remap(g.0);
            orig.push((ch, g.0));
        }
    }
    let sub = subsetter::subset(data, 0, &remap).ok()?;
    let map: Vec<(u32, u16)> = orig.into_iter().filter_map(|(c, g)| remap.get(g).map(|n| (c as u32, n))).collect();
    // the subsetter drops the character map (it writes fonts for PDFs); fontdue loads glyphs through it, so put one back
    with_cmap(&sub, &map)
}

/// `font` with a format-12 Unicode `cmap` table for `map` (character, glyph) added.
fn with_cmap(font: &[u8], map: &[(u32, u16)]) -> Option<Vec<u8>> {
    let be16 = |o: usize| font.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let be32 = |o: usize| font.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let version = be32(0)?;
    let n = be16(4)? as usize;
    let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::with_capacity(n + 1);
    for i in 0..n {
        let r = 12 + 16 * i;
        let tag: [u8; 4] = font.get(r..r + 4)?.try_into().ok()?;
        let (off, len) = (be32(r + 8)? as usize, be32(r + 12)? as usize);
        if &tag != b"cmap" {
            tables.push((tag, font.get(off..off + len)?.to_vec()));
        }
    }
    let mut m: Vec<(u32, u16)> = map.to_vec();
    m.sort_unstable();
    m.dedup_by_key(|e| e.0);
    let mut cmap = Vec::with_capacity(28 + 12 * m.len());
    cmap.extend_from_slice(&0u16.to_be_bytes()); // version
    cmap.extend_from_slice(&1u16.to_be_bytes()); // one encoding record
    cmap.extend_from_slice(&3u16.to_be_bytes()); // Windows
    cmap.extend_from_slice(&10u16.to_be_bytes()); // Unicode full repertoire
    cmap.extend_from_slice(&12u32.to_be_bytes()); // subtable offset
    let sub_len = 16 + 12 * m.len() as u32;
    cmap.extend_from_slice(&12u16.to_be_bytes()); // format 12
    cmap.extend_from_slice(&0u16.to_be_bytes());
    cmap.extend_from_slice(&sub_len.to_be_bytes());
    cmap.extend_from_slice(&0u32.to_be_bytes()); // language
    cmap.extend_from_slice(&(m.len() as u32).to_be_bytes());
    for (c, g) in &m {
        cmap.extend_from_slice(&c.to_be_bytes());
        cmap.extend_from_slice(&c.to_be_bytes());
        cmap.extend_from_slice(&(*g as u32).to_be_bytes());
    }
    tables.push((*b"cmap", cmap));
    tables.sort_by(|a, b| a.0.cmp(&b.0));
    let nt = tables.len();
    let (mut es, mut sr) = (0u16, 1usize);
    while sr * 2 <= nt {
        sr *= 2;
        es += 1;
    }
    let mut out = Vec::new();
    out.extend_from_slice(&version.to_be_bytes());
    out.extend_from_slice(&(nt as u16).to_be_bytes());
    out.extend_from_slice(&((sr * 16) as u16).to_be_bytes());
    out.extend_from_slice(&es.to_be_bytes());
    out.extend_from_slice(&((nt * 16 - sr * 16) as u16).to_be_bytes());
    let mut off = 12 + 16 * nt;
    for (tag, data) in &tables {
        let sum = data.chunks(4).fold(0u32, |a, c| {
            let mut w = [0u8; 4];
            w[..c.len()].copy_from_slice(c);
            a.wrapping_add(u32::from_be_bytes(w))
        });
        out.extend_from_slice(tag);
        out.extend_from_slice(&sum.to_be_bytes());
        out.extend_from_slice(&(off as u32).to_be_bytes());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        off += data.len().div_ceil(4) * 4;
    }
    for (_, data) in &tables {
        out.extend_from_slice(data);
        out.resize(out.len().div_ceil(4) * 4, 0);
    }
    Some(out)
}

struct Cv<'a, 'b> {
    pm: &'a mut PixmapMut<'b>,
    tf: Transform,
}
impl Cv<'_, '_> {
    fn fill(&mut self, p: &Option<Path>, paint: &Paint) {
        if let Some(p) = p {
            self.pm.fill_path(p, paint, FillRule::Winding, self.tf, None);
        }
    }
    fn stroke(&mut self, p: &Option<Path>, paint: &Paint, w: f32, round: bool) {
        if let Some(p) = p {
            self.pm.stroke_path(p, paint, &stroke(w, round), self.tf, None);
        }
    }
    fn circle(&mut self, cx: f32, cy: f32, r: f32, paint: &Paint) {
        let p = PathBuilder::from_circle(cx, cy, r);
        self.fill(&p, paint);
    }
    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, paint: &Paint, w: f32) {
        let mut pb = PathBuilder::new();
        pb.move_to(x0, y0);
        pb.line_to(x1, y1);
        let p = pb.finish();
        self.stroke(&p, paint, w, false);
    }
}

impl Gfx {
    pub fn new(font_bytes: Option<Vec<u8>>) -> Self {
        let font = font_bytes.and_then(|b| {
            subset_font(&b)
                .and_then(|sub| fontdue::Font::from_bytes(sub, fontdue::FontSettings::default()).ok())
                .or_else(|| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).ok())
        });
        Self { font, cache: HashMap::new(), face: None, needle: None, needle_crop: None, skin_gen: 0, stat: None }
    }

    pub fn set_skin(&mut self, face: Option<Pixmap>, needle: Option<Pixmap>) {
        self.face = face;
        self.needle_crop = needle.as_ref().and_then(crop_to_alpha);
        self.needle = needle;
        self.skin_gen = self.skin_gen.wrapping_add(1);
        self.stat = None;
    }

    /// Key of the static layer of style / layout `id` for these settings.
    fn layer_key(&self, pm: &PixmapMut<'_>, p: &Params, s: f32, id: u32) -> StatKey {
        StatKey {
            id,
            gear: p.gear != i32::MIN,
            w: pm.width(),
            h: pm.height(),
            s: s.to_bits(),
            accent: p.accent,
            bg: p.bg.to_bits(),
            skin: p.skin && self.face.is_some(),
            skin_gen: self.skin_gen,
        }
    }

    /// Starts a frame: copies in the cached static layer for `key` (true), or clears `pm` (false: the caller draws
    /// the static parts and then calls `layer_save`).
    fn layer_load(&mut self, pm: &mut PixmapMut<'_>, key: &StatKey) -> bool {
        match &self.stat {
            Some((k, layer)) if k == key => {
                pm.data_mut().copy_from_slice(layer.data());
                true
            }
            _ => {
                pm.fill(Color::TRANSPARENT);
                false
            }
        }
    }

    /// Keeps what `pm` holds now (the static parts just drawn) as the layer for `key`.
    fn layer_save(&mut self, pm: &PixmapMut<'_>, key: StatKey) {
        let reuse = self.stat.take().map(|(_, l)| l).filter(|l| l.width() == key.w && l.height() == key.h);
        let Some(mut layer) = reuse.or_else(|| Pixmap::new(key.w, key.h)) else { return };
        layer.data_mut().copy_from_slice(pm.as_ref().data());
        self.stat = Some((key, layer));
    }

    /// Frees everything that is rebuilt on demand (while the HUD is hidden for a while).
    pub fn trim(&mut self) {
        self.stat = None;
        self.cache = HashMap::new();
    }

    pub fn canvas_size(s: f32) -> (u32, u32) {
        (((BASE_W + 2.0 * PAD) * s).ceil() as u32, ((BASE_H + 2.0 * PAD) * s).ceil() as u32)
    }

    fn glyph(&mut self, ch: char, px: u32) -> Option<&(fontdue::Metrics, Vec<u8>)> {
        let font = self.font.as_ref()?;
        if self.cache.len() >= GLYPH_CACHE_MAX && !self.cache.contains_key(&(ch, px)) {
            self.cache.clear();
        }
        Some(self.cache.entry((ch, px)).or_insert_with(|| font.rasterize(ch, px as f32)))
    }

    /// Tabular width of a digit at `px`.
    fn digit_adv(&mut self, px: u32) -> f32 {
        let mut m = 0.0f32;
        for d in '0'..='9' {
            if let Some((mt, _)) = self.glyph(d, px) {
                m = m.max(mt.advance_width);
            }
        }
        m
    }

    fn measure(&mut self, t: &str, px: u32, tab: bool) -> f32 {
        let da = if tab { self.digit_adv(px) } else { 0.0 };
        t.chars().map(|c| if tab && c.is_ascii_digit() { da } else { self.glyph(c, px).map_or(0.0, |g| g.0.advance_width) }).sum()
    }

    /// `x,y` in canvas pixels; y is the baseline. align: 0 left, 1 centre, 2 right.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, pm: &mut PixmapMut<'_>, t: &str, x: f32, y: f32, px: f32, col: Rgb, a: f32, shear: f32, align: u8, tab: bool) {
        if self.font.is_none() || t.is_empty() {
            return;
        }
        let pxi = px.round().max(6.0) as u32;
        let wtot = self.measure(t, pxi, tab);
        let mut pen = match align {
            1 => x - wtot * 0.5,
            2 => x - wtot,
            _ => x,
        };
        let da = if tab { self.digit_adv(pxi) } else { 0.0 };
        let (w, h) = (pm.width() as i32, pm.height() as i32);
        // make sure every glyph is cached first, so the loop below only borrows the cache
        for ch in t.chars() {
            let _ = self.glyph(ch, pxi);
        }
        let data = pm.data_mut();
        for ch in t.chars() {
            let Some((m, bmp)) = self.cache.get(&(ch, pxi)).map(|g| (g.0, &g.1)) else { continue };
            let adv = if tab && ch.is_ascii_digit() { da } else { m.advance_width };
            let gx0 = pen + if tab && ch.is_ascii_digit() { (da - m.advance_width) * 0.5 } else { 0.0 } + m.xmin as f32;
            let gy0 = y - m.height as f32 - m.ymin as f32;
            for row in 0..m.height {
                let py = (gy0 + row as f32).round() as i32;
                if py < 0 || py >= h {
                    continue;
                }
                let sx = ((y - py as f32) * shear).round() as i32;
                for colx in 0..m.width {
                    let cov = bmp[row * m.width + colx] as f32 / 255.0;
                    if cov <= 0.0 {
                        continue;
                    }
                    let pxx = (gx0 + colx as f32).round() as i32 + sx;
                    if pxx < 0 || pxx >= w {
                        continue;
                    }
                    let i = ((py * w + pxx) * 4) as usize;
                    let sa = cov * a;
                    for (k, c) in [col.0, col.1, col.2].into_iter().enumerate() {
                        let d = data[i + k] as f32;
                        data[i + k] = (c as f32 * sa + d * (1.0 - sa)).min(255.0) as u8;
                    }
                    let da_ = data[i + 3] as f32;
                    data[i + 3] = (255.0 * sa + da_ * (1.0 - sa)).min(255.0) as u8;
                }
            }
            pen += adv;
        }
    }

    pub fn render(&mut self, pm: &mut PixmapMut<'_>, p: &Params, s: f32) {
        let tf = Transform::from_scale(s, s).post_translate(PAD * s, PAD * s);
        if !matches!(p.kind, 1..=3) && p.style.min(11) == 0 {
            return self.dial(pm, tf, p, s);
        }
        // every layout starts with layer_load (its cached static layer, or a clear) or clears `pm` itself
        match (p.kind, p.style.min(11)) {
            (1, _) => match p.variant { 1 => self.plane_tapes(pm, tf, p, s), 2 => self.plane_hud(pm, tf, p, s), _ => self.plane(pm, tf, p, s) },
            (2, _) => match p.variant { 1 => self.heli_panel(pm, tf, p, s), 2 => self.heli_bars(pm, tf, p, s), _ => self.heli(pm, tf, p, s) },
            (3, _) => match p.variant { 1 => self.boat_digital(pm, tf, p, s), 2 => self.boat_round(pm, tf, p, s), _ => self.boat(pm, tf, p, s) },
            (_, 4..=11) => self.digital(pm, tf, p, s),
            (_, 0) => self.dial(pm, tf, p, s),
            (_, 1) => self.horizon(pm, tf, p, s),
            (_, 2) => self.minimal(pm, tf, p, s),
            _ => self.sport(pm, tf, p, s),
        }
    }

    fn tx(&mut self, pm: &mut PixmapMut<'_>, s: f32, t: &str, x: f32, y: f32, size: f32, col: Rgb, a: f32, shear: f32, align: u8, tab: bool) {
        // soft shadow then text (logical coords -> canvas px)
        let (px, py) = ((PAD + x) * s, (PAD + y) * s);
        self.text(pm, t, px + 2.0 * s, py + 2.0 * s, size * s, (0, 0, 0), a * 0.45, shear, align, tab);
        self.text(pm, t, px, py, size * s, col, a, shear, align, tab);
    }

    fn gear_str(g: i32) -> String {
        match g {
            -1 => "R".into(),
            0 => "N".into(),
            n => n.to_string(),
        }
    }

    /// Generates a dial face PNG (square, `px` wide) matching the built-in Most Wanted face.
    pub fn make_face(&mut self, px: u32, accent: (Rgb, Rgb), bg: f32) -> Pixmap {
        let mut pm = Pixmap::new(px, px).unwrap();
        let k = px as f32 / 280.0;
        let tf = Transform::from_scale(k, k);
        let (c0, c1) = accent;
        let (r, cx, cy) = (140.0, 140.0, 140.0);
        let (a0, sweep) = (0.75 * PI, 1.5 * PI);
        {
            let mut cv = Cv { pm: &mut pm.as_mut(), tf };
            let rim = lin(0.0, 0.0, 0.0, 280.0, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]);
            cv.circle(cx, cy, r, &rim);
            let mut face = Paint::default();
            face.anti_alias = true;
            if let Some(sh) = RadialGradient::new(
                pt(cx, cy - 30.0),
                pt(cx, cy - 30.0),
                r * 1.1,
                vec![GradientStop::new(0.0, color((34, 40, 52), 0.55 + 0.45 * bg)), GradientStop::new(1.0, color((6, 8, 12), 0.65 + 0.35 * bg))],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                face.shader = sh;
            }
            cv.circle(cx, cy, r - 5.0, &face);
            let ring = arc(cx, cy, r - 5.5, 0.0, 2.0 * PI);
            cv.stroke(&ring, &solid(WHITE, 0.10), 1.2, false);
            let gloss = arc(cx, cy, r - 12.0, 1.15 * PI, 1.85 * PI);
            cv.stroke(&gloss, &solid(WHITE, 0.07), 10.0, true);
            let band = arc(cx, cy, r * 0.885, a0 + sweep * 0.78, a0 + sweep);
            cv.stroke(&band, &solid(RED, 0.95), 5.0, false);
            for i in 0..=18 {
                let t = i as f32 / 18.0;
                let a = a0 + sweep * t;
                let major = i % 2 == 0;
                let (ri, ro) = if major { (r * 0.76, r * 0.93) } else { (r * 0.84, r * 0.93) };
                let col = if t > 0.78 { RED } else { WHITE };
                cv.line(cx + a.cos() * ri, cy + a.sin() * ri, cx + a.cos() * ro, cy + a.sin() * ro, &solid(col, if major { 0.95 } else { 0.6 }), if major { 3.0 } else { 1.6 });
            }
        }
        for i in 0..=9 {
            let a = a0 + sweep * i as f32 / 9.0;
            let red = i as f32 / 9.0 > 0.78;
            let (x, y) = ((cx + a.cos() * r * 0.70) * k, (cy + a.sin() * r * 0.70 + 6.0) * k);
            self.text(&mut pm.as_mut(), &i.to_string(), x, y, 16.0 * k, if red { RED } else { WHITE }, 0.9, 0.0, 1, false);
        }
        pm
    }

    /// Generates a needle PNG: square, pointing up, pivot at the image centre.
    pub fn make_needle(px: u32, accent: (Rgb, Rgb)) -> Pixmap {
        let mut pm = Pixmap::new(px, px).unwrap();
        let k = px as f32 / 280.0;
        let tf = Transform::from_scale(k, k);
        let (cx, cy, r) = (140.0, 140.0, 140.0);
        let ncol = accent.0;
        let mut cv = Cv { pm: &mut pm.as_mut(), tf };
        let mut pb = PathBuilder::new();
        pb.move_to(cx, cy - r * 0.90);
        pb.line_to(cx + 5.0, cy);
        pb.line_to(cx + 3.0, cy + r * 0.16);
        pb.line_to(cx - 3.0, cy + r * 0.16);
        pb.line_to(cx - 5.0, cy);
        pb.close();
        let path = pb.finish();
        cv.line(cx, cy + r * 0.12, cx, cy - r * 0.90, &solid(ncol, 0.18), 14.0);
        cv.fill(&path, &solid(ncol, 1.0));
        pm
    }

    // ---- shared pieces for the variants ----
    /// Horizontal heading tape drawn inside `x0..x1`, top at `y`, height `h`.
    #[allow(clippy::too_many_arguments)]
    fn htape(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, s: f32, hd: f32, x0: f32, x1: f32, y: f32, h: f32, c0: Rgb) {
        let tc = (x0 + x1) * 0.5;
        let k = (x1 - x0 - 16.0) / 90.0;
        {
            let mut cv = Cv { pm, tf };
            let mut d = ((hd - 45.0) / 5.0).floor() * 5.0;
            while d <= hd + 45.0 {
                let x = tc + (d - hd) * k;
                if x >= x0 + 8.0 && x <= x1 - 8.0 {
                    let dn = d.rem_euclid(360.0).round() as i32;
                    let len = if dn % 10 == 0 { h * 0.28 } else { h * 0.16 };
                    cv.line(x, y + 4.0, x, y + 4.0 + len, &solid(WHITE, if dn % 10 == 0 { 0.85 } else { 0.5 }), 1.5);
                }
                d += 5.0;
            }
            let mut tri = PathBuilder::new();
            tri.move_to(tc - 5.0, y - 1.0);
            tri.line_to(tc + 5.0, y - 1.0);
            tri.line_to(tc, y + 7.0);
            tri.close();
            let tri = tri.finish();
            cv.fill(&tri, &solid(c0, 1.0));
        }
        let mut d = ((hd - 45.0) / 30.0).floor() * 30.0;
        while d <= hd + 45.0 {
            let x = tc + (d - hd) * k;
            if x >= x0 + 12.0 && x <= x1 - 12.0 {
                let dn = d.rem_euclid(360.0).round() as i32;
                let lab = match dn { 0 => "N".to_string(), 90 => "E".to_string(), 180 => "S".to_string(), 270 => "W".to_string(), _ => format!("{:02}", dn / 10) };
                self.tx(pm, s, &lab, x, y + h - 5.0, 12.0, WHITE, 0.9, 0.0, 1, false);
            }
            d += 30.0;
        }
    }

    /// Vertical value tape (airspeed / altitude). `left_edge` = ticks on the left edge of the strip.
    #[allow(clippy::too_many_arguments)]
    fn vtape(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, s: f32, val: f32, step: f32, x: f32, y: f32, w: f32, h: f32, left_edge: bool, c0: Rgb, bg: f32) {
        let ppu = h / (step * 8.0);
        let yc = y + h * 0.5;
        {
            let mut cv = Cv { pm, tf };
            cv.fill(&rrect(x, y, w, h, 8.0), &solid((6, 8, 12), 0.45 + 0.4 * bg));
            cv.stroke(&rrect(x, y, w, h, 8.0), &solid(WHITE, 0.12), 1.0, false);
            let i0 = ((val - 4.5 * step) / step).floor() as i32;
            let i1 = ((val + 4.5 * step) / step).ceil() as i32;
            for i in i0..=i1 {
                let v = i as f32 * step;
                let yy = yc - (v - val) * ppu;
                if yy < y + 5.0 || yy > y + h - 5.0 || v < 0.0 {
                    continue;
                }
                let long = i % 2 == 0;
                let l = if long { 12.0 } else { 7.0 };
                let (xa, xb) = if left_edge { (x + 2.0, x + 2.0 + l) } else { (x + w - 2.0 - l, x + w - 2.0) };
                cv.line(xa, yy, xb, yy, &solid(WHITE, if long { 0.85 } else { 0.5 }), 1.5);
            }
        }
        let i0 = ((val - 4.5 * step) / step).floor() as i32;
        let i1 = ((val + 4.5 * step) / step).ceil() as i32;
        for i in i0..=i1 {
            let v = i as f32 * step;
            let yy = yc - (v - val) * ppu;
            if i % 2 == 0 && v >= 0.0 && yy > y + 14.0 && yy < y + h - 14.0 && (yy - yc).abs() > 16.0 {
                let tx = if left_edge { x + 20.0 } else { x + w - 20.0 };
                self.tx(pm, s, &thousands(v), tx, yy + 4.5, 12.0, WHITE, 0.85, 0.0, if left_edge { 0 } else { 2 }, false);
            }
        }
        {
            let mut cv = Cv { pm, tf };
            let bx = if left_edge { x - 2.0 } else { x + 2.0 };
            let bw = w - 2.0;
            cv.fill(&rrect(bx, yc - 14.0, bw, 28.0, 6.0), &solid((0, 0, 0), 0.85));
            cv.stroke(&rrect(bx, yc - 14.0, bw, 28.0, 6.0), &solid(c0, 1.0), 1.6, false);
        }
        self.tx(pm, s, &thousands(val), x + w * 0.5 + if left_edge { -1.0 } else { 1.0 }, yc + 6.0, 17.0, WHITE, 1.0, 0.0, 1, true);
    }

    // ---------------- Plane variant 1: glass tapes ----------------
    fn plane_tapes(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let hd = p.heading.rem_euclid(360.0);
        let key = self.layer_key(pm, p, s, 110);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            // horizon window
            let (hx, hy, hw, hh) = (76.0, 28.0, 208.0, 190.0);
            let win = rrect(hx, hy, hw, hh, 10.0);
            if !hit {
                bg_panel(&mut cv, 0.0, 0.0, BASE_W, BASE_H, 16.0, p.bg);
                cv.fill(&win, &solid((58, 138, 224), 1.0));
                self.layer_save(cv.pm, key);
            }
            if let (Some(mut mask), Some(wp)) = (Mask::new(cv.pm.width(), cv.pm.height()), win.clone()) {
                mask.fill_path(&wp, FillRule::Winding, true, cv.tf);
                let (cx, cy) = (hx + hw * 0.5, hy + hh * 0.5);
                let off = if p.att { p.pitch * 3.0 } else { 0.0 };
                let th = if p.att { -p.roll.to_radians() } else { 0.0 };
                let rot = |x: f32, y: f32| (cx + x * th.cos() - y * th.sin(), cy + x * th.sin() + y * th.cos());
                let big = 400.0;
                let mut pb = PathBuilder::new();
                let (a, b, c, d) = (rot(-big, off), rot(big, off), rot(big, big), rot(-big, big));
                pb.move_to(a.0, a.1);
                pb.line_to(b.0, b.1);
                pb.line_to(c.0, c.1);
                pb.line_to(d.0, d.1);
                pb.close();
                if let Some(gp) = pb.finish() {
                    cv.pm.fill_path(&gp, &solid((140, 92, 46), 1.0), FillRule::Winding, cv.tf, Some(&mask));
                }
                for k in -3..=3 {
                    let yy = off - k as f32 * 10.0 * 3.0;
                    let half = if k == 0 { 130.0 } else if k % 2 == 0 { 26.0 } else { 16.0 };
                    let (l0, l1) = (rot(-half, yy), rot(half, yy));
                    let mut lb = PathBuilder::new();
                    lb.move_to(l0.0, l0.1);
                    lb.line_to(l1.0, l1.1);
                    if let Some(lp) = lb.finish() {
                        cv.pm.stroke_path(&lp, &solid(WHITE, if k == 0 { 0.95 } else { 0.8 }), &stroke(if k == 0 { 2.0 } else { 1.5 }, false), cv.tf, Some(&mask));
                    }
                }
            }
            cv.stroke(&win, &solid(WHITE, 0.25), 1.2, false);
            let (cx, cy) = (hx + hw * 0.5, hy + hh * 0.5);
            cv.line(cx - 40.0, cy, cx - 12.0, cy, &solid((255, 190, 40), 1.0), 3.0);
            cv.line(cx + 12.0, cy, cx + 40.0, cy, &solid((255, 190, 40), 1.0), 3.0);
            cv.circle(cx, cy, 3.0, &solid((255, 190, 40), 1.0));
            // VS strip
            cv.fill(&rrect(76.0, 232.0, 208.0, 8.0, 4.0), &solid(WHITE, 0.12));
            let vf = (p.vs / p.vs_full).clamp(-1.0, 1.0);
            if vf.abs() > 0.02 {
                let half = 104.0;
                let (x0, w0) = if vf > 0.0 { (180.0, half * vf) } else { (180.0 + half * vf, -half * vf) };
                cv.fill(&rrect(x0, 232.0, w0.max(4.0), 8.0, 4.0), &solid(if vf > 0.0 { c0 } else { c1 }, 1.0));
            }
            cv.line(180.0, 229.0, 180.0, 243.0, &solid(WHITE, 0.8), 1.5);
        }
        let step_s = (p.gmax / 20.0).max(1.0);
        let step_a = if p.alt_unit == "FT" { 100.0 } else { 50.0 };
        self.vtape(pm, tf, s, p.speed.max(0.0), step_s, 8.0, 28.0, 62.0, 190.0, true, c0, p.bg);
        self.vtape(pm, tf, s, p.alt.max(0.0), step_a, 290.0, 28.0, 62.0, 190.0, false, c0, p.bg);
        self.tx(pm, s, p.unit, 39.0, 20.0, 12.0, WHITE, 0.7, 0.0, 1, false);
        self.tx(pm, s, p.alt_unit, 321.0, 20.0, 12.0, WHITE, 0.7, 0.0, 1, false);
        self.tx(pm, s, &format!("{}{} {}", if p.vs >= 0.0 { "+" } else { "-" }, thousands(p.vs.abs()), p.vs_unit), 180.0, 262.0, 13.0, mix(c0, c1, (p.vs.abs() / p.vs_full).clamp(0.0, 1.0)), 1.0, 0.0, 1, false);
        self.htape(pm, tf, s, hd, 76.0, 284.0, 268.0, 30.0, c0);
        self.tx(pm, s, &format!("{:03}\u{b0}", hd.round() as i32 % 360), 39.0, 262.0, 18.0, WHITE, 0.95, 0.0, 1, true);
        self.tx(pm, s, compass_pt(hd), 321.0, 262.0, 18.0, WHITE, 0.95, 0.0, 1, false);
    }

    // ---------------- Plane variant 2: HUD ----------------
    fn plane_hud(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let hd = p.heading.rem_euclid(360.0);
        let (cx, cy, ppd) = (180.0, 150.0, 3.0);
        pm.fill(Color::TRANSPARENT); // all of this layout moves
        {
            let mut cv = Cv { pm, tf };
            let th = if p.att { -p.roll.to_radians() } else { 0.0 };
            let pitch = if p.att { p.pitch } else { 0.0 };
            let rot = |x: f32, y: f32| (cx + x * th.cos() - y * th.sin(), cy + x * th.sin() + y * th.cos());
            let col = solid(c0, 0.95);
            let shadow = solid((0, 0, 0), 0.35);
            for k in -4..=4 {
                let y = (pitch - k as f32 * 10.0) * ppd;
                if y.abs() > 110.0 {
                    continue;
                }
                let segs: Vec<(f32, f32)> = if k == 0 { vec![(-80.0, -22.0), (22.0, 80.0)] } else { vec![(-52.0, -16.0), (16.0, 52.0)] };
                for (a, b) in segs {
                    let (p0, p1) = (rot(a, y), rot(b, y));
                    let mut lb = PathBuilder::new();
                    lb.move_to(p0.0, p0.1);
                    lb.line_to(p1.0, p1.1);
                    if let Some(lp) = lb.finish() {
                        cv.pm.stroke_path(&lp, &shadow, &stroke(4.0, false), cv.tf, None);
                        cv.pm.stroke_path(&lp, &col, &stroke(2.0, false), cv.tf, None);
                    }
                    if k != 0 {
                        let end = if a < 0.0 { p0 } else { p1 };
                        let dir = if k > 0 { 1.0 } else { -1.0 };
                        let e2 = rot(if a < 0.0 { a } else { b }, y + 7.0 * dir);
                        let mut tb = PathBuilder::new();
                        tb.move_to(end.0, end.1);
                        tb.line_to(e2.0, e2.1);
                        if let Some(tp) = tb.finish() {
                            cv.pm.stroke_path(&tp, &col, &stroke(2.0, false), cv.tf, None);
                        }
                    }
                }
            }
            cv.line(cx - 24.0, cy, cx - 8.0, cy, &solid((255, 255, 255), 1.0), 3.0);
            cv.line(cx + 8.0, cy, cx + 24.0, cy, &solid((255, 255, 255), 1.0), 3.0);
            cv.circle(cx, cy, 3.0, &solid((255, 255, 255), 1.0));
            cv.fill(&rrect(cx - 40.0, 10.0, 80.0, 30.0, 8.0), &solid((0, 0, 0), 0.35 + 0.4 * p.bg));
            cv.stroke(&rrect(cx - 40.0, 10.0, 80.0, 30.0, 8.0), &solid(c0, 0.8), 1.4, false);
        }
        self.tx(pm, s, &format!("{:03}\u{b0}", hd.round() as i32 % 360), cx, 33.0, 22.0, WHITE, 1.0, 0.0, 1, true);
        self.tx(pm, s, p.unit, 14.0, 108.0, 12.0, WHITE, 0.7, 0.0, 0, false);
        self.tx(pm, s, &format!("{}", p.speed.round().max(0.0) as u32), 14.0, 150.0, 40.0, WHITE, 1.0, 0.18, 0, true);
        self.tx(pm, s, p.alt_unit, 346.0, 108.0, 12.0, WHITE, 0.7, 0.0, 2, false);
        self.tx(pm, s, &thousands(p.alt), 346.0, 150.0, 40.0, WHITE, 1.0, 0.18, 2, true);
        self.tx(pm, s, &format!("{}{} {}", if p.vs >= 0.0 { "+" } else { "-" }, thousands(p.vs.abs()), p.vs_unit), 346.0, 178.0, 15.0, mix(c0, c1, (p.vs.abs() / p.vs_full).clamp(0.0, 1.0)), 1.0, 0.0, 2, false);
    }

    // ---------------- Helicopter variant 1: digital panel ----------------
    fn heli_panel(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let hd = p.heading.rem_euclid(360.0);
        let key = self.layer_key(pm, p, s, 121);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                bg_panel(&mut cv, 0.0, 30.0, BASE_W, 262.0, 16.0, p.bg);
                bg_panel(&mut cv, 0.0, 0.0, BASE_W, 36.0, 10.0, p.bg);
                cv.line(170.0, 60.0, 170.0, 276.0, &solid(WHITE, 0.10), 1.2);
                self.layer_save(cv.pm, key);
            }
            attitude(&mut cv, 82.0, 176.0, 62.0, if p.att { p.pitch } else { 0.0 }, if p.att { p.roll } else { 0.0 }, c0);
        }
        self.htape(pm, tf, s, hd, 6.0, 354.0, 2.0, 32.0, c0);
        self.tx(pm, s, "SPEED", 184.0, 66.0, 12.0, WHITE, 0.6, 0.0, 0, false);
        self.tx(pm, s, p.unit, 346.0, 66.0, 12.0, WHITE, 0.6, 0.0, 2, false);
        self.tx(pm, s, &format!("{}", p.speed.round().max(0.0) as u32), 346.0, 118.0, 56.0, WHITE, 1.0, 0.18, 2, true);
        self.tx(pm, s, "ALT", 184.0, 150.0, 12.0, WHITE, 0.6, 0.0, 0, false);
        self.tx(pm, s, p.alt_unit, 346.0, 150.0, 12.0, WHITE, 0.6, 0.0, 2, false);
        self.tx(pm, s, &thousands(p.alt), 346.0, 184.0, 34.0, WHITE, 1.0, 0.18, 2, true);
        self.tx(pm, s, "V/S", 184.0, 214.0, 12.0, WHITE, 0.6, 0.0, 0, false);
        self.tx(pm, s, p.vs_unit, 346.0, 214.0, 12.0, WHITE, 0.6, 0.0, 2, false);
        self.tx(pm, s, &format!("{}{}", if p.vs >= 0.0 { "+" } else { "-" }, thousands(p.vs.abs())), 346.0, 248.0, 30.0, mix(c0, c1, (p.vs.abs() / p.vs_full).clamp(0.0, 1.0)), 1.0, 0.18, 2, true);
        self.tx(pm, s, &format!("{:03}\u{b0} {}", hd.round() as i32 % 360, compass_pt(hd)), 82.0, 282.0, 16.0, WHITE, 0.9, 0.0, 1, false);
    }

    // ---------------- Helicopter variant 2: bars ----------------
    fn heli_bars(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let hd = p.heading.rem_euclid(360.0);
        let sf = (p.speed / p.gmax).clamp(0.0, 1.0);
        let alt_full = if p.alt_unit == "FT" { 5000.0 } else { 1500.0 };
        let af = (p.alt / alt_full).clamp(0.0, 1.0);
        let vf = (p.vs / p.vs_full).clamp(-1.0, 1.0);
        let key = self.layer_key(pm, p, s, 122);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                bg_panel(&mut cv, 0.0, 0.0, BASE_W, 46.0, 12.0, p.bg);
                bg_panel(&mut cv, 0.0, 54.0, 262.0, 244.0, 16.0, p.bg);
                for y in [128.0, 204.0, 270.0] {
                    cv.fill(&rrect(16.0, y, 230.0, 10.0, 5.0), &solid(WHITE, 0.12)); // bar tracks
                }
                self.layer_save(cv.pm, key);
            }
            let grad = |x0: f32, x1: f32| lin(x0, 0.0, x1, 0.0, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]);
            // speed bar
            if sf > 0.01 {
                cv.fill(&rrect(16.0, 128.0, (230.0 * sf).max(10.0), 10.0, 5.0), &grad(16.0, 246.0));
            }
            // altitude bar
            if af > 0.01 {
                cv.fill(&rrect(16.0, 204.0, (230.0 * af).max(10.0), 10.0, 5.0), &grad(16.0, 246.0));
            }
            // vertical speed bar (centre zero)
            if vf.abs() > 0.02 {
                let (x0, w0) = if vf > 0.0 { (131.0, 115.0 * vf) } else { (131.0 + 115.0 * vf, -115.0 * vf) };
                cv.fill(&rrect(x0, 270.0, w0.max(5.0), 10.0, 5.0), &solid(if vf > 0.0 { c0 } else { c1 }, 1.0));
            }
            cv.line(131.0, 266.0, 131.0, 284.0, &solid(WHITE, 0.85), 1.6);
            attitude(&mut cv, 312.0, 130.0, 42.0, if p.att { p.pitch } else { 0.0 }, if p.att { p.roll } else { 0.0 }, c0);
            cv.fill(&rrect(268.0, 200.0, 88.0, 40.0, 10.0), &solid((0, 0, 0), 0.35 + 0.4 * p.bg));
        }
        self.htape(pm, tf, s, hd, 6.0, 354.0, 2.0, 40.0, c0);
        self.tx(pm, s, "SPEED", 16.0, 84.0, 12.0, WHITE, 0.6, 0.0, 0, false);
        self.tx(pm, s, p.unit, 246.0, 84.0, 12.0, WHITE, 0.6, 0.0, 2, false);
        self.tx(pm, s, &format!("{}", p.speed.round().max(0.0) as u32), 246.0, 122.0, 40.0, WHITE, 1.0, 0.18, 2, true);
        self.tx(pm, s, "ALTITUDE", 16.0, 160.0, 12.0, WHITE, 0.6, 0.0, 0, false);
        self.tx(pm, s, p.alt_unit, 246.0, 160.0, 12.0, WHITE, 0.6, 0.0, 2, false);
        self.tx(pm, s, &thousands(p.alt), 246.0, 198.0, 40.0, WHITE, 1.0, 0.18, 2, true);
        self.tx(pm, s, "VERTICAL SPEED", 16.0, 236.0, 12.0, WHITE, 0.6, 0.0, 0, false);
        self.tx(pm, s, p.vs_unit, 246.0, 236.0, 12.0, WHITE, 0.6, 0.0, 2, false);
        self.tx(pm, s, &format!("{}{}", if p.vs >= 0.0 { "+" } else { "-" }, thousands(p.vs.abs())), 246.0, 264.0, 24.0, mix(c0, c1, (p.vs.abs() / p.vs_full).clamp(0.0, 1.0)), 1.0, 0.18, 2, true);
        self.tx(pm, s, &format!("{:03}\u{b0} {}", hd.round() as i32 % 360, compass_pt(hd)), 312.0, 226.0, 15.0, WHITE, 1.0, 0.0, 1, false);
    }

    // ---------------- Boat variant 1: digital ----------------
    fn boat_digital(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let hd = p.heading.rem_euclid(360.0);
        let fr = (p.speed / p.gmax).clamp(0.0, 1.0);
        let key = self.layer_key(pm, p, s, 131);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                bg_panel(&mut cv, 0.0, 44.0, BASE_W, 252.0, 18.0, p.bg);
                // waves
                for (k, al) in [0.22f32, 0.14].into_iter().enumerate() {
                    let mut wb = PathBuilder::new();
                    let base = 256.0 + k as f32 * 8.0;
                    wb.move_to(14.0, 290.0);
                    for i in 0..=40 {
                        let x = 14.0 + 332.0 * i as f32 / 40.0;
                        wb.line_to(x, base + (i as f32 * 0.6 + k as f32 * 1.9).sin() * 4.0);
                    }
                    wb.line_to(346.0, 290.0);
                    wb.close();
                    if let Some(wp) = wb.finish() {
                        cv.fill(&Some(wp), &solid(c0, al));
                    }
                }
                self.layer_save(cv.pm, key);
            }
            // segmented speed bar
            let n = 36;
            let sw = 332.0 / n as f32;
            for i in 0..n {
                let t = i as f32 / n as f32;
                let col = if t < fr { mix(c0, c1, t) } else { (255, 255, 255) };
                let a = if t < fr { 1.0 } else { 0.14 };
                cv.fill(&rrect(14.0 + i as f32 * sw, 226.0, sw - 3.0, 12.0, 3.0), &solid(col, a));
            }
        }
        self.htape(pm, tf, s, hd, 8.0, 352.0, 52.0, 34.0, c0);
        self.tx(pm, s, &format!("{}", p.speed.round().max(0.0) as u32), 180.0, 190.0, 96.0, WHITE, 1.0, 0.18, 1, true);
        self.tx(pm, s, p.unit, 180.0, 214.0, 15.0, WHITE, 0.8, 0.0, 1, false);
        self.tx(pm, s, &format!("{:03}\u{b0} {}", hd.round() as i32 % 360, compass_pt(hd)), 180.0, 110.0, 18.0, c0, 1.0, 0.0, 1, false);
    }

    // ---------------- Boat variant 2: round dial ----------------
    fn boat_round(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let (cx, cy, r) = (180.0, 164.0, 124.0);
        let (a0, sweep) = (0.75 * PI, 1.5 * PI);
        let fr = (p.speed / p.gmax).clamp(0.0, 1.0);
        let hd = p.heading.rem_euclid(360.0);
        let key = self.layer_key(pm, p, s, 132);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                cv.fill(&rrect(cx - 56.0, 0.0, 112.0, 22.0, 11.0), &solid((0, 0, 0), 0.35 + 0.4 * p.bg));
                cv.circle(cx, cy, r + 7.0, &solid((0, 0, 0), 0.25));
                cv.circle(cx, cy, r + 3.0, &lin(0.0, cy - r, 0.0, cy + r, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]));
                cv.circle(cx, cy, r, &lin(0.0, cy - r, 0.0, cy + r, vec![(0.0, color((14, 30, 44), 0.6 + 0.4 * p.bg)), (1.0, color((4, 12, 20), 0.75 + 0.25 * p.bg))]));
                let track = arc(cx, cy, r * 0.88, a0, a0 + sweep);
                cv.stroke(&track, &solid(WHITE, 0.10), 7.0, false);
                self.layer_save(cv.pm, key);
            }
            let n = 80;
            let upto = (fr * n as f32).ceil() as i32;
            for i in 0..upto {
                let t0 = i as f32 / n as f32;
                let t1 = ((i + 1) as f32 / n as f32).min(fr);
                let seg = arc(cx, cy, r * 0.88, a0 + sweep * t0, a0 + sweep * t1 + 0.004);
                cv.stroke(&seg, &solid(mix(c0, c1, t0), 1.0), 7.0, false);
            }
            for i in 0..=20 {
                let a = a0 + sweep * i as f32 / 20.0;
                let major = i % 2 == 0;
                let (ri, ro) = if major { (r * 0.68, r * 0.78) } else { (r * 0.73, r * 0.78) };
                cv.line(cx + a.cos() * ri, cy + a.sin() * ri, cx + a.cos() * ro, cy + a.sin() * ro, &solid(WHITE, if major { 0.9 } else { 0.45 }), if major { 2.4 } else { 1.3 });
            }
            needle(&mut cv, cx, cy, r * 0.74, a0 + sweep * fr, c0);
            for (k, al) in [(0usize, 0.22f32), (1, 0.13)] {
                let mut wb = PathBuilder::new();
                for i in 0..=36 {
                    let x = cx - 64.0 + 128.0 * i as f32 / 36.0;
                    let y = cy + 86.0 + k as f32 * 7.0 + (i as f32 * 0.6 + k as f32 * 1.7).sin() * 3.0;
                    if i == 0 { wb.move_to(x, y) } else { wb.line_to(x, y) }
                }
                let wp = wb.finish();
                cv.stroke(&wp, &solid(c0, al), 2.0, true);
            }
        }
        for i in (0..=10).step_by(2) {
            let a = a0 + sweep * i as f32 / 10.0;
            if i == 0 || i == 10 {
                continue;
            }
            self.tx(pm, s, &format!("{}", (p.gmax * i as f32 / 10.0).round() as i32), cx + a.cos() * r * 0.56, cy + a.sin() * r * 0.56 + 5.0, 12.0, WHITE, 0.8, 0.0, 1, false);
        }
        self.tx(pm, s, &format!("{:03}\u{b0} {}", hd.round() as i32 % 360, compass_pt(hd)), cx, 15.0, 14.0, c0, 1.0, 0.0, 1, false);
        self.tx(pm, s, &format!("{}", p.speed.round().max(0.0) as u32), cx, cy + 62.0, 52.0, WHITE, 1.0, 0.18, 1, true);
        self.tx(pm, s, p.unit, cx, cy + 78.0, 12.0, WHITE, 0.75, 0.0, 1, false);
    }

    // ---------------- Aircraft: plane ----------------
    fn plane(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let (cx, cy, r) = (116.0, 178.0, 96.0);
        let (a0, sweep) = (0.75 * PI, 1.5 * PI);
        let fr = (p.speed / p.gmax).clamp(0.0, 1.0);
        let hd = p.heading.rem_euclid(360.0);
        let key = self.layer_key(pm, p, s, 100);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                bg_panel(&mut cv, 0.0, 54.0, BASE_W, 244.0, 18.0, p.bg);
                bg_panel(&mut cv, 0.0, 0.0, BASE_W, 46.0, 12.0, p.bg);
                self.layer_save(cv.pm, key);
            }
            // heading tape
            let (tx0, tx1, tc) = (16.0, 344.0, 180.0);
            let k = (tx1 - tx0) / 90.0;
            let mut d = ((hd - 45.0) / 5.0).floor() * 5.0;
            while d <= hd + 45.0 {
                let x = tc + (d - hd) * k;
                if x >= tx0 && x <= tx1 {
                    let dn = d.rem_euclid(360.0).round() as i32;
                    let len = if dn % 10 == 0 { 11.0 } else { 6.0 };
                    cv.line(x, 6.0, x, 6.0 + len, &solid(WHITE, if dn % 10 == 0 { 0.85 } else { 0.5 }), 1.6);
                }
                d += 5.0;
            }
            let mut tri = PathBuilder::new();
            tri.move_to(tc - 6.0, 0.0);
            tri.line_to(tc + 6.0, 0.0);
            tri.line_to(tc, 9.0);
            tri.close();
            let tri = tri.finish();
            cv.fill(&tri, &solid(c0, 1.0));
            // dial
            cv.circle(cx, cy, r + 4.0, &lin(0.0, cy - r, 0.0, cy + r, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]));
            cv.circle(cx, cy, r, &solid((8, 10, 14), 0.92));
            let band = arc(cx, cy, r * 0.86, a0 + sweep * 0.9, a0 + sweep);
            cv.stroke(&band, &solid(RED, 0.95), 4.0, false);
            for i in 0..=20 {
                let t = i as f32 / 20.0;
                let a = a0 + sweep * t;
                let major = i % 2 == 0;
                let (ri, ro) = if major { (r * 0.76, r * 0.93) } else { (r * 0.84, r * 0.93) };
                let col = if t > 0.9 { RED } else { WHITE };
                cv.line(cx + a.cos() * ri, cy + a.sin() * ri, cx + a.cos() * ro, cy + a.sin() * ro, &solid(col, if major { 0.95 } else { 0.55 }), if major { 2.6 } else { 1.4 });
            }
            needle(&mut cv, cx, cy, r * 0.88, a0 + sweep * fr, if fr > 0.9 { RED } else { c0 });
            // vertical speed bar
            let (bx, by, bw) = (238.0, 232.0, 108.0);
            cv.fill(&rrect(bx, by, bw, 9.0, 4.5), &solid(WHITE, 0.12));
            let vf = (p.vs / p.vs_full).clamp(-1.0, 1.0);
            let half = bw * 0.5;
            if vf.abs() > 0.02 {
                let (x0, w0) = if vf > 0.0 { (bx + half, half * vf) } else { (bx + half + half * vf, -half * vf) };
                cv.fill(&rrect(x0, by, w0.max(4.0), 9.0, 4.5), &solid(if vf > 0.0 { c0 } else { c1 }, 1.0));
            }
            cv.line(bx + half, by - 3.0, bx + half, by + 12.0, &solid(WHITE, 0.8), 1.6);
            cv.line(bx, 150.0, bx + bw, 150.0, &solid(WHITE, 0.12), 1.2);
        }
        for i in (2..=8).step_by(2) {
            let a = a0 + sweep * i as f32 / 10.0;
            let v = p.gmax * i as f32 / 10.0;
            self.tx(pm, s, &format!("{}", v.round() as i32), cx + a.cos() * r * 0.62, cy + a.sin() * r * 0.62 + 4.5, 12.0, if i == 10 { RED } else { WHITE }, 0.85, 0.0, 1, false);
        }
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, cx, cy + 50.0, 38.0, WHITE, 1.0, 0.18, 1, true);
        self.tx(pm, s, p.unit, cx, cy + 68.0, 12.0, WHITE, 0.75, 0.0, 1, false);
        // heading numbers on tape
        let mut d = ((hd - 45.0) / 30.0).floor() * 30.0;
        while d <= hd + 45.0 {
            let x = 180.0 + (d - hd) * (328.0 / 90.0);
            if x >= 22.0 && x <= 338.0 {
                let dn = d.rem_euclid(360.0).round() as i32;
                let lab = match dn { 0 => "N".to_string(), 90 => "E".to_string(), 180 => "S".to_string(), 270 => "W".to_string(), _ => format!("{:02}", dn / 10) };
                self.tx(pm, s, &lab, x, 40.0, 13.0, WHITE, 0.9, 0.0, 1, false);
            }
            d += 30.0;
        }
        self.tx(pm, s, "ALT", 238.0, 88.0, 12.0, WHITE, 0.6, 0.0, 0, false);
        self.tx(pm, s, p.alt_unit, 346.0, 88.0, 12.0, WHITE, 0.6, 0.0, 2, false);
        self.tx(pm, s, &thousands(p.alt), 346.0, 128.0, 38.0, WHITE, 1.0, 0.18, 2, true);
        self.tx(pm, s, "V/S", 238.0, 176.0, 12.0, WHITE, 0.6, 0.0, 0, false);
        self.tx(pm, s, p.vs_unit, 346.0, 176.0, 12.0, WHITE, 0.6, 0.0, 2, false);
        self.tx(pm, s, &format!("{}{}", if p.vs >= 0.0 { "+" } else { "-" }, thousands(p.vs.abs())), 346.0, 214.0, 28.0, mix(c0, c1, (p.vs.abs() / p.vs_full).clamp(0.0, 1.0)), 1.0, 0.18, 2, true);
        if p.att {
            let mut cv = Cv { pm, tf };
            attitude(&mut cv, 322.0, 266.0, 24.0, p.pitch, p.roll, c0);
            self.tx(pm, s, &format!("{:03}\u{b0}", hd.round() as i32 % 360), 238.0, 272.0, 18.0, WHITE, 0.95, 0.0, 0, false);
            self.tx(pm, s, compass_pt(hd), 238.0, 288.0, 12.0, WHITE, 0.6, 0.0, 0, false);
        } else {
            self.tx(pm, s, &format!("HDG {:03}\u{b0} {}", hd.round() as i32 % 360, compass_pt(hd)), 238.0, 276.0, 16.0, WHITE, 0.9, 0.0, 0, false);
        }
    }

    // ---------------- Aircraft: helicopter ----------------
    fn heli(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let (cx, cy, r) = (180.0, 150.0, 112.0);
        let hd = p.heading.rem_euclid(360.0);
        let fr = (p.speed / p.gmax).clamp(0.0, 1.0);
        let key = self.layer_key(pm, p, s, 120);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                cv.circle(cx, cy, r + 8.0, &solid((0, 0, 0), 0.22));
                cv.circle(cx, cy, r + 3.0, &lin(0.0, cy - r, 0.0, cy + r, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]));
                cv.circle(cx, cy, r, &solid((8, 10, 14), 0.55 + 0.45 * p.bg));
                cv.fill(&rrect(6.0, 40.0, 12.0, 220.0, 6.0), &solid(WHITE, 0.12)); // speed bar track
                self.layer_save(cv.pm, key);
            }
            // rotating compass ticks (heading up)
            for b in (0..360).step_by(10) {
                let a = (b as f32 - hd - 90.0).to_radians();
                let major = b % 30 == 0;
                let (ri, ro) = if major { (r * 0.86, r * 0.97) } else { (r * 0.92, r * 0.97) };
                cv.line(cx + a.cos() * ri, cy + a.sin() * ri, cx + a.cos() * ro, cy + a.sin() * ro, &solid(if b == 0 { RED } else { WHITE }, if major { 0.95 } else { 0.5 }), if major { 2.4 } else { 1.3 });
            }
            // lubber pointer
            let mut tri = PathBuilder::new();
            tri.move_to(cx - 7.0, cy - r - 12.0);
            tri.line_to(cx + 7.0, cy - r - 12.0);
            tri.line_to(cx, cy - r + 2.0);
            tri.close();
            let tri = tri.finish();
            cv.fill(&tri, &solid(c0, 1.0));
            // speed bar (left) and vertical speed bar (right)
            if fr > 0.01 {
                let hgt = (220.0 * fr).max(12.0);
                cv.fill(&rrect(6.0, 40.0 + 220.0 - hgt, 12.0, hgt, 6.0), &lin(0.0, 260.0, 0.0, 40.0, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]));
            }
            cv.fill(&rrect(342.0, 40.0, 12.0, 220.0, 6.0), &solid(WHITE, 0.12));
            let vf = (p.vs / p.vs_full).clamp(-1.0, 1.0);
            if vf.abs() > 0.02 {
                let hgt = 110.0 * vf.abs();
                let y0 = if vf > 0.0 { 150.0 - hgt } else { 150.0 };
                cv.fill(&rrect(342.0, y0, 12.0, hgt.max(5.0), 5.0), &solid(if vf > 0.0 { c0 } else { c1 }, 1.0));
            }
            cv.line(338.0, 150.0, 358.0, 150.0, &solid(WHITE, 0.9), 1.6);
        }
        for b in (0..360).step_by(30) {
            let a = (b as f32 - hd - 90.0).to_radians();
            let lab = match b { 0 => "N".to_string(), 90 => "E".to_string(), 180 => "S".to_string(), 270 => "W".to_string(), _ => format!("{}", b / 10) };
            let rr = r * 0.76;
            self.tx(pm, s, &lab, cx + a.cos() * rr, cy + a.sin() * rr + 5.0, 14.0, if b == 0 { RED } else { WHITE }, 0.9, 0.0, 1, false);
        }
        self.tx(pm, s, &format!("{:03}\u{b0}", hd.round() as i32 % 360), cx, cy - 38.0, 22.0, c0, 1.0, 0.0, 1, true);
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, cx, cy + 20.0, 56.0, WHITE, 1.0, 0.18, 1, true);
        self.tx(pm, s, p.unit, cx, cy + 40.0, 13.0, WHITE, 0.75, 0.0, 1, false);
        self.tx(pm, s, &format!("{} {}", thousands(p.alt), p.alt_unit), cx, cy + 66.0, 17.0, WHITE, 0.95, 0.0, 1, false);
        if p.att {
            let mut cv = Cv { pm, tf };
            attitude(&mut cv, 52.0, 262.0, 26.0, p.pitch, p.roll, c0);
        }
        self.tx(pm, s, &format!("{}{} {}", if p.vs >= 0.0 { "+" } else { "-" }, thousands(p.vs.abs()), p.vs_unit), 354.0, 24.0, 13.0, mix(c0, c1, (p.vs.abs() / p.vs_full).clamp(0.0, 1.0)), 1.0, 0.0, 2, false);
    }

    // ---------------- Boat ----------------
    fn boat(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let (cx, cy, r) = (180.0, 196.0, 140.0);
        let fr = (p.speed / p.gmax).clamp(0.0, 1.0);
        let hd = p.heading.rem_euclid(360.0);
        let key = self.layer_key(pm, p, s, 130);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            // base plate (half disc from bands) + rim
            let rimp = arc(cx, cy, r + 2.0, PI, 2.0 * PI);
            let mut pb = PathBuilder::new();
            for i in 0..=60 {
                let a = PI + PI * i as f32 / 60.0;
                let (x, y) = (cx + a.cos() * (r + 8.0), cy + a.sin() * (r + 8.0));
                if i == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
            }
            pb.line_to(cx + r + 8.0, cy + 96.0);
            pb.line_to(cx - r - 8.0, cy + 96.0);
            pb.close();
            let plate = pb.finish();
            if !hit {
                cv.fill(&plate, &lin(0.0, cy - r, 0.0, cy + 96.0, vec![(0.0, color((24, 30, 40), 0.55 + 0.45 * p.bg)), (1.0, color((4, 8, 12), 0.75 + 0.25 * p.bg))]));
                cv.stroke(&plate, &solid(WHITE, 0.12), 1.2, false);
                let track = arc(cx, cy, r - 14.0, PI, 2.0 * PI);
                cv.stroke(&track, &solid(WHITE, 0.14), 10.0, true);
                self.layer_save(cv.pm, key);
            }
            let _ = rimp;
            let n = 70;
            let upto = (fr * n as f32).ceil() as i32;
            for i in 0..upto {
                let t0 = i as f32 / n as f32;
                let t1 = ((i + 1) as f32 / n as f32).min(fr);
                let seg = arc(cx, cy, r - 14.0, PI + PI * t0, PI + PI * t1 + 0.004);
                cv.stroke(&seg, &solid(mix(c0, c1, t0), 1.0), 10.0, false);
            }
            for i in 0..=20 {
                let a = PI + PI * i as f32 / 20.0;
                let major = i % 2 == 0;
                let (ri, ro) = if major { (r * 0.66, r * 0.76) } else { (r * 0.72, r * 0.76) };
                cv.line(cx + a.cos() * ri, cy + a.sin() * ri, cx + a.cos() * ro, cy + a.sin() * ro, &solid(WHITE, if major { 0.9 } else { 0.45 }), if major { 2.4 } else { 1.3 });
            }
            needle(&mut cv, cx, cy, r * 0.62, PI + PI * fr, c0);
            // waves
            for (k, (yy, al)) in [(cy + 80.0, 0.20), (cy + 88.0, 0.12)].into_iter().enumerate() {
                let mut wb = PathBuilder::new();
                for i in 0..=48 {
                    let x = cx - r + 2.0 * r * i as f32 / 48.0;
                    let y = yy + (i as f32 * 0.55 + k as f32 * 1.7).sin() * 3.0;
                    if i == 0 { wb.move_to(x, y) } else { wb.line_to(x, y) }
                }
                let wp = wb.finish();
                cv.stroke(&wp, &solid(c0, al), 2.0, true);
            }
            // heading pill
            cv.fill(&rrect(cx - 52.0, 6.0, 104.0, 26.0, 13.0), &solid((0, 0, 0), 0.35 + 0.4 * p.bg));
        }
        for i in (0..=10).step_by(2) {
            let a = PI + PI * i as f32 / 10.0;
            let v = p.gmax * i as f32 / 10.0;
            self.tx(pm, s, &format!("{}", v.round() as i32), cx + a.cos() * r * 0.54, cy + a.sin() * r * 0.54 + 5.0, 13.0, WHITE, 0.85, 0.0, 1, false);
        }
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, cx, cy + 56.0, 60.0, WHITE, 1.0, 0.18, 1, true);
        self.tx(pm, s, p.unit, cx + 78.0, cy + 56.0, 14.0, WHITE, 0.8, 0.0, 0, false);
        self.tx(pm, s, &format!("{:03}\u{b0} {}", hd.round() as i32 % 360, compass_pt(hd)), cx, 25.0, 16.0, c0, 1.0, 0.0, 1, false);
    }

    // ---------------- Most Wanted dial ----------------
    /// The parts of the dial that only change with size / colours / skin.
    fn dial_static(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let r = 140.0;
        let (cx, cy) = (BASE_W * 0.5, BASE_H * 0.5);
        let (a0, sweep) = (0.75 * PI, 1.5 * PI);
        {
            let mut cv = Cv { pm, tf };
            if let Some(face) = if p.skin { self.face.as_ref() } else { None } {
                let k = 2.0 * r / face.width() as f32;
                let t = Transform::from_scale(k, k).post_translate(cx - r, cy - r).post_concat(tf);
                cv.pm.draw_pixmap(0, 0, face.as_ref(), &PixmapPaint::default(), t, None);
            } else {
                cv.circle(cx, cy, r + 7.0, &solid((0, 0, 0), 0.30));
                cv.circle(cx, cy, r + 3.0, &solid((0, 0, 0), 0.30));
                // rim
                let rim = lin(0.0, cy - r, 0.0, cy + r, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]);
                cv.circle(cx, cy, r, &rim);
                // face
                let mut face = Paint::default();
                face.anti_alias = true;
                if let Some(sh) = RadialGradient::new(
                    pt(cx, cy - 30.0),
                    pt(cx, cy - 30.0),
                    r * 1.1,
                    vec![GradientStop::new(0.0, color((34, 40, 52), 0.55 + 0.45 * p.bg)), GradientStop::new(1.0, color((6, 8, 12), 0.65 + 0.35 * p.bg))],
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    face.shader = sh;
                }
                cv.circle(cx, cy, r - 5.0, &face);
                // inner ring + gloss
                let ring = arc(cx, cy, r - 5.5, 0.0, 2.0 * PI);
                cv.stroke(&ring, &solid(WHITE, 0.10), 1.2, false);
                let gloss = arc(cx, cy, r - 12.0, 1.15 * PI, 1.85 * PI);
                cv.stroke(&gloss, &solid(WHITE, 0.07), 10.0, true);
                // redline band
                let band = arc(cx, cy, r * 0.885, a0 + sweep * 0.78, a0 + sweep);
                cv.stroke(&band, &solid(RED, 0.95), 5.0, false);
                // ticks
                for i in 0..=18 {
                    let t = i as f32 / 18.0;
                    let a = a0 + sweep * t;
                    let major = i % 2 == 0;
                    let (ri, ro) = if major { (r * 0.76, r * 0.93) } else { (r * 0.84, r * 0.93) };
                    let col = if t > 0.78 { RED } else { WHITE };
                    cv.line(cx + a.cos() * ri, cy + a.sin() * ri, cx + a.cos() * ro, cy + a.sin() * ro, &solid(col, if major { 0.95 } else { 0.6 }), if major { 3.0 } else { 1.6 });
                }
            }
        }
        if !(p.skin && self.face.is_some()) {
            for i in 0..=9 {
                let a = a0 + sweep * i as f32 / 9.0;
                let red = i as f32 / 9.0 > 0.78;
                self.tx(pm, s, &i.to_string(), cx + a.cos() * r * 0.70, cy + a.sin() * r * 0.70 + 6.0, 16.0, if red { RED } else { WHITE }, 0.9, 0.0, 1, false);
            }
        }
    }

    fn dial(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let key = self.layer_key(pm, p, s, 0);
        if !self.layer_load(pm, &key) {
            self.dial_static(pm, tf, p, s);
            self.layer_save(pm, key);
        }
        let (c0, _) = p.accent;
        let r = 140.0;
        let (cx, cy) = (BASE_W * 0.5, BASE_H * 0.5);
        let (a0, sweep) = (0.75 * PI, 1.5 * PI);
        let rv = p.rev.clamp(0.0, 1.0);
        let in_red = rv > 0.78;
        // needle
        let an = a0 + sweep * rv;
        let ncol = if in_red { RED } else { c0 };
        {
            let mut cv = Cv { pm, tf };
            if let Some((nd, ox, oy, fw, fh)) = if p.skin { self.needle_crop.as_ref() } else { None } {
                let k = 2.0 * r / fh;
                let t = Transform::from_translate(-fw * 0.5 + ox, -fh * 0.5 + oy)
                    .post_scale(k, k)
                    .post_concat(Transform::from_rotate((an + PI * 0.5).to_degrees()))
                    .post_translate(cx, cy)
                    .post_concat(tf);
                cv.pm.draw_pixmap(0, 0, nd.as_ref(), &PixmapPaint::default(), t, None);
            } else {
                let (ca, sa) = (an.cos(), an.sin());
                let (nx, ny) = (-sa, ca);
                let tip = (cx + ca * r * 0.90, cy + sa * r * 0.90);
                let tail = (cx - ca * r * 0.16, cy - sa * r * 0.16);
                let hw = 5.0;
                let mut pb = PathBuilder::new();
                pb.move_to(tip.0, tip.1);
                pb.line_to(cx + nx * hw, cy + ny * hw);
                pb.line_to(tail.0 + nx * 3.0, tail.1 + ny * 3.0);
                pb.line_to(tail.0 - nx * 3.0, tail.1 - ny * 3.0);
                pb.line_to(cx - nx * hw, cy - ny * hw);
                pb.close();
                let path = pb.finish();
                cv.line(cx, cy, tip.0, tip.1, &solid(ncol, 0.18), 14.0);
                cv.fill(&path, &solid(ncol, 1.0));
            }
            cv.circle(cx, cy, 13.0, &solid((14, 16, 20), 1.0));
            cv.circle(cx, cy, 13.0, &solid(ncol, 0.0));
            let ring = arc(cx, cy, 13.0, 0.0, 2.0 * PI);
            cv.stroke(&ring, &solid(ncol, 1.0), 2.5, false);
            cv.circle(cx, cy, 4.0, &solid(WHITE, 0.9));
        }
        if p.gear != i32::MIN {
            self.tx(pm, s, &Self::gear_str(p.gear), cx, cy - 44.0, 44.0, c0, 1.0, 0.18, 1, false);
        }
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, cx, cy + 76.0, 54.0, WHITE, 1.0, 0.18, 1, true);
        self.tx(pm, s, p.unit, cx, cy + 98.0, 14.0, WHITE, 0.75, 0.0, 1, false);
    }

    // ---------------- Horizon ----------------
    fn horizon(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let (x, y, w, h) = (0.0, 62.0, BASE_W, 214.0);
        let rv = p.rev.clamp(0.0, 1.0);
        let key = self.layer_key(pm, p, s, 1);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            let (bx, by, bw, bh) = (22.0, y + h - 40.0, w - 44.0, 14.0);
            if !hit {
                let panel = rrect(x, y, w, h, 18.0);
                cv.fill(&rrect(x + 2.0, y + 4.0, w, h, 18.0), &solid((0, 0, 0), 0.25));
                let bg = lin(0.0, y, 0.0, y + h, vec![(0.0, color((24, 28, 38), 0.55 + 0.45 * p.bg)), (1.0, color((6, 8, 12), 0.70 + 0.30 * p.bg))]);
                cv.fill(&panel, &bg);
                cv.stroke(&panel, &solid(WHITE, 0.12), 1.2, false);
                let top = rrect(x + 14.0, y + 1.0, w - 28.0, 4.0, 2.0);
                cv.fill(&top, &lin(x, 0.0, x + w, 0.0, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]));
                // gear box
                if p.gear != i32::MIN {
                    let gb = rrect(w - 80.0, y + 28.0, 58.0, 74.0, 10.0);
                    cv.fill(&gb, &solid((0, 0, 0), 0.35));
                    cv.stroke(&gb, &lin(0.0, y, 0.0, y + h, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]), 2.0, false);
                }
                // rev bar track
                cv.fill(&rrect(bx, by, bw, bh, 7.0), &solid(WHITE, 0.12));
                self.layer_save(cv.pm, key);
            }
            if rv > 0.01 {
                let fw = (bw * rv).max(bh);
                let fill = rrect(bx, by, fw, bh, 7.0);
                cv.fill(&fill, &lin(bx, 0.0, bx + bw, 0.0, vec![(0.0, color(c0, 1.0)), (0.80, color(c1, 1.0)), (0.82, color(RED, 1.0)), (1.0, color(RED, 1.0))]));
            }
            for i in 1..20 {
                let xx = bx + bw * i as f32 / 20.0;
                cv.line(xx, by, xx, by + bh, &solid((0, 0, 0), 0.55), 1.6);
            }
            cv.line(bx + bw * 0.82, by - 4.0, bx + bw * 0.82, by + bh + 4.0, &solid(RED, 0.9), 2.0);
        }
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, w - 96.0, y + 126.0, 112.0, WHITE, 1.0, 0.18, 2, true);
        self.tx(pm, s, p.unit, w - 96.0, y + 150.0, 16.0, WHITE, 0.8, 0.0, 2, false);
        if p.gear != i32::MIN {
            self.tx(pm, s, &Self::gear_str(p.gear), w - 51.0, y + 85.0, 54.0, mix(c0, c1, rv), 1.0, 0.18, 1, false);
        }
    }

    // ---------------- Minimal ----------------
    fn minimal(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let (x, y, w, h) = (0.0, 150.0, BASE_W, 124.0);
        let fr = (p.speed / p.gmax).clamp(0.0, 1.0);
        let key = self.layer_key(pm, p, s, 2);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            let (bx, by, bw, bh) = (18.0, y + h - 30.0, w - 36.0, 10.0);
            if !hit {
                let panel = rrect(x, y, w, h, 14.0);
                cv.fill(&panel, &lin(0.0, y, 0.0, y + h, vec![(0.0, color((24, 28, 38), 0.55 + 0.45 * p.bg)), (1.0, color((6, 8, 12), 0.70 + 0.30 * p.bg))]));
                cv.stroke(&panel, &solid(WHITE, 0.12), 1.2, false);
                cv.fill(&rrect(bx, by, bw, bh, 5.0), &solid(WHITE, 0.12));
                self.layer_save(cv.pm, key);
            }
            if fr > 0.01 {
                cv.fill(&rrect(bx, by, (bw * fr).max(bh), bh, 5.0), &lin(bx, 0.0, bx + bw, 0.0, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]));
            }
            if p.gear != i32::MIN {
                cv.fill(&rrect(18.0, y + 18.0, 4.0, 52.0, 2.0), &solid(mix(c0, c1, fr), 1.0));
            }
        }
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, w - 100.0, y + 74.0, 70.0, WHITE, 1.0, 0.18, 2, true);
        self.tx(pm, s, p.unit, w - 90.0, y + 74.0, 16.0, WHITE, 0.8, 0.0, 0, false);
        if p.gear != i32::MIN {
            self.tx(pm, s, &Self::gear_str(p.gear), 36.0, y + 62.0, 44.0, WHITE, 0.95, 0.18, 0, false);
        }
    }

    // ---------------- Sport arc ----------------
    fn sport(&mut self, pm: &mut PixmapMut<'_>, tf: Transform, p: &Params, s: f32) {
        let (c0, c1) = p.accent;
        let r = 122.0;
        let (cx, cy) = (BASE_W * 0.5, BASE_H * 0.54);
        let (a0, sweep) = (0.75 * PI, 1.5 * PI);
        let fr = (p.speed / p.gmax).clamp(0.0, 1.0);
        let key = self.layer_key(pm, p, s, 3);
        let hit = self.layer_load(pm, &key);
        {
            let mut cv = Cv { pm, tf };
            if !hit {
                let mut disc = Paint::default();
                disc.anti_alias = true;
                if let Some(sh) = RadialGradient::new(
                    pt(cx, cy),
                    pt(cx, cy),
                    r,
                    vec![GradientStop::new(0.0, color((10, 12, 18), 0.35 + 0.55 * p.bg)), GradientStop::new(1.0, color((0, 0, 0), 0.35 + 0.55 * p.bg))],
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    disc.shader = sh;
                }
                cv.circle(cx, cy, r - 6.0, &disc);
                let track = arc(cx, cy, r, a0, a0 + sweep);
                cv.stroke(&track, &solid(WHITE, 0.14), 14.0, true);
                self.layer_save(cv.pm, key);
            }
            // gradient fill from small segments
            let n = 90;
            let upto = (fr * n as f32).ceil() as i32;
            for i in 0..upto {
                let t0 = i as f32 / n as f32;
                let t1 = ((i + 1) as f32 / n as f32).min(fr);
                let seg = arc(cx, cy, r, a0 + sweep * t0, a0 + sweep * t1 + 0.004);
                cv.stroke(&seg, &solid(mix(c0, c1, t0), 1.0), 14.0, false);
            }
            if fr > 0.0 {
                let cap = |t: f32| (cx + (a0 + sweep * t).cos() * r, cy + (a0 + sweep * t).sin() * r);
                let (sx, sy) = cap(0.0);
                cv.circle(sx, sy, 7.0, &solid(c0, 1.0));
                let (ex, ey) = cap(fr);
                cv.circle(ex, ey, 7.0, &solid(mix(c0, c1, fr), 1.0));
                cv.circle(ex, ey, 17.0, &solid(mix(c0, c1, fr), 0.22));
                cv.circle(ex, ey, 3.5, &solid(WHITE, 1.0));
            }
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let a = a0 + sweep * t;
                let rr = r - 17.0;
                cv.line(cx + a.cos() * rr, cy + a.sin() * rr, cx + a.cos() * (rr - 6.0), cy + a.sin() * (rr - 6.0), &solid(WHITE, if t <= fr { 0.9 } else { 0.35 }), 2.0);
            }
        }
        let v = format!("{}", p.speed.round().max(0.0) as u32);
        self.tx(pm, s, &v, cx, cy + 14.0, 76.0, WHITE, 1.0, 0.18, 1, true);
        self.tx(pm, s, p.unit, cx, cy + 38.0, 15.0, WHITE, 0.8, 0.0, 1, false);
        if p.gear != i32::MIN {
            self.tx(pm, s, &Self::gear_str(p.gear), cx, cy + 82.0, 38.0, mix(c0, c1, fr), 1.0, 0.18, 1, false);
        }
    }
}
