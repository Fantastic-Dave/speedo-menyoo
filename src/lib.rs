//! Speedometer plugin for Menyoo DX12 (menyoo-plugin-sdk v6).
//!
//! Four styles: Most Wanted dial, Horizon digital, Minimal bar, Sport arc.
//! The overlay API only has filled rectangles + 16px text and a 256 command/frame cap, so
//! everything (digits, dial ticks, needle, arcs) is built from small rectangles.

pub mod gfx;
#[cfg(windows)]
mod win;
mod radio;
mod update;

use std::f32::consts::PI;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

use menyoo_plugin_sdk::PluginContext;

const MAX_CMDS: u32 = 252;
const STYLE_NAMES: [&str; 12] = ["Most Wanted dial", "Horizon digital", "Minimal bar", "Sport arc", "Ribbon", "Half arc", "Seven-segment", "Hyper LED", "PRND minimal", "Rev ring", "Dot matrix", "Dual pane"];
const SKIN_NAMES: [&str; 59] = ["Default (white/red)", "Cyan-Magenta", "Orange-Red", "Green-Yellow", "Blue-Cyan", "Purple-Pink", "Red", "White", "Custom files", "Classic Cluster", "Retro Muscle", "Carbon GT", "Neon Grid", "Track Day", "Rally", "Amber Dash", "Ice Blue", "Brushed Steel", "Sunset Drive", "Alpine Night", "Italian Red", "Chrono White", "Gold Luxury", "Champagne", "Hex Carbon", "Chequered", "Racing Stripes", "Perforated", "Lime Hyper", "Cyan Hyper", "Magenta Pulse", "Emerald Lux", "Crimson Sport", "Stealth", "Cobalt GT", "Orange Crush", "Mint Retro", "Desert Sand", "Military Olive", "Blueprint", "Terminal Green", "Infra Red", "Ice Chrome", "Copper", "Pearl", "Midnight Purple", "Sakura Drift", "Toxic", "Livery Blue", "British Green", "Night Race", "Drift King", "Drag Strip", "Gunmetal", "Titanium", "Solar Flare", "Aurora", "Arcade", "Studio White"];
const POS_NAMES: [&str; 3] = ["Bottom right", "Bottom centre", "Bottom left"];

pub(crate) static SHOW: AtomicBool = AtomicBool::new(true);
pub(crate) static STYLE: AtomicU32 = AtomicU32::new(0);
pub(crate) static MPH: AtomicBool = AtomicBool::new(false);
pub(crate) static SIZE: AtomicU32 = AtomicU32::new(100);
pub(crate) static POS: AtomicU32 = AtomicU32::new(0);
static GAUGE_MAX: AtomicU32 = AtomicU32::new(0); // 0 = auto
static REAL: AtomicBool = AtomicBool::new(true);
static ONLY_VEH: AtomicBool = AtomicBool::new(true);
pub(crate) static OFF_X: AtomicI32 = AtomicI32::new(0);
pub(crate) static OFF_Y: AtomicI32 = AtomicI32::new(0);
static ACCENT: AtomicU32 = AtomicU32::new(6);
pub(crate) static BG: AtomicU32 = AtomicU32::new(60);
pub(crate) static SHOW_GEAR: AtomicBool = AtomicBool::new(true);
pub(crate) static SHOW_UNIT: AtomicBool = AtomicBool::new(true);
pub(crate) static GAME_WH: AtomicU32 = AtomicU32::new(0); // (w << 16) | h of the game window, set by the overlay thread
pub(crate) static FONT_OK: AtomicBool = AtomicBool::new(false);
pub(crate) static PLANE_VAR: AtomicU32 = AtomicU32::new(0);
pub(crate) static HELI_VAR: AtomicU32 = AtomicU32::new(0);
pub(crate) static BOAT_VAR: AtomicU32 = AtomicU32::new(0);
pub(crate) static AIR_UNIT: AtomicU32 = AtomicU32::new(0); // 0 knots, 1 km/h, 2 mph (aircraft + boats)
pub(crate) static AIRSEA_UI: AtomicBool = AtomicBool::new(true);
pub(crate) static SKIN_ID: AtomicU32 = AtomicU32::new(0);
pub(crate) static USE_SKIN: AtomicBool = AtomicBool::new(true);
pub(crate) static HIDE_UI: AtomicBool = AtomicBool::new(true);
static HIDE_ENGINE_OFF: AtomicBool = AtomicBool::new(true);
/// Last engine read, for diagnostics: 0 unknown, 1 on, 2 off (hidden), 3 flag off but never seen on, 4 flag off but moving / RPM.
static ENGINE_STATE: AtomicU32 = AtomicU32::new(0);
static UI_BLOCKED: AtomicBool = AtomicBool::new(false);
static USE_WIN: AtomicBool = AtomicBool::new(true);
static WIN_OK: AtomicBool = AtomicBool::new(false);
#[derive(Clone, Copy)]
pub(crate) struct Snap {
    pub t: Instant,
    pub speed: f32,
    pub gmax: f32,
    pub rev: f32,
    pub gear: i32,
    pub kind: u8,
    pub unit: &'static str,
    pub alt: f32,
    pub alt_unit: &'static str,
    pub vs: f32,
    pub vs_full: f32,
    pub vs_unit: &'static str,
    pub heading: f32,
    pub pitch: f32,
    pub roll: f32,
    pub att: bool,
    pub variant: u8,
}
pub(crate) static SNAP: Mutex<Option<Snap>> = Mutex::new(None);
#[cfg(windows)]
static WIN: Mutex<Option<win::Handle>> = Mutex::new(None);
static CACHE_BAD: AtomicBool = AtomicBool::new(false);

struct State {
    last_pos: Option<[f32; 3]>,
    last_t: Option<Instant>,
    speed: f32, // m/s, smoothed
    rev: f32,
    gear: i32, // -1 = reverse, 0 = neutral, 1.. forward
    veh: u64,
    active: bool,
    top_seen: f32,
    kind: u8,
    vs: f32,
    heading: f32,
    alt: f32,
    pitch: f32,
    roll: f32,
    att: bool,
    type_byte: i32,
}
static ST: Mutex<State> = Mutex::new(State {
    last_pos: None,
    last_t: None,
    speed: 0.0,
    rev: 0.0,
    gear: 0,
    veh: 0,
    active: false,
    top_seen: 0.0,
    kind: 0,
    vs: 0.0,
    heading: 0.0,
    alt: 0.0,
    pitch: 0.0,
    roll: 0.0,
    att: false,
    type_byte: -1,
});

// ---------- settings persistence (best effort) ----------
const INI_PATHS: [&str; 2] = ["menyooStuff/plugins/speedo.ini", "speedo.ini"];

fn save_ini() {
    let s = format!(
        "hide_engine_off={}\nauto_update={}\nhide_radio={}\nradio_key={}\nplane_var={}\nheli_var={}\nboat_var={}\nair_unit={}\nairsea_ui={}\nskin_id={}\nhide_ui={}\nskin={}\nwin={}\nshow={}\nstyle={}\nmph={}\nsize={}\npos={}\nmax={}\nreal={}\nonly_veh={}\noff_x={}\noff_y={}\naccent={}\nbg={}\ngear={}\nunit={}\n",
        HIDE_ENGINE_OFF.load(Relaxed) as u8,
        update::MODE.load(std::sync::atomic::Ordering::SeqCst),
        radio::HIDE_RADIO.load(Relaxed) as u8,
        radio::RADIO_KEY.load(Relaxed),
        PLANE_VAR.load(Relaxed),
        HELI_VAR.load(Relaxed),
        BOAT_VAR.load(Relaxed),
        AIR_UNIT.load(Relaxed),
        AIRSEA_UI.load(Relaxed) as u8,
        SKIN_ID.load(Relaxed),
        HIDE_UI.load(Relaxed) as u8,
        USE_SKIN.load(Relaxed) as u8,
        USE_WIN.load(Relaxed) as u8,
        SHOW.load(Relaxed) as u8,
        STYLE.load(Relaxed),
        MPH.load(Relaxed) as u8,
        SIZE.load(Relaxed),
        POS.load(Relaxed),
        GAUGE_MAX.load(Relaxed),
        REAL.load(Relaxed) as u8,
        ONLY_VEH.load(Relaxed) as u8,
        OFF_X.load(Relaxed),
        OFF_Y.load(Relaxed),
        ACCENT.load(Relaxed),
        BG.load(Relaxed),
        SHOW_GEAR.load(Relaxed) as u8,
        SHOW_UNIT.load(Relaxed) as u8
    );
    for p in INI_PATHS {
        if std::fs::write(p, &s).is_ok() {
            return;
        }
    }
}

