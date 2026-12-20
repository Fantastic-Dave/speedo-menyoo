//! Radio wheel detection, used to hide the HUD while the in-car radio wheel is open.
//!
//! Two independent signals, either one hides the HUD:
//! 1. Engine UI app probe: the host's `is_uiapp_running_by_hash` with joaat hashes of the likely
//!    radio-wheel app names (UI apps are keyed by joaat of their plain name, e.g. "phone", "map").
//!    A candidate that reports "running" for more than `STUCK_AFTER` continuously is treated as a
//!    false match (the wheel is only ever held open briefly) and ignored until it stops.
//! 2. Input: while in a vehicle and the game window is in front, any controller D-Pad button held (at once), or the
//!    chosen keyboard radio key held for longer than a short tap.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(crate) static HIDE_RADIO: AtomicBool = AtomicBool::new(true);
/// Index into `KEYS`.
pub(crate) static RADIO_KEY: AtomicU32 = AtomicU32::new(0);
/// What last triggered a hide, for diagnostics (0 none yet, 1 ui app, 2 controller, 3 keyboard).
pub(crate) static LAST_SOURCE: AtomicU32 = AtomicU32::new(0);

pub(crate) const KEYS: [(&str, u16); 9] = [
    ("Q", 0x51),
    ("E", 0x45),
    ("R", 0x52),
    ("T", 0x54),
    ("Z", 0x5A),
    ("X", 0x58),
    ("C", 0x43),
    ("V", 0x56),
    ("Off (controller only)", 0),
];

const CANDIDATES: [&str; 14] = [
    "radio",
    "radiowheel",
    "radio_wheel",
    "radiomenu",
    "radio_menu",
    "radiostation",
    "radio_station",
    "radiostations",
    "radio_stations",
    "vehicleradio",
    "vehicle_radio",
    "selectionwheel",
    "selection_wheel",
    "wheel",
];

/// A keyboard tap shorter than this switches station without opening the wheel; don't flicker the HUD for it.
const HOLD_DELAY: Duration = Duration::from_millis(180);
const STUCK_AFTER: Duration = Duration::from_secs(10);

pub(crate) const fn joaat(s: &str) -> u32 {
    let b = s.as_bytes();
    let mut h: u32 = 0;
    let mut i = 0;
    while i < b.len() {
        h = h.wrapping_add(b[i].to_ascii_lowercase() as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
        i += 1;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

struct Cand {
    name: &'static str,
    hash: u32,
    since: Option<Instant>,
    logged: bool,
}

struct State {
    cands: Vec<Cand>,
    key_since: Option<Instant>,
    was_hidden: bool,
    /// Last UI-app probe and its result: the 14 names are checked at most every `APP_EVERY`, not every tick.
    app_at: Option<Instant>,
    app: bool,
}

const APP_EVERY: Duration = Duration::from_millis(100);

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Names of candidates seen running at least once (for diagnostics).
pub(crate) static SEEN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// `running` is the host's is-ui-app-running function, if it was resolved.
/// Returns (hidden, newly_logged_message).
pub(crate) fn radio_open(running: Option<extern "system" fn(u32) -> u8>, in_vehicle: bool) -> (bool, Option<String>) {
    if !HIDE_RADIO.load(Relaxed) {
        return (false, None);
    }
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = g.get_or_insert_with(|| State {
        cands: CANDIDATES.iter().map(|&n| Cand { name: n, hash: joaat(n), since: None, logged: false }).collect(),
        key_since: None,
        was_hidden: false,
        app_at: None,
        app: false,
    });
    let now = Instant::now();
    let mut msg = None;

    // 1. engine UI app probe (throttled)
    let due = st.app_at.is_none_or(|t| now.duration_since(t) >= APP_EVERY);
    let mut app = if due { false } else { st.app };
    if let Some(f) = running.filter(|_| due) {
        for c in st.cands.iter_mut() {
            if f(c.hash) != 0 {
                let since = *c.since.get_or_insert(now);
                if !c.logged {
                    c.logged = true;
                    msg = Some(format!("speedo: radio probe: ui app \"{}\" (0x{:08x}) is running", c.name, c.hash));
                    if let Ok(mut s) = SEEN.lock() {
                        if !s.contains(&c.name) {
                            s.push(c.name);
                        }
                    }
                }
                if now.duration_since(since) < STUCK_AFTER {
                    app = true;
                }
            } else {
                c.since = None;
            }
        }
    }

    if due {
        st.app_at = Some(now);
        st.app = app;
    }

    // 2. input (only meaningful in a vehicle with the game in front)
    let (pad, key) = if in_vehicle && game_focused() { (pad_dpad_any(), key_down()) } else { (false, false) };
    if key {
        st.key_since.get_or_insert(now);
    } else {
        st.key_since = None;
    }
    let held = pad || st.key_since.is_some_and(|t| now.duration_since(t) >= HOLD_DELAY);

    let hidden = app || held;
    if hidden && !st.was_hidden {
        LAST_SOURCE.store(if app { 1 } else if pad { 2 } else { 3 }, Relaxed);
    }
    st.was_hidden = hidden;
    (hidden, msg)
}

pub(crate) fn source_name() -> &'static str {
    match LAST_SOURCE.load(Relaxed) {
        1 => "game UI app",
        2 => "controller D-Pad",
        3 => "keyboard key",
        _ => "not triggered yet",
    }
}

#[cfg(windows)]
fn game_focused() -> bool {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, &mut pid);
        pid == GetCurrentProcessId()
    }
}

