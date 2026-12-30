//! resinote's window. It shows state.json and writes config.json; the worker (resinote-core) does
//! the rest, in this process or in the background one.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod login;
mod system;
mod view;

use gpui::{App, Bounds, Context, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use resinote_core::cookie::Cookies;
use resinote_core::state::{self, Config, Prefs, State};
use resinote_core::worker::{Platform, Worker};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use system::{Desktop, tr};

/// Replace with your own page before release
const TIP_PAGE: Option<&str> = option_env!("RESINOTE_TIP_URL");
/// In `Main::copied`, where codes are otherwise
const LOGIN_COPIED: &str = "(login)";
const LOGIN_PAGE: &str = "https://www.hoyolab.com/";
const REDEEM_PAGE: &str = "https://genshin.hoyoverse.com/gift";

/// The three pages
#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Now,
    Codes,
    Settings,
}

struct Main {
    dir: PathBuf,
    config: Config,
    state: State,
    problem: Option<String>,
    tab: Tab,
    /// The code just copied, to say so
    copied: Option<String>,
    /// While the login window is open; true asks it to close
    logging_in: Option<Arc<AtomicBool>>,
}

impl Main {
    fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |m, cx| m.reload(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        let mut main = Main {
            dir: system::dir(),
            config: Config::default(),
            state: State::default(),
            problem: None,
            tab: Tab::Now,
            copied: None,
            logging_in: None,
        };
        #[cfg(debug_assertions)]
        match std::env::var("RESINOTE_TAB").as_deref() {
            Ok("codes") => main.tab = Tab::Codes,
            Ok("settings") => main.tab = Tab::Settings,
            _ => {}
        }
        main.reload(cx);
        main
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        match state::load(&self.dir.join(state::CONFIG)) {
            Ok(c) => self.config = c,
            Err(e) => self.problem = Some(format!("config.json: {e}")),
        }
        match state::load(&self.dir.join(state::STATE)) {
            Ok(s) => self.state = s,
            Err(e) => self.problem = Some(format!("state.json: {e}")),
        }
        cx.notify();
    }

    fn set(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Config)) {
        change(&mut self.config);
        let saved = state::save(&self.dir.join(state::CONFIG), &self.config);
        self.problem = saved.err().map(|e| e.to_string());
        cx.notify();
    }

    /// Changes the settings of the account shown, and of no other
    fn set_prefs(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Prefs)) {
        let uid = self.chosen().map(|r| r.uid.clone());
        self.set(cx, |c| change(c.prefs_mut(uid.as_deref())));
    }

    fn log_in(&mut self, cx: &mut Context<Self>) {
        if self.logging_in.is_some() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.logging_in = Some(cancel.clone());
        self.problem = None;
        let dir = self.dir.clone();
        let done = cx.background_executor().spawn(async move { login::run(&dir, LOGIN_PAGE, &[], &cancel) });
        cx.spawn(async move |this, cx| {
            let result = done.await;
            let _ = this.update(cx, |m, cx| {
                m.logging_in = None;
                match result {
                    Ok(Some(c)) => m.keep_login(system::save_login(&c), cx),
                    Ok(None) => {}
                    Err(e) => m.problem = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn keep_login(&mut self, saved: Result<(), String>, cx: &mut Context<Self>) {
        match saved {
            Ok(()) => self.set(cx, |c| c.login += 1),
            Err(e) => self.problem = Some(e),
        }
    }

    fn paste_login(&mut self, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
        let result = match Cookies::parse(&text) {
            Some(c) => system::save_login(&c),
            None => Err(tr("There is no HoYoLAB login in the clipboard.", "클립보드에 HoYoLAB 로그인 쿠키가 없습니다.").into()),
        };
        self.keep_login(result, cx);
        cx.notify();
    }

    /// For the phone apps, where Google's login does not work
    fn copy_login(&mut self, cx: &mut Context<Self>) {
        match Desktop.cookies() {
            Ok(Some(c)) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(c.header()));
                self.copied = Some(LOGIN_COPIED.into());
            }
            Ok(None) => {}
            Err(e) => self.problem = Some(e),
        }
        cx.notify();
    }

    fn log_out(&mut self, cx: &mut Context<Self>) {
        match system::forget_login() {
            Ok(()) => self.set(cx, |c| c.login += 1),
            Err(e) => self.problem = Some(e),
        }
        cx.notify();
    }

    fn set_background(&mut self, on: bool, cx: &mut Context<Self>) {
        self.set(cx, |c| c.background = on);
        let result = system::autostart(on).and_then(|()| if on { system::start_background() } else { Ok(()) });
        if let Err(e) = result {
            self.problem = Some(e.to_string());
        }
    }
}

#[cfg(target_os = "macos")]
gpui::actions!(resinote, [Quit]);

fn main() {
    // so that notifications carry resinote's name and icon; fails harmlessly outside the .app
    #[cfg(target_os = "macos")]
    let _ = notify_rust::set_application("com.typhoonplay.resinote");
    match std::env::args().nth(1).as_deref() {
        None => {
            std::thread::spawn(|| report(Worker::new(system::dir(), Desktop).run(|_| true)));
            open();
        }
        // ends when the user turns it off in the window
        Some("--background") => report(Worker::new(system::dir(), Desktop).run(|c| c.background)),
        Some(_) => {
            eprintln!("resinote                open the window\nresinote --background   work without it");
            std::process::exit(2);
        }
    }
}

fn report(result: std::io::Result<()>) {
    if let Err(e) = result {
        eprintln!("resinote: {e}");
    }
}

fn open() {
    // on macOS a program otherwise stays open without a window
    gpui_platform::application().with_quit_mode(gpui::QuitMode::LastWindowClosed).run(|cx: &mut App| {
        #[cfg(target_os = "macos")]
        {
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.bind_keys([gpui::KeyBinding::new("cmd-q", Quit, None)]);
            cx.set_menus([gpui::Menu::new("resinote").items([gpui::MenuItem::action(tr("Quit resinote", "resinote 종료"), Quit)])]);
        }
        let fonts = [
            include_bytes!("../fonts/Pretendard-Regular.otf").as_slice(),
            include_bytes!("../fonts/Pretendard-SemiBold.otf").as_slice(),
        ];
        if let Err(e) = cx.text_system().add_fonts(fonts.map(Into::into).into()) {
            eprintln!("resinote: fonts: {e}");
        }
        let bounds = Bounds::centered(None, size(px(860.0), px(820.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions { title: Some("resinote".into()), ..Default::default() }),
                app_id: Some("resinote".into()),
                window_min_size: Some(size(px(420.0), px(400.0))),
                ..Default::default()
            },
            |_, cx| cx.new(Main::new),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
