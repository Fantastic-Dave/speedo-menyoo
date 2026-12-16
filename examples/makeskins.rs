use speedo_menyoo::gfx::*;
fn main() {
    let out = std::env::args().nth(1).expect("out dir");
    let font = std::fs::read("/usr/share/fonts/truetype/google-fonts/Poppins-Bold.ttf").or_else(|_| std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf")).ok();
    let mut g = Gfx::new(font);
    let themes: [(&str, ((u8, u8, u8), (u8, u8, u8))); 7] = [
        ("cyan-magenta", ((0, 220, 255), (255, 40, 200))),
        ("orange-red", ((255, 138, 0), (255, 40, 20))),
        ("green-yellow", ((40, 230, 90), (255, 230, 40))),
        ("blue-cyan", ((30, 90, 255), (0, 230, 255))),
        ("purple-pink", ((150, 60, 255), (255, 80, 200))),
        ("red", ((255, 60, 60), (255, 120, 90))),
        ("white", ((235, 235, 235), (255, 255, 255))),
    ];
    for (n, a) in themes {
        g.make_face(1024, a, 0.8).save_png(format!("{out}/speedo_face_{n}.png")).unwrap();
        Gfx::make_needle(1024, a).save_png(format!("{out}/speedo_needle_{n}.png")).unwrap();
    }
}