fn load_ini() {
    for p in INI_PATHS {
        let Ok(txt) = std::fs::read_to_string(p) else { continue };
        for line in txt.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let Ok(i) = v.trim().parse::<i32>() else { continue };
            let n = i.max(0) as u32;
            match k.trim() {
                "hide_engine_off" => HIDE_ENGINE_OFF.store(n != 0, Relaxed),
                "auto_update" => update::MODE.store(n.min(2), std::sync::atomic::Ordering::SeqCst),
                "hide_radio" => radio::HIDE_RADIO.store(n != 0, Relaxed),
                "radio_key" => radio::RADIO_KEY.store(n.min(radio::KEYS.len() as u32 - 1), Relaxed),
                "plane_var" => PLANE_VAR.store(n.min(2), Relaxed),
                "heli_var" => HELI_VAR.store(n.min(2), Relaxed),
                "boat_var" => BOAT_VAR.store(n.min(2), Relaxed),
                "air_unit" => AIR_UNIT.store(n.min(2), Relaxed),
                "airsea_ui" => AIRSEA_UI.store(n != 0, Relaxed),
                "skin_id" => SKIN_ID.store(n.min(58), Relaxed),
                "hide_ui" => HIDE_UI.store(n != 0, Relaxed),
                "skin" => USE_SKIN.store(n != 0, Relaxed),
                "win" => USE_WIN.store(n != 0, Relaxed),
                "show" => SHOW.store(n != 0, Relaxed),
                "style" => STYLE.store(n.min(11), Relaxed),
                "mph" => MPH.store(n != 0, Relaxed),
                "size" => SIZE.store(n.clamp(50, 160), Relaxed),
                "pos" => POS.store(n.min(2), Relaxed),
                "max" => GAUGE_MAX.store(if n == 0 { 0 } else { n.clamp(160, 400) }, Relaxed),
                "real" => REAL.store(n != 0, Relaxed),
                "only_veh" => ONLY_VEH.store(n != 0, Relaxed),
                "off_x" => OFF_X.store(i.clamp(-900, 900), Relaxed),
                "off_y" => OFF_Y.store(i.clamp(-900, 900), Relaxed),
                "accent" => ACCENT.store(n.min(ACCENTS.len() as u32 - 1), Relaxed),
                "bg" => BG.store(n.min(100), Relaxed),
                "gear" => SHOW_GEAR.store(n != 0, Relaxed),
                "unit" => SHOW_UNIT.store(n != 0, Relaxed),
                _ => {}
            }
        }
        return;
    }
}

// ---------- drawing helpers ----------
enum Out<'a> {
    Ctx(&'a PluginContext),
    Rec(Vec<String>),
}
struct Pen<'a> {
    out: Out<'a>,
    n: u32,
}
impl Pen<'_> {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        if self.n >= MAX_CMDS || (c & 0xFF) == 0 {
            return;
        }
        self.n += 1;
        let (x, y, w, h) = (x.round() as i32, y.round() as i32, (w.round() as i32).max(1), (h.round() as i32).max(1));
        match &mut self.out {
            Out::Ctx(ctx) => ctx.draw_overlay_rect(x, y, w, h, c),
            Out::Rec(v) => v.push(format!("R {x} {y} {w} {h} {c:08x}")),
        }
    }
    fn dot(&mut self, cx: f32, cy: f32, s: f32, c: u32) {
        self.rect(cx - s * 0.5, cy - s * 0.5, s, s, c);
    }
    fn text(&mut self, x: f32, y: f32, t: &str, c: u32) {
        if self.n >= MAX_CMDS || t.is_empty() {
            return;
        }
        self.n += 1;
        let (x, y) = (x.round() as i32, y.round() as i32);
        match &mut self.out {
            Out::Ctx(ctx) => ctx.draw_overlay_text(x, y, t, c),
            Out::Rec(v) => v.push(format!("T {x} {y} {c:08x} {t}")),
        }
    }
    /// Filled disc from horizontal bands.
    fn disc(&mut self, cx: f32, cy: f32, r: f32, bands: u32, c: u32) {
        let bh = 2.0 * r / bands as f32;
        for i in 0..bands {
            let t = (i as f32 + 0.5) / bands as f32 * 2.0 - 1.0;
            let hw = (1.0 - t * t).sqrt() * r;
            let y0 = (cy - r + i as f32 * bh).round();
            let y1 = (cy - r + (i + 1) as f32 * bh).round();
            self.rect((cx - hw).round(), y0, (hw * 2.0).round(), y1 - y0, c);
        }
    }
    /// Panel with notched (pseudo-rounded) corners.
    fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, k: f32, c: u32) {
        self.rect(x + k, y, w - 2.0 * k, h, c);
        self.rect(x, y + k, k, h - 2.0 * k, c);
        self.rect(x + w - k, y + k, k, h - 2.0 * k, c);
    }
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | a as u32
}
fn lerp_col(a: (u8, u8, u8), b: (u8, u8, u8), t: f32, alpha: u8) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    rgba(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2), alpha)
}
fn with_a(c: u32, a: u8) -> u32 {
    (c & 0xFFFF_FF00) | a as u32
}

// segments: bit0 a(top) 1 b(top-right) 2 c(bot-right) 3 d(bottom) 4 e(bot-left) 5 f(top-left) 6 g(mid)
const SEG: [u8; 10] = [0x3F, 0x06, 0x5B, 0x4F, 0x66, 0x6D, 0x7D, 0x07, 0x7F, 0x6F];
const SEG_R: u8 = 0x50; // r
const SEG_N: u8 = 0x54; // n
const SLANT: f32 = 0.12;

fn seg_digit(p: &mut Pen, x: f32, y: f32, w: f32, h: f32, mask: u8, c: u32, shadow: bool) {
    let t = (w * 0.2).max(2.0);
    let hh = (h - 3.0 * t) * 0.5;
    let put = |p: &mut Pen, sx: f32, sy: f32, sw: f32, sh: f32| {
        let cy = sy + sh * 0.5;
        let ox = (y + h * 0.5 - cy) * SLANT; // italic: top leans right
        let _ = shadow;
        p.rect(sx + ox, sy, sw, sh, c);
    };
    let on = |b: u8| mask & (1 << b) != 0;
    if on(0) { put(p, x, y, w, t); }
    if on(6) { put(p, x, y + t + hh, w, t); }
    if on(3) { put(p, x, y + h - t, w, t); }
    if on(5) { put(p, x, y + t * 0.5, t, hh + t); }
    if on(1) { put(p, x + w - t, y + t * 0.5, t, hh + t); }
    if on(4) { put(p, x, y + t + hh + t * 0.5, t, hh + t); }
    if on(2) { put(p, x + w - t, y + t + hh + t * 0.5, t, hh + t); }
}

/// Draws an integer right-aligned ending at `x_right`. Unused leading digits show a dim ghost "8"
/// when `ghost` is set. Returns the left edge.
fn seg_number(p: &mut Pen, x_right: f32, y: f32, dw: f32, dh: f32, v: u32, min_digits: usize, c: u32, dim: u32, ghost: bool) -> f32 {
    let s = v.min(999).to_string();
    let n = s.len().max(min_digits);
    let gap = dw * 0.30;
    let total = n as f32 * dw + (n as f32 - 1.0) * gap;
    let x0 = x_right - total;
    let pad = n - s.len();
    for i in 0..n {
        let x = x0 + i as f32 * (dw + gap);
        if i < pad {
            seg_digit(p, x, y, dw, dh, if ghost { 0x7F } else { 0x40 }, dim, false);
        } else {
            let d = (s.as_bytes()[i - pad] - b'0') as usize;
            seg_digit(p, x, y, dw, dh, SEG[d], c, true);
        }
    }
    x0
}

fn gear_mask(g: i32) -> u8 {
    match g {
        -1 => SEG_R,
        0 => SEG_N,
        1..=9 => SEG[g as usize],
        _ => 0x40,
    }
}

