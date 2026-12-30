//! What the desktop provides: a place for the login, notifications, files, and starting by itself.

use resinote_core::cookie::Cookies;
use resinote_core::lang::Lang;
use resinote_core::worker::Platform;
use std::path::PathBuf;
use std::sync::LazyLock;

static LANG: LazyLock<Lang> = LazyLock::new(|| Lang::of(&sys_locale::get_locale().unwrap_or_default()));

pub fn tr(en: &'static str, ko: &'static str) -> &'static str {
    LANG.tr(en, ko)
}

/// RESINOTE_DIR puts it elsewhere, to try things out
pub fn dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("RESINOTE_DIR") {
        return dir.into();
    }
    let dirs = directories::ProjectDirs::from("com", "typhoonplay", "resinote").expect("no home directory");
    dirs.data_local_dir().to_owned()
}

fn entry() -> keyring::Result<keyring::Entry> {
    keyring::Entry::new("resinote", "hoyolab")
}

pub fn save_login(cookies: &Cookies) -> Result<(), String> {
    entry().and_then(|e| e.set_password(&cookies.header())).map_err(|e| e.to_string())
}

pub fn forget_login() -> Result<(), String> {
    match entry().and_then(|e| e.delete_credential()) {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

pub struct Desktop;

impl Platform for Desktop {
    fn cookies(&self) -> Result<Option<Cookies>, String> {
        if std::env::var_os("RESINOTE_DIR").is_some() {
            return Ok(None); // trying things out does not touch the real login
        }
        match entry().and_then(|e| e.get_password()) {
            Ok(text) => Ok(Cookies::parse(&text)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(format!("{}: {e}", tr("The keyring cannot be read", "키링을 읽을 수 없습니다"))),
        }
    }

    fn notify(&self, title: &str, body: &str) {
        if let Err(e) = notify_rust::Notification::new().appname("resinote").summary(title).body(body).show() {
            eprintln!("resinote: notification: {e}");
        }
    }

    fn lang(&self) -> Lang {
        *LANG
    }
}

/// Starts the background program, which waits for its turn while the window is open
pub fn start_background() -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let mut c = Command::new(std::env::current_exe()?);
    c.arg("--background").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    c.spawn().map(drop)
}

#[cfg(target_os = "macos")]
pub fn autostart(on: bool) -> std::io::Result<()> {
    let dirs = directories::BaseDirs::new().ok_or_else(|| std::io::Error::other("no home directory"))?;
    let file = dirs.home_dir().join("Library/LaunchAgents/com.typhoonplay.resinote.plist");
    if on {
        let exe = std::env::current_exe()?;
        // where macOS runs a downloaded app that was not moved; the place is gone after a restart
        if exe.components().any(|c| c.as_os_str() == "AppTranslocation") || exe.starts_with("/Volumes") {
            return Err(std::io::Error::other(tr(
                "Move resinote to the Applications folder and open it from there.",
                "resinote를 응용 프로그램 폴더로 옮긴 뒤 거기에서 열어 주세요.",
            )));
        }
        let exe = exe.display().to_string().replace('&', "&amp;").replace('<', "&lt;");
        std::fs::create_dir_all(file.parent().unwrap())?;
        let text = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key><string>com.typhoonplay.resinote</string>
    <key>ProgramArguments</key><array><string>{exe}</string><string>--background</string></array>
    <key>RunAtLoad</key><true/>
</dict>
</plist>
"#
        );
        std::fs::write(file, text)
    } else {
        match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn autostart(on: bool) -> std::io::Result<()> {
    let dirs = directories::BaseDirs::new().ok_or_else(|| std::io::Error::other("no home directory"))?;
    let file = dirs.config_dir().join("autostart/resinote.desktop");
    if on {
        std::fs::create_dir_all(file.parent().unwrap())?;
        let exe = std::env::current_exe()?;
        let text = format!(
            "[Desktop Entry]\nType=Application\nName=resinote\nExec=\"{}\" --background\nNoDisplay=true\n",
            exe.display()
        );
        std::fs::write(file, text)
    } else {
        match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(windows)]
pub fn autostart(on: bool) -> std::io::Result<()> {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let (run, _) = user.create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
    if on {
        run.set_value("resinote", &format!("\"{}\" --background", std::env::current_exe()?.display()))
    } else {
        match run.delete_value("resinote") {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}
