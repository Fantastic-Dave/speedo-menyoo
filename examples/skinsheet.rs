//! Preview sheet of the extra skins: cargo run --release --example skinsheet -- out.png [px]
use speedo_menyoo::gfx::skins::*;
use speedo_menyoo::gfx::*;
fn main() {
    let out = std::env::args().nth(1).unwrap_or("/tmp/skinsheet.png".into());
    let (w, h) = Gfx::canvas_size(1.0);
    let cols = 8u32;
    let (lo, hi): (u32, u32) = (std::env::args().nth(2).and_then(|a| a.parse().ok()).unwrap_or(FIRST_EXTRA_SKIN), std::env::args().nth(3).and_then(|a| a.parse().ok()).unwrap_or(LAST_EXTRA_SKIN));
    let n = hi - lo + 1;
    let rows = n.div_ceil(cols);
    let mut sheet = tiny_skia::Pixmap::new(w * cols, h * rows).unwrap();
    sheet.fill(tiny_skia::Color::from_rgba8(70, 95, 80, 255));
    for (i, id) in (lo..=hi).enumerate() {
        let mut g = Gfx::new(std::fs::read(skin_font_path(id)).ok());
        let (f, nd) = g.make_skin(id, 512);
        g.face = Some(f);
        g.needle = Some(nd);
        let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
        g.render(&mut pm, &Params { style: 0, speed: 128.0, gmax: 280.0, rev: 0.62 + 0.03 * (i as f32 % 4.0), gear: 3, unit: "KM/H", accent: ((235, 235, 235), (255, 255, 255)), bg: 0.6, skin: true, kind: 0, alt: 0.0, alt_unit: "FT", vs: 0.0, vs_full: 2000.0, vs_unit: "FT/MIN", heading: 0.0, pitch: 0.0, roll: 0.0, att: false, variant: 0 }, 1.0);
        sheet.draw_pixmap(((i as u32 % cols) * w) as i32, ((i as u32 / cols) * h) as i32, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    sheet.save_png(out).unwrap();
}
