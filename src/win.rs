//! Transparent click-through overlay window that presents the `gfx` renderer on top of the game.

use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::gfx::{Gfx, Params};

/// The overlay is re-rendered and presented at this rate (the game keeps updating the data at its own
/// tick rate; the HUD just samples it). 30 Hz is smooth enough for gauges and costs about a quarter
/// of the CPU of the old ~125 Hz loop.
const OVERLAY_HZ: u64 = 30;
/// While nothing is shown the thread only checks this often whether it should be.
const HIDDEN_HZ: u64 = 10;
/// Hidden this long: the drawing buffers and caches are freed (rebuilt when the HUD comes back).
const TRIM_AFTER: Duration = Duration::from_secs(10);

/// Everything a frame's pixels depend on, rounded to below what can be seen, so a frame that would look the
/// same as the last one is neither drawn nor handed to Windows (a parked car or steady cruise costs almost nothing).
fn frame_key(p: &Params, s: f32, w: i32, h: i32, wx: i32, wy: i32, skin: u32) -> [i64; 24] {
    let q = |v: f32, step: f32| (v / step).round() as i64;
    let ptr = |t: &'static str| t.as_ptr() as i64;
    [
        p.style as i64,
        q(p.speed, 0.1),
        q(p.gmax, 1.0),
        q(p.rev, 0.002),
        p.gear as i64,
        ptr(p.unit),
        ((p.accent.0 .0 as i64) << 40) | ((p.accent.0 .1 as i64) << 32) | ((p.accent.0 .2 as i64) << 24) | ((p.accent.1 .0 as i64) << 16) | ((p.accent.1 .1 as i64) << 8) | p.accent.1 .2 as i64,
        q(p.bg, 0.01),
        p.skin as i64,
        p.kind as i64,
        q(p.alt, 0.5),
        ptr(p.alt_unit),
        q(p.vs, 0.1),
        q(p.vs_full, 1.0),
        ptr(p.vs_unit),
        q(p.heading, 0.2),
        q(p.pitch, 0.1),
        q(p.roll, 0.1),
        p.att as i64,
        p.variant as i64,
        s.to_bits() as i64,
        ((w as i64) << 32) | h as i64,
        ((wx as i64) << 32) | (wy as i64 & 0xFFFF_FFFF),
        skin as i64,
    ]
}

/// Whether the current settings draw the PNG dial skin (only then is a skin decoded and kept in memory).
fn skin_needed(kind: u8) -> bool {
    kind == 0 && crate::STYLE.load(Relaxed) == 0 && crate::USE_SKIN.load(Relaxed)
}

