//! Self-update from this project's GitHub releases (ported from the GTA VI YouTube Music Radio updater).
//!
//! Only for an installed copy: a DLL in a `plugins` folder (Menyoo's `menyooStuff\plugins`). Once per load, on its
//! own thread (nothing waits for it), it asks GitHub for the latest release. If that is newer than this build, it
//! downloads the release's `speedo_menyoo.dll` asset, checks it (size and SHA-256 must match what GitHub reports,
//! it must be an x64 DLL, and every function it imports must exist on this PC), renames this DLL to
//! `speedo_menyoo.dll.old` (Windows allows renaming a loaded DLL) and puts the new one in its place. Menyoo loads
//! only `*.dll` files, so the old copy and the download (`.new`) are never loaded. The new version loads at the next
//! game start, or straight away with Menyoo's **Reload Plugins**.
//!
//! Probation: a newly installed version deletes `.old` once it has been running (ticked) for a minute. If instead it
//! is loaded `MAX_BOOTS` times without getting there, or cannot record its load count, it puts the old DLL back and
//! that version is never downloaded again. `speedo_update.txt` next to the DLL keeps that state.
//!
//! Setting `auto_update` in speedo.ini (menu **Auto update**): 2 = on (default, installs by itself), 1 = ask (a
//! Yes / No box when an update is found), 0 = off. **Check for updates now** in the menu installs a newer release
//! whatever the setting.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const API_HOST: &str = "api.github.com";
const API_PATH: &str = "/repos/Fantastic-Dave/speedo-menyoo/releases/latest";
const DL_HOST: &str = "github.com";
/// Release assets are only fetched from here: `<DL_PREFIX><tag>/<ASSET>`.
const DL_PREFIX: &str = "/Fantastic-Dave/speedo-menyoo/releases/download/";
const ASSET: &str = "speedo_menyoo.dll";
const STATE_FILE: &str = "speedo_update.txt";
/// The DLL is a few MB at most; anything this big is a mistake, not an update.
const MAX_DLL: usize = 32 << 20;
const MAX_JSON: usize = 1 << 20;
/// A new version loaded this often without running a minute is put back.
const MAX_BOOTS: u32 = 3;
const CONFIRM_AFTER: Duration = Duration::from_secs(60);

/// 0 off, 1 ask, 2 on.
pub(crate) static MODE: AtomicU32 = AtomicU32::new(2);
static QUIT: AtomicBool = AtomicBool::new(false);
/// Set while a check runs (launch or menu), so two never overlap.
static BUSY: AtomicBool = AtomicBool::new(false);
static THREADS: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());
/// Log lines and notifications from the update thread, handed to Menyoo on the game's tick (drain).
static LOGQ: Mutex<Vec<String>> = Mutex::new(Vec::new());
static NOTES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
/// Last result, for diagnostics.
pub(crate) static STATUS: Mutex<String> = Mutex::new(String::new());
/// When this copy started being ticked (probation confirm).
static TICKING_SINCE: Mutex<Option<Instant>> = Mutex::new(None);
static CONFIRMED: AtomicBool = AtomicBool::new(false);

pub(crate) const MODE_NAMES: [&str; 3] = ["off", "ask", "on"];

fn log(msg: &str) {
    if let Ok(mut q) = LOGQ.lock() {
        q.push(format!("speedo: update: {msg}"));
    }
}
fn note(title: &str, body: &str) {
    if let Ok(mut q) = NOTES.lock() {
        q.push((title.to_string(), body.to_string()));
    }
}
fn set_status(s: &str) {
    if let Ok(mut g) = STATUS.lock() {
        *g = s.to_string();
    }
}
fn quit() -> bool {
    QUIT.load(SeqCst)
}

/// `<me>.<what>` next to it: `speedo_menyoo.dll.old`, `.new`, `.bad`.
fn aside(me: &Path, what: &str) -> PathBuf {
    let mut s = me.as_os_str().to_owned();
    s.push(".");
    s.push(what);
    PathBuf::from(s)
}
fn file_name(me: &Path) -> String {
    me.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

// ---------- versions ----------
fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let mut it = s.split('.').map(|p| p.parse::<u64>().ok());
    let v = (it.next()??, it.next()??, it.next()??);
    if it.next().is_some() {
        return None;
    }
    Some(v)
}
fn newer(latest: &str, current: &str) -> bool {
    matches!((parse_version(latest), parse_version(current)), (Some(l), Some(c)) if l > c)
}
fn shown(v: &str) -> String {
    format!("v{}", v.trim_start_matches('v'))
}

