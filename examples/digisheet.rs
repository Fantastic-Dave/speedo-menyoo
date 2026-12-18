//! Preview of the digital styles: cargo run --release --example digisheet -- out.png
use speedo_menyoo::gfx::*;
fn main() {
    let out = std::env::args().nth(1).unwrap_or("/tmp/digisheet.png".into());
    let (w, h) = Gfx::canvas_size(1.0);
    let mut sheet = tiny_skia::Pixmap::new(w * 4, h * 2).unwrap();
    sheet.fill(tiny_skia::Color::from_rgba8(70, 95, 80, 255));
    for (i, st) in (digital::FIRST_DIGITAL..=digital::LAST_DIGITAL).enumerate() {
        let mut g = Gfx::new(std::fs::read("/usr/share/fonts/truetype/google-fonts/Poppins-Bold.ttf").ok());
        let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
        g.render(&mut pm, &Params { style: st, speed: 128.0, gmax: 280.0, rev: 0.58, gear: 3, unit: "KM/H", accent: ((0, 220, 255), (255, 40, 200)), bg: 0.6, skin: false, kind: 0, alt: 0.0, alt_unit: "FT", vs: 0.0, vs_full: 2000.0, vs_unit: "FT/MIN", heading: 0.0, pitch: 0.0, roll: 0.0, att: false, variant: 0 }, 1.0);
        sheet.draw_pixmap(((i as u32 % 4) * w) as i32, ((i as u32 / 4) * h) as i32, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    sheet.save_png(out).unwrap();
}
