use speedo_menyoo::gfx::*;
fn main() {
    let mut g = Gfx::new(std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf").ok());
    g.face = tiny_skia::Pixmap::load_png("assets/speedo_face_default.png").ok();
    g.needle = tiny_skia::Pixmap::load_png("assets/speedo_needle_default.png").ok();
    let (w, h) = Gfx::canvas_size(1.0);
    let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
    g.render(&mut pm, &Params { style: 0, speed: 128.0, gmax: 280.0, rev: 0.58, gear: 3, unit: "KM/H", accent: ((235, 235, 235), (255, 255, 255)), bg: 0.6, skin: true, kind: 0, alt: 0.0, alt_unit: "FT", vs: 0.0, vs_full: 2000.0, vs_unit: "FT/MIN", heading: 0.0, pitch: 0.0, roll: 0.0, att: false, variant: 0 }, 1.0);
    let mut sheet = tiny_skia::Pixmap::new(w * 2, h).unwrap();
    sheet.fill(tiny_skia::Color::from_rgba8(70, 95, 80, 255));
    sheet.draw_pixmap(0, 0, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    let f = tiny_skia::Pixmap::load_png("assets/speedo_face_default.png").unwrap();
    let k = h as f32 / 1024.0;
    sheet.draw_pixmap(0, 0, f.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::from_scale(k, k).post_translate(w as f32, 0.0), None);
    sheet.save_png("/tmp/skinprev.png").unwrap();
}