// ---------- pause menu / phone detection ----------
// Uses the host's own verified engine probes: `g_is_game_paused` and the UI-app "is running" function
// with the pause-menu / map / progress and phone / camera app hashes. Anything that can't be resolved
// is skipped, so on failure the HUD simply stays visible.
/// Offsets / functions from Menyoo's table, looked up once (each host lookup takes a lock and hashes the name, and
/// these were asked for several times every game tick). A name the host doesn't know is asked again every few
/// seconds, in case Menyoo loads its table after the plugin.
fn rva(ctx: &PluginContext, key: &'static str) -> Option<u64> {
    static CACHE: Mutex<Vec<(&'static str, Option<u64>, Instant)>> = Mutex::new(Vec::new());
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(e) = c.iter_mut().find(|e| e.0 == key) {
        if e.1.is_some() || e.2.elapsed() < Duration::from_secs(5) {
            return e.1;
        }
        e.1 = ctx.lookup_rva(key);
        e.2 = Instant::now();
        return e.1;
    }
    let v = ctx.lookup_rva(key);
    c.push((key, v, Instant::now()));
    v
}

/// Above this speed (m/s, about 7 km/h) the HUD never hides for engine off: a rolling vehicle is worth a speedometer.
const ENGINE_OFF_MAX_SPEED: f32 = 2.0;
/// Vehicle, and whether its engine flag has read "on" since the player got in.
static ENGINE_SEEN_ON: Mutex<(u64, bool)> = Mutex::new((0, false));

/// Below this gearbox RPM (0-1 scale) a car whose engine flag reads off is taken as really off.
const ENGINE_OFF_RPM: f32 = 0.05;

/// The last engine-state read, re-read at most this often (it changes when the player turns the key).
const ENGINE_EVERY: Duration = Duration::from_millis(250);
static ENGINE_READ: Mutex<Option<(u64, Instant, Option<bool>)>> = Mutex::new(None);
fn engine_running_cached(ctx: &PluginContext, veh: u64) -> Option<bool> {
    let mut g = ENGINE_READ.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((v, t, r)) = *g {
        if v == veh && t.elapsed() < ENGINE_EVERY {
            return r;
        }
    }
    let r = engine_running(ctx, veh);
    *g = Some((veh, Instant::now(), r));
    r
}

struct UiProbe {
    base: u64,
    running_fn: u64,
    paused_flag: u64,
    pause_hashes: Vec<u32>,
}
static PROBE: Mutex<Option<Option<UiProbe>>> = Mutex::new(None);
const PHONE_HASHES: [u32; 3] = [0xc44a_10d7, 0x2558_4db6, 0x515f_8e76]; // cellphone, camera, phone
const PAUSE_HASHES: [u32; 3] = [0x8646_b488, 0x7b28_cd27, 0xd18a_333e]; // pause map + pause sub-menus

fn ui_blocked(ctx: &PluginContext) -> bool {
    let mut g = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        let base = ctx.game_base();
        let running_fn = ctx.lookup_rva("is_uiapp_running_by_hash").unwrap_or(0);
        let paused_flag = ctx.lookup_rva("g_is_game_paused").unwrap_or(0);
        let mut ph: Vec<u32> = PAUSE_HASHES.to_vec();
        for k in ["ui_event_channel_pause", "uiapp_hash_progress"] {
            if let Some(v) = ctx.lookup_rva(k) {
                if v != 0 && v <= u32::MAX as u64 {
                    ph.push(v as u32);
                }
            }
        }
        ctx.log_info(&format!(
            "speedo: pause/phone detection: running_fn={} paused_flag={}",
            running_fn != 0,
            paused_flag != 0
        ));
        *g = Some(if base > 0x10000 && (running_fn != 0 || paused_flag != 0) {
            Some(UiProbe { base, running_fn, paused_flag, pause_hashes: ph })
        } else {
            None
        });
    }
    let Some(Some(p)) = g.as_ref() else { return false };
    if p.paused_flag != 0 && ctx.safe_read::<u8>(p.base + p.paused_flag).is_some_and(|v| v != 0) {
        return true;
    }
    if p.running_fn != 0 {
        let f: extern "system" fn(u32) -> u8 = unsafe { std::mem::transmute((p.base + p.running_fn) as usize) };
        if p.pause_hashes.iter().chain(PHONE_HASHES.iter()).any(|&h| f(h) != 0) {
            return true;
        }
    }
    false
}

fn uiapp_running_fn() -> Option<extern "system" fn(u32) -> u8> {
    let g = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    match g.as_ref() {
        Some(Some(p)) if p.running_fn != 0 => Some(unsafe { std::mem::transmute::<usize, extern "system" fn(u32) -> u8>((p.base + p.running_fn) as usize) }),
        _ => None,
    }
}

/// Whether the vehicle's engine is running: bit 29 of `[lights/engine component + 0x220]`, the same flag Menyoo's
/// engine toggle and co-op engine sync use. None = can't be read on this game build (treated as running).
fn engine_running(ctx: &PluginContext, veh: u64) -> Option<bool> {
    let base = ctx.game_base();
    if base == 0 || veh < 0x10000 {
        return None;
    }
    let eid_off = rva(ctx, "ped_entity_id").unwrap_or(0x9c);
    let ent_id = ctx.safe_read::<u32>(veh + eid_off)?;
    if ent_id == 0 {
        return None;
    }
    // the engine component first: that is where Menyoo's own engine toggle reads and sets this flag
    for key in ["get_veh_engine_comp", "fn_get_veh_engine_comp", "get_veh_lights_comp", "fn_get_veh_lights_comp"] {
        let Some(rva) = rva(ctx, key).filter(|&r| r != 0) else { continue };
        let f: extern "system" fn(u32) -> u64 = unsafe { std::mem::transmute((base + rva) as usize) };
        let comp = f(ent_id);
        if comp <= 0x10000 {
            continue;
        }
        if let Some(w) = ctx.safe_read::<u32>(comp + 0x220) {
            return Some(w & (1 << 29) != 0);
        }
    }
    None
}

// ---------- vehicle data ----------
fn read_real_gear(ctx: &PluginContext, veh: u64) -> Option<(f32, i32)> {
    let base = ctx.game_base();
    let fn_rva = rva(ctx, "get_veh_transmission_comp").or_else(|| rva(ctx, "fn_get_veh_transmission_comp"))?;
    let eid_off = rva(ctx, "ped_entity_id").unwrap_or(0x9c);
    if base == 0 {
        return None;
    }
    let ent_id = ctx.safe_read::<u32>(veh + eid_off)?;
    if ent_id == 0 {
        return None;
    }
    let f: extern "system" fn(u32) -> u64 = unsafe { std::mem::transmute((base + fn_rva) as usize) };
    let comp = f(ent_id);
    if comp < 0x10000 {
        return None;
    }
    let rev = ctx.safe_read::<f32>(comp + 0x94)?;
    let gear = ctx.safe_read::<i32>(comp + 0xd4)?;
    let num = ctx.safe_read::<i32>(comp + 0xe4)?;
    let ffg = ctx.safe_read::<i32>(comp + 0xf8)?;
    if !rev.is_finite() || !(-0.01..=1.5).contains(&rev) || !(1..=12).contains(&num) || !(0..=1).contains(&ffg) {
        return None;
    }
    let g = if gear < ffg { -1 } else { gear - ffg + 1 };
    Some((rev.clamp(0.0, 1.0), g))
}

const THRESH: [f32; 6] = [0.12, 0.26, 0.43, 0.61, 0.80, 1.01];
fn simulate(frac: f32) -> (f32, i32) {
    let mut lo = 0.0;
    for (i, &hi) in THRESH.iter().enumerate() {
        if frac < hi {
            let r = ((frac - lo) / (hi - lo)).clamp(0.0, 1.0);
            return (0.25 + 0.72 * r, i as i32 + 1);
        }
        lo = hi;
    }
    (0.97, 6)
}

/// 0 = ground vehicle, 1 = plane, 2 = helicopter / blimp, 3 = boat / submarine.
/// Reads `CVehicleModelInfo` vehicle type (0 car, 1 plane, 2 quad, 5 heli, 6 blimp, 7 bike, 8 bicycle,
/// 9 boat, 10 canoe, 11 rowing boat, 15 submarine) the same way Menyoo does.
fn vehicle_kind(ctx: &PluginContext, veh: u64) -> (u8, i32) {
    let off = rva(ctx, "model_info_veh_type").filter(|&o| o < 0x1000).unwrap_or(0x1dc);
    let Some(mi) = ctx.safe_read::<u64>(veh + 0x20) else { return (0, -1) };
    if mi < 0x10000 {
        return (0, -1);
    }
    let t = ctx.safe_read::<u8>(mi + off);
    let k = match t {
        Some(1) => 1,
        Some(5) | Some(6) => 2,
        Some(9) | Some(10) | Some(11) | Some(15) => 3,
        _ => 0,
    };
    (k, t.map_or(-1, |v| v as i32))
}

