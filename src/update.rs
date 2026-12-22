//! Looks for a newer FPVI on GitHub and, when asked or allowed to, installs it.
//!
//! Every release carries `update.txt` (made by `tools/release.py`): the version, and name, SHA-256 and
//! size of the two files. Only files that differ are fetched, over HTTPS, and nothing on disk is
//! touched before all of them arrived complete and with the right hash. ViceHook runs plugins from
//! copies, so `FPVI.asi` can be replaced while the game runs; `libfpv.dll` is in use and is renamed out
//! of the way. The new version starts with the next start of the game.

use crate::log;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const SOURCE: &str = "https://github.com/abelbrata/fpvi/releases";

/// `update.mode` in fpvi.ini, and its names in the menu.
pub const MODES: [&str; 3] = ["off", "ask", "auto"];
pub const MODE_NAMES: [&str; 3] = ["Off", "Tell me", "Automatic"];
pub const OFF: i32 = 0;
pub const AUTO: i32 = 2;

/// What the menu shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    Idle,
    Checking,
    Current,
    Found,
    Loading,
    /// Installed; the game has to be started again.
    Ready,
    Failed,
}
pub const STATE_NAMES: [&str; 7] = ["Check", "Checking", "Up to date", "Install", "Loading", "Restart game", "Try again"];

static STATE: AtomicU8 = AtomicU8::new(0);
static STOP: AtomicBool = AtomicBool::new(false);
static NEWS: Mutex<Option<String>> = Mutex::new(None);
static WORKER: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static ASI: OnceLock<PathBuf> = OnceLock::new();

pub fn state() -> i32 {
    STATE.load(Ordering::Relaxed) as i32
}
fn set(s: State) {
    STATE.store(s as u8, Ordering::Relaxed);
}
pub fn has_news() -> bool {
    NEWS.try_lock().is_ok_and(|n| n.is_some())
}
/// Something to tell the player, once.
pub fn news() -> Option<String> {
    NEWS.try_lock().ok()?.take()
}
fn tell(s: String) {
    log!("update: {s}");
    *NEWS.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("FPVI: {s}"));
}

/// At the start of the mod. `asi` is where ViceHook found it.
pub fn start(asi: PathBuf, mode: i32) {
    let _ = std::fs::remove_file(lib_of(&asi).with_extension("dll.old"));
    let _ = ASI.set(asi);
    if mode != OFF {
        spawn(mode == AUTO, false);
    }
}

/// Enter on the menu's row: look, or install what was found.
pub fn pressed() {
    let s = state();
    if s == State::Found as i32 {
        spawn(true, true);
    } else if ![State::Checking, State::Loading, State::Ready].map(|x| x as i32).contains(&s) {
        spawn(false, true);
    }
}

/// Before the DLL is unloaded: no thread may be left in it.
pub fn stop() {
    STOP.store(true, Ordering::Relaxed);
    if let Some(t) = WORKER.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = t.join();
    }
}

fn spawn(install: bool, asked: bool) {
    let Some(asi) = ASI.get().cloned() else { return };
    let mut w = WORKER.lock().unwrap_or_else(|e| e.into_inner());
    if w.as_ref().is_some_and(|t| !t.is_finished()) {
        return;
    }
    set(State::Checking);
    *w = std::thread::Builder::new().name("fpvi update".into()).spawn(move || match run(SOURCE, &asi, VERSION, install) {
        Ok(Found::Nothing) => {
            set(State::Current);
            log!("update: {VERSION} is the newest version");
        }
        Ok(Found::Newer(v)) => {
            set(State::Found);
            tell(format!("version {v} is available. Menu, SETUP, Update"));
        }
        Ok(Found::Installed(v)) => {
            set(State::Ready);
            tell(format!("version {v} is installed. Restart the game to use it"));
        }
        Err(e) => {
            set(State::Failed);
            log!("update: {e}");
            if asked {
                tell("the update did not work, see fpvi.log. Your version is unchanged".into());
            }
        }
    }).ok();
}

#[derive(Debug, PartialEq)]
enum Found {
    Nothing,
    Newer(String),
    Installed(String),
}