// ---------- state file ----------
/// `installed=<tag>` (put in place, not yet confirmed) with `boots=<n>`; `skip=<tag>` (rolled back once).
#[derive(Default, Debug, PartialEq, Clone)]
struct State {
    installed: Option<String>,
    boots: u32,
    skip: Option<String>,
}
impl State {
    fn parse(t: &str) -> State {
        let mut s = State::default();
        for l in t.lines() {
            match l.trim().split_once('=') {
                Some(("installed", v)) if !v.trim().is_empty() => s.installed = Some(v.trim().to_string()),
                Some(("boots", v)) => s.boots = v.trim().parse().unwrap_or(0),
                Some(("skip", v)) if !v.trim().is_empty() => s.skip = Some(v.trim().to_string()),
                _ => {}
            }
        }
        s
    }
    fn text(&self) -> String {
        let mut t = String::new();
        if let Some(v) = &self.installed {
            t += &format!("installed={v}\nboots={}\n", self.boots);
        }
        if let Some(v) = &self.skip {
            t += &format!("skip={v}\n");
        }
        t
    }
    /// No file is no state; a file that exists but can't be read is an error (it may hold a pending version).
    fn read(dir: &Path) -> std::io::Result<State> {
        match std::fs::read_to_string(dir.join(STATE_FILE)) {
            Ok(t) => Ok(State::parse(&t)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
            Err(e) => Err(e),
        }
    }
    /// Written to a temporary file and renamed over the old one; retried (a virus scanner can hold a fresh file).
    fn save(&self, dir: &Path) -> std::io::Result<()> {
        let mut r = self.save_once(dir);
        for _ in 0..2 {
            if r.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
            r = self.save_once(dir);
        }
        r
    }
    fn save_once(&self, dir: &Path) -> std::io::Result<()> {
        let p = dir.join(STATE_FILE);
        let t = self.text();
        if t.is_empty() {
            return match std::fs::remove_file(&p) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        let tmp = dir.join(format!("{STATE_FILE}.tmp"));
        std::fs::write(&tmp, t)?;
        std::fs::rename(&tmp, &p)
    }
    fn forget_pending(&mut self) {
        self.installed = None;
        self.boots = 0;
    }
}

/// The state if version `current` was just installed in place of `me` and isn't confirmed yet; stale state is cleared.
fn pending(dir: &Path, me: &Path, current: &str) -> Option<State> {
    let mut st = State::read(dir).unwrap_or_default();
    let ver = st.installed.clone()?;
    if parse_version(&ver) != parse_version(current) || !aside(me, "old").exists() {
        // replaced by hand, or the old copy removed: nothing to watch any more
        st.forget_pending();
        let _ = st.save(dir);
        return None;
    }
    Some(st)
}

/// Put the previous DLL back in place of `me` and skip this version. True = done.
fn roll_back(dir: &Path, me: &Path, mut st: State, why: &str) -> bool {
    let ver = st.installed.clone().unwrap_or_default();
    let (old, bad) = (aside(me, "old"), aside(me, "bad"));
    let _ = std::fs::remove_file(&bad);
    if let Err(e) = std::fs::rename(me, &bad) {
        log(&format!("{ver} {why}, but it cannot be moved aside ({e}); it keeps running"));
        return false;
    }
    if let Err(e) = std::fs::rename(&old, me) {
        match std::fs::rename(&bad, me) {
            Ok(()) => log(&format!("{ver} {why}, but the previous version cannot be put back ({e}); {ver} keeps running")),
            Err(e2) => {
                let n = file_name(me);
                log(&format!("ROLLBACK FAILED ({e}; {e2}): rename {n}.old (or {n}.bad) in {} back to {n} by hand", dir.display()))
            }
        }
        return false;
    }
    st.forget_pending();
    st.skip = Some(ver.clone());
    if let Err(e) = st.save(dir) {
        log(&format!("could not record the rollback ({e}); {ver} may be downloaded again"));
    }
    log(&format!("{ver} {why}; the previous version is back from the next load and {ver} is skipped from now on"));
    note("Speedometer update rolled back", &format!("{} {why}. The previous version is back after a restart or Reload Plugins.", shown(&ver)));
    true
}

// ---------- releases ----------
#[derive(Debug, Clone, PartialEq)]
struct Release {
    tag: String,
    path: String,
    size: u64,
    sha256: String,
}

/// The latest release's tag and its DLL asset; None = it has no such asset (or is a draft / pre-release).
fn parse_release(json: &[u8]) -> Result<Option<Release>, String> {
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|e| format!("bad JSON: {e}"))?;
    let tag = v["tag_name"].as_str().ok_or("no tag_name")?.to_string();
    parse_version(&tag).ok_or_else(|| format!("tag {tag:?} is not a version"))?;
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return Ok(None);
    }
    let Some(a) = v["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"].as_str() == Some(ASSET))) else {
        return Ok(None);
    };
    let url = a["browser_download_url"].as_str().ok_or("asset without a URL")?;
    // only this repository's own release download for this very tag
    let want = format!("https://{DL_HOST}{DL_PREFIX}{tag}/{ASSET}");
    if url != want {
        return Err(format!("unexpected asset URL {url}"));
    }
    let size = a["size"].as_u64().ok_or("asset without a size")?;
    let sha256 = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).ok_or("asset without a SHA-256 digest")?;
    if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("bad SHA-256 digest".into());
    }
    Ok(Some(Release { path: want[8 + DL_HOST.len()..].to_string(), tag, size, sha256: sha256.to_ascii_lowercase() }))
}