/// (heading, pitch, roll) in degrees from the vehicle's world matrix (right/forward/up vectors,
/// same offsets Menyoo uses). Returns None if the matrix looks invalid.
fn read_attitude(ctx: &PluginContext, veh: u64) -> Option<(f32, f32, f32)> {
    let ro = rva(ctx, "ped_right_vec").filter(|&o| o < 0x400).unwrap_or(0x40);
    let fo = rva(ctx, "ped_forward_vec").filter(|&o| o < 0x400).unwrap_or(0x50);
    let uo = rva(ctx, "ped_up_vec").filter(|&o| o < 0x400).unwrap_or(0x60);
    let r = ctx.safe_read::<[f32; 3]>(veh + ro)?;
    let f = ctx.safe_read::<[f32; 3]>(veh + fo)?;
    let u = ctx.safe_read::<[f32; 3]>(veh + uo)?;
    let len = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let ok = |v: [f32; 3]| v.iter().all(|c| c.is_finite()) && (0.9..1.1).contains(&len(v));
    if !ok(r) || !ok(f) || !ok(u) {
        return None;
    }
    if (r[0] * f[0] + r[1] * f[1] + r[2] * f[2]).abs() > 0.1 {
        return None;
    }
    let heading = f[0].atan2(f[1]).to_degrees().rem_euclid(360.0);
    let pitch = f[2].clamp(-1.0, 1.0).asin().to_degrees();
    let roll = (-r[2]).atan2(u[2]).to_degrees();
    Some((heading, pitch, roll))
}

fn eff_kind(st_kind: u8) -> u8 {
    if AIRSEA_UI.load(Relaxed) { st_kind } else { 0 }
}

/// (speed in display unit, unit label) for a speed in m/s.
fn disp_speed(ms: f32, kind: u8) -> (f32, &'static str) {
    if kind == 0 {
        return if MPH.load(Relaxed) { (ms * 2.236_94, "MPH") } else { (ms * 3.6, "KM/H") };
    }
    match AIR_UNIT.load(Relaxed) {
        1 => (ms * 3.6, "KM/H"),
        2 => (ms * 2.236_94, "MPH"),
        _ => (ms * 1.943_84, "KT"),
    }
}

fn air_max(kind: u8, top: f32) -> f32 {
    let unit = AIR_UNIT.load(Relaxed);
    let steps: &[f32] = match (kind, unit) {
        (1, 0) => &[200.0, 300.0, 400.0, 500.0, 600.0],
        (1, 1) => &[400.0, 600.0, 800.0, 1000.0, 1200.0],
        (1, _) => &[250.0, 350.0, 450.0, 600.0, 700.0],
        (2, 0) => &[100.0, 150.0, 200.0],
        (2, 1) => &[200.0, 300.0, 400.0],
        (2, _) => &[120.0, 180.0, 250.0],
        (_, 0) => &[40.0, 60.0, 80.0, 120.0],
        (_, 1) => &[80.0, 120.0, 160.0, 240.0],
        (_, _) => &[50.0, 70.0, 100.0, 140.0],
    };
    for &s in steps {
        if top <= s * 0.95 {
            return s;
        }
    }
    *steps.last().unwrap()
}

fn update(ctx: PluginContext) {
    let in_veh = ctx.current_vehicle();
    if in_veh.is_none() && ONLY_VEH.load(Relaxed) {
        // on foot: nothing is shown, so none of the pause / phone / radio / engine checks are needed
        UI_BLOCKED.store(false, Relaxed);
        let mut st = ST.lock().unwrap_or_else(|e| e.into_inner());
        st.veh = 0;
        st.active = false;
        st.last_pos = None;
        st.last_t = None;
        st.speed = 0.0;
        return;
    }
    let mut blocked = HIDE_UI.load(Relaxed) && ui_blocked(&ctx);
    if !blocked && radio::HIDE_RADIO.load(Relaxed) {
        if !HIDE_UI.load(Relaxed) {
            ui_blocked(&ctx); // make sure the UI-app probe is resolved
        }
        let (radio, msg) = radio::radio_open(uiapp_running_fn(), in_veh.is_some());
        if let Some(m) = msg {
            ctx.log_info(&m);
        }
        blocked = radio;
    }
    if let Some(v) = in_veh {
        // The engine flag alone isn't trusted (on some game builds it isn't set while the engine runs, which hid the
        // HUD for good in 2.8.0-2.9.0): "off" only counts when the gearbox also reads the engine as stopped. If the
        // RPM can't be read (aircraft, boats, unknown builds) the HUD stays visible.
        // It only counts as off once the flag has been seen "on" in this vehicle (so the flag is known to work
        // for it), and while the vehicle is standing still: a flag that never reads on keeps the HUD visible.
        let eng = engine_running_cached(&ctx, v);
        let rpm = read_real_gear(&ctx, v).map(|(r, _)| r);
        let moving = ST.lock().map(|st| st.veh == v && st.speed > ENGINE_OFF_MAX_SPEED).unwrap_or(false);
        let seen_on = {
            let mut g = ENGINE_SEEN_ON.lock().unwrap_or_else(|e| e.into_inner());
            if g.0 != v {
                *g = (v, false);
            }
            if eng == Some(true) {
                g.1 = true;
            }
            g.1
        };
        let off = eng == Some(false) && seen_on && !moving && rpm.is_none_or(|r| r < ENGINE_OFF_RPM);
        ENGINE_STATE.store(
            match eng {
                None => 0,
                Some(true) => 1,
                Some(false) if off => 2,
                Some(false) if !seen_on => 3,
                Some(false) => 4,
            },
            Relaxed,
        );
        if !blocked && HIDE_ENGINE_OFF.load(Relaxed) && off {
            blocked = true;
        }
    }
    UI_BLOCKED.store(blocked, Relaxed);
    let mut st = ST.lock().unwrap_or_else(|e| e.into_inner());
    if in_veh.is_none() && ONLY_VEH.load(Relaxed) {
        st.veh = 0;
        st.active = false;
        st.last_pos = None;
        st.last_t = None;
        st.speed = 0.0;
        return;
    }
    st.active = true;
    let veh = in_veh.unwrap_or(1); // 1 = on foot marker
    let Some(pos) = ctx.player_pos() else { return };
    let now = Instant::now();
    if st.veh != veh {
        st.veh = veh;
        st.last_pos = None;
        st.speed = 0.0;
        st.top_seen = 0.0;
        st.vs = 0.0;
        let (k, tb) = if in_veh.is_some() { vehicle_kind(&ctx, veh) } else { (0, -1) };
        st.kind = k;
        st.type_byte = tb;
    }
    match (st.last_pos, st.last_t) {
        (Some(lp), Some(lt)) => {
            let dt = now.duration_since(lt).as_secs_f32();
            if dt >= 0.04 {
                let d = ((pos[0] - lp[0]).powi(2) + (pos[1] - lp[1]).powi(2) + (pos[2] - lp[2]).powi(2)).sqrt();
                let v = d / dt;
                if v < 400.0 {
                    let a = (dt * 8.0).min(1.0);
                    st.speed += (v - st.speed) * a;
                    let vz = (pos[2] - lp[2]) / dt;
                    st.vs += (vz - st.vs) * (dt * 5.0).min(1.0);
                    let (dx, dy) = (pos[0] - lp[0], pos[1] - lp[1]);
                    if !st.att && (dx * dx + dy * dy).sqrt() / dt > 1.5 {
                        let target = dx.atan2(dy).to_degrees().rem_euclid(360.0);
                        let diff = (target - st.heading + 540.0).rem_euclid(360.0) - 180.0;
                        st.heading = (st.heading + diff * (dt * 4.0).min(1.0)).rem_euclid(360.0);
                    }
                    if st.speed < 0.15 {
                        st.speed = 0.0;
                    }
                    if st.vs.abs() < 0.05 {
                        st.vs = 0.0;
                    }
                } // else: teleport / streaming spike, ignore sample
                st.last_pos = Some(pos);
                st.last_t = Some(now);
            }
        }
        _ => {
            st.last_pos = Some(pos);
            st.last_t = Some(now);
        }
    }
    st.alt = pos[2];
    st.att = false;
    if st.kind != 0
        && let Some(v) = in_veh
        && let Some((h, p, rl)) = read_attitude(&ctx, v)
    {
        st.att = true;
        st.pitch = p;
        st.roll = rl;
        let diff = (h - st.heading + 540.0).rem_euclid(360.0) - 180.0;
        st.heading = (st.heading + diff * 0.5).rem_euclid(360.0);
    }
    let (shown, _) = disp_speed(st.speed, eff_kind(st.kind));
    if shown > st.top_seen {
        st.top_seen = shown;
    }
    let gmax = gauge_max(&st);
    let frac = (shown / gmax).clamp(0.0, 1.0);
    let mut got = None;
    if in_veh.is_none() {
        got = Some((0.0, 0));
    } else if REAL.load(Relaxed) && !CACHE_BAD.load(Relaxed) {
        got = read_real_gear(&ctx, veh);
        if got.is_none() {
            CACHE_BAD.store(true, Relaxed);
            ctx.log_info("speedo: real gear/RPM unavailable on this build, using simulated values");
        }
    }
    let (rev, gear) = got.unwrap_or_else(|| simulate(frac));
    let r = st.rev;
    st.rev = r + (rev - r) * 0.35;
    st.gear = if in_veh.is_some() { gear } else { i32::MIN };
}