#[cfg(windows)]
fn key_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let i = (RADIO_KEY.load(Relaxed) as usize).min(KEYS.len() - 1);
    let vk = KEYS[i].1;
    vk != 0 && unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

/// XInput loaded at runtime so a missing XInput DLL just disables the controller check.
#[cfg(windows)]
fn pad_dpad_any() -> bool {
    use std::sync::OnceLock;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    #[repr(C)]
    #[derive(Default)]
    struct Pad {
        packet: u32,
        buttons: u16,
        lt: u8,
        rt: u8,
        lx: i16,
        ly: i16,
        rx: i16,
        ry: i16,
    }
    type GetState = unsafe extern "system" fn(u32, *mut Pad) -> u32;
    static FUNC: OnceLock<Option<GetState>> = OnceLock::new();
    let f = FUNC.get_or_init(|| unsafe {
        for dll in [&b"xinput1_4.dll\0"[..], b"xinput1_3.dll\0", b"xinput9_1_0.dll\0"] {
            let h = LoadLibraryA(dll.as_ptr());
            if h.is_null() {
                continue;
            }
            if let Some(p) = GetProcAddress(h, b"XInputGetState\0".as_ptr()) {
                return Some(std::mem::transmute::<_, GetState>(p));
            }
        }
        None
    });
    let Some(f) = *f else { return false };
    const DPAD_ANY: u16 = 0x000F; // up, down, left, right
    // XInputGetState on an empty slot can be slow, so empty slots are only re-checked every 2 s.
    static EMPTY_UNTIL: Mutex<[Option<Instant>; 4]> = Mutex::new([None; 4]);
    let now = Instant::now();
    let mut empty = EMPTY_UNTIL.lock().unwrap_or_else(|e| e.into_inner());
    let mut down = false;
    for i in 0..4 {
        if empty[i].is_some_and(|t| now < t) {
            continue;
        }
        let mut p = Pad::default();
        if unsafe { f(i as u32, &mut p) } == 0 {
            empty[i] = None;
            down |= p.buttons & DPAD_ANY != 0;
        } else {
            empty[i] = Some(now + Duration::from_secs(2));
        }
    }
    down
}

#[cfg(not(windows))]
fn game_focused() -> bool {
    false
}
#[cfg(not(windows))]
fn key_down() -> bool {
    false
}
#[cfg(not(windows))]
fn pad_dpad_any() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::joaat;
    #[test]
    fn joaat_matches_known_uiapp_hashes() {
        assert_eq!(joaat("phone"), 0x515f_8e76);
        assert_eq!(joaat("cellphone"), 0xc44a_10d7);
        assert_eq!(joaat("map"), 0x8646_b488);
    }
}