/// The download must match GitHub's size and SHA-256 and be an x64 DLL.
fn verify(rel: &Release, data: &[u8]) -> Result<(), String> {
    if data.len() as u64 != rel.size {
        return Err(format!("size {} differs from the release's {}", data.len(), rel.size));
    }
    let got = format!("{:x}", Sha256::digest(data));
    if got != rel.sha256 {
        return Err("SHA-256 differs from the release's".into());
    }
    let rd16 = |o: usize| data.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let pe = data.get(0x3c..0x40).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let ok = data.starts_with(b"MZ")
        && pe.is_some_and(|p| {
            data.get(p..p + 4) == Some(b"PE\0\0".as_slice())
                && rd16(p + 4) == Some(0x8664) // x64
                && rd16(p + 22).is_some_and(|c| c & 0x2000 != 0) // IMAGE_FILE_DLL
                && rd16(p + 24) == Some(0x20b) // PE32+
        });
    if !ok {
        return Err("the download is not an x64 DLL".into());
    }
    Ok(())
}

/// Put `data` (version `tag`) in place of `me`. The pending state is written first: an update it can't record
/// (and so couldn't roll back) isn't applied.
fn install(dir: &Path, me: &Path, tag: &str, data: &[u8]) -> Result<(), String> {
    let fresh = aside(me, "new");
    let old = aside(me, "old");
    let before = State::read(dir).map_err(|e| format!("cannot read {STATE_FILE} ({e}); not applied"))?;
    if before.installed.is_some() {
        return Err("an update is still waiting to be confirmed (restart the game or Reload Plugins first)".into());
    }
    std::fs::write(&fresh, data).map_err(|e| format!("cannot write {}: {e}", fresh.display()))?;
    let mut st = before.clone();
    st.installed = Some(tag.to_string());
    st.boots = 0;
    if let Err(e) = st.save(dir) {
        let _ = std::fs::remove_file(&fresh);
        return Err(format!("cannot record the update ({e}); not applied"));
    }
    let undo = |why: String| {
        let _ = before.save(dir);
        let _ = std::fs::remove_file(&fresh);
        Err(why)
    };
    let _ = std::fs::remove_file(&old);
    if let Err(e) = std::fs::rename(me, &old) {
        return undo(format!("cannot move this DLL aside: {e}"));
    }
    if let Err(e) = std::fs::rename(&fresh, me) {
        if let Err(e2) = std::fs::rename(&old, me) {
            let n = file_name(me);
            return undo(format!("cannot put the new DLL in place ({e}) nor this one back ({e2}): rename {n}.old in {} back to {n} by hand", dir.display()));
        }
        return undo(format!("cannot put the new DLL in place: {e}"));
    }
    Ok(())
}

// ---------- entry points (called from lib.rs) ----------

/// Plugin init: probation bookkeeping, then the launch check on its own thread.
pub(crate) fn on_load() {
    QUIT.store(false, SeqCst);
    CONFIRMED.store(false, SeqCst);
    if let Ok(mut t) = TICKING_SINCE.lock() {
        *t = None;
    }
    let Some(me) = sys::our_path() else {
        set_status("not installed copy (path unknown)");
        return;
    };
    if !installed(&me) {
        set_status("not an installed copy (not in a plugins folder); updates off");
        return;
    }
    let dir = me.parent().map(Path::to_path_buf).unwrap_or_default();
    let _ = std::fs::remove_file(aside(&me, "bad"));
    let _ = std::fs::remove_file(aside(&me, "new"));
    match State::read(&dir) {
        Err(e) => {
            log(&format!("{STATE_FILE} cannot be read ({e}); not checking this time"));
            return;
        }
        Ok(_) => {}
    }
    if let Some(mut st) = pending(&dir, &me, VERSION) {
        if st.boots >= MAX_BOOTS {
            roll_back(&dir, &me, st, &format!("was loaded {MAX_BOOTS} times without running a minute"));
            return;
        }
        st.boots += 1;
        if let Err(e) = st.save(&dir) {
            roll_back(&dir, &me, st, &format!("cannot record its load count ({e})"));
            return;
        }
        log(&format!("{VERSION} was just installed; it checks for updates once it has run a minute"));
        set_status(&format!("{VERSION} just installed, on probation"));
        return;
    }
    let mode = MODE.load(SeqCst);
    if mode == 0 {
        set_status("auto update off");
        return;
    }
    spawn_check(mode == 1, false);
}