fn lib_of(asi: &Path) -> PathBuf {
    asi.with_extension("").join("libfpv.dll")
}

/// Checks `source`, and installs what is newer than `have` if `install` is set.
fn run(source: &str, asi: &Path, have: &str, install: bool) -> Result<Found, String> {
    let text = fetch(&format!("{source}/latest/download/update.txt"), 16 << 10)?;
    let m = Manifest::parse(&String::from_utf8_lossy(&text)).ok_or("update.txt cannot be read")?;
    if number(&m.version) <= number(have) {
        return Ok(Found::Nothing);
    }
    let changed: Vec<(&FileInfo, PathBuf)> = m.files.iter().map(|f| (f, if f.name == "FPVI.asi" { asi.to_path_buf() } else { lib_of(asi) }))
        .filter(|(f, to)| std::fs::read(to).ok().and_then(|b| sha256(&b)) != Some(f.sha)).collect();
    if changed.is_empty() {
        return Ok(Found::Installed(m.version)); // since the last start of the game
    }
    if !install {
        return Ok(Found::Newer(m.version));
    }
    set(State::Loading);
    let mut ready = Vec::new();
    for (f, to) in changed {
        let data = fetch(&format!("{source}/download/v{}/{}", m.version, f.name), f.size)?;
        if data.len() != f.size || sha256(&data) != Some(f.sha) {
            return Err(format!("{} did not arrive intact", f.name));
        }
        let new = to.with_extension("new");
        std::fs::write(&new, &data).map_err(|e| format!("cannot write {}: {e}", new.display()))?;
        ready.push((new, to));
    }
    if STOP.load(Ordering::Relaxed) {
        return Err("stopped".into());
    }
    // The engine first: the plugin is what makes it a new version. If the second fails the first goes back.
    ready.sort_by_key(|(_, to)| to == asi);
    let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (new, to) in &ready {
        match swap(new, to) {
            Ok(old) => done.push((old, to.clone())),
            Err(e) => {
                for (old, to) in done.iter().rev() {
                    let _ = std::fs::remove_file(to);
                    let _ = std::fs::rename(old, to);
                }
                ready.iter().for_each(|(new, _)| drop(std::fs::remove_file(new)));
                return Err(format!("cannot replace {}: {e}", to.display()));
            }
        }
    }
    // One that is in use goes at the next start.
    done.iter().for_each(|(old, _)| drop(std::fs::remove_file(old)));
    Ok(Found::Installed(m.version))
}

/// Puts `new` in the place of `to`, which may be loaded, and returns where the old file went.
fn swap(new: &Path, to: &Path) -> std::io::Result<PathBuf> {
    let old = to.with_extension(format!("{}.old", to.extension().and_then(|e| e.to_str()).unwrap_or("")));
    let _ = std::fs::remove_file(&old);
    let had = to.exists();
    if had {
        std::fs::rename(to, &old)?;
    }
    std::fs::rename(new, to).inspect_err(|_| {
        if had {
            let _ = std::fs::rename(&old, to);
        }
    })?;
    Ok(old)
}

struct FileInfo {
    name: &'static str,
    sha: [u8; 32],
    size: usize,
}
struct Manifest {
    version: String,
    files: Vec<FileInfo>,
}

fn number(v: &str) -> Option<[u32; 3]> {
    let p: Vec<u32> = v.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    p.try_into().ok()
}

impl Manifest {
    /// `version = 1.2.0`, then `file = NAME SHA256 SIZE` for exactly the two known files.
    fn parse(text: &str) -> Option<Manifest> {
        let mut m = Manifest { version: String::new(), files: Vec::new() };
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            match k.trim() {
                "version" => m.version = v.trim().to_string(),
                "file" => {
                    let p: Vec<&str> = v.split_whitespace().collect();
                    let [name, sha, size] = p[..] else { return None };
                    let name = ["FPVI.asi", "libfpv.dll"].into_iter().find(|n| *n == name)?;
                    let size: usize = size.parse().ok().filter(|s| (1..=64 << 20).contains(s))?;
                    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) || m.files.iter().any(|f| f.name == name) {
                        return None;
                    }
                    let mut b = [0u8; 32];
                    for (i, x) in b.iter_mut().enumerate() {
                        *x = u8::from_str_radix(&sha[i * 2..i * 2 + 2], 16).ok()?;
                    }
                    m.files.push(FileInfo { name, sha: b, size });
                }
                _ => {}
            }
        }
        (number(&m.version).is_some() && m.files.len() == 2).then_some(m)
    }
}

fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    let r = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    (r == 0).then_some(out)
}

/// A WinHTTP handle that closes itself.
struct Net(*mut std::ffi::c_void);
impl Net {
    fn new(p: *mut std::ffi::c_void, what: &str) -> Result<Net, String> {
        if p.is_null() { Err(format!("{what}: {}", std::io::Error::last_os_error())) } else { Ok(Net(p)) }
    }
}
impl Drop for Net {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Fetches a page of at most `cap` bytes. Follows redirects, but never from HTTPS to HTTP.
fn fetch(url: &str, cap: usize) -> Result<Vec<u8>, String> {
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() };
    let (secure, rest) = match url.split_once("://") {
        Some(("https", r)) => (true, r),
        Some(("http", r)) => (false, r),
        _ => return Err("bad address".into()),
    };
    let (host, path) = rest.split_once('/').ok_or("bad address")?;
    let (host, port) = match host.split_once(':') {
        Some((h, p)) => (h, p.parse().map_err(|_| "bad port")?),
        None => (host, if secure { 443 } else { 80 }),
    };
    let fail = |what: &str| format!("{what}: {}", std::io::Error::last_os_error());
    unsafe {
        let agent = wide(&format!("FPVI/{VERSION}"));
        let session = Net::new(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0), "network")?;
        WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 5000);
        let conn = Net::new(WinHttpConnect(session.0, wide(host).as_ptr(), port, 0), "connect")?;
        let req = Net::new(
            WinHttpOpenRequest(conn.0, wide("GET").as_ptr(), wide(&format!("/{path}")).as_ptr(), null(), null(), null(), if secure { WINHTTP_FLAG_SECURE } else { 0 }),
            "request",
        )?;
        if WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(req.0, null_mut()) == 0 {
            return Err(fail("no answer"));
        }
        let (mut status, mut len) = (0u32, 4u32);
        WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), (&raw mut status).cast(), &mut len, null_mut());
        if status != 200 {
            return Err(format!("the server answered {status}"));
        }
        let mut out = Vec::new();
        let mut buf = vec![0u8; 64 << 10];
        loop {
            if STOP.load(Ordering::Relaxed) {
                return Err("stopped".into());
            }
            let mut n = 0;
            if WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0 {
                return Err(fail("the download broke off"));
            }
            if n == 0 {
                return Ok(out);
            }
            out.extend_from_slice(&buf[..n as usize]);
            if out.len() > cap {
                return Err("larger than announced".into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn hex(b: &[u8]) -> String {
        sha256(b).unwrap().iter().map(|x| format!("{x:02x}")).collect()
    }

    /// Serves these pages on this PC until the test program ends. The manifest comes by a redirect, as on GitHub.
    fn serve(pages: Vec<(String, Vec<u8>)>) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || for s in l.incoming() {
            let mut s = s.unwrap();
            let mut b = [0u8; 4096];
            let n = s.read(&mut b).unwrap_or(0);
            let path = String::from_utf8_lossy(&b[..n]).split(' ').nth(1).unwrap_or("").to_string();
            let _ = if path == "/latest/download/update.txt" {
                s.write_all(b"HTTP/1.1 302 Found\r\nLocation: /update.txt\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            } else if let Some((_, d)) = pages.iter().find(|p| p.0 == path) {
                s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", d.len()).as_bytes()).and_then(|_| s.write_all(d))
            } else {
                s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            };
        });
        at
    }

    fn release(version: &str, asi: &[u8], lib: &[u8], sent_lib: &[u8]) -> String {
        let text = format!("version = {version}\nfile = FPVI.asi {} {}\nfile = libfpv.dll {} {}\n", hex(asi), asi.len(), hex(lib), lib.len());
        serve(vec![("/update.txt".into(), text.into()), (format!("/download/v{version}/FPVI.asi"), asi.into()), (format!("/download/v{version}/libfpv.dll"), sent_lib.into())])
    }

    fn installed(name: &str, lib: &[u8]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fpvi-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("FPVI")).unwrap();
        std::fs::write(d.join("FPVI.asi"), b"old plugin").unwrap();
        std::fs::write(d.join("FPVI/libfpv.dll"), lib).unwrap();
        std::fs::write(d.join("FPVI/fpvi.ini"), b"mine").unwrap();
        d.join("FPVI.asi")
    }

    #[test]
    fn a_new_version_is_found_and_installed_over_a_loaded_dll() {
        let sys = std::fs::read(r"C:\Windows\System32\version.dll").unwrap();
        let asi = installed("full", &sys);
        let lib = lib_of(&asi);
        let w: Vec<u16> = lib.to_str().unwrap().encode_utf16().chain(Some(0)).collect();
        assert!(!unsafe { windows_sys::Win32::System::LibraryLoader::LoadLibraryW(w.as_ptr()) }.is_null());
        assert!(std::fs::write(&lib, b"x").is_err(), "a loaded DLL cannot be overwritten");

        let new = vec![7u8; 300_000];
        let at = release("9.10.0", b"new plugin", &new, &new);
        assert_eq!(run(&at, &asi, "9.9.0", false), Ok(Found::Newer("9.10.0".into())));
        assert_eq!(std::fs::read(&asi).unwrap(), b"old plugin");
        assert_eq!(run(&at, &asi, "9.9.0", true), Ok(Found::Installed("9.10.0".into())));
        assert_eq!((std::fs::read(&asi).unwrap(), std::fs::read(&lib).unwrap()), (b"new plugin".to_vec(), new));
        assert_eq!(std::fs::read(lib.with_file_name("fpvi.ini")).unwrap(), b"mine");
        // Asked again before the restart; and by the new version itself.
        assert_eq!(run(&at, &asi, "9.9.0", true), Ok(Found::Installed("9.10.0".into())));
        assert_eq!(run(&at, &asi, "9.10.0", true), Ok(Found::Nothing));
        assert_eq!(run(&at, &asi, "10.0.0", true), Ok(Found::Nothing));
    }

    #[test]
    fn a_damaged_or_missing_download_changes_nothing() {
        let asi = installed("bad", b"old engine");
        for at in [release("9.9.9", b"new plugin", b"new engine", b"bad engine"), release("9.9.9", b"new plugin", b"new engine", b"new engine and more"), serve(vec![])] {
            assert!(run(&at, &asi, "1.0.0", true).is_err());
            assert_eq!((std::fs::read(&asi).unwrap(), std::fs::read(lib_of(&asi)).unwrap()), (b"old plugin".to_vec(), b"old engine".to_vec()));
        }
    }

    /// Needs the internet: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn github_answers_over_https() {
        let b = fetch(&format!("{SOURCE}/latest/download/no-such-file"), 100);
        assert_eq!(b, Err("the server answered 404".into()));
        let b = fetch(&format!("{SOURCE}/download/v1.1.0/FPVI-1.1.0.zip.sha256"), 200).unwrap();
        assert!(String::from_utf8_lossy(&b).contains("FPVI-1.1.0.zip"));
    }

    #[test]
    fn only_a_sound_manifest_is_accepted() {
        let h = "ab".repeat(32);
        let ok = format!("version = 1.2.3\nfile = FPVI.asi {h} 10\nfile = libfpv.dll {h} 20\n");
        assert_eq!(Manifest::parse(&ok).unwrap().version, "1.2.3");
        for bad in [ok.replace("1.2.3", "1.2/../3"), ok.replace("libfpv.dll", "..\\evil.dll"), ok.replace("libfpv.dll", "FPVI.asi"), ok.replace(" 20", " 999999999"), ok.replace("ab", "é"), "<html>".into()] {
            assert!(Manifest::parse(&bad).is_none(), "{bad}");
        }
        assert!(number("1.10.0") > number("1.9.9") && number(VERSION).is_some());
        assert_eq!(hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
