//! Generates the embedded skin set: cargo run --release --example makeskins -- assets/skins
use speedo_menyoo::gfx::*;
fn main() {
    let out = std::env::args().nth(1).expect("out dir");
    let font = std::fs::read("/usr/share/fonts/truetype/google-fonts/Poppins-Bold.ttf").or_else(|_| std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf")).ok();
    let mut g = Gfx::new(font);
    let themes: [((u8, u8, u8), (u8, u8, u8)); 7] = [
        ((0, 220, 255), (255, 40, 200)),
        ((255, 138, 0), (255, 40, 20)),
        ((40, 230, 90), (255, 230, 40)),
        ((30, 90, 255), (0, 230, 255)),
        ((150, 60, 255), (255, 80, 200)),
        ((255, 60, 60), (255, 120, 90)),
        ((235, 235, 235), (255, 255, 255)),
    ];
    for (i, a) in themes.into_iter().enumerate() {
        g.make_face(512, a, 0.8).save_png(format!("{out}/face_{}.png", i + 1)).unwrap();
        Gfx::make_needle(512, a).save_png(format!("{out}/needle_{}.png", i + 1)).unwrap();
    }
}