/// Every game tick: confirm a new version after a minute, and hand queued log lines / notices to Menyoo.
pub(crate) fn on_tick(ctx: &menyoo_plugin_sdk::PluginContext) {
    if !CONFIRMED.load(SeqCst) {
        let since = TICKING_SINCE.lock().map(|mut t| *t.get_or_insert_with(Instant::now)).ok();
        if since.is_some_and(|t| t.elapsed() >= CONFIRM_AFTER) {
            CONFIRMED.store(true, SeqCst);
            if let Some(me) = sys::our_path().filter(|m| installed(m)) {
                let dir = me.parent().map(Path::to_path_buf).unwrap_or_default();
                if let Some(mut st) = pending(&dir, &me, VERSION) {
                    st.forget_pending();
                    match st.save(&dir) {
                        Ok(()) => {
                            let _ = std::fs::remove_file(aside(&me, "old"));
                            log(&format!("{VERSION} ran a minute; the previous version's copy is removed"));
                            set_status(&format!("{VERSION} confirmed"));
                            // the check skipped at load
                            let mode = MODE.load(SeqCst);
                            if mode != 0 {
                                spawn_check(false, false); // mid-game: `ask` only logs
                            }
                        }
                        Err(e) => log(&format!("could not record that {VERSION} runs fine ({e})")),
                    }
                }
            }
        }
    }
    let lines = LOGQ.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
    for l in lines {
        ctx.log_info(&l);
    }
    let notes = NOTES.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
    for (t, b) in notes {
        ctx.notify(t.as_str(), "", b.as_str());
    }
}

/// Menu: check now and install a newer release whatever the mode (the user asked).
pub(crate) fn check_now_from_menu() {
    let Some(me) = sys::our_path() else { return note("Speedometer update", "Can't find this plugin's file.") };
    if !installed(&me) {
        return note("Speedometer update", "Updates only work for a copy installed in menyooStuff\\plugins.");
    }
    if BUSY.load(SeqCst) {
        return note("Speedometer update", "A check is already running.");
    }
    note("Speedometer update", "Checking GitHub for a newer version…");
    spawn_check(false, true);
}

/// Plugin shutdown / Reload Plugins: stop and wait for the update thread (the DLL is unloaded right after).
pub(crate) fn on_unload() {
    QUIT.store(true, SeqCst);
    let hs = THREADS.lock().map(|mut t| std::mem::take(&mut *t)).unwrap_or_default();
    let t0 = Instant::now();
    for h in hs {
        while !h.is_finished() && t0.elapsed() < Duration::from_secs(40) {
            std::thread::sleep(Duration::from_millis(50));
        }
        if h.is_finished() {
            let _ = h.join();
        }
    }
}

/// Installed for play: in a `plugins` folder, and not a debug build.
fn installed(me: &Path) -> bool {
    !cfg!(debug_assertions)
        && me.parent().and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case("plugins"))
}

/// `interactive`: in ask mode, show the Yes / No box. `forced`: install whatever the mode (menu).
fn spawn_check(interactive: bool, forced: bool) {
    if BUSY.swap(true, SeqCst) {
        return;
    }
    let r = std::thread::Builder::new().name("speedo update".into()).spawn(move || {
        let r = run_check(interactive, forced);
        match &r {
            Ok(m) => {
                log(m);
                set_status(m);
            }
            Err(e) => {
                let m = format!("check failed ({e}); this version keeps running");
                log(&m);
                set_status(&m);
            }
        }
        if forced {
            match r {
                Ok(m) => note("Speedometer update", &m),
                Err(e) => note("Speedometer update", &format!("The check didn't work: {e}")),
            }
        }
        BUSY.store(false, SeqCst);
    });
    match r {
        Ok(h) => {
            if let Ok(mut t) = THREADS.lock() {
                t.retain(|h| !h.is_finished());
                t.push(h);
            }
        }
        Err(e) => {
            BUSY.store(false, SeqCst);
            log(&format!("thread spawn failed: {e}"));
        }
    }
}