fn gauge_max(st: &State) -> f32 {
    let k = eff_kind(st.kind);
    if k != 0 {
        return air_max(k, st.top_seen);
    }
    let m = GAUGE_MAX.load(Relaxed);
    if m != 0 {
        return m as f32;
    }
    let steps = if MPH.load(Relaxed) { [100.0, 140.0, 180.0, 220.0, 260.0] } else { [160.0, 220.0, 280.0, 340.0, 400.0] };
    for s in steps {
        if st.top_seen <= s * 0.92 {
            return s;
        }
    }
    steps[4]
}

// ---------- styles ----------
const WHITE: u32 = 0xF4F6FAFF;
const DIMW: u32 = 0xFFFFFF1C;
const RED: u32 = 0xFF2A2AFF;
const ACCENT_NAMES: [&str; 7] = ["Cyan-Magenta", "Orange-Red", "Green-Yellow", "Blue-Cyan", "Purple-Pink", "Red", "White"];
const ACCENTS: [((u8, u8, u8), (u8, u8, u8)); 7] = [
    ((0, 220, 255), (255, 40, 200)),
    ((255, 138, 0), (255, 40, 20)),
    ((40, 230, 90), (255, 230, 40)),
    ((30, 90, 255), (0, 230, 255)),
    ((150, 60, 255), (255, 80, 200)),
    ((255, 60, 60), (255, 120, 90)),
    ((235, 235, 235), (255, 255, 255)),
];
pub(crate) fn acc() -> ((u8, u8, u8), (u8, u8, u8)) {
    ACCENTS[(ACCENT.load(Relaxed) as usize).min(ACCENTS.len() - 1)]
}
fn bg_col() -> u32 {
    (BG.load(Relaxed).min(100) * 255 / 100) & 0xFF
}
fn grad(t: f32) -> u32 {
    lerp_col(acc().0, acc().1, t, 255)
}

struct Lay {
    ax: f32,
    ay: f32,
    w: f32,
    h: f32,
    sc: f32,
    v: u32,
    frac: f32,
    rev: f32,
    gear: i32,
    unit: &'static str,
}

fn draw(ctx: PluginContext) {
    if !SHOW.load(Relaxed) || UI_BLOCKED.load(Relaxed) {
        if let Ok(mut g) = SNAP.lock() {
            *g = None;
        }
        return;
    }
    let (speed_ms, rev, gear, gmax, active, kind, vs_ms, heading, alt_m, pitch, roll, att) = {
        let st = ST.lock().unwrap_or_else(|e| e.into_inner());
        (st.speed, st.rev, st.gear, gauge_max(&st), st.active, eff_kind(st.kind), st.vs, st.heading, st.alt, st.pitch, st.roll, st.att)
    };
    let (shown, unit_s) = disp_speed(speed_ms, kind);
    let imperial = kind != 0 && AIR_UNIT.load(Relaxed) != 1;
    let (alt, alt_unit, vs, vs_unit, vs_full) = if imperial {
        (alt_m * 3.280_84, "FT", vs_ms * 196.85, "FT/MIN", if kind == 2 { 1500.0 } else { 3000.0 })
    } else {
        (alt_m, "M", vs_ms, "M/S", if kind == 2 { 8.0 } else { 15.0 })
    };
    if let Ok(mut g) = SNAP.lock() {
        *g = if active {
            Some(Snap { t: Instant::now(), speed: shown, gmax, rev, gear: if kind != 0 { i32::MIN } else { gear }, kind, unit: unit_s, alt, alt_unit, vs, vs_full, vs_unit, heading, pitch, roll, att, variant: match kind { 1 => PLANE_VAR.load(Relaxed) as u8, 2 => HELI_VAR.load(Relaxed) as u8, 3 => BOAT_VAR.load(Relaxed) as u8, _ => 0 } })
        } else {
            None
        };
    }
    if !active || (USE_WIN.load(Relaxed) && WIN_OK.load(Relaxed)) {
        return;
    }
    let unit = if SHOW_UNIT.load(Relaxed) { unit_s } else { "" };
    let gear = if SHOW_GEAR.load(Relaxed) && kind == 0 { gear } else { i32::MIN };
    let mut p = Pen { out: Out::Ctx(&ctx), n: 0 };
    compose(&mut p, STYLE.load(Relaxed), shown, gmax, rev, gear, unit, SIZE.load(Relaxed), POS.load(Relaxed), OFF_X.load(Relaxed), OFF_Y.load(Relaxed));
}

#[allow(clippy::too_many_arguments)]
fn compose(p: &mut Pen, style: u32, shown: f32, gmax: f32, rev: f32, gear: i32, unit: &'static str, size: u32, pos: u32, ox: i32, oy: i32) {
    let sc = size as f32 / 100.0;
    let (w, h) = (360.0 * sc, 300.0 * sc);
    let ax = match pos {
        0 => 1920.0 - w - 40.0,
        1 => (1920.0 - w) * 0.5,
        _ => 40.0,
    } + ox as f32;
    let ay = 1080.0 - h - 40.0 + oy as f32;
    let l = Lay { ax, ay, w, h, sc, v: shown.round().max(0.0) as u32, frac: (shown / gmax).clamp(0.0, 1.0), rev, gear, unit };
    match style.min(3) {
        0 => most_wanted(p, &l),
        1 => horizon(p, &l),
        2 => minimal(p, &l),
        _ => sport(p, &l),
    }
}

/// Offline preview helper (used by the test harness): returns the draw commands as text lines.
#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn preview_dump(style: u32, speed: f32, gmax: f32, rev: f32, gear: i32, accent: u32, bg: u32) -> Vec<String> {
    ACCENT.store(accent, Relaxed);
    BG.store(bg, Relaxed);
    let mut p = Pen { out: Out::Rec(Vec::new()), n: 0 };
    compose(&mut p, style, speed, gmax, rev, gear, "KM/H", 100, 0, 0, 0);
    let n = p.n;
    match p.out {
        Out::Rec(mut v) => {
            v.push(format!("N {n}"));
            v
        }
        _ => vec![],
    }
}

fn gear_box(p: &mut Pen, x: f32, y: f32, sc: f32, gear: i32, c: u32) {
    if gear == i32::MIN {
        return;
    }
    seg_digit(p, x, y, 22.0 * sc, 40.0 * sc, gear_mask(gear), c, true);
}

