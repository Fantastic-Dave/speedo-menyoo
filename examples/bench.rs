//! Render-cost benchmark and reference frames: `cargo run --release --example bench -- [out_dir]`.
//! Renders every style / vehicle kind at 1440p scale with a moving speed, prints the average time per frame and
//! writes one reference PNG per case to `out_dir` (to compare output before / after a renderer change).
use speedo_menyoo::gfx::*;
use std::time::Instant;

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "/tmp/bench".into());
    std::fs::create_dir_all(&out).unwrap();
    let font = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf").ok();
    let face = tiny_skia::Pixmap::load_png("assets/speedo_face_default.png").ok();
    let needle = tiny_skia::Pixmap::load_png("assets/speedo_needle_default.png").ok();
    let mut g = Gfx::new(font);
    g.set_skin(face, needle);
    let s = 1440.0 / 1080.0;
    let (w, h) = Gfx::canvas_size(s);
    let mut pm = tiny_skia::Pixmap::new(w, h).unwrap();
    // (name, kind, style, variant, skin)
    let mut cases: Vec<(String, u8, u32, u8, bool)> = vec![
        ("dial_skin".into(), 0, 0, 0, true),
        ("dial_vector".into(), 0, 0, 0, false),
        ("horizon".into(), 0, 1, 0, false),
        ("minimal".into(), 0, 2, 0, false),
        ("sport".into(), 0, 3, 0, false),
    ];
    for st in 4..=11 {
        cases.push((format!("digital{st}"), 0, st, 0, false));
    }
    for (k, n) in [(1u8, "plane"), (2, "heli"), (3, "boat")] {
        for v in 0..3u8 {
            cases.push((format!("{n}{v}"), k, 0, v, false));
        }
    }
    let frames: u32 = std::env::var("BENCH_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(120);
    let mut total = 0.0;
    let only = std::env::var("BENCH_ONLY").ok();
    for (name, kind, style, variant, skin) in &cases {
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        let mk = |i: u32| Params {
            style: *style,
            speed: 40.0 + i as f32 * 0.7,
            gmax: 280.0,
            rev: 0.2 + (i % 60) as f32 / 100.0,
            gear: 3,
            unit: "KM/H",
            accent: ((235, 235, 235), (255, 255, 255)),
            bg: 0.6,
            skin: *skin,
            kind: *kind,
            alt: 300.0 + i as f32,
            alt_unit: "FT",
            vs: 400.0,
            vs_full: 2000.0,
            vs_unit: "FT/MIN",
            heading: (i * 2) as f32,
            pitch: 4.0,
            roll: 8.0,
            att: true,
            variant: *variant,
        };
        g.render(&mut pm.as_mut(), &mk(0), s); // warm-up (caches)
        let t0 = Instant::now();
        for i in 0..frames {
            g.render(&mut pm.as_mut(), &mk(i), s);
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        total += ms;
        g.render(&mut pm.as_mut(), &mk(17), s);
        pm.save_png(format!("{out}/{name}.png")).unwrap();
        println!("{name:12} {ms:7.3} ms/frame");
    }
    println!("average      {:7.3} ms/frame", total / cases.len() as f64);
}