fn run_check(interactive: bool, forced: bool) -> Result<String, String> {
    let me = sys::our_path().ok_or("this plugin's file can't be found")?;
    let dir = me.parent().map(Path::to_path_buf).unwrap_or_default();
    let st = State::read(&dir).map_err(|e| format!("{STATE_FILE} cannot be read ({e})"))?;
    let json = sys::http_get(API_HOST, API_PATH, "application/vnd.github+json", MAX_JSON)?;
    let Some(rel) = parse_release(&json)? else {
        return Ok(format!("up to date ({}; the latest release has no {ASSET})", shown(VERSION)));
    };
    if !newer(&rel.tag, VERSION) {
        return Ok(format!("up to date ({}, latest release {})", shown(VERSION), shown(&rel.tag)));
    }
    if !forced && st.skip.as_deref().is_some_and(|s| parse_version(s) == parse_version(&rel.tag)) {
        return Ok(format!("{} is out but was rolled back once; it isn't taken again (use Check for updates now to force it)", shown(&rel.tag)));
    }
    if quit() {
        return Err("stopping".into());
    }
    let mode = MODE.load(SeqCst);
    if !forced && mode == 1 {
        if !interactive {
            return Ok(format!("{} is out; you'll be asked at the next game start", shown(&rel.tag)));
        }
        let text = format!(
            "Speedometer for Menyoo {} is out (you have {}).\n\nUpdate now? It's downloaded now and takes effect the next time you start the game (or use Menyoo's Reload Plugins).",
            shown(&rel.tag),
            shown(VERSION)
        );
        if !sys::ask(&me, &text) {
            return Ok(format!("{} is out; not now (asked again at the next game start)", shown(&rel.tag)));
        }
    }
    if rel.size as usize > MAX_DLL {
        return Err(format!("{} is {} bytes, too big", rel.tag, rel.size));
    }
    let data = sys::http_get(DL_HOST, &rel.path, "application/octet-stream", MAX_DLL)?;
    verify(&rel, &data)?;
    sys::imports_resolve(&data).map_err(|e| format!("{} would not load here: {e}", rel.tag))?;
    if forced {
        // the user asked: a version skipped after a rollback may be taken again
        if let Ok(mut s) = State::read(&dir) {
            if s.skip.is_some() {
                s.skip = None;
                let _ = s.save(&dir);
            }
        }
    }
    install(&dir, &me, &rel.tag, &data)?;
    let msg = format!(
        "{} installed (SHA-256 checked). It loads at the next game start, or now with Menyoo's Reload Plugins.",
        shown(&rel.tag)
    );
    if !forced {
        note("Speedometer updated", &msg);
    }
    Ok(msg)
}

