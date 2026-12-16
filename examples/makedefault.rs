use speedo_menyoo::gfx::*;
fn main() {
    let font = std::fs::read("/usr/share/fonts/truetype/google-fonts/Poppins-Bold.ttf").ok();
    let mut g = Gfx::new(font);
    g.make_face(512, ((235, 235, 235), (255, 255, 255)), 0.8).save_png("assets/speedo_face_default.png").unwrap();
    Gfx::make_needle(512, ((255, 52, 52), (255, 120, 90))).save_png("assets/speedo_needle_default.png").unwrap();
}
