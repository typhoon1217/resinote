//! The native side of `com.typhoonplay.resinote.Core`. Kotlin gives a `Host` that keeps the login
//! and shows notifications; everything else is resinote-core.

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jstring};
use jni::{JNIEnv, JavaVM};
use resinote_core::cookie::Cookies;
use resinote_core::lang::Lang;
use resinote_core::state::{self, Config, State};
use resinote_core::worker::{Platform, Worker};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::time::Duration;

struct Host {
    vm: JavaVM,
    host: GlobalRef,
    lang: Lang,
}

impl Host {
    /// Calls into Kotlin. An exception there counts as no answer
    fn with<T>(&self, call: impl FnOnce(&mut JNIEnv, &GlobalRef) -> jni::errors::Result<T>) -> Option<T> {
        let mut env = self.vm.get_env().ok()?;
        let result = call(&mut env, &self.host);
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
            return None;
        }
        result.ok()
    }

    fn go(&self) -> bool {
        self.with(|env, host| env.call_method(host, "go", "()Z", &[])?.z()).unwrap_or(false)
    }
}

impl Platform for &Host {
    fn cookies(&self) -> Result<Option<Cookies>, String> {
        let text = self.with(|env, host| {
            let text = JString::from(env.call_method(host, "cookies", "()Ljava/lang/String;", &[])?.l()?);
            if text.is_null() { Ok(None) } else { Ok(Some(String::from(env.get_string(&text)?))) }
        });
        match text {
            Some(text) => Ok(text.and_then(|t| Cookies::parse(&t))),
            None => Err(self.lang().tr("The stored login cannot be read", "저장된 로그인 정보를 읽을 수 없습니다").into()),
        }
    }

    fn notify(&self, title: &str, body: &str) {
        self.with(|env, host| {
            let (title, body) = (env.new_string(title)?, env.new_string(body)?);
            let args = [JValue::Object(&title), JValue::Object(&body)];
            env.call_method(host, "notify", "(Ljava/lang/String;Ljava/lang/String;)V", &args)?;
            env.delete_local_ref(title)?;
            env.delete_local_ref(body)
        });
    }

    fn lang(&self) -> Lang {
        self.lang
    }
}

fn text(env: &mut JNIEnv, s: &JString) -> Option<String> {
    env.get_string(s).ok().map(Into::into)
}

/// Does the work on the calling thread: while `Host.go()` says so, or once through if `once`
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_typhoonplay_resinote_Core_work<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    dir: JString<'a>,
    host: JObject<'a>,
    locale: JString<'a>,
    once: jboolean,
) {
    // a panic must not cross into Java
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let dir = PathBuf::from(text(&mut env, &dir)?);
        let lang = Lang::of(&text(&mut env, &locale)?);
        let host = Host { vm: env.get_java_vm().ok()?, host: env.new_global_ref(host).ok()?, lang };
        let worker = Worker::new(dir, &host);
        if once != 0 {
            // Android stops background work after ten minutes
            worker.pass(Duration::from_secs(8 * 60), || host.go()).ok()
        } else {
            worker.run(|_| host.go()).ok()
        }
    }));
}

fn answer(env: &mut JNIEnv, s: Option<String>) -> jstring {
    s.and_then(|s| env.new_string(s).ok()).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

/// The login in what was pasted or what the web page set, in the form to keep; null if there is
/// none, or with `all` if it cannot redeem
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_typhoonplay_resinote_Core_login<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    pasted: JString<'a>,
    all: jboolean,
) -> jstring {
    let found = catch_unwind(AssertUnwindSafe(|| {
        let cookies = Cookies::parse(&text(&mut env, &pasted)?)?;
        let whole = cookies.can_read_notes() && cookies.can_redeem();
        (whole || all == 0).then(|| cookies.header())
    }));
    answer(&mut env, found.ok().flatten())
}

/// config.json and state.json as one JSON object, with the defaults filled in; null if unreadable
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_typhoonplay_resinote_Core_read<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    dir: JString<'a>,
) -> jstring {
    let found = catch_unwind(AssertUnwindSafe(|| {
        let dir = PathBuf::from(text(&mut env, &dir)?);
        let config: Config = state::load(&dir.join(state::CONFIG)).ok()?;
        let state: State = state::load(&dir.join(state::STATE)).ok()?;
        Some(serde_json::json!({ "config": config, "state": state }).to_string())
    }));
    answer(&mut env, found.ok().flatten())
}

/// Writes config.json, if what is given is one
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_typhoonplay_resinote_Core_write<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    dir: JString<'a>,
    config: JString<'a>,
) -> jboolean {
    let done = catch_unwind(AssertUnwindSafe(|| {
        let dir = PathBuf::from(text(&mut env, &dir)?);
        let config: Config = serde_json::from_str(&text(&mut env, &config)?).ok()?;
        state::save(&dir.join(state::CONFIG), &config).ok()
    }));
    done.ok().flatten().is_some().into()
}

/// The translations into the language of `locale` by the English text, as a JSON object; empty for
/// English and Korean, which are in the code
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_typhoonplay_resinote_Core_words<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    locale: JString<'a>,
) -> jstring {
    let found = catch_unwind(AssertUnwindSafe(|| {
        serde_json::to_string(&Lang::of(&text(&mut env, &locale)?).words()).ok()
    }));
    answer(&mut env, found.ok().flatten())
}