// ---------- Windows ----------
#[cfg(windows)]
mod sys {
    use super::{quit, VERSION};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    /// This DLL's own path.
    pub(super) fn our_path() -> Option<PathBuf> {
        use windows_sys::Win32::System::LibraryLoader::{
            GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        };
        use std::os::windows::ffi::OsStringExt;
        unsafe {
            let mut h = std::ptr::null_mut();
            let addr = our_path as *const () as *const u16;
            if GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, addr, &mut h) == 0 {
                return None;
            }
            let mut buf = vec![0u16; 32768];
            let n = GetModuleFileNameW(h, buf.as_mut_ptr(), buf.len() as u32) as usize;
            if n == 0 || n >= buf.len() {
                return None;
            }
            Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..n])))
        }
    }

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// HTTPS GET through WinHTTP (the system's TLS and proxy settings; redirects followed). 200 only, at most `max` bytes.
    pub(super) fn http_get(host: &str, path: &str, accept: &str, max: usize) -> Result<Vec<u8>, String> {
        use windows_sys::Win32::Networking::WinHttp::*;
        struct H(*mut core::ffi::c_void);
        impl Drop for H {
            fn drop(&mut self) {
                if !self.0.is_null() {
                    unsafe { WinHttpCloseHandle(self.0) };
                }
            }
        }
        let err = |what: &str| format!("{what} failed ({})", std::io::Error::last_os_error());
        unsafe {
            let agent = w(&format!("speedo-menyoo/{VERSION}"));
            let s = H(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0));
            if s.0.is_null() {
                return Err(err("WinHttpOpen"));
            }
            WinHttpSetTimeouts(s.0, 15_000, 15_000, 15_000, 30_000);
            let hw = w(host);
            let c = H(WinHttpConnect(s.0, hw.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0));
            if c.0.is_null() {
                return Err(err("WinHttpConnect"));
            }
            let (verb, pw) = (w("GET"), w(path));
            let r = H(WinHttpOpenRequest(c.0, verb.as_ptr(), pw.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), WINHTTP_FLAG_SECURE));
            if r.0.is_null() {
                return Err(err("WinHttpOpenRequest"));
            }
            let headers: Vec<u16> = format!("Accept: {accept}\r\n").encode_utf16().collect();
            if WinHttpSendRequest(r.0, headers.as_ptr(), headers.len() as u32, std::ptr::null(), 0, 0, 0) == 0 {
                return Err(err(&format!("request to {host}")));
            }
            if WinHttpReceiveResponse(r.0, std::ptr::null_mut()) == 0 {
                return Err(err(&format!("response from {host}")));
            }
            let mut status: u32 = 0;
            let mut len = 4u32;
            if WinHttpQueryHeaders(
                r.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                std::ptr::null(),
                &mut status as *mut u32 as *mut core::ffi::c_void,
                &mut len,
                std::ptr::null_mut(),
            ) == 0
            {
                return Err(err(&format!("status from {host}")));
            }
            if status != 200 {
                return Err(format!("{host} answered HTTP {status}"));
            }
            let mut out = Vec::new();
            let mut buf = vec![0u8; 64 << 10];
            loop {
                if quit() {
                    return Err("stopping".into());
                }
                let mut n = 0u32;
                if WinHttpReadData(r.0, buf.as_mut_ptr() as *mut core::ffi::c_void, buf.len() as u32, &mut n) == 0 {
                    return Err(err(&format!("reading from {host}")));
                }
                if n == 0 {
                    break;
                }
                out.extend_from_slice(&buf[..n as usize]);
                if out.len() > max {
                    return Err(format!("{host} sent more than {max} bytes"));
                }
            }
            Ok(out)
        }
    }

    /// Every function the DLL imports exists here (a DLL whose imports don't resolve wouldn't load, and a DLL that
    /// doesn't load can't roll itself back). Each imported DLL is the one already loaded in the game, else System32's.
    pub(super) fn imports_resolve(data: &[u8]) -> Result<(), String> {
        use windows_sys::Win32::Foundation::FreeLibrary;
        use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
        let bad = || "malformed import table".to_string();
        let u16_at = |o: usize| data.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
        let u32_at = |o: usize| data.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let u64_at = |o: usize| data.get(o..o + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
        let pe = u32_at(0x3c).ok_or_else(bad)? as usize;
        let nsec = u16_at(pe + 6).ok_or_else(bad)? as usize;
        let opt = pe + 24;
        let opt_size = u16_at(pe + 20).ok_or_else(bad)? as usize;
        if opt_size < 128 || u32_at(opt + 108).ok_or_else(bad)? < 2 || nsec == 0 {
            return Err(bad());
        }
        let sec = opt + opt_size;
        if data.get(sec..sec + 40 * nsec).is_none() {
            return Err(bad());
        }
        let rva_off = |rva: u32| -> Option<usize> {
            (0..nsec).find_map(|i| {
                let s = sec + 40 * i;
                let (va, vsize, raw, rsize) = (u32_at(s + 12)?, u32_at(s + 8)?, u32_at(s + 20)?, u32_at(s + 16)?);
                if rva < va || rva - va >= vsize.max(rsize) || rva - va >= rsize {
                    return None;
                }
                raw.checked_add(rva - va).map(|o| o as usize)
            })
        };
        let cstr = |off: usize| -> Option<&str> {
            let s = data.get(off..)?;
            let n = s.iter().take(512).position(|&b| b == 0)?;
            std::str::from_utf8(&s[..n]).ok().filter(|t| !t.is_empty() && t.is_ascii())
        };
        let imp = u32_at(opt + 120).ok_or_else(bad)?; // data directory 1 (imports) of a PE32+ optional header
        if imp == 0 {
            return Ok(());
        }
        let imp = rva_off(imp).ok_or_else(bad)?;
        for k in 0..1024 {
            let d = imp + 20 * k;
            let (oft, name, ft) = (u32_at(d).ok_or_else(bad)?, u32_at(d + 12).ok_or_else(bad)?, u32_at(d + 16).ok_or_else(bad)?);
            if oft == 0 && name == 0 && ft == 0 {
                return Ok(());
            }
            if ft == 0 {
                return Err(bad());
            }
            let dll = rva_off(name).and_then(cstr).ok_or_else(bad)?;
            // only bare module names, never a path supplied by the download
            if dll.bytes().any(|b| matches!(b, b'/' | b'\\' | b':')) || dll == "." || dll == ".." {
                return Err(bad());
            }
            let wd = w(dll);
            let here = unsafe { GetModuleHandleW(wd.as_ptr()) };
            let h = if here.is_null() { unsafe { LoadLibraryExW(wd.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) } } else { here };
            if h.is_null() {
                return Err(format!("it needs {dll}, which this PC does not have"));
            }
            let mut res = Err(bad()); // success needs a terminating zero thunk
            match rva_off(if oft != 0 { oft } else { ft }).ok_or_else(bad) {
                Err(e) => res = Err(e),
                Ok(t) => {
                    for j in 0..65536 {
                        let Some(v) = u64_at(t + 8 * j) else {
                            res = Err(bad());
                            break;
                        };
                        if v == 0 {
                            res = Ok(());
                            break;
                        }
                        let (p, what) = if v & (1 << 63) != 0 {
                            if v & 0x7fff_ffff_ffff_0000 != 0 {
                                res = Err(bad());
                                break;
                            }
                            (unsafe { GetProcAddress(h, (v & 0xffff) as usize as *const u8) }, format!("#{}", v & 0xffff))
                        } else {
                            if v > 0x7fff_ffff {
                                res = Err(bad());
                                break;
                            }
                            let Some(n) = rva_off(v as u32 + 2).and_then(cstr) else {
                                res = Err(bad());
                                break;
                            };
                            let c: Vec<u8> = n.bytes().chain(Some(0)).collect();
                            (unsafe { GetProcAddress(h, c.as_ptr()) }, n.to_string())
                        };
                        if p.is_none() {
                            res = Err(format!("it needs {dll}!{what}, which this PC's Windows does not have"));
                            break;
                        }
                    }
                }
            }
            if here.is_null() {
                unsafe { FreeLibrary(h) };
            }
            res?;
        }
        Err(bad())
    }

    /// The `ask` box: Yes = update. Shown by a helper process (rundll32 running `speedo_box` of this DLL) rather than
    /// in the game's process, so it can't disturb the game's window. 0 / No when it can't be shown.
    pub(super) fn ask(me: &Path, text: &str) -> bool {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONQUESTION, MB_YESNO};
        if !me.is_file() {
            return false;
        }
        let hex: String = text.bytes().map(|b| format!("{b:02x}")).collect();
        let rundll = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("System32").join("rundll32.exe");
        let args = format!("\"{}\",speedo_box {} {} {hex}", me.display(), std::process::id(), MB_YESNO | MB_ICONQUESTION);
        let Ok(mut child) = Command::new(&rundll).raw_arg(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
            return false;
        };
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(child.id()) };
        loop {
            match child.try_wait() {
                Ok(Some(st)) => return st.code().unwrap_or(0) == IDYES,
                Ok(None) => {}
                Err(_) => return false,
            }
            if quit() {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// rundll32 entry for the ask box (see sys::ask): `<game pid> <style> <text as hex UTF-8>`. Exits with the button
/// pressed, or 0 when the game ends first.
#[cfg(windows)]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn speedo_box(_hwnd: usize, _hinst: usize, cmd: *const u8, _show: i32) {
    use windows_sys::Win32::System::Threading::{ExitProcess, OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_SETFOREGROUND, MB_TOPMOST};
    if cmd.is_null() {
        return;
    }
    let line = unsafe { std::ffi::CStr::from_ptr(cmd as *const std::ffi::c_char) }.to_string_lossy().into_owned();
    let mut it = line.split_whitespace();
    let pid = it.next().and_then(|s| s.parse::<u32>().ok());
    let style = it.next().and_then(|s| s.parse::<u32>().ok());
    let text = it.next().and_then(|s| {
        if s.len() % 2 != 0 {
            return None;
        }
        let b = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect::<Option<Vec<u8>>>()?;
        String::from_utf8(b).ok()
    });
    let (Some(pid), Some(style), Some(text)) = (pid, style, text) else { return };
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() {
            ExitProcess(0); // the game is gone already
        }
        let h = h as usize;
        if std::thread::Builder::new()
            .spawn(move || unsafe {
                WaitForSingleObject(h as _, INFINITE);
                ExitProcess(0);
            })
            .is_err()
        {
            ExitProcess(0);
        }
        let w = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let (t, c) = (w(&text), w("Speedometer for Menyoo"));
        let r = MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), style | MB_TOPMOST | MB_SETFOREGROUND);
        ExitProcess(r as u32);
    }
}

