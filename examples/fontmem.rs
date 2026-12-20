//! Memory taken by the HUD font: `cargo run --release --example fontmem -- <font.ttf>`.
fn rss() -> u64 {
    std::fs::read_to_string("/proc/self/status").unwrap().lines().find(|l| l.starts_with("VmRSS")).unwrap().split_whitespace().nth(1).unwrap().parse().unwrap()
}
fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf".into());
    let b = std::fs::read(&path).unwrap();
    let r0 = rss();
    let full = fontdue::Font::from_bytes(b.clone(), fontdue::FontSettings::default()).unwrap();
    let r1 = rss();
    let g = speedo_menyoo::gfx::Gfx::new(Some(b.clone()));
    let r2 = rss();
    println!("{path}: file {} KB; full font +{} KB ({} glyphs); HUD font +{} KB", b.len() / 1024, r1 - r0, full.glyph_count(), r2 - r1);
    drop((full, g));
}
