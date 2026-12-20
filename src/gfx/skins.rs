//! Generator for the extra dial skins (ids 9..=18): face + needle PNGs inspired by real
//! instrument clusters and racing-game gauges. Used by `examples/makeskins.rs` to produce
//! the embedded 512 px PNGs and the 1024 px user copies in `skins/`.
use super::*;

pub const FIRST_EXTRA_SKIN: u32 = 9;
pub const LAST_EXTRA_SKIN: u32 = 58;

#[derive(Clone, Copy)]
enum Face {
    Flat(Rgb, Rgb), // centre, edge
    Carbon,
    Neon,
    Sunset,
    Brushed(Rgb, Rgb),
    Grad(Rgb, Rgb), // top, bottom
}
#[derive(Clone, Copy, PartialEq)]
enum Deco {
    None,
    Checker,
    Stripes(Rgb),
    Rings(Rgb),
    Dots,
    Hex(Rgb),
}
#[derive(Clone, Copy, PartialEq)]
enum Red {
    Band,
    Ticks,
    None,
}
#[derive(Clone, Copy)]
struct Needle {
    col: Rgb,
    tip: Option<Rgb>,
    outline: Option<Rgb>,
    base_hw: f32,
    tail: f32,
    len: f32,
    glow: f32,
    weight: bool, // counterweight disc at the tail
}
#[derive(Clone, Copy)]
struct Spec {
    name: &'static str,
    font: &'static str,
    bezel: [(f32, Rgb); 3],
    bezel_w: f32,
    face: Face,
    deco: Deco,
    tick: Rgb,
    major_w: f32,
    num: Rgb,
    num_n: usize,
    minors: usize,
    num_size: f32,
    num_r: f32,
    tick_in: f32,
    red: Rgb,
    red_from: f32,
    red_style: Red,
    blocks: bool,
    ring: Option<(Rgb, f32)>,
    plates: bool,
    needle: Needle,
}

