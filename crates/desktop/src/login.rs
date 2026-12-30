//! Logging in: opens HoYoLAB in a browser window of its own, and when the user has closed it takes
//! the login cookies from that window's profile. Google refuses to log in inside embedded web views
//! and in browsers under remote control, so the window is an ordinary one; only afterwards is the
//! browser started again, unseen and with remote control, to read the cookies. The profile is made
//! for this and then deleted; the user's own browser profile is never read.

use crate::system::tr;
use resinote_core::cookie::Cookies;
use serde_json::{Value, json};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tungstenite::{Message, WebSocket};

/// Long enough for a password manager and two factors
const PATIENCE: Duration = Duration::from_secs(15 * 60);

#[cfg(windows)]
fn browser() -> Option<PathBuf> {
    let places = [
        r"Google\Chrome\Application\chrome.exe",
        r"Microsoft\Edge\Application\msedge.exe",
        r"BraveSoftware\Brave-Browser\Application\brave.exe",
    ];
    let roots = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].map(std::env::var_os);
    places.iter().flat_map(|p| roots.iter().flatten().map(move |r| Path::new(r).join(p))).find(|p| p.is_file())
}

#[cfg(target_os = "macos")]
fn browser() -> Option<PathBuf> {
    let names = ["Google Chrome", "Chromium", "Microsoft Edge", "Brave Browser", "Vivaldi"];
    let roots = [Some(PathBuf::from("/Applications")), std::env::home_dir().map(|h| h.join("Applications"))];
    let place = |r: &PathBuf, n: &str| r.join(format!("{n}.app/Contents/MacOS/{n}"));
    names.iter().flat_map(|n| roots.iter().flatten().map(move |r| place(r, n))).find(|p| p.is_file())
}

#[cfg(not(any(windows, target_os = "macos")))]
fn browser() -> Option<PathBuf> {
    let names = [
        "google-chrome-stable",
        "google-chrome",
        "chromium",
        "chromium-browser",
        "brave",
        "brave-browser",
        "microsoft-edge-stable",
        "vivaldi-stable",
    ];
    let path = std::env::var_os("PATH")?;
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    names.iter().flat_map(|n| dirs.iter().map(move |d| d.join(n))).find(|p| p.is_file())
}

/// The browser and its profile; both are gone when this is dropped, however the login went
struct Session {
    child: Child,
    profile: PathBuf,
}

impl Drop for Session {
    fn drop(&mut self) {
        // it was asked to close; its helper processes may still be writing for a moment
        let end = Instant::now() + Duration::from_secs(5);
        while matches!(self.child.try_wait(), Ok(None)) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        for _ in 0..20 {
            match std::fs::remove_dir_all(&self.profile) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(150)),
                _ => return,
            }
        }
        eprintln!("resinote: {} could not be deleted", self.profile.display());
    }
}

struct Remote {
    socket: WebSocket<TcpStream>,
    id: u64,
}

impl Remote {
    /// The browser writes its port and address into the profile once it listens
    fn find(profile: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(profile.join("DevToolsActivePort")).ok()?;
        let (port, path) = text.trim().split_once('\n')?;
        let stream = TcpStream::connect(("127.0.0.1", port.trim().parse().ok()?)).ok()?;
        stream.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
        let (socket, _) = tungstenite::client(format!("ws://127.0.0.1:{}{}", port.trim(), path.trim()), stream).ok()?;
        Some(Remote { socket, id: 0 })
    }

    fn call(&mut self, method: &str, params: Value) -> Option<Value> {
        self.id += 1;
        let text = json!({ "id": self.id, "method": method, "params": params }).to_string();
        self.socket.send(Message::text(text)).ok()?;
        loop {
            if let Message::Text(text) = self.socket.read().ok()? {
                let mut v: Value = serde_json::from_str(&text).ok()?;
                if v["id"] == self.id {
                    return Some(v["result"].take());
                }
            }
        }
    }

    fn cookies(&mut self) -> Option<Option<Cookies>> {
        let all = self.call("Storage.getCookies", json!({}))?;
        let ours: Vec<&Value> = all["cookies"]
            .as_array()?
            .iter()
            .filter(|c| c["domain"].as_str().is_some_and(|d| d == "hoyolab.com" || d.ends_with(".hoyolab.com")))
            .collect();
        Some(Cookies::parse(&json!(ours).to_string()))
    }
}