pub struct Handle {
    stop: Arc<AtomicBool>,
    th: Option<JoinHandle<()>>,
}
impl Handle {
    pub fn stop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(t) = self.th.take() {
            let _ = t.join();
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct Find {
    pid: u32,
    skip: HWND,
    best: HWND,
    area: i64,
}
unsafe extern "system" fn enum_cb(h: HWND, lp: LPARAM) -> BOOL {
    unsafe {
        let f = &mut *(lp as *mut Find);
        if h == f.skip || IsWindowVisible(h) == 0 || !GetWindow(h, GW_OWNER).is_null() {
            return 1;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, &mut pid);
        if pid != f.pid {
            return 1;
        }
        let mut rc = std::mem::zeroed::<RECT>();
        if GetClientRect(h, &mut rc) == 0 {
            return 1;
        }
        let a = (rc.right - rc.left) as i64 * (rc.bottom - rc.top) as i64;
        if a > f.area {
            f.area = a;
            f.best = h;
        }
        1
    }
}

fn load_font() -> Option<Vec<u8>> {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    for f in ["segoeuib.ttf", "arialbd.ttf", "bahnschrift.ttf", "arial.ttf"] {
        if let Ok(b) = std::fs::read(format!("{dir}\\Fonts\\{f}")) {
            return Some(b);
        }
    }
    None
}

fn load_png(name: &str) -> Option<tiny_skia::Pixmap> {
    for dir in ["menyooStuff/plugins/", ""] {
        if let Ok(b) = std::fs::read(format!("{dir}{name}")) {
            if let Ok(p) = tiny_skia::Pixmap::decode_png(&b) {
                return Some(p);
            }
        }
    }
    None
}

const THEME_FACES: [&[u8]; 7] = [
    include_bytes!("../assets/skins/face_1.png"),
    include_bytes!("../assets/skins/face_2.png"),
    include_bytes!("../assets/skins/face_3.png"),
    include_bytes!("../assets/skins/face_4.png"),
    include_bytes!("../assets/skins/face_5.png"),
    include_bytes!("../assets/skins/face_6.png"),
    include_bytes!("../assets/skins/face_7.png"),
];
const THEME_NEEDLES: [&[u8]; 7] = [
    include_bytes!("../assets/skins/needle_1.png"),
    include_bytes!("../assets/skins/needle_2.png"),
    include_bytes!("../assets/skins/needle_3.png"),
    include_bytes!("../assets/skins/needle_4.png"),
    include_bytes!("../assets/skins/needle_5.png"),
    include_bytes!("../assets/skins/needle_6.png"),
    include_bytes!("../assets/skins/needle_7.png"),
];

const EXTRA_FACES: [&[u8]; 10] = [
    include_bytes!("../assets/skins/face_9.png"),
    include_bytes!("../assets/skins/face_10.png"),
    include_bytes!("../assets/skins/face_11.png"),
    include_bytes!("../assets/skins/face_12.png"),
    include_bytes!("../assets/skins/face_13.png"),
    include_bytes!("../assets/skins/face_14.png"),
    include_bytes!("../assets/skins/face_15.png"),
    include_bytes!("../assets/skins/face_16.png"),
    include_bytes!("../assets/skins/face_17.png"),
    include_bytes!("../assets/skins/face_18.png"),
];
const EXTRA_NEEDLES: [&[u8]; 10] = [
    include_bytes!("../assets/skins/needle_9.png"),
    include_bytes!("../assets/skins/needle_10.png"),
    include_bytes!("../assets/skins/needle_11.png"),
    include_bytes!("../assets/skins/needle_12.png"),
    include_bytes!("../assets/skins/needle_13.png"),
    include_bytes!("../assets/skins/needle_14.png"),
    include_bytes!("../assets/skins/needle_15.png"),
    include_bytes!("../assets/skins/needle_16.png"),
    include_bytes!("../assets/skins/needle_17.png"),
    include_bytes!("../assets/skins/needle_18.png"),
];

const MORE_FACES: [&[u8]; 40] = [
    include_bytes!("../assets/skins/face_19.png"),
    include_bytes!("../assets/skins/face_20.png"),
    include_bytes!("../assets/skins/face_21.png"),
    include_bytes!("../assets/skins/face_22.png"),
    include_bytes!("../assets/skins/face_23.png"),
    include_bytes!("../assets/skins/face_24.png"),
    include_bytes!("../assets/skins/face_25.png"),
    include_bytes!("../assets/skins/face_26.png"),
    include_bytes!("../assets/skins/face_27.png"),
    include_bytes!("../assets/skins/face_28.png"),
    include_bytes!("../assets/skins/face_29.png"),
    include_bytes!("../assets/skins/face_30.png"),
    include_bytes!("../assets/skins/face_31.png"),
    include_bytes!("../assets/skins/face_32.png"),
    include_bytes!("../assets/skins/face_33.png"),
    include_bytes!("../assets/skins/face_34.png"),
    include_bytes!("../assets/skins/face_35.png"),
    include_bytes!("../assets/skins/face_36.png"),
    include_bytes!("../assets/skins/face_37.png"),
    include_bytes!("../assets/skins/face_38.png"),
    include_bytes!("../assets/skins/face_39.png"),
    include_bytes!("../assets/skins/face_40.png"),
    include_bytes!("../assets/skins/face_41.png"),
    include_bytes!("../assets/skins/face_42.png"),
    include_bytes!("../assets/skins/face_43.png"),
    include_bytes!("../assets/skins/face_44.png"),
    include_bytes!("../assets/skins/face_45.png"),
    include_bytes!("../assets/skins/face_46.png"),
    include_bytes!("../assets/skins/face_47.png"),
    include_bytes!("../assets/skins/face_48.png"),
    include_bytes!("../assets/skins/face_49.png"),
    include_bytes!("../assets/skins/face_50.png"),
    include_bytes!("../assets/skins/face_51.png"),
    include_bytes!("../assets/skins/face_52.png"),
    include_bytes!("../assets/skins/face_53.png"),
    include_bytes!("../assets/skins/face_54.png"),
    include_bytes!("../assets/skins/face_55.png"),
    include_bytes!("../assets/skins/face_56.png"),
    include_bytes!("../assets/skins/face_57.png"),
    include_bytes!("../assets/skins/face_58.png"),
];
const MORE_NEEDLES: [&[u8]; 40] = [
    include_bytes!("../assets/skins/needle_19.png"),
    include_bytes!("../assets/skins/needle_20.png"),
    include_bytes!("../assets/skins/needle_21.png"),
    include_bytes!("../assets/skins/needle_22.png"),
    include_bytes!("../assets/skins/needle_23.png"),
    include_bytes!("../assets/skins/needle_24.png"),
    include_bytes!("../assets/skins/needle_25.png"),
    include_bytes!("../assets/skins/needle_26.png"),
    include_bytes!("../assets/skins/needle_27.png"),
    include_bytes!("../assets/skins/needle_28.png"),
    include_bytes!("../assets/skins/needle_29.png"),
    include_bytes!("../assets/skins/needle_30.png"),
    include_bytes!("../assets/skins/needle_31.png"),
    include_bytes!("../assets/skins/needle_32.png"),
    include_bytes!("../assets/skins/needle_33.png"),
    include_bytes!("../assets/skins/needle_34.png"),
    include_bytes!("../assets/skins/needle_35.png"),
    include_bytes!("../assets/skins/needle_36.png"),
    include_bytes!("../assets/skins/needle_37.png"),
    include_bytes!("../assets/skins/needle_38.png"),
    include_bytes!("../assets/skins/needle_39.png"),
    include_bytes!("../assets/skins/needle_40.png"),
    include_bytes!("../assets/skins/needle_41.png"),
    include_bytes!("../assets/skins/needle_42.png"),
    include_bytes!("../assets/skins/needle_43.png"),
    include_bytes!("../assets/skins/needle_44.png"),
    include_bytes!("../assets/skins/needle_45.png"),
    include_bytes!("../assets/skins/needle_46.png"),
    include_bytes!("../assets/skins/needle_47.png"),
    include_bytes!("../assets/skins/needle_48.png"),
    include_bytes!("../assets/skins/needle_49.png"),
    include_bytes!("../assets/skins/needle_50.png"),
    include_bytes!("../assets/skins/needle_51.png"),
    include_bytes!("../assets/skins/needle_52.png"),
    include_bytes!("../assets/skins/needle_53.png"),
    include_bytes!("../assets/skins/needle_54.png"),
    include_bytes!("../assets/skins/needle_55.png"),
    include_bytes!("../assets/skins/needle_56.png"),
    include_bytes!("../assets/skins/needle_57.png"),
    include_bytes!("../assets/skins/needle_58.png"),
];

/// 0 = embedded default (white face, red needle), 1..=7 = embedded colour themes, 9..=18 = designer skins, 8 = user files
/// (`speedo_face.png` / `speedo_needle.png` in menyooStuff/plugins, falling back to the default).
fn load_skin(id: u32) -> (Option<tiny_skia::Pixmap>, Option<tiny_skia::Pixmap>) {
    let dec = |b: &[u8]| tiny_skia::Pixmap::decode_png(b).ok();
    let def_f = || dec(include_bytes!("../assets/speedo_face_default.png"));
    let def_n = || dec(include_bytes!("../assets/speedo_needle_default.png"));
    match id {
        1..=7 => (dec(THEME_FACES[id as usize - 1]), dec(THEME_NEEDLES[id as usize - 1])),
        19..=58 => (dec(MORE_FACES[id as usize - 19]), dec(MORE_NEEDLES[id as usize - 19])),
        9..=18 => (dec(EXTRA_FACES[id as usize - 9]), dec(EXTRA_NEEDLES[id as usize - 9])),
        8 => (load_png("speedo_face.png").or_else(def_f), load_png("speedo_needle.png").or_else(def_n)),
        _ => (def_f(), def_n()),
    }
}

struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u8,
    w: i32,
    h: i32,
}
impl Dib {
    unsafe fn new(w: i32, h: i32) -> Option<Self> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bi = std::mem::zeroed::<BITMAPINFO>();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut core::ffi::c_void = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            SelectObject(dc, bmp as _);
            Some(Self { dc, bmp, bits: bits as *mut u8, w, h })
        }
    }
    unsafe fn free(&mut self) {
        unsafe {
            DeleteObject(self.bmp as _);
            DeleteDC(self.dc);
        }
    }
}