fn spec(id: u32) -> Spec {
    let sans = "/usr/share/fonts/truetype/google-fonts/Poppins-Bold.ttf";
    let cond = "/usr/share/fonts/truetype/dejavu/DejaVuSansCondensed-Bold.ttf";
    let serif = "/usr/share/fonts/truetype/liberation/LiberationSerif-Bold.ttf";
    let chrome = [(0.0, (236, 238, 242)), (0.5, (110, 114, 122)), (1.0, (200, 204, 210))];
    let base = Spec {
        name: "",
        font: sans,
        bezel: chrome,
        bezel_w: 8.0,
        face: Face::Flat((30, 32, 38), (8, 9, 12)),
        deco: Deco::None,
        tick: WHITE,
        major_w: 3.0,
        num: WHITE,
        num_n: 8,
        minors: 1,
        num_size: 17.0,
        num_r: 0.70,
        tick_in: 0.78,
        red: RED,
        red_from: 0.78,
        red_style: Red::Band,
        blocks: false,
        ring: None,
        plates: false,
        needle: Needle { col: (255, 120, 20), tip: None, outline: None, base_hw: 4.5, tail: 0.16, len: 0.90, glow: 0.2, weight: false },
    };
    match id {
        // German-sports-car style: black face, white figures, orange pointer
        9 => Spec { name: "Classic Cluster", face: Face::Flat((26, 27, 31), (6, 6, 8)), ring: Some(((255, 140, 30), 0.5)), ..base },
        // 60s/70s muscle-car gauge: cream face, serif figures, chrome bezel, slim red pointer
        10 => Spec {
            name: "Retro Muscle",
            font: serif,
            bezel: [(0.0, (250, 250, 252)), (0.5, (120, 124, 132)), (1.0, (225, 228, 232))],
            bezel_w: 11.0,
            face: Face::Flat((246, 238, 214), (206, 192, 158)),
            tick: (28, 24, 20),
            num: (28, 24, 20),
            num_size: 21.0,
            red: (200, 30, 24),
            plates: true,
            needle: Needle { col: (210, 32, 24), tip: None, outline: None, base_hw: 2.6, tail: 0.22, len: 0.92, glow: 0.0, weight: true },
            ..base
        },
        // Supercar carbon-fibre face with red bezel and white pointer
        11 => Spec {
            name: "Carbon GT",
            bezel: [(0.0, (255, 70, 60)), (0.5, (150, 14, 20)), (1.0, (255, 90, 70))],
            bezel_w: 7.0,
            face: Face::Carbon,
            num_n: 9,
            needle: Needle { col: (245, 246, 250), tip: Some((255, 50, 50)), outline: None, base_hw: 4.0, tail: 0.16, len: 0.90, glow: 0.12, weight: false },
            ..base
        },
        // Neon synth-wave / cyberpunk
        12 => Spec {
            name: "Neon Grid",
            bezel: [(0.0, (255, 60, 200)), (0.5, (120, 60, 255)), (1.0, (0, 220, 255))],
            bezel_w: 6.0,
            face: Face::Neon,
            tick: (0, 230, 255),
            num: (255, 120, 230),
            num_n: 9,
            red: (255, 60, 200),
            needle: Needle { col: (255, 70, 210), tip: Some((255, 255, 255)), outline: None, base_hw: 3.6, tail: 0.14, len: 0.92, glow: 0.35, weight: false },
            ..base
        },
        // Track-day / sim-racing: block rev strip, yellow figures
        13 => Spec {
            name: "Track Day",
            font: cond,
            bezel: [(0.0, (60, 62, 68)), (0.5, (22, 23, 26)), (1.0, (50, 52, 58))],
            bezel_w: 8.0,
            face: Face::Flat((20, 21, 24), (4, 4, 5)),
            tick: (255, 214, 0),
            major_w: 3.6,
            num: (255, 214, 0),
            num_n: 9,
            num_size: 18.0,
            num_r: 0.62,
            tick_in: 0.71,
            red_style: Red::Ticks,
            blocks: true,
            needle: Needle { col: (255, 214, 0), tip: None, outline: None, base_hw: 5.0, tail: 0.12, len: 0.90, glow: 0.15, weight: false },
            ..base
        },
        // Rally: orange face, black bezel, white pointer with black outline
        14 => Spec {
            name: "Rally",
            font: cond,
            bezel: [(0.0, (46, 46, 50)), (0.5, (10, 10, 12)), (1.0, (38, 38, 42))],
            bezel_w: 9.0,
            face: Face::Flat((255, 140, 20), (205, 70, 0)),
            tick: (14, 14, 16),
            major_w: 3.6,
            num: (14, 14, 16),
            num_n: 9,
            num_size: 20.0,
            red: (140, 0, 0),
            plates: true,
            needle: Needle { col: (250, 250, 250), tip: None, outline: Some((10, 10, 12)), base_hw: 5.0, tail: 0.14, len: 0.92, glow: 0.0, weight: false },
            ..base
        },
        // Amber back-lit cluster (JDM street racer)
        15 => Spec {
            name: "Amber Dash",
            bezel: [(0.0, (70, 50, 30)), (0.5, (20, 14, 8)), (1.0, (60, 44, 26))],
            bezel_w: 7.0,
            face: Face::Flat((38, 24, 10), (6, 4, 2)),
            tick: (255, 176, 48),
            num: (255, 176, 48),
            num_n: 9,
            red: (255, 70, 30),
            ring: Some(((255, 150, 30), 0.35)),
            needle: Needle { col: (255, 96, 24), tip: None, outline: None, base_hw: 3.2, tail: 0.15, len: 0.92, glow: 0.35, weight: false },
            ..base
        },
        // Modern EV minimal: ice blue hairlines
        16 => Spec {
            name: "Ice Blue",
            bezel: [(0.0, (190, 225, 255)), (0.5, (60, 100, 150)), (1.0, (150, 200, 245))],
            bezel_w: 3.5,
            face: Face::Flat((14, 24, 40), (3, 6, 12)),
            tick: (150, 215, 255),
            major_w: 2.2,
            num: (170, 225, 255),
            num_n: 9,
            minors: 3,
            num_size: 15.0,
            red: (120, 200, 255),
            red_style: Red::None,
            ring: Some(((120, 200, 255), 0.35)),
            needle: Needle { col: (245, 252, 255), tip: None, outline: None, base_hw: 2.4, tail: 0.10, len: 0.92, glow: 0.4, weight: false },
            ..base
        },
        // Brushed-aluminium face, dark gunmetal bezel, black pointer with red tip
        17 => Spec {
            name: "Brushed Steel",
            bezel: [(0.0, (88, 92, 100)), (0.5, (26, 28, 32)), (1.0, (70, 74, 82))],
            bezel_w: 9.0,
            face: Face::Brushed((214, 218, 224), (132, 138, 148)),
            tick: (18, 20, 24),
            num: (18, 20, 24),
            num_n: 9,
            red: (200, 30, 24),
            plates: true,
            needle: Needle { col: (22, 24, 28), tip: Some((220, 36, 28)), outline: None, base_hw: 4.0, tail: 0.18, len: 0.92, glow: 0.0, weight: true },
            ..base
        },
        // Outrun sunset
        18 => Spec {
            name: "Sunset Drive",
            bezel: [(0.0, (255, 214, 90)), (0.5, (255, 70, 150)), (1.0, (130, 40, 220))],
            bezel_w: 6.0,
            face: Face::Sunset,
            tick: (255, 236, 200),
            num: (255, 236, 200),
            num_n: 9,
            red: (255, 60, 120),
            needle: Needle { col: (40, 235, 255), tip: Some((255, 255, 255)), outline: None, base_hw: 3.6, tail: 0.14, len: 0.92, glow: 0.35, weight: false },
            ..base
        },
        _ => extra(id, base),
    }
}


const F_SANS: &str = "/usr/share/fonts/truetype/google-fonts/Poppins-Bold.ttf";
const F_COND: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSansCondensed-Bold.ttf";
#[allow(dead_code)]
const F_SERIF: &str = "/usr/share/fonts/truetype/liberation/LiberationSerif-Bold.ttf";
const F_ANTON: &str = "/usr/share/fonts/truetype/google-fonts/ofl/anton/Anton-Regular.ttf";
const F_BLACK: &str = "/usr/share/fonts/truetype/google-fonts/ofl/archivoblack/ArchivoBlack-Regular.ttf";
const F_FIRA: &str = "/usr/share/fonts/truetype/google-fonts/ofl/firasans/FiraSans-Bold.ttf";
const F_FIRAL: &str = "/usr/share/fonts/truetype/google-fonts/ofl/firasans/FiraSans-Light.ttf";
const F_CARDO: &str = "/usr/share/fonts/truetype/google-fonts/ofl/cardo/Cardo-Bold.ttf";
const F_MONO: &str = "/usr/share/fonts/truetype/google-fonts/ofl/anonymouspro/AnonymousPro-Bold.ttf";

