//! Checks that the cut-down HUD font draws every HUD character exactly like the full font:
//! `cargo run --release --example fontcheck -- <font.ttf>...`
fn main() {
    for path in std::env::args().skip(1) {
        let b = std::fs::read(&path).unwrap();
        let full = fontdue::Font::from_bytes(b.clone(), fontdue::FontSettings::default()).unwrap();
        let Some(sub) = speedo_menyoo::gfx::subset_font(&b) else {
            println!("{path}: not cut down (whole font would be used)");
            continue;
        };
        let small = fontdue::Font::from_bytes(sub, fontdue::FontSettings::default()).unwrap();
        let mut bad = 0;
        let mut n = 0;
        for ch in speedo_menyoo::gfx::hud_chars() {
            for px in [12.0, 19.0, 37.0, 73.0, 149.0] {
                n += 1;
                let (a, b) = (full.rasterize(ch, px), small.rasterize(ch, px));
                if a != b {
                    bad += 1;
                    if std::env::var("SHOW").is_ok() && px == 37.0 {
                        println!("  {ch:?} U+{:04X}: full {:?} / cut {:?}", ch as u32, a.0, b.0);
                    }
                }
            }
        }
        println!("{path}: {n} glyph renders, {bad} different");
    }
}