fn most_wanted(p: &mut Pen, l: &Lay) {
    let sc = l.sc;
    let r = l.w.min(l.h) * 0.47;
    let (cx, cy) = (l.ax + l.w * 0.5, l.ay + l.h * 0.5);
    // rim + face
    p.disc(cx, cy, r * 1.10, 26, with_a(grad(0.0), 0x70));
    p.disc(cx, cy, r * 1.05, 26, 0x0A0C10F0 & 0xFFFFFF00 | (bg_col().max(0x90)));
    let (a0, sweep) = (0.75 * PI, 1.5 * PI);
    // ticks (10 majors -> 0..9 x1000rpm, 4 minors between => too many; 1 minor between)
    let majors = 9;
    for i in 0..=majors * 2 {
        let t = i as f32 / (majors * 2) as f32;
        let a = a0 + sweep * t;
        let major = i % 2 == 0;
        let red = t > 0.78;
        let col = if red { RED } else if major { WHITE } else { 0xFFFFFFA0 };
        let n = if major { 3 } else { 2 };
        for k in 0..n {
            let rr = r * (0.97 - (if major { 0.15 } else { 0.08 }) * k as f32 / n as f32);
            p.dot(a.cos() * rr + cx, a.sin() * rr + cy, (if major { 5.0 } else { 3.0 }) * sc, col);
        }
        if major && sc >= 0.8 {
            let rr = r * 0.66;
            let lab = (i / 2).to_string();
            p.text(cx + a.cos() * rr - 4.0, cy + a.sin() * rr - 9.0, &lab, if red { 0xFF6060FF } else { 0xFFFFFFD0 });
        }
    }
    // needle: tapered, accent coloured, red in the redline
    let rv = l.rev.clamp(0.0, 1.0);
    let an = a0 + sweep * rv;
    let ncol = if rv > 0.78 { RED } else { grad(0.0) };
    for k in 0..16 {
        let f = k as f32 / 15.0;
        let rr = r * (-0.12 + 0.98 * f);
        p.dot(cx + an.cos() * rr, cy + an.sin() * rr, (8.0 - 5.0 * f) * sc, ncol);
    }
    p.dot(cx, cy, 14.0 * sc, 0x15171CFF);
    p.dot(cx, cy, 7.0 * sc, ncol);
    // gear (top), speed (bottom)
    gear_box(p, cx - 11.0 * sc, cy - r * 0.50, sc, l.gear, grad(0.0));
    let (dw, dh) = (24.0 * sc, 44.0 * sc);
    seg_number(p, cx + dw * 1.7, cy + r * 0.18, dw, dh, l.v, 3, WHITE, DIMW, true);
    p.text(cx - 14.0 * sc, cy + r * 0.18 + dh + 4.0 * sc, l.unit, 0xFFFFFFC0);
}

fn horizon(p: &mut Pen, l: &Lay) {
    let sc = l.sc;
    let (x, y, w) = (l.ax, l.ay + l.h * 0.2, l.w);
    let h = l.h * 0.72;
    p.panel(x, y, w, h, 6.0 * sc, bg_col());
    // accent top edge
    let n = 18;
    for i in 0..n {
        p.rect(x + 6.0 * sc + i as f32 * ((w - 12.0 * sc) / n as f32), y, (w - 12.0 * sc) / n as f32 + 1.0, 3.0 * sc, grad(i as f32 / n as f32));
    }
    let (dw, dh) = (54.0 * sc, 100.0 * sc);
    let right = x + w - 112.0 * sc;
    seg_number(p, right, y + 16.0 * sc, dw, dh, l.v, 3, WHITE, DIMW, true);
    p.text(right + 12.0 * sc, y + 16.0 * sc + dh - 20.0 * sc, l.unit, 0xFFFFFFD0);
    // gear
    if l.gear != i32::MIN {
        p.rect(right + 12.0 * sc, y + 16.0 * sc, 2.0 * sc, 50.0 * sc, grad(0.0));
        gear_box(p, right + 26.0 * sc, y + 22.0 * sc, sc * 1.1, l.gear, grad(l.rev));
    }
    // rev segments with redline
    let n = 40;
    let bx = x + 14.0 * sc;
    let sw = (w - 28.0 * sc) / n as f32;
    let by = y + 16.0 * sc + dh + 18.0 * sc;
    for i in 0..n {
        let t = i as f32 / n as f32;
        let col = if t < l.rev { if t > 0.82 { RED } else { grad(t) } } else if t > 0.82 { 0xFF2A2A30 } else { 0xFFFFFF22 };
        let hgt = (7.0 + 5.0 * t) * sc;
        p.rect(bx + i as f32 * sw, by + (12.0 * sc - hgt), (sw - 2.0).max(1.0), hgt, col);
    }
}

fn minimal(p: &mut Pen, l: &Lay) {
    let sc = l.sc;
    let top = l.ay + l.h * 0.55;
    let (x, w, h) = (l.ax, l.w, l.h * 0.42);
    p.panel(x, top, w, h, 5.0 * sc, bg_col());
    let (dw, dh) = (30.0 * sc, 54.0 * sc);
    seg_number(p, x + w - 100.0 * sc, top + 10.0 * sc, dw, dh, l.v, 3, WHITE, DIMW, false);
    p.text(x + w - 88.0 * sc, top + 10.0 * sc + dh - 18.0 * sc, l.unit, 0xFFFFFFC0);
    if l.gear != i32::MIN {
        p.rect(x + 12.0 * sc, top + 12.0 * sc, 3.0 * sc, 50.0 * sc, grad(l.frac));
        gear_box(p, x + 24.0 * sc, top + 17.0 * sc, sc * 0.9, l.gear, 0xFFFFFFD0);
    }
    let n = 48;
    let sw = (w - 24.0 * sc) / n as f32;
    let y = top + dh + 22.0 * sc;
    for i in 0..n {
        let t = i as f32 / n as f32;
        let col = if t < l.frac { grad(t) } else { 0xFFFFFF22 };
        p.rect(x + 12.0 * sc + i as f32 * sw, y, (sw - 1.5).max(1.0), 7.0 * sc, col);
    }
}

fn sport(p: &mut Pen, l: &Lay) {
    let sc = l.sc;
    let r = l.w.min(l.h) * 0.46;
    let (cx, cy) = (l.ax + l.w * 0.5, l.ay + l.h * 0.56);
    let (a0, sweep) = (0.75 * PI, 1.5 * PI);
    p.disc(cx, cy, r * 0.80, 22, with_a(0x000000, (bg_col() as u8) / 2));
    // inner tick ring
    for i in 0..=10 {
        let a = a0 + sweep * i as f32 / 10.0;
        let rr = r * 0.80;
        p.dot(cx + a.cos() * rr, cy + a.sin() * rr, 3.0 * sc, if i as f32 / 10.0 <= l.frac { 0xFFFFFFE0 } else { 0xFFFFFF50 });
    }
    // track + fill
    let n = 56;
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let a = a0 + sweep * t;
        let (px, py) = (cx + a.cos() * r, cy + a.sin() * r);
        if t <= l.frac {
            p.dot(px, py, 9.0 * sc, grad(t));
        } else {
            p.dot(px, py, 4.0 * sc, 0xFFFFFF30);
        }
    }
    // glow at tip
    let at = a0 + sweep * l.frac;
    p.dot(cx + at.cos() * r, cy + at.sin() * r, 17.0 * sc, with_a(grad(l.frac), 0x50));
    p.dot(cx + at.cos() * r, cy + at.sin() * r, 5.0 * sc, WHITE);
    let (dw, dh) = (28.0 * sc, 52.0 * sc);
    seg_number(p, cx + dw * 1.75, cy - dh * 0.75, dw, dh, l.v, 3, WHITE, DIMW, true);
    p.text(cx - 14.0 * sc, cy + dh * 0.35, l.unit, 0xFFFFFFC0);
    gear_box(p, cx - 10.0 * sc, cy + dh * 0.35 + 22.0 * sc, sc * 0.9, l.gear, grad(l.frac));
}