/// Returns the login, or None if `cancel` was set. `extra` is for the window, in tests
pub fn run(dir: &Path, url: &str, extra: &[&str], cancel: &AtomicBool) -> Result<Option<Cookies>, String> {
    let program = browser().ok_or_else(|| {
        tr(
            "Logging in needs Chrome, Chromium, Edge or Brave. Without one, copy the cookie by hand.",
            "로그인 창을 열려면 Chrome, Chromium, Edge, Brave 중 하나가 필요합니다. 없으면 쿠키를 직접 복사해 주세요.",
        )
        .to_owned()
    })?;
    let profile = dir.join("login-window");
    match std::fs::remove_dir_all(&profile) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
        _ => std::fs::create_dir_all(&profile).map_err(|e| e.to_string())?,
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&profile, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    }
    let start = |args: &[&str]| {
        Command::new(&program)
            .arg(format!("--user-data-dir={}", profile.display()))
            // both runs must be able to read the profile, whichever keyring there is
            .args(["--password-store=basic", "--use-mock-keychain", "--no-first-run", "--no-default-browser-check"])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())
    };
    let window = start(&[extra, &["--new-window", url]].concat())?;
    let mut session = Session { child: window, profile: profile.clone() };
    let end = Instant::now() + PATIENCE;
    while matches!(session.child.try_wait(), Ok(None)) {
        if cancel.load(Ordering::Relaxed) || Instant::now() > end {
            let _ = session.child.kill();
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(300));
    }

    let _ = std::fs::remove_file(profile.join("DevToolsActivePort"));
    // a free port, on this computer only, for the second or two this takes
    session.child = start(&["--headless=new", "--remote-debugging-port=0", "--restore-last-session", "about:blank"])?;
    let end = Instant::now() + Duration::from_secs(20);
    let mut remote = loop {
        match Remote::find(&profile) {
            Some(r) => break r,
            None if Instant::now() > end => {
                let _ = session.child.kill();
                return Err(tr("The browser does not answer.", "브라우저가 응답하지 않습니다.").into());
            }
            None => std::thread::sleep(Duration::from_millis(100)),
        }
    };
    let found = remote.cookies();
    remote.call("Browser.close", json!({}));
    found.flatten().map(Some).ok_or_else(|| {
        tr(
            "No login was found. Wait until HoYoLAB shows your profile before you close the browser.",
            "로그인이 확인되지 않았습니다. HoYoLAB에 내 프로필이 보인 뒤에 브라우저를 닫아 주세요.",
        )
        .into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page cannot set these, so the test puts them in as the login would
    #[test]
    #[ignore = "opens a browser"]
    fn takes_the_login_and_leaves_nothing() {
        let dir = std::env::temp_dir().join(format!("resinote-login-{}", std::process::id()));
        let profile = dir.join("login-window");
        let setter = std::thread::spawn(move || {
            let mut r = loop {
                std::thread::sleep(Duration::from_millis(100));
                if let Some(r) = Remote::find(&profile) {
                    break r;
                }
            };
            let c = |n: &str, d: &str| json!({"name": n, "value": format!("{n}-x"), "domain": d, "path": "/", "httpOnly": true, "secure": true, "expires": 4_000_000_000u32});
            let names = ["ltoken_v2", "ltuid_v2", "cookie_token_v2", "account_id_v2"];
            let mut all: Vec<Value> = names.iter().map(|n| c(n, ".hoyolab.com")).collect();
            all.push(c("ltmid_v2", ".nothoyolab.com"));
            r.call("Storage.setCookies", json!({ "cookies": all })).unwrap();
            // the user closes the window
            r.call("Browser.close", json!({}));
        });
        let got = run(&dir, "about:blank", &["--headless=new", "--remote-debugging-port=0"], &AtomicBool::new(false)).unwrap().unwrap();
        setter.join().unwrap();
        assert_eq!(
            got.header(),
            "account_id_v2=account_id_v2-x; cookie_token_v2=cookie_token_v2-x; ltoken_v2=ltoken_v2-x; ltuid_v2=ltuid_v2-x"
        );
        assert!(!dir.join("login-window").exists());
        // and giving up ends the browser too
        assert!(run(&dir, "about:blank", &["--headless=new", "--remote-debugging-port=0"], &AtomicBool::new(true)).unwrap().is_none());
        assert!(!dir.join("login-window").exists());
        std::fs::remove_dir(dir).unwrap();
    }
}