pub fn start() -> Option<Handle> {
    let stop = Arc::new(AtomicBool::new(false));
    let ok = Arc::new(AtomicBool::new(false));
    let ready = Arc::new(AtomicBool::new(false));
    let (s2, o2, r2) = (stop.clone(), ok.clone(), ready.clone());
    let th = std::thread::Builder::new().name("speedo-overlay".into()).spawn(move || unsafe { run(s2, o2, r2) }).ok()?;
    let t0 = Instant::now();
    while !ready.load(Relaxed) && t0.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(5));
    }
    if ok.load(Relaxed) {
        Some(Handle { stop, th: Some(th) })
    } else {
        stop.store(true, Relaxed);
        let _ = th.join();
        None
    }
}

unsafe fn run(stop: Arc<AtomicBool>, ok: Arc<AtomicBool>, ready: Arc<AtomicBool>) {
    unsafe {
        let hinst = GetModuleHandleW(null());
        let cname = wide(&format!("SpeedoOverlay{}", GetCurrentProcessId()));
        let mut wc = std::mem::zeroed::<WNDCLASSW>();
        wc.lpfnWndProc = Some(DefWindowProcW);
        wc.hInstance = hinst;
        wc.lpszClassName = cname.as_ptr();
        if RegisterClassW(&wc) == 0 {
            ready.store(true, Relaxed);
            return;
        }
        let title = wide("Speedometer overlay");
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            cname.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            8,
            8,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if hwnd.is_null() {
            UnregisterClassW(cname.as_ptr(), hinst);
            ready.store(true, Relaxed);
            return;
        }
        ok.store(true, Relaxed);
        ready.store(true, Relaxed);

        let font = load_font();
        crate::FONT_OK.store(font.is_some(), Relaxed);
        let mut gfx = Gfx::new(font);
        // u32::MAX = nothing loaded yet, NO_SKIN = skin images released (not needed by the current style)
        const NO_SKIN: u32 = u32::MAX - 1;
        let mut skin_loaded: u32 = u32::MAX;
        let mut dib: Option<Dib> = None;
        let mut game: HWND = null_mut();
        let mut visible = false;
        let mut last_top = Instant::now();
        let mut last_key: Option<[i64; 24]> = None;
        let mut hidden_since: Option<Instant> = None;
        let mut trimmed = false;
        let frame_dt = Duration::from_micros(1_000_000 / OVERLAY_HZ);
        let hidden_dt = Duration::from_micros(1_000_000 / HIDDEN_HZ);
        let mut next_frame = Instant::now();
        let mut shown_last = true;

        while !stop.load(Relaxed) {
            let mut msg = std::mem::zeroed::<MSG>();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            // fixed-rate pacing: wait out the rest of the frame, never try to catch up after a stall
            let now = Instant::now();
            if now < next_frame {
                std::thread::sleep(next_frame - now);
            }
            next_frame = (next_frame + if shown_last { frame_dt } else { hidden_dt }).max(Instant::now());
            shown_last = false;

            let mut snap = crate::SNAP.lock().ok().and_then(|g| *g);
            // if the game stops ticking plugins (e.g. paused) the snapshot goes stale -> hide
            if crate::HIDE_UI.load(Relaxed) && snap.is_some_and(|s| s.t.elapsed() > Duration::from_millis(400)) {
                snap = None;
            }
            let want = crate::SHOW.load(Relaxed) && crate::USE_WIN.load(Relaxed) && snap.is_some();
            // hidden for a while: give the buffers and caches back (they're rebuilt when the HUD returns)
            let mut hide = |visible: &mut bool, last_key: &mut Option<[i64; 24]>| {
                if *visible {
                    ShowWindow(hwnd, SW_HIDE);
                    *visible = false;
                }
                *last_key = None;
                let since = *hidden_since.get_or_insert_with(Instant::now);
                if !trimmed && since.elapsed() >= TRIM_AFTER {
                    trimmed = true;
                    if let Some(mut d) = dib.take() {
                        d.free();
                    }
                    gfx.trim();
                    gfx.set_skin(None, None);
                    skin_loaded = u32::MAX;
                }
            };
            if !want {
                hide(&mut visible, &mut last_key);
                continue;
            }
            let snap = snap.unwrap();

            if game.is_null() || IsWindow(game) == 0 {
                let mut f = Find { pid: GetCurrentProcessId(), skip: hwnd, best: null_mut(), area: 0 };
                EnumWindows(Some(enum_cb), &mut f as *mut Find as LPARAM);
                game = f.best;
            }
            if game.is_null() {
                hide(&mut visible, &mut last_key);
                continue;
            }
            // only draw while the game is the active window
            let fg = GetForegroundWindow();
            if fg != game && fg != hwnd {
                hide(&mut visible, &mut last_key);
                continue;
            }
            hidden_since = None;
            trimmed = false;
            shown_last = true;
            // the PNG skin is only decoded (and kept) while the dial style uses it
            let want_skin = if skin_needed(snap.kind) { crate::SKIN_ID.load(Relaxed) } else { NO_SKIN };
            if want_skin != skin_loaded {
                skin_loaded = want_skin;
                let (f, n) = if want_skin == NO_SKIN { (None, None) } else { load_skin(want_skin) };
                gfx.set_skin(f, n);
                last_key = None;
            }
            let mut rc = std::mem::zeroed::<RECT>();
            GetClientRect(game, &mut rc);
            let (cw, ch) = ((rc.right - rc.left).max(1), (rc.bottom - rc.top).max(1));
            crate::GAME_WH.store(((cw as u32) << 16) | (ch as u32 & 0xFFFF), Relaxed);
            let mut origin = POINT { x: 0, y: 0 };
            ClientToScreen(game, &mut origin);

            let k = ch as f32 / 1080.0; // logical->pixels
            let size = crate::SIZE.load(Relaxed) as f32 / 100.0;
            let s = k * size;
            let (w, h) = Gfx::canvas_size(s);
            let (w, h) = (w as i32, h as i32);
            let logical_w = cw as f32 / k;
            let hud_w = crate::gfx::BASE_W * size;
            let hud_h = crate::gfx::BASE_H * size;
            let ax = match crate::POS.load(Relaxed) {
                0 => logical_w - hud_w - 40.0,
                1 => (logical_w - hud_w) * 0.5,
                _ => 40.0,
            } + crate::OFF_X.load(Relaxed) as f32;
            let ay = 1080.0 - hud_h - 40.0 + crate::OFF_Y.load(Relaxed) as f32;
            let wx = origin.x + (ax * k - crate::gfx::PAD * s).round() as i32;
            let wy = origin.y + (ay * k - crate::gfx::PAD * s).round() as i32;

            if dib.as_ref().is_none_or(|d| d.w != w || d.h != h) {
                if let Some(mut d) = dib.take() {
                    d.free();
                }
                dib = Dib::new(w, h);
                last_key = None;
            }
            let Some(d) = dib.as_ref() else { continue };

            let params = Params {
                style: crate::STYLE.load(Relaxed),
                speed: snap.speed,
                gmax: snap.gmax,
                rev: snap.rev,
                gear: if crate::SHOW_GEAR.load(Relaxed) { snap.gear } else { i32::MIN },
                unit: if crate::SHOW_UNIT.load(Relaxed) { snap.unit } else { "" },
                accent: crate::acc(),
                bg: crate::BG.load(Relaxed) as f32 / 100.0,
                skin: crate::USE_SKIN.load(Relaxed),
                kind: snap.kind,
                alt: snap.alt,
                alt_unit: snap.alt_unit,
                vs: snap.vs,
                vs_full: snap.vs_full,
                vs_unit: snap.vs_unit,
                heading: snap.heading,
                pitch: snap.pitch,
                roll: snap.roll,
                att: snap.att,
                variant: snap.variant,
            };
            let key = frame_key(&params, s, w, h, wx, wy, skin_loaded);
            if visible && last_key == Some(key) {
                // same picture as last frame: nothing to draw or present (only keep it on top)
                if last_top.elapsed() > Duration::from_secs(1) {
                    SetWindowPos(hwnd, HWND_TOPMOST, wx, wy, w, h, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE);
                    last_top = Instant::now();
                }
                continue;
            }
            last_key = Some(key);
            // draw straight into the window bitmap (RGBA premultiplied), then swap to the BGRA order GDI wants
            let bytes = std::slice::from_raw_parts_mut(d.bits, (w * h * 4) as usize);
            let Some(mut pmv) = tiny_skia::PixmapMut::from_bytes(bytes, w as u32, h as u32) else { continue };
            gfx.render(&mut pmv, &params, s);
            let px = std::slice::from_raw_parts_mut(d.bits as *mut u32, (w * h) as usize);
            for v in px.iter_mut() {
                let x = *v; // bytes R,G,B,A -> B,G,R,A (little endian: swap the low and third byte)
                *v = (x & 0xFF00_FF00) | ((x >> 16) & 0xFF) | ((x & 0xFF) << 16);
            }

            if !visible || last_top.elapsed() > Duration::from_secs(1) {
                SetWindowPos(hwnd, HWND_TOPMOST, wx, wy, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                visible = true;
                last_top = Instant::now();
            }
            let pt_dst = POINT { x: wx, y: wy };
            let sz = SIZE { cx: w, cy: h };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(hwnd, null_mut(), &pt_dst, &sz, d.dc, &pt_src, 0, &blend, ULW_ALPHA);
        }
        if let Some(mut d) = dib.take() {
            d.free();
        }
        DestroyWindow(hwnd);
        UnregisterClassW(cname.as_ptr(), hinst);
    }
}
