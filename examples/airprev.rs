use speedo_menyoo::gfx::*;
fn main() {
    let mut g = Gfx::new(std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf").ok());
    let (w, h) = Gfx::canvas_size(1.0);
    let acc = [((235u8, 235u8, 235u8), (255u8, 255u8, 255u8)), ((0, 220, 255), (255, 40, 200)), ((40, 230, 90), (255, 230, 40))];
    let mut sheet = tiny_skia::Pixmap::new(w * 3, h * 2).unwrap();
    sheet.fill(tiny_skia::Color::from_rgba8(70, 95, 120, 255));
    let cases = [
        (1u8, 245.0, 400.0, "KT", 3250.0, "FT", 850.0, 2000.0, "FT/MIN", 47.0),
        (2, 96.0, 150.0, "KT", 1240.0, "FT", -400.0, 2000.0, "FT/MIN", 312.0),
        (3, 42.0, 80.0, "KT", 0.0, "FT", 0.0, 2000.0, "FT/MIN", 128.0),
        (1, 520.0, 1000.0, "KM/H", 12500.0, "M", -8.0, 10.0, "M/S", 270.0),
        (2, 20.0, 150.0, "MPH", 80.0, "FT", 1200.0, 2000.0, "FT/MIN", 5.0),
        (3, 110.0, 160.0, "KM/H", 0.0, "M", 0.0, 10.0, "M/S", 355.0),
    ];
    for (i, c) in cases.into_iter().enumerate() {
        let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
        g.render(&mut pm, &Params { style: 0, speed: c.1, gmax: c.2, rev: 0.0, gear: i32::MIN, unit: c.3, accent: acc[i % 3], bg: 0.6, skin: false, kind: c.0, alt: c.4, alt_unit: c.5, vs: c.6, vs_full: c.7, vs_unit: c.8, heading: c.9, pitch: [8.0, -5.0, 0.0, 12.0, 3.0, 0.0][i], roll: [18.0, -10.0, 0.0, -25.0, 6.0, 0.0][i], att: i != 2 && i != 5, variant: std::env::args().nth(1).map_or(0, |v| v.parse().unwrap()) }, 1.0);
        sheet.draw_pixmap(((i % 3) as u32 * w) as i32, ((i / 3) as u32 * h) as i32, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    sheet.save_png(format!("/tmp/air_v{}.png", std::env::args().nth(1).unwrap_or("0".into()))).unwrap();
}