fn bz(a: Rgb, b: Rgb) -> [(f32, Rgb); 3] {
    [(0.0, a), (0.5, b), (1.0, a)]
}
fn nd(col: Rgb, tip: Option<Rgb>, glow: f32, hw: f32, weight: bool) -> Needle {
    Needle { col, tip, outline: None, base_hw: hw, tail: 0.15, len: 0.92, glow, weight }
}
#[allow(clippy::too_many_arguments)]
fn mk(base: Spec, name: &'static str, font: &'static str, bezel: [(f32, Rgb); 3], bw: f32, face: Face, deco: Deco, tick: Rgb, num: Rgb, n: usize, nsz: f32, needle: Needle, red: Rgb, plates: bool) -> Spec {
    Spec { name, font, bezel, bezel_w: bw, face, deco, tick, num, num_n: n, num_size: nsz, needle, red, plates, ..base }
}

/// Skins 19..=58.
fn extra(id: u32, b: Spec) -> Spec {
    let chrome = bz((236, 238, 242), (100, 104, 112));
    let black = bz((60, 62, 68), (14, 14, 16));
    let gold = bz((255, 232, 150), (160, 110, 30));
    let c = |r: u8, g: u8, bl: u8| (r, g, bl);
    let fl = Face::Flat;
    match id {
        19 => mk(b, "Alpine Night", F_SANS, bz(c(170, 200, 235), c(50, 80, 130)), 7.0, fl(c(20, 34, 58), c(4, 8, 16)), Deco::None, WHITE, c(190, 215, 255), 9, 16.0, nd(WHITE, Some(c(255, 70, 60)), 0.1, 4.0, false), RED, false),
        20 => mk(b, "Italian Red", F_BLACK, bz(c(255, 60, 50), c(130, 8, 12)), 8.0, fl(c(28, 28, 30), c(6, 6, 6)), Deco::Rings(c(255, 60, 50)), WHITE, WHITE, 9, 15.0, nd(c(255, 220, 0), None, 0.2, 4.5, false), c(255, 60, 50), false),
        21 => mk(b, "Chrono White", F_FIRA, black, 9.0, fl(c(246, 246, 248), c(214, 214, 220)), Deco::None, c(20, 20, 24), c(20, 20, 24), 9, 19.0, nd(c(20, 20, 24), Some(RED), 0.0, 3.4, true), c(215, 30, 30), true),
        22 => mk(b, "Gold Luxury", F_CARDO, gold, 9.0, fl(c(34, 26, 16), c(6, 5, 3)), Deco::None, c(240, 200, 110), c(240, 200, 110), 9, 20.0, nd(c(255, 214, 120), None, 0.2, 3.0, true), c(230, 70, 40), false),
        23 => mk(b, "Champagne", F_CARDO, gold, 10.0, fl(c(236, 220, 186), c(196, 172, 128)), Deco::None, c(70, 44, 20), c(70, 44, 20), 9, 20.0, nd(c(120, 24, 20), None, 0.0, 3.0, true), c(170, 30, 24), true),
        24 => mk(b, "Hex Carbon", F_SANS, bz(c(255, 150, 40), c(150, 60, 0)), 7.0, fl(c(30, 31, 34), c(8, 8, 10)), Deco::Hex(c(255, 150, 40)), c(255, 150, 40), c(255, 170, 70), 9, 16.0, nd(WHITE, Some(c(255, 140, 30)), 0.12, 4.0, false), RED, false),
        25 => mk(b, "Chequered", F_COND, chrome, 8.0, fl(c(24, 24, 26), c(4, 4, 4)), Deco::Checker, WHITE, WHITE, 9, 18.0, nd(c(255, 40, 40), None, 0.2, 4.5, false), RED, false),
        26 => mk(b, "Racing Stripes", F_ANTON, bz(c(120, 150, 220), c(20, 40, 100)), 7.0, fl(c(14, 32, 80), c(4, 10, 30)), Deco::Stripes(WHITE), WHITE, WHITE, 9, 19.0, nd(c(255, 60, 50), None, 0.15, 4.5, false), c(255, 60, 50), false),
        27 => mk(b, "Perforated", F_SANS, bz(c(210, 40, 36), c(90, 6, 8)), 8.0, fl(c(52, 52, 58), c(18, 18, 20)), Deco::Dots, WHITE, WHITE, 8, 17.0, nd(c(255, 50, 40), None, 0.12, 4.2, false), RED, false),
        28 => mk(b, "Lime Hyper", F_ANTON, black, 7.0, fl(c(14, 18, 8), c(2, 4, 1)), Deco::None, c(170, 255, 0), c(170, 255, 0), 9, 20.0, nd(c(170, 255, 0), None, 0.4, 3.6, false), c(255, 40, 160), false),
        29 => mk(b, "Cyan Hyper", F_BLACK, black, 7.0, fl(c(6, 20, 26), c(1, 4, 6)), Deco::None, c(0, 225, 255), c(0, 225, 255), 9, 15.0, nd(c(0, 225, 255), Some(WHITE), 0.4, 3.6, false), c(255, 60, 90), false),
        30 => mk(b, "Magenta Pulse", F_SANS, black, 7.0, fl(c(30, 8, 28), c(5, 1, 6)), Deco::Rings(c(255, 40, 160)), c(255, 60, 170), c(255, 130, 210), 9, 16.0, nd(c(255, 40, 160), Some(WHITE), 0.4, 3.6, false), c(255, 220, 60), false),
        31 => mk(b, "Emerald Lux", F_CARDO, gold, 9.0, fl(c(8, 52, 36), c(2, 14, 10)), Deco::None, c(236, 220, 160), c(236, 220, 160), 9, 20.0, nd(c(240, 214, 130), None, 0.15, 3.2, true), c(240, 80, 60), false),
        32 => mk(b, "Crimson Sport", F_FIRA, chrome, 8.0, fl(c(52, 8, 10), c(10, 1, 2)), Deco::None, WHITE, WHITE, 9, 18.0, nd(WHITE, None, 0.15, 4.2, false), c(255, 150, 30), false),
        33 => mk(b, "Stealth", F_FIRAL, black, 8.0, fl(c(24, 24, 26), c(9, 9, 10)), Deco::None, c(150, 150, 158), c(190, 190, 198), 9, 17.0, nd(c(255, 50, 50), None, 0.15, 2.6, false), c(255, 50, 50), false),
        34 => mk(b, "Cobalt GT", F_SANS, chrome, 8.0, Face::Grad(c(30, 74, 180), c(4, 10, 42)), Deco::None, WHITE, WHITE, 9, 16.0, nd(c(255, 140, 20), None, 0.2, 4.2, false), c(255, 90, 40), false),
        35 => mk(b, "Orange Crush", F_COND, black, 9.0, Face::Grad(c(255, 140, 20), c(92, 14, 8)), Deco::None, WHITE, WHITE, 9, 19.0, nd(WHITE, None, 0.0, 4.6, false), c(255, 255, 255), false),
        36 => mk(b, "Mint Retro", F_CARDO, chrome, 10.0, fl(c(206, 232, 214), c(150, 190, 166)), Deco::None, c(18, 50, 38), c(18, 50, 38), 9, 20.0, nd(c(160, 24, 24), None, 0.0, 2.8, true), c(190, 30, 30), true),
        37 => mk(b, "Desert Sand", F_CARDO, bz(c(200, 150, 90), c(90, 56, 24)), 9.0, fl(c(228, 206, 166), c(184, 156, 112)), Deco::None, c(60, 38, 18), c(60, 38, 18), 8, 20.0, nd(c(24, 20, 16), Some(c(200, 40, 30)), 0.0, 3.6, true), c(190, 40, 30), true),
        38 => mk(b, "Military Olive", F_MONO, black, 8.0, fl(c(80, 88, 56), c(42, 48, 28)), Deco::None, c(238, 232, 196), c(238, 232, 196), 9, 20.0, nd(c(238, 232, 196), Some(c(255, 120, 20)), 0.0, 3.6, false), c(255, 120, 20), false),
        39 => mk(b, "Blueprint", F_MONO, bz(c(200, 220, 255), c(60, 100, 170)), 6.0, fl(c(24, 66, 130), c(10, 34, 80)), Deco::Rings(WHITE), WHITE, WHITE, 9, 20.0, nd(WHITE, None, 0.1, 2.6, false), c(255, 214, 90), false),
        40 => mk(b, "Terminal Green", F_MONO, black, 7.0, fl(c(4, 20, 8), c(0, 4, 1)), Deco::Rings(c(60, 255, 100)), c(60, 255, 100), c(110, 255, 140), 9, 20.0, nd(c(60, 255, 100), None, 0.4, 2.8, false), c(255, 70, 60), false),
        41 => mk(b, "Infra Red", F_FIRA, black, 7.0, fl(c(36, 4, 4), c(4, 0, 0)), Deco::Hex(c(255, 40, 40)), c(255, 50, 50), c(255, 90, 80), 9, 17.0, nd(c(255, 60, 50), Some(WHITE), 0.4, 3.6, false), c(255, 255, 255), false),
        42 => mk(b, "Ice Chrome", F_FIRA, chrome, 9.0, fl(c(206, 220, 236), c(150, 172, 200)), Deco::None, c(14, 30, 60), c(14, 30, 60), 9, 19.0, nd(c(14, 30, 70), Some(RED), 0.0, 3.4, true), c(210, 30, 30), true),
        43 => mk(b, "Copper", F_CARDO, bz(c(240, 160, 100), c(110, 50, 20)), 9.0, fl(c(40, 24, 16), c(8, 4, 3)), Deco::None, c(236, 150, 90), c(236, 150, 90), 9, 20.0, nd(c(240, 150, 90), None, 0.2, 3.4, true), c(255, 70, 50), false),
        44 => mk(b, "Pearl", F_SANS, bz(c(240, 214, 214), c(150, 120, 126)), 8.0, fl(c(248, 247, 244), c(212, 210, 206)), Deco::None, c(50, 50, 56), c(50, 50, 56), 9, 16.0, nd(c(200, 70, 90), None, 0.0, 2.8, true), c(200, 50, 70), true),
        45 => mk(b, "Midnight Purple", F_SANS, bz(c(170, 120, 255), c(60, 20, 130)), 7.0, Face::Grad(c(56, 22, 110), c(8, 4, 24)), Deco::None, c(200, 170, 255), c(210, 190, 255), 9, 16.0, nd(c(210, 180, 255), Some(WHITE), 0.35, 3.6, false), c(255, 80, 190), false),
        46 => mk(b, "Sakura Drift", F_BLACK, bz(c(255, 220, 232), c(230, 110, 160)), 7.0, fl(c(30, 14, 26), c(6, 2, 5)), Deco::Rings(c(255, 130, 180)), c(255, 140, 190), c(255, 170, 205), 9, 15.0, nd(c(255, 130, 180), Some(WHITE), 0.35, 3.4, false), c(255, 70, 110), false),
        47 => mk(b, "Toxic", F_COND, bz(c(150, 255, 0), c(120, 0, 220)), 7.0, fl(c(14, 10, 24), c(2, 2, 4)), Deco::Hex(c(150, 255, 0)), c(150, 255, 0), c(150, 255, 0), 9, 19.0, nd(c(170, 60, 255), Some(c(150, 255, 0)), 0.35, 3.8, false), c(190, 80, 255), false),
        48 => mk(b, "Livery Blue", F_FIRA, bz(c(255, 150, 40), c(170, 70, 0)), 8.0, fl(c(130, 184, 222), c(84, 134, 180)), Deco::None, c(10, 28, 60), c(10, 28, 60), 9, 19.0, nd(c(255, 120, 20), None, 0.0, 4.0, true), c(230, 90, 20), true),
        49 => mk(b, "British Green", F_CARDO, gold, 9.0, fl(c(10, 70, 46), c(2, 24, 16)), Deco::None, c(244, 234, 206), c(244, 234, 206), 8, 21.0, nd(c(244, 234, 206), Some(c(220, 50, 40)), 0.0, 3.2, true), c(230, 70, 50), false),
        50 => Spec { blocks: true, ..mk(b, "Night Race", F_COND, black, 8.0, fl(c(10, 16, 34), c(1, 3, 8)), Deco::None, c(180, 210, 255), c(200, 222, 255), 9, 18.0, nd(WHITE, None, 0.25, 4.6, false), RED, false) },
        51 => mk(b, "Drift King", F_ANTON, black, 8.0, fl(c(22, 22, 24), c(4, 4, 4)), Deco::Stripes(c(255, 40, 40)), WHITE, WHITE, 9, 20.0, nd(c(255, 40, 40), Some(WHITE), 0.2, 4.6, false), c(255, 40, 40), false),
        52 => Spec { blocks: true, red_style: Red::Ticks, ..mk(b, "Drag Strip", F_ANTON, bz(c(240, 240, 244), c(90, 90, 96)), 7.0, fl(c(14, 14, 16), c(2, 2, 3)), Deco::None, WHITE, WHITE, 9, 21.0, nd(WHITE, Some(RED), 0.2, 4.6, false), RED, false) },
        53 => mk(b, "Gunmetal", F_SANS, bz(c(210, 214, 220), c(70, 74, 82)), 8.0, Face::Brushed(c(86, 90, 98), c(30, 32, 36)), Deco::None, WHITE, WHITE, 9, 16.0, nd(c(255, 130, 20), None, 0.2, 4.0, false), RED, false),
        54 => mk(b, "Titanium", F_FIRA, bz(c(230, 238, 248), c(100, 120, 150)), 8.0, Face::Brushed(c(224, 230, 238), c(150, 166, 188)), Deco::None, c(16, 28, 52), c(16, 28, 52), 9, 19.0, nd(c(16, 28, 60), Some(RED), 0.0, 3.4, true), c(210, 30, 30), true),
        55 => mk(b, "Solar Flare", F_BLACK, black, 8.0, Face::Grad(c(255, 156, 24), c(80, 8, 8)), Deco::None, WHITE, WHITE, 9, 15.0, nd(WHITE, None, 0.0, 4.4, false), c(255, 255, 255), false),
        56 => mk(b, "Aurora", F_SANS, bz(c(120, 255, 220), c(10, 80, 90)), 7.0, Face::Grad(c(8, 36, 70), c(2, 6, 22)), Deco::Rings(c(120, 255, 220)), c(130, 255, 225), c(150, 255, 230), 9, 16.0, nd(WHITE, Some(c(120, 255, 220)), 0.4, 3.4, false), c(255, 100, 180), false),
        57 => Spec { blocks: true, ..mk(b, "Arcade", F_MONO, bz(c(255, 70, 70), c(40, 90, 255)), 8.0, fl(c(8, 10, 30), c(2, 2, 10)), Deco::None, c(255, 240, 80), c(90, 240, 255), 9, 21.0, nd(WHITE, None, 0.25, 4.4, false), c(255, 70, 70), false) },
        58 => mk(b, "Studio White", F_FIRAL, bz(c(255, 255, 255), c(176, 180, 188)), 5.0, fl(c(252, 252, 252), c(228, 229, 232)), Deco::None, c(30, 30, 34), c(30, 30, 34), 9, 18.0, nd(c(255, 110, 20), None, 0.0, 2.4, false), c(255, 110, 20), true),
        _ => b,
    }
}

