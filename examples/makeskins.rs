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
    // extra skins 9..=18: 512 px embedded copies in assets/skins, 1024 px user copies in skins/ (arg 2)
    let user_dir = std::env::args().nth(2);
    for id in skins::FIRST_EXTRA_SKIN..=skins::LAST_EXTRA_SKIN {
        let mut g = Gfx::new(std::fs::read(skins::skin_font_path(id)).ok());
        let (f, n) = g.make_skin(id, 512);
        f.save_png(format!("{out}/face_{id}.png")).unwrap();
        n.save_png(format!("{out}/needle_{id}.png")).unwrap();
        if let Some(d) = &user_dir {
            let (f, n) = g.make_skin(id, 1024);
            let slug = skins::skin_name(id).to_lowercase().replace(' ', "-");
            f.save_png(format!("{d}/speedo_face_{slug}.png")).unwrap();
            n.save_png(format!("{d}/speedo_needle_{slug}.png")).unwrap();
        }
    }
}