#[cfg(not(windows))]
mod sys {
    use std::path::{Path, PathBuf};
    pub(super) fn our_path() -> Option<PathBuf> {
        None
    }
    pub(super) fn http_get(_: &str, _: &str, _: &str, _: usize) -> Result<Vec<u8>, String> {
        Err("not on Windows".into())
    }
    pub(super) fn imports_resolve(_: &[u8]) -> Result<(), String> {
        Ok(())
    }
    pub(super) fn ask(_: &Path, _: &str) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel_json(tag: &str, url_tag: &str, digest: &str, pre: bool) -> String {
        format!(
            r#"{{"tag_name":"{tag}","draft":false,"prerelease":{pre},"assets":[
                {{"name":"SpeedoMenyoo.zip","browser_download_url":"https://github.com/Fantastic-Dave/speedo-menyoo/releases/download/{tag}/SpeedoMenyoo.zip","size":5,"digest":"sha256:{d}"}},
                {{"name":"speedo_menyoo.dll","browser_download_url":"https://github.com/Fantastic-Dave/speedo-menyoo/releases/download/{url_tag}/speedo_menyoo.dll","size":1234,"digest":"{digest}"}}]}}"#,
            d = "0".repeat(64)
        )
    }

    #[test]
    fn versions() {
        assert!(newer("v2.8.0", "2.7.0"));
        assert!(newer("v2.10.0", "2.9.3"));
        assert!(!newer("v2.7.0", "2.7.0"));
        assert!(!newer("v2.6.9", "2.7.0"));
        assert!(!newer("latest", "2.7.0"));
        assert_eq!(parse_version("v1.2"), None);
    }

    #[test]
    fn release_parsing() {
        let d = format!("sha256:{}", "Ab".repeat(32));
        let r = parse_release(rel_json("v2.8.0", "v2.8.0", &d, false).as_bytes()).unwrap().unwrap();
        assert_eq!(r.tag, "v2.8.0");
        assert_eq!(r.size, 1234);
        assert_eq!(r.path, "/Fantastic-Dave/speedo-menyoo/releases/download/v2.8.0/speedo_menyoo.dll");
        assert_eq!(r.sha256, "ab".repeat(32));
        // asset from another tag / host is refused
        assert!(parse_release(rel_json("v2.8.0", "v2.7.0", &d, false).as_bytes()).is_err());
        // no digest is refused
        assert!(parse_release(rel_json("v2.8.0", "v2.8.0", "", false).as_bytes()).is_err());
        // pre-releases are not taken
        assert_eq!(parse_release(rel_json("v2.8.0", "v2.8.0", &d, true).as_bytes()).unwrap(), None);
    }

    #[test]
    fn verify_checks_size_hash_and_pe() {
        let mut dll = vec![0u8; 0x200];
        dll[0] = b'M';
        dll[1] = b'Z';
        dll[0x3c] = 0x80;
        dll[0x80..0x84].copy_from_slice(b"PE\0\0");
        dll[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        dll[0x96..0x98].copy_from_slice(&0x2022u16.to_le_bytes());
        dll[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
        let sha = format!("{:x}", Sha256::digest(&dll));
        let rel = Release { tag: "v9.0.0".into(), path: String::new(), size: dll.len() as u64, sha256: sha };
        assert!(verify(&rel, &dll).is_ok());
        let mut tampered = dll.clone();
        tampered[0x100] = 1;
        assert!(verify(&rel, &tampered).is_err());
        let mut exe = dll.clone();
        exe[0x96..0x98].copy_from_slice(&0x0022u16.to_le_bytes());
        let rel2 = Release { sha256: format!("{:x}", Sha256::digest(&exe)), ..rel.clone() };
        assert!(verify(&rel2, &exe).unwrap_err().contains("x64 DLL"));
    }

    #[test]
    fn state_round_trip_and_install_rollback() {
        let dir = std::env::temp_dir().join(format!("speedo-upd-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let me = dir.join("speedo_menyoo.dll");
        std::fs::write(&me, b"old build").unwrap();

        install(&dir, &me, "v9.0.0", b"new build").unwrap();
        assert_eq!(std::fs::read(&me).unwrap(), b"new build");
        assert_eq!(std::fs::read(aside(&me, "old")).unwrap(), b"old build");
        let st = State::read(&dir).unwrap();
        assert_eq!(st.installed.as_deref(), Some("v9.0.0"));
        // a second install while one is pending is refused
        assert!(install(&dir, &me, "v9.1.0", b"x").is_err());

        let st = pending(&dir, &me, "9.0.0").unwrap();
        assert!(roll_back(&dir, &me, st, "test"));
        assert_eq!(std::fs::read(&me).unwrap(), b"old build");
        let st = State::read(&dir).unwrap();
        assert_eq!(st, State { installed: None, boots: 0, skip: Some("v9.0.0".into()) });
        assert_eq!(State::parse(&st.text()), st);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