// ---------- plugin glue ----------
fn on_init(ctx: PluginContext) -> Result<(), String> {
    load_ini();
    update::on_load();
    let menu = ctx
        .register_submenu("Speedometer", "NFS Most Wanted / Forza Horizon style speedometer HUD")
        .ok_or_else(|| "failed to register submenu".to_owned())?;
    menu.on_toggle(
        "Smooth overlay window",
        "On = high quality anti-aliased overlay in its own transparent window (borderless/windowed). Off = built-in blocky overlay.",
        USE_WIN.load(Relaxed),
        |on| {
            USE_WIN.store(on, Relaxed);
            save_ini();
        },
    );
    menu.on_toggle(
        "Dial skin (PNG face + needle)",
        "Most Wanted dial uses the white face + red needle PNGs (or your speedo_face.png / speedo_needle.png). Off = built-in vector dial.",
        USE_SKIN.load(Relaxed),
        |on| {
            USE_SKIN.store(on, Relaxed);
            save_ini();
        },
    );
    menu.on_slider(
        "Dial skin (0-58)",
        "0 = white face + red needle, 1 Cyan-Magenta, 2 Orange-Red, 3 Green-Yellow, 4 Blue-Cyan, 5 Purple-Pink, 6 Red, 7 White, 8 = your speedo_face.png / speedo_needle.png, 9 Classic Cluster, 10 Retro Muscle, 11 Carbon GT, 12 Neon Grid, 13 Track Day, 14 Rally, 15 Amber Dash, 16 Ice Blue, 17 Brushed Steel, 18 Sunset Drive, 19-58 more designer skins (see README). Remembered between sessions.",
        SKIN_ID.load(Relaxed) as f32,
        0.0,
        58.0,
        1.0,
        move |v| {
            let i = (v.round() as u32).min(58);
            SKIN_ID.store(i, Relaxed);
            ctx.log_info(&format!("speedo skin: {}", SKIN_NAMES[i as usize]));
            save_ini();
        },
    );
    menu.on_action("Run diagnostics", "Shows what the plugin could detect (vehicle type, attitude, pause/phone probes, overlay window) and writes it to the Menyoo log.", move || {
        let (kind, tb, att, active) = {
            let st = ST.lock().unwrap_or_else(|e| e.into_inner());
            (st.kind, st.type_byte, st.att, st.active)
        };
        let kind_name = ["road vehicle / on foot", "plane", "helicopter", "boat"][kind.min(3) as usize];
        let probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
        let probe_txt = match probe.as_ref() {
            None => "not initialised yet".to_string(),
            Some(None) => "UNAVAILABLE (HUD will not hide in pause/phone)".to_string(),
            Some(Some(p)) => format!("ok (uiapp fn {}, paused flag {})", p.running_fn != 0, p.paused_flag != 0),
        };
        drop(probe);
        let gwh = GAME_WH.load(Relaxed);
        let lines = [
            format!("Vehicle: {} (model type byte {}), tracking {}", kind_name, tb, if active { "active" } else { "idle" }),
            format!("Attitude from vehicle matrix: {}", if att { "ok" } else { "not available (n/a on road vehicles)" }),
            format!("Pause/phone probes: {}", probe_txt),
            format!(
                "Hide when engine off: {} | engine: {}",
                if HIDE_ENGINE_OFF.load(Relaxed) { "on" } else { "off" },
                [
                    "unknown (can't be read - HUD stays visible)",
                    "running",
                    "off (flag went from on to off, vehicle stopped)",
                    "flag reads off but has never read on in this vehicle - flag ignored, HUD stays visible",
                    "flag reads off, but the vehicle is moving or the RPM says running - HUD stays visible",
                ][ENGINE_STATE.load(Relaxed).min(4) as usize]
            ),
            format!(
                "Version {} | auto update {} | {}",
                update::VERSION,
                update::MODE_NAMES[update::MODE.load(std::sync::atomic::Ordering::SeqCst).min(2) as usize],
                update::STATUS.lock().map(|s| if s.is_empty() { "no check yet".to_string() } else { s.clone() }).unwrap_or_default()
            ),
            format!(
                "Radio wheel / D-Pad hiding: {} | key {} + any D-Pad | last trigger: {} | ui apps seen: {}",
                if radio::HIDE_RADIO.load(Relaxed) { "on" } else { "off" },
                radio::KEYS[(radio::RADIO_KEY.load(Relaxed) as usize).min(radio::KEYS.len() - 1)].0,
                radio::source_name(),
                radio::SEEN.lock().map(|s| if s.is_empty() { "none".to_string() } else { s.join(", ") }).unwrap_or_default()
            ),
            format!("Gear/RPM: {}", if CACHE_BAD.load(Relaxed) { "simulated (real transmission data unavailable)" } else if REAL.load(Relaxed) { "real (if in a car) " } else { "simulated (disabled)" }),
            format!("Overlay window: {}{}", if WIN_OK.load(Relaxed) { "running" } else { "not running - using built-in overlay" }, if gwh != 0 { format!(", game window {}x{}", gwh >> 16, gwh & 0xFFFF) } else { String::new() }),
            format!("Font: {}", if FONT_OK.load(Relaxed) { "system font loaded" } else { "NOT loaded (text will be missing)" }),
            format!("Skin {} | theme {} | air unit {} | styles road {} plane {} heli {} boat {}", SKIN_ID.load(Relaxed), ACCENT.load(Relaxed), AIR_UNIT.load(Relaxed), STYLE.load(Relaxed), PLANE_VAR.load(Relaxed), HELI_VAR.load(Relaxed), BOAT_VAR.load(Relaxed)),
        ];
        for l in &lines {
            ctx.log_info(&format!("speedo diag: {l}"));
        }
        ctx.notify("Speedometer diagnostics", &lines[0], &lines[1..].join("\n"));
    });
    menu.on_toggle(
        "Hide in pause menu / phone",
        "Hides the speedometer while the pause menu, map or phone (incl. phone camera) is open.",
        HIDE_UI.load(Relaxed),
        |on| {
            HIDE_UI.store(on, Relaxed);
            save_ini();
        },
    );
    menu.on_slider(
        "Auto update (0 off, 1 ask, 2 on)",
        "2 = installs new versions from GitHub by itself when the game starts, 1 = asks first, 0 = never checks. A new version loads at the next game start or with Menyoo's Reload Plugins.",
        update::MODE.load(std::sync::atomic::Ordering::SeqCst) as f32,
        0.0,
        2.0,
        1.0,
        move |v| {
            let i = (v.round() as u32).min(2);
            update::MODE.store(i, std::sync::atomic::Ordering::SeqCst);
            ctx.log_info(&format!("speedo auto update: {}", update::MODE_NAMES[i as usize]));
            save_ini();
        },
    );
    menu.on_action("Check for updates now", "Checks GitHub for a newer version and installs it (whatever the Auto update setting). It loads at the next game start or with Menyoo's Reload Plugins.", || {
        update::check_now_from_menu();
    });
    menu.on_toggle(
        "Hide when engine is off",
        "Hides the speedometer while the vehicle's engine is switched off.",
        HIDE_ENGINE_OFF.load(Relaxed),
        |on| {
            HIDE_ENGINE_OFF.store(on, Relaxed);
            save_ini();
        },
    );
    menu.on_toggle(
        "Hide when radio wheel is open / D-Pad held",
        "Hides the speedometer while the in-car radio wheel is open or any D-Pad button is held in a vehicle (plus the radio key below).",
        radio::HIDE_RADIO.load(Relaxed),
        |on| {
            radio::HIDE_RADIO.store(on, Relaxed);
            save_ini();
        },
    );
    menu.on_slider(
        "Radio wheel key (0 Q, 1 E, 2 R, 3 T, 4 Z, 5 X, 6 C, 7 V, 8 off)",
        "The keyboard key you hold to open the radio wheel in a vehicle. Controller D-Pad Left is always checked. Remembered between sessions.",
        radio::RADIO_KEY.load(Relaxed) as f32,
        0.0,
        (radio::KEYS.len() - 1) as f32,
        1.0,
        move |v| {
            let i = (v.round() as u32).min(radio::KEYS.len() as u32 - 1);
            radio::RADIO_KEY.store(i, Relaxed);
            ctx.log_info(&format!("speedo radio key: {}", radio::KEYS[i as usize].0));
            save_ini();
        },
    );
    menu.on_toggle("Show speedometer", "Master on/off for the HUD", SHOW.load(Relaxed), |on| {
        SHOW.store(on, Relaxed);
        save_ini();
    });
    menu.on_toggle(
        "Only show in vehicle",
        "On = HUD appears only while you are in a vehicle. Off = also shows on foot (speed only).",
        ONLY_VEH.load(Relaxed),
        |on| {
            ONLY_VEH.store(on, Relaxed);
            save_ini();
        },
    );
    menu.on_slider(
        "Road vehicle style (0-11)",
        "0 Most Wanted dial, 1 Horizon digital, 2 Minimal bar, 3 Sport arc, 4 Ribbon, 5 Half arc, 6 Seven-segment, 7 Hyper LED, 8 PRND minimal, 9 Rev ring, 10 Dot matrix, 11 Dual pane",
        STYLE.load(Relaxed) as f32,
        0.0,
        11.0,
        1.0,
        move |v| {
            let s = (v.round() as u32).min(11);
            STYLE.store(s, Relaxed);
            ctx.log_info(&format!("speedo style: {}", STYLE_NAMES[s as usize]));
            save_ini();
        },
    );
    menu.on_toggle(
        "Custom aircraft & boat UI",
        "On = planes, helicopters and boats get their own gauges (compass, altitude, vertical speed). Off = normal style everywhere.",
        AIRSEA_UI.load(Relaxed),
        |on| {
            AIRSEA_UI.store(on, Relaxed);
            save_ini();
        },
    );
    menu.on_slider(
        "Plane style (0 Classic, 1 Glass tapes, 2 HUD)",
        "0 = airspeed dial + heading tape, 1 = glass-cockpit speed/altitude tapes with a horizon, 2 = transparent head-up display with pitch ladder",
        PLANE_VAR.load(Relaxed) as f32,
        0.0,
        2.0,
        1.0,
        |v| {
            PLANE_VAR.store((v.round() as u32).min(2), Relaxed);
            save_ini();
        },
    );
    menu.on_slider(
        "Helicopter style (0 Compass, 1 Panel, 2 Bars)",
        "0 = rotating compass rose, 1 = digital panel with big horizon, 2 = horizontal bars for speed / altitude / vertical speed",
        HELI_VAR.load(Relaxed) as f32,
        0.0,
        2.0,
        1.0,
        |v| {
            HELI_VAR.store((v.round() as u32).min(2), Relaxed);
            save_ini();
        },
    );
    menu.on_slider(
        "Boat style (0 Half dial, 1 Digital, 2 Round dial)",
        "0 = half-circle gauge, 1 = big digital readout with waves and heading tape, 2 = full round dial",
        BOAT_VAR.load(Relaxed) as f32,
        0.0,
        2.0,
        1.0,
        |v| {
            BOAT_VAR.store((v.round() as u32).min(2), Relaxed);
            save_ini();
        },
    );
    menu.on_slider(
        "Air / sea units (0 knots, 1 km/h, 2 mph)",
        "Speed unit for planes, helicopters and boats. Altitude shows in metres for km/h, feet otherwise.",
        AIR_UNIT.load(Relaxed) as f32,
        0.0,
        2.0,
        1.0,
        |v| {
            AIR_UNIT.store((v.round() as u32).min(2), Relaxed);
            if let Ok(mut st) = ST.lock() {
                st.top_seen = 0.0;
            }
            save_ini();
        },
    );
    menu.on_toggle("Use MPH", "Road vehicles: off = km/h", MPH.load(Relaxed), |on| {
        MPH.store(on, Relaxed);
        if let Ok(mut st) = ST.lock() {
            st.top_seen = 0.0;
        }
        save_ini();
    });
    menu.on_slider("Size %", "HUD scale, 50-160%", SIZE.load(Relaxed) as f32, 50.0, 160.0, 10.0, |v| {
        SIZE.store((v.round() as u32).clamp(50, 160), Relaxed);
        save_ini();
    });
    menu.on_slider(
        "Position (0 right, 1 centre, 2 left)",
        "0 = bottom right, 1 = bottom centre, 2 = bottom left",
        POS.load(Relaxed) as f32,
        0.0,
        2.0,
        1.0,
        move |v| {
            let s = (v.round() as u32).min(2);
            POS.store(s, Relaxed);
            ctx.log_info(&format!("speedo position: {}", POS_NAMES[s as usize]));
            save_ini();
        },
    );
    menu.on_slider(
        "Gauge max (0 = auto)",
        "Top of the gauge scale in km/h or mph. 0 picks a scale automatically.",
        GAUGE_MAX.load(Relaxed) as f32,
        0.0,
        400.0,
        20.0,
        |v| {
            let n = v.round() as u32;
            GAUGE_MAX.store(if n < 160 { 0 } else { n.min(400) }, Relaxed);
            save_ini();
        },
    );
    menu.on_slider("Offset X (px)", "Nudge the HUD left/right from its anchor", OFF_X.load(Relaxed) as f32, -900.0, 900.0, 10.0, |v| {
        OFF_X.store(v.round() as i32, Relaxed);
        save_ini();
    });
    menu.on_slider("Offset Y (px)", "Nudge the HUD up/down (negative = up)", OFF_Y.load(Relaxed) as f32, -900.0, 900.0, 10.0, |v| {
        OFF_Y.store(v.round() as i32, Relaxed);
        save_ini();
    });
    menu.on_slider(
        "Colour theme (0-6)",
        "0 Cyan-Magenta, 1 Orange-Red, 2 Green-Yellow, 3 Blue-Cyan, 4 Purple-Pink, 5 Red, 6 White",
        ACCENT.load(Relaxed) as f32,
        0.0,
        6.0,
        1.0,
        move |v| {
            let i = (v.round() as u32).min(6);
            ACCENT.store(i, Relaxed);
            ctx.log_info(&format!("speedo colour: {}", ACCENT_NAMES[i as usize]));
            save_ini();
        },
    );
    menu.on_slider("Background opacity %", "0 = transparent, 100 = solid", BG.load(Relaxed) as f32, 0.0, 100.0, 10.0, |v| {
        BG.store((v.round() as u32).min(100), Relaxed);
        save_ini();
    });
    menu.on_toggle("Show gear", "Gear indicator on/off", SHOW_GEAR.load(Relaxed), |on| {
        SHOW_GEAR.store(on, Relaxed);
        save_ini();
    });
    menu.on_toggle("Show unit label", "KM/H or MPH label on/off", SHOW_UNIT.load(Relaxed), |on| {
        SHOW_UNIT.store(on, Relaxed);
        save_ini();
    });
    menu.on_action("Reset layout", "Position, offsets, size, opacity and theme back to defaults", || {
        POS.store(0, Relaxed);
        OFF_X.store(0, Relaxed);
        OFF_Y.store(0, Relaxed);
        SIZE.store(100, Relaxed);
        BG.store(60, Relaxed);
        ACCENT.store(6, Relaxed);
        USE_SKIN.store(true, Relaxed);
        SKIN_ID.store(0, Relaxed);
        save_ini();
    });
    menu.on_toggle(
        "Real gear / RPM (experimental)",
        "Reads the vehicle transmission component. Off = simulated gear and RPM.",
        REAL.load(Relaxed),
        |on| {
            REAL.store(on, Relaxed);
            CACHE_BAD.store(false, Relaxed);
            save_ini();
        },
    );
    #[cfg(windows)]
    {
        match win::start() {
            Some(h) => {
                *WIN.lock().unwrap_or_else(|e| e.into_inner()) = Some(h);
                WIN_OK.store(true, Relaxed);
                ctx.log_info("speedo: smooth overlay window started");
            }
            None => ctx.log_info("speedo: overlay window failed, using built-in overlay"),
        }
    }
    ctx.log_info("Speedometer plugin loaded");
    Ok(())
}