pub fn skin_name(id: u32) -> &'static str {
    spec(id).name
}
pub fn skin_font_path(id: u32) -> &'static str {
    spec(id).font
}

fn rad(cx: f32, cy: f32, r: f32, stops: &[(f32, Color)]) -> Paint<'static> {
    let mut p = Paint::default();
    p.anti_alias = true;
    let st: Vec<GradientStop> = stops.iter().map(|(o, c)| GradientStop::new(*o, *c)).collect();
    if let Some(sh) = RadialGradient::new(pt(cx, cy), pt(cx, cy), r, st, SpreadMode::Pad, Transform::identity()) {
        p.shader = sh;
    }
    p
}

impl Gfx {
    /// Face + needle for an extra skin id (9..=18) at `px` square.
    pub fn make_skin(&mut self, id: u32, px: u32) -> (Pixmap, Pixmap) {
        let sp = spec(id);
        (self.skin_face(&sp, px), skin_needle(&sp.needle, px))
    }

    fn skin_face(&mut self, sp: &Spec, px: u32) -> Pixmap {
        let mut pm = Pixmap::new(px, px).unwrap();
        let k = px as f32 / 280.0;
        let tf = Transform::from_scale(k, k);
        let (cx, cy, r) = (140.0f32, 140.0f32, 140.0f32);
        let fr = r - sp.bezel_w;
        let (a0, sweep) = (0.75 * PI, 1.5 * PI);
        let bz: Vec<(f32, Color)> = sp.bezel.iter().map(|(o, c)| (*o, color(*c, 1.0))).collect();
        let mut mask = Mask::new(px, px).unwrap();
        mask.fill_path(&PathBuilder::from_circle(cx, cy, fr - 0.5).unwrap(), FillRule::Winding, true, tf);
        {
            let mut cv = Cv { pm: &mut pm.as_mut(), tf };
            // soft drop shadow so the cluster separates from the game picture
            cv.circle(cx, cy, r - 0.5, &lin(0.0, 0.0, 0.0, 280.0, bz));
            let edge = arc(cx, cy, r - 1.0, 0.0, 2.0 * PI);
            cv.stroke(&edge, &solid(WHITE, 0.30), 1.0, false);
            let inner = arc(cx, cy, fr + 0.5, 0.0, 2.0 * PI);
            cv.stroke(&inner, &solid((0, 0, 0), 0.65), 1.6, false);
        }
        // face body
        match sp.face {
            Face::Flat(c0, c1) => {
                let p = rad(cx, cy - 30.0, fr * 1.15, &[(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]);
                pm.fill_path(&PathBuilder::from_circle(cx, cy, fr).unwrap(), &p, FillRule::Winding, tf, None);
            }
            Face::Grad(c0, c1) => {
                let p = lin(0.0, cy - fr, 0.0, cy + fr, vec![(0.0, color(c0, 1.0)), (1.0, color(c1, 1.0))]);
                pm.fill_path(&PathBuilder::from_circle(cx, cy, fr).unwrap(), &p, FillRule::Winding, tf, None);
            }
            Face::Brushed(c0, c1) => {
                let p = lin(0.0, 0.0, 280.0, 280.0, vec![(0.0, color(c0, 1.0)), (0.5, color(mix(c0, c1, 0.6), 1.0)), (1.0, color(c1, 1.0))]);
                pm.fill_path(&PathBuilder::from_circle(cx, cy, fr).unwrap(), &p, FillRule::Winding, tf, None);
                let mut rr = 1.0;
                let mut i = 0;
                while rr < fr {
                    let col = if i % 3 == 0 { (255, 255, 255) } else { (0, 0, 0) };
                    let ring = arc(cx, cy, rr, 0.0, 2.0 * PI).unwrap();
                    pm.stroke_path(&ring, &solid(col, if i % 3 == 0 { 0.10 } else { 0.05 }), &stroke(0.7, false), tf, Some(&mask));
                    rr += 1.1;
                    i += 1;
                }
                // sheen
                let sh = lin(0.0, 0.0, 280.0, 280.0, vec![(0.0, color(WHITE, 0.0)), (0.35, color(WHITE, 0.22)), (0.5, color(WHITE, 0.0)), (1.0, color(WHITE, 0.0))]);
                pm.fill_path(&PathBuilder::from_circle(cx, cy, fr).unwrap(), &sh, FillRule::Winding, tf, None);
            }
            Face::Carbon => {
                pm.fill_path(&PathBuilder::from_circle(cx, cy, fr).unwrap(), &solid((14, 15, 17), 1.0), FillRule::Winding, tf, None);
                let cell = 4.0;
                let n = (280.0 / cell) as i32;
                for gy in 0..n {
                    for gx in 0..n {
                        let (x, y) = (gx as f32 * cell, gy as f32 * cell);
                        let dx = x + cell * 0.5 - cx;
                        let dy = y + cell * 0.5 - cy;
                        if dx * dx + dy * dy > (fr + 4.0) * (fr + 4.0) {
                            continue;
                        }
                        let horiz = (gx + gy) % 2 == 0;
                        let (hi, lo) = (color((74, 76, 82), 1.0), color((16, 17, 19), 1.0));
                        let paint = if horiz { lin(x, y, x, y + cell, vec![(0.0, hi), (1.0, lo)]) } else { lin(x, y, x + cell, y, vec![(0.0, lo), (1.0, hi)]) };
                        if let Some(path) = rrect(x + 0.2, y + 0.2, cell - 0.4, cell - 0.4, 0.8) {
                            pm.fill_path(&path, &paint, FillRule::Winding, tf, Some(&mask));
                        }
                    }
                }
                // darken toward the edge and under the readouts
                let v = rad(cx, cy - 20.0, fr * 1.05, &[(0.0, color((0, 0, 0), 0.0)), (0.7, color((0, 0, 0), 0.25)), (1.0, color((0, 0, 0), 0.75))]);
                pm.fill_path(&PathBuilder::from_circle(cx, cy, fr).unwrap(), &v, FillRule::Winding, tf, None);
            }
            Face::Neon => {
                let p = rad(cx, cy - 10.0, fr * 1.1, &[(0.0, color((46, 14, 78), 1.0)), (0.6, color((18, 8, 40), 1.0)), (1.0, color((6, 3, 16), 1.0))]);
                pm.fill_path(&PathBuilder::from_circle(cx, cy, fr).unwrap(), &p, FillRule::Winding, tf, None);
                let mut cv = Cv { pm: &mut pm.as_mut(), tf };
                let mut g = 20.0;
                while g < 280.0 {
                    cv.line(g, 0.0, g, 280.0, &solid((0, 220, 255), 0.07), 0.8);
                    cv.line(0.0, g, 280.0, g, &solid((255, 60, 200), 0.07), 0.8);
                    g += 20.0;
                }
                for (rf, c) in [(0.97, (255, 60, 200)), (0.90, (0, 220, 255))] {
                    let ring = arc(cx, cy, fr * rf, 0.0, 2.0 * PI);
                    cv.stroke(&ring, &solid(c, 0.35), 1.2, false);
                }
                // keep the edge clean
                let ring = arc(cx, cy, fr + 4.0, 0.0, 2.0 * PI);
                cv.stroke(&ring, &solid((0, 0, 0), 0.0), 1.0, false);
            }
            Face::Sunset => {
                let hy = 176.0;
                let bgp = lin(0.0, 0.0, 0.0, 280.0, vec![(0.0, color((24, 6, 56), 1.0)), (0.40, color((120, 22, 110), 1.0)), (0.62, color((255, 96, 70), 1.0)), (0.625, color((14, 4, 30), 1.0)), (1.0, color((8, 2, 18), 1.0))]);
                pm.fill_path(&PathBuilder::from_circle(cx, cy, fr).unwrap(), &bgp, FillRule::Winding, tf, None);
                // sun with slits
                let sun = lin(0.0, 70.0, 0.0, 180.0, vec![(0.0, color((255, 226, 110), 0.85)), (1.0, color((255, 60, 150), 0.85))]);
                if let Some(c) = PathBuilder::from_circle(cx, 120.0, 60.0) {
                    pm.fill_path(&c, &sun, FillRule::Winding, tf, Some(&mask));
                }
                let mut y = 126.0;
                let mut h = 1.5;
                while y < hy {
                    if let Some(sl) = rrect(cx - 70.0, y, 140.0, h, 0.0) {
                        pm.fill_path(&sl, &lin(0.0, y, 0.0, y + h, vec![(0.0, color((60, 14, 90), 0.9)), (1.0, color((60, 14, 90), 0.9))]), FillRule::Winding, tf, Some(&mask));
                    }
                    y += 9.0;
                    h += 0.9;
                }
                // ground
                if let Some(g) = rrect(0.0, hy, 280.0, 120.0, 0.0) {
                    pm.fill_path(&g, &solid((10, 3, 24), 1.0), FillRule::Winding, tf, Some(&mask));
                }
                let mut cv = Cv { pm: &mut pm.as_mut(), tf };
                for i in -8..=8 {
                    let x2 = cx + i as f32 * 42.0;
                    cv.line(cx + i as f32 * 4.0, hy, x2, 290.0, &solid((255, 60, 190), 0.30), 0.9);
                }
                let mut yy = hy + 5.0;
                let mut step = 6.0;
                while yy < 280.0 {
                    cv.line(0.0, yy, 280.0, yy, &solid((255, 60, 190), 0.30), 0.9);
                    yy += step;
                    step *= 1.45;
                }
                cv.line(0.0, hy, 280.0, hy, &solid((255, 200, 120), 0.8), 1.6);
            }
        }
        // soft vignette ring at the face edge for depth
        {
            let v = rad(cx, cy, fr, &[(0.80, color((0, 0, 0), 0.0)), (1.0, color((0, 0, 0), 0.35))]);
            pm.fill_path(&PathBuilder::from_circle(cx, cy, fr).unwrap(), &v, FillRule::Winding, tf, None);
        }
        // decoration layer
        match sp.deco {
            Deco::None => {}
            Deco::Checker => {
                let n = 72;
                for i in 0..n {
                    let (t0, t1) = (i as f32 / n as f32 * 2.0 * PI, (i as f32 + 1.0) / n as f32 * 2.0 * PI);
                    let col = if i % 2 == 0 { (235, 235, 238) } else { (10, 10, 12) };
                    if let Some(seg) = arc(cx, cy, fr * 0.968, t0, t1 + 0.004) {
                        pm.stroke_path(&seg, &solid(col, 0.92), &stroke(fr * 0.05, false), tf, None);
                    }
                }
            }
            Deco::Stripes(c) => {
                for (off, w, a) in [(-14.0, 14.0, 0.22), (8.0, 14.0, 0.22)] {
                    let mut pb = PathBuilder::new();
                    pb.move_to(cx + off - 90.0, 300.0);
                    pb.line_to(cx + off - 90.0 + w, 300.0);
                    pb.line_to(cx + off + 90.0 + w, -20.0);
                    pb.line_to(cx + off + 90.0, -20.0);
                    pb.close();
                    if let Some(path) = pb.finish() {
                        pm.fill_path(&path, &solid(c, a), FillRule::Winding, tf, Some(&mask));
                    }
                }
            }
            Deco::Rings(c) => {
                let mut f = 0.25;
                while f < 0.95 {
                    if let Some(ring) = arc(cx, cy, fr * f, 0.0, 2.0 * PI) {
                        pm.stroke_path(&ring, &solid(c, 0.13), &stroke(0.8, false), tf, Some(&mask));
                    }
                    f += 0.11;
                }
            }
            Deco::Dots => {
                let mut y = 4.0;
                while y < 280.0 {
                    let mut x = if ((y / 7.0) as i32) % 2 == 0 { 3.0 } else { 6.5 };
                    while x < 280.0 {
                        pm.fill_path(&PathBuilder::from_circle(x, y, 1.5).unwrap(), &solid((0, 0, 0), 0.55), FillRule::Winding, tf, Some(&mask));
                        x += 7.0;
                    }
                    y += 7.0;
                }
            }
            Deco::Hex(c) => {
                let hs = 13.0f32;
                let (hw, vh) = (hs * 3.0f32.sqrt(), hs * 1.5);
                let mut row = 0;
                let mut y = -hs;
                while y < 300.0 {
                    let mut x = if row % 2 == 0 { 0.0 } else { hw * 0.5 };
                    while x < 300.0 {
                        let mut pb = PathBuilder::new();
                        for k in 0..6 {
                            let a = PI / 6.0 + k as f32 * PI / 3.0;
                            let (px_, py_) = (x + a.cos() * hs, y + a.sin() * hs);
                            if k == 0 { pb.move_to(px_, py_) } else { pb.line_to(px_, py_) }
                        }
                        pb.close();
                        if let Some(path) = pb.finish() {
                            pm.stroke_path(&path, &solid(c, 0.16), &stroke(0.9, false), tf, Some(&mask));
                        }
                        x += hw;
                    }
                    y += vh;
                    row += 1;
                }
            }
        }
        // readout plates behind gear and speed for light faces
        if sp.plates {
            let mut cv = Cv { pm: &mut pm.as_mut(), tf };
            let pl = solid((8, 9, 12), 0.88);
            let (gp, sp2) = (rrect(cx - 24.0, cy - 77.0, 48.0, 42.0, 9.0), rrect(cx - 52.0, cy + 28.0, 104.0, 82.0, 12.0));
            cv.fill(&gp, &pl);
            cv.fill(&sp2, &pl);
            cv.stroke(&sp2, &solid(WHITE, 0.12), 1.0, false);
            cv.stroke(&gp, &solid(WHITE, 0.12), 1.0, false);
        }
        {
            let mut cv = Cv { pm: &mut pm.as_mut(), tf };
            if let Some((c, a)) = sp.ring {
                let ring = arc(cx, cy, fr * 0.97, 0.0, 2.0 * PI);
                cv.stroke(&ring, &solid(c, a), 1.4, false);
            }
            // red zone
            let ra = a0 + sweep * sp.red_from;
            if sp.red_style == Red::Band {
                let band = arc(cx, cy, fr * 0.885, ra, a0 + sweep);
                cv.stroke(&band, &solid(sp.red, 0.95), 5.0, false);
            }
            // rev blocks strip (sim-racing style)
            if sp.blocks {
                let n = 36;
                for i in 0..n {
                    let t0 = i as f32 / n as f32;
                    let t1 = (i as f32 + 0.78) / n as f32;
                    let col = if t0 < 0.55 { mix((50, 220, 90), (255, 214, 40), t0 / 0.55) } else { mix((255, 214, 40), (255, 50, 40), (t0 - 0.55) / 0.45) };
                    let seg = arc(cx, cy, fr * 0.925, a0 + sweep * t0, a0 + sweep * t1);
                    cv.stroke(&seg, &solid(col, 0.95), 5.5, false);
                }
            }
            // ticks
            let total = sp.num_n * (sp.minors + 1);
            let outer = if sp.blocks { 0.84 } else { 0.93 };
            for i in 0..=total {
                let t = i as f32 / total as f32;
                let a = a0 + sweep * t;
                let major = i % (sp.minors + 1) == 0;
                let ri = if major { fr * sp.tick_in.min(outer - 0.08) } else { fr * (outer - 0.07) };
                let ro = fr * outer;
                let red = sp.red_style != Red::None && t > sp.red_from + 0.001;
                let col = if red { sp.red } else { sp.tick };
                let w = if major { sp.major_w } else { sp.major_w * 0.5 };
                cv.line(cx + a.cos() * ri, cy + a.sin() * ri, cx + a.cos() * ro, cy + a.sin() * ro, &solid(col, if major { 0.97 } else { 0.65 }), w);
            }
        }
        // numerals
        for i in 0..=sp.num_n {
            let t = i as f32 / sp.num_n as f32;
            let a = a0 + sweep * t;
            let red = sp.red_style != Red::None && t > sp.red_from + 0.001;
            let (x, y) = ((cx + a.cos() * fr * sp.num_r) * k, (cy + a.sin() * fr * sp.num_r + sp.num_size * 0.36) * k);
            self.text(&mut pm.as_mut(), &i.to_string(), x, y, sp.num_size * k, if red { sp.red } else { sp.num }, 0.95, 0.0, 1, false);
        }
        pm
    }
}

fn skin_needle(n: &Needle, px: u32) -> Pixmap {
    let mut pm = Pixmap::new(px, px).unwrap();
    let k = px as f32 / 280.0;
    let tf = Transform::from_scale(k, k);
    let (cx, cy, r) = (140.0f32, 140.0f32, 140.0f32);
    let l = r * n.len;
    let tw = n.base_hw * 0.6;
    let tail = r * n.tail;
    let poly = |hw_scale: f32, d0: f32, d1: f32| -> Option<Path> {
        // slice of the pointer between distance d0..d1 (fractions of l) from the pivot
        let w = |d: f32| (n.base_hw * (1.0 - d)).max(0.4) * hw_scale;
        let mut pb = PathBuilder::new();
        if d1 >= 0.999 {
            pb.move_to(cx, cy - l);
        } else {
            pb.move_to(cx - w(d1), cy - l * d1);
            pb.line_to(cx + w(d1), cy - l * d1);
        }
        pb.line_to(cx + w(d0), cy - l * d0);
        if d0 <= 0.001 {
            pb.line_to(cx + tw * hw_scale, cy + tail);
            pb.line_to(cx - tw * hw_scale, cy + tail);
        }
        pb.line_to(cx - w(d0), cy - l * d0);
        pb.close();
        pb.finish()
    };
    let mut cv = Cv { pm: &mut pm.as_mut(), tf };
    if n.glow > 0.0 {
        cv.line(cx, cy + 6.0, cx, cy - l, &solid(n.col, n.glow), 13.0);
        cv.line(cx, cy + 6.0, cx, cy - l, &solid(n.col, n.glow * 0.6), 7.0);
    }
    if let Some(o) = n.outline {
        let p = poly(1.0, 0.0, 1.0);
        cv.stroke(&p, &solid(o, 1.0), 3.4, false);
    }
    let body = poly(1.0, 0.0, 1.0);
    cv.fill(&body, &solid(n.col, 1.0));
    if let Some(t) = n.tip {
        let tip = poly(1.0, 0.68, 1.0);
        cv.fill(&tip, &solid(t, 1.0));
    }
    if n.weight {
        cv.circle(cx, cy + tail, 6.0, &solid(n.col, 1.0));
    }
    pm
}
