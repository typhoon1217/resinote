//! The native side of ios/resinote.h, as crates/android is for Kotlin. Swift gives a `Host` that
//! keeps the login and shows notifications; everything else is resinote-core.

use resinote_core::cookie::Cookies;
use resinote_core::lang::Lang;
use resinote_core::state::{self, Config, State};
use resinote_core::worker::{Platform, Worker};
use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::time::Duration;

unsafe extern "C" {
    fn free(p: *mut c_void);
}

#[repr(C)]
pub struct Host {
    context: *const c_void,
    /// 1 and a string from malloc, 0 if there is no login, -1 if it cannot be read
    cookies: extern "C" fn(*const c_void, *mut *mut c_char) -> i32,
    notify: extern "C" fn(*const c_void, *const c_char, *const c_char),
    go: extern "C" fn(*const c_void) -> bool,
    /// As iOS calls the language
    locale: *const c_char,
}

impl Platform for &Host {
    fn cookies(&self) -> Result<Option<Cookies>, String> {
        let mut found = std::ptr::null_mut();
        match (self.cookies)(self.context, &mut found) {
            1 if !found.is_null() => {
                // SAFETY: a string from malloc, given to us
                let text = unsafe {
                    let text = CStr::from_ptr(found).to_string_lossy().into_owned();
                    free(found.cast());
                    text
                };
                Ok(Cookies::parse(&text))
            }
            0 => Ok(None),
            _ => Err(self.lang().tr("The stored login cannot be read", "저장된 로그인 정보를 읽을 수 없습니다").into()),
        }
    }

    fn notify(&self, title: &str, body: &str) {
        if let (Ok(title), Ok(body)) = (CString::new(title), CString::new(body)) {
            (self.notify)(self.context, title.as_ptr(), body.as_ptr());
        }
    }

    fn lang(&self) -> Lang {
        // SAFETY: as `resinote_work` asks
        Lang::of(&unsafe { text(self.locale) }.unwrap_or_default())
    }
}

/// # Safety
/// `s` is null or a C string
unsafe fn text(s: *const c_char) -> Option<String> {
    if s.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(s) }.to_str().ok().map(Into::into)
}

fn answer(s: Option<String>) -> *mut c_char {
    s.and_then(|s| CString::new(s).ok()).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// Does the work on the calling thread while `go` says so; with `seconds`, only what is due and
/// for about so long
///
/// # Safety
/// `dir` and the locale are C strings, and `host` stays valid until this returns
#[unsafe(no_mangle)]
pub unsafe extern "C" fn resinote_work(dir: *const c_char, host: *const Host, seconds: u32) {
    // a panic must not cross into Swift
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let dir = PathBuf::from(unsafe { text(dir) }?);
        let host = unsafe { host.as_ref() }?;
        let worker = Worker::new(dir, host);
        let go = || (host.go)(host.context);
        if seconds > 0 {
            worker.pass(Duration::from_secs(seconds.into()), go).ok()
        } else {
            worker.run(|_| go()).ok()
        }
    }));
}

/// The login in what was pasted or what the web page set, in the form to keep; null if there is
/// none, or with `all` if it cannot redeem. Give it back with `resinote_free`
///
/// # Safety
/// `pasted` is a C string
#[unsafe(no_mangle)]
pub unsafe extern "C" fn resinote_login(pasted: *const c_char, all: bool) -> *mut c_char {
    let found = catch_unwind(AssertUnwindSafe(|| {
        let cookies = Cookies::parse(&unsafe { text(pasted) }?)?;
        let whole = cookies.can_read_notes() && cookies.can_redeem();
        (whole || !all).then(|| cookies.header())
    }));
    answer(found.ok().flatten())
}

/// config.json and state.json as one JSON object, with the defaults filled in; null if unreadable.
/// Give it back with `resinote_free`
///
/// # Safety
/// `dir` is a C string
#[unsafe(no_mangle)]
pub unsafe extern "C" fn resinote_read(dir: *const c_char) -> *mut c_char {
    let found = catch_unwind(AssertUnwindSafe(|| {
        let dir = PathBuf::from(unsafe { text(dir) }?);
        let config: Config = state::load(&dir.join(state::CONFIG)).ok()?;
        let state: State = state::load(&dir.join(state::STATE)).ok()?;
        Some(serde_json::json!({ "config": config, "state": state }).to_string())
    }));
    answer(found.ok().flatten())
}

/// Writes config.json, if what is given is one
///
/// # Safety
/// Both are C strings
#[unsafe(no_mangle)]
pub unsafe extern "C" fn resinote_write(dir: *const c_char, config: *const c_char) -> bool {
    let done = catch_unwind(AssertUnwindSafe(|| {
        let dir = PathBuf::from(unsafe { text(dir) }?);
        let config: Config = serde_json::from_str(&unsafe { text(config) }?).ok()?;
        state::save(&dir.join(state::CONFIG), &config).ok()
    }));
    done.ok().flatten().is_some()
}

/// The translations into the language of `locale` by the English text, as a JSON object; empty for
/// English and Korean, which are in the code. Give it back with `resinote_free`
///
/// # Safety
/// `locale` is a C string
#[unsafe(no_mangle)]
pub unsafe extern "C" fn resinote_words(locale: *const c_char) -> *mut c_char {
    let found = catch_unwind(AssertUnwindSafe(|| {
        serde_json::to_string(&Lang::of(&unsafe { text(locale) }?).words()).ok()
    }));
    answer(found.ok().flatten())
}

/// # Safety
/// `s` is null or came from one of the functions here
#[unsafe(no_mangle)]
pub unsafe extern "C" fn resinote_free(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}