fn on_tick(ctx: PluginContext) {
    update::on_tick(&ctx);
    update(ctx);
    draw(ctx);
}

/// Oldest plugin ABI this DLL needs (v2 = overlay draw API). Reporting the minimum, instead of the
/// SDK crate's newest version, lets older hosts (supporting only 1..=5) load the DLL; newer hosts
/// accept any version up to their own.
const REQUIRED_API: u32 = 2;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn menyoo_plugin_init(
    api: *const menyoo_plugin_sdk::MenyooPluginApi,
    out_info: *mut menyoo_plugin_sdk::MenyooPluginInfo,
) -> i32 {
    let rc = unsafe {
        menyoo_plugin_sdk::__private::init_entry(
            api,
            out_info,
            c"Speedometer",
            std::ffi::CStr::from_bytes_with_nul_unchecked(concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes()),
            c"you",
            c"NFS Most Wanted / Forza Horizon style speedometer with four styles",
            on_init,
        )
    };
    if rc == 0 && !out_info.is_null() {
        unsafe { (*out_info).api_version = REQUIRED_API };
    }
    rc
}

#[unsafe(no_mangle)]
pub extern "C" fn menyoo_plugin_tick() {
    menyoo_plugin_sdk::__private::tick_entry(Some(on_tick));
}

fn on_shutdown(_ctx: PluginContext) {
    update::on_unload();
    WIN_OK.store(false, Relaxed);
    #[cfg(windows)]
    if let Some(mut h) = WIN.lock().unwrap_or_else(|e| e.into_inner()).take() {
        h.stop();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn menyoo_plugin_shutdown() {
    menyoo_plugin_sdk::__private::shutdown_entry(Some(on_shutdown));
}
