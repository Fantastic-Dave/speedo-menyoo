use speedo_menyoo::gfx::*;
fn main() {
    let font = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf").ok();
    let mut g = Gfx::new(font);
    let s = 1.0;
    let (w, h) = Gfx::canvas_size(s);
    let acc = [((0u8, 220u8, 255u8), (255u8, 40u8, 200u8)), ((255, 138, 0), (255, 40, 20)), ((40, 230, 90), (255, 230, 40)), ((150, 60, 255), (255, 80, 200))];
    let mut sheet = tiny_skia::Pixmap::new(w * 4, h * 2).unwrap();
    sheet.fill(tiny_skia::Color::from_rgba8(70, 95, 80, 255));
    for i in 0..8u32 {
        let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
        let (sp, rev, gear) = if i < 4 { (128.0, 0.58, 3) } else { (212.0, 0.9, 6) };
        g.render(&mut pm, &Params { style: i % 4, speed: sp, gmax: 280.0, rev, gear, unit: "KM/H", accent: acc[(i as usize) % 4], bg: 0.6, skin: false, kind: 0, alt: 0.0, alt_unit: "FT", vs: 0.0, vs_full: 2000.0, vs_unit: "FT/MIN", heading: 0.0, pitch: 0.0, roll: 0.0, att: false, variant: 0 }, s);
        sheet.draw_pixmap(((i % 4) * w) as i32, ((i / 4) * h) as i32, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    sheet.save_png("/tmp/gfx.png").unwrap();
}
