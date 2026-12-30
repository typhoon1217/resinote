//! The loop behind it all. Window and background program may both run it: a lock file lets one of
//! them work, and the window shows what is in state.json whoever wrote it.

use crate::api::{Api, Error, HoYoLab};
use crate::cookie::Cookies;
use crate::redeem;
use crate::state::{self, Config, Login, State};
use crate::{codes, now};
use std::fs::File;
use std::path::PathBuf;
use std::time::Duration;

/// After HoYoLAB said that it is asked too often, or wants a captcha
const REST: i64 = 60 * 60;

/// What differs from one system to the next
pub trait Platform {
    /// The login, from wherever this system keeps secrets
    fn cookies(&self) -> Result<Option<Cookies>, String>;
    fn notify(&self, title: &str, body: &str);
    fn korean(&self) -> bool;
}

pub struct Worker<P> {
    pub dir: PathBuf,
    pub platform: P,
    config: Config,
    state: State,
    api: Option<Box<dyn Api>>,
    /// When it was last tried; 0 to try again now
    notes_last: i64,
    codes_last: i64,
    codes_extra: i64,
    redeem_last: i64,
    /// Not yet told to the user
    redeemed: Vec<String>,
}

impl<P: Platform> Worker<P> {
    pub fn new(dir: PathBuf, platform: P) -> Self {
        let (config, state) = (Config::default(), State::default());
        Worker {
            dir,
            platform,
            config,
            state,
            api: None,
            notes_last: 0,
            codes_last: 0,
            codes_extra: 0,
            redeem_last: 0,
            redeemed: Vec::new(),
        }
    }

    /// Works until `go` says no. Waits while another process is at it
    pub fn run(mut self, go: impl Fn(&Config) -> bool) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let lock = File::create(self.dir.join("worker.lock"))?;
        let mut working = false;
        loop {
            // a config that cannot be read just now leaves the last one in place
            let config = state::load(&self.dir.join(state::CONFIG)).unwrap_or_else(|_| self.config.clone());
            if !go(&config) {
                return Ok(());
            }
            if working {
                self.follow(config);
                self.step();
            } else if lock.try_lock().is_ok() {
                working = true;
                self.state = state::load(&self.dir.join(state::STATE))?;
                self.config = config;
                self.start();
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    /// Does what is due and returns, for systems that wake the app now and then. If another
    /// worker is at it, there is nothing to do
    pub fn pass(mut self, limit: Duration, go: impl Fn() -> bool) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let lock = File::create(self.dir.join("worker.lock"))?;
        if lock.try_lock().is_err() {
            return Ok(());
        }
        self.config = state::load(&self.dir.join(state::CONFIG))?;
        self.state = state::load(&self.dir.join(state::STATE))?;
        self.start();
        let end = std::time::Instant::now() + limit;
        loop {
            self.step();
            let more = self.config.codes.on && self.state.redeem_login == Login::Good && self.state.redeem_due <= now();
            if !more || !go() || std::time::Instant::now() > end {
                return Ok(());
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    /// Goes on where the last run ended, unless the login is another one now
    fn start(&mut self) {
        let same = self.state.seen == Some(self.config.login) && self.state.login != Login::Missing;
        let Some(cookies) = self.platform.cookies().ok().flatten().filter(|_| same) else {
            return self.log_in();
        };
        self.api = Some(Box::new(HoYoLab::new(cookies, self.platform.korean())));
        self.codes_last = self.state.offers_at;
        self.notes_last = self.state.notes.as_ref().map_or(0, |n| n.at);
        self.choose_role();
    }

    fn tr(&self, en: &str, ko: &str) -> String {
        if self.platform.korean() { ko } else { en }.to_owned()
    }

    fn save(&self) {
        if let Err(e) = state::save(&self.dir.join(state::STATE), &self.state) {
            eprintln!("resinote: state.json: {e}");
        }
    }

    fn follow(&mut self, config: Config) {
        let old = std::mem::replace(&mut self.config, config);
        if old.login != self.config.login {
            self.log_in();
        }
        if old.uid != self.config.uid {
            self.choose_role();
            self.notes_last = 0;
            self.save();
        }
        if old.refresh != self.config.refresh {
            if self.state.login == Login::Expired || self.state.redeem_login == Login::Expired {
                self.log_in();
            }
            (self.notes_last, self.state.notes_rest, self.codes_last) = (0, 0, 0);
        }
        if old.codes.on != self.config.codes.on {
            self.state.redeem_due = 0;
        }
        if old.auto_check_in != self.config.auto_check_in {
            self.state.check_in_due = 0;
        }
    }

    fn log_in(&mut self) {
        let cookies = self.platform.cookies();
        let status = |yes: bool| if yes { Login::Good } else { Login::Missing };
        self.state.notes_problem = cookies.as_ref().err().cloned();
        let cookies = cookies.ok().flatten();
        self.state.login = status(cookies.is_some());
        self.state.redeem_login = status(cookies.as_ref().is_some_and(Cookies::can_redeem));
        self.state.redeem_problem = None;
        self.state.check_in_problem = None;
        self.state.told.remove("login");
        // it may be someone else's
        self.state.roles.clear();
        if cookies.is_none() {
            (self.state.notes, self.state.uid) = (None, None);
        }
        self.state.seen = Some(self.config.login);
        let korean = self.platform.korean();
        self.api = cookies.map(|c| Box::new(HoYoLab::new(c, korean)) as Box<dyn Api>);
        (self.notes_last, self.state.notes_rest) = (0, 0);
        (self.state.redeem_due, self.state.check_in_due) = (0, 0);
        self.save();
    }

    /// The account the user chose, or else the one played most
    fn choose_role(&mut self) {
        let chosen = self.state.roles.iter().find(|r| Some(&r.uid) == self.config.uid.as_ref());
        let uid = chosen.or(self.state.roles.iter().max_by_key(|r| r.level)).map(|r| r.uid.clone());
        if uid != self.state.uid {
            self.state.notes = None;
            self.state.told.clear();
            self.state.uid = uid;
            self.state.redeem_due = 0;
            self.notes_last = 0;
        }
    }

    fn step(&mut self) {
        let t = now();
        let watch = self.config.codes;
        if watch.on && t >= self.codes_last + watch.seconds() + self.codes_extra {
            // not all copies of the app at the same moment
            (self.codes_last, self.codes_extra) = (t, fastrand::i64(0..watch.seconds() / 10));
            match codes::fetch() {
                Ok(offers) => {
                    (self.state.offers, self.state.offers_at, self.state.offers_problem) = (offers, now(), None);
                }
                Err(e) => self.state.offers_problem = Some(e),
            }
            self.save();
        }
        let due = self.config.notes_every().is_some_and(|every| t >= (self.notes_last + every).max(self.state.notes_rest));
        if due && self.state.login == Login::Good {
            self.notes_last = t;
            if let Err(e) = self.read_notes() {
                self.state.notes_rest = t + self.rest(&e, 0);
                if e.is_login() {
                    self.state.login = Login::Expired;
                }
                self.state.notes_problem = Some(self.explain(&e));
            }
            self.save();
        }
        self.tell();
        let paused = t < self.redeem_last + redeem::PAUSE;
        if t >= self.state.redeem_due && !paused && self.config.codes.on && self.state.redeem_login == Login::Good {
            self.state.redeem_due = t + 60;
            self.redeem();
        }
        if t >= self.state.check_in_due && self.config.auto_check_in && self.state.login == Login::Good {
            self.state.check_in_due = t + 10 * 60;
            self.check_in();
        }
    }

    fn rest(&self, e: &Error, usual: i64) -> i64 {
        if e.is_too_often() || e.is_captcha() { REST } else { usual }
    }

    fn explain(&self, e: &Error) -> String {
        if e.is_login() {
            self.tr("The login has expired. Log in again.", "로그인이 만료됐습니다. 다시 로그인해 주세요.")
        } else if e.is_captcha() {
            self.tr(
                "HoYoLAB wants a captcha. Open Battle Chronicle in the HoYoLAB app once; resinote tries again in an hour.",
                "HoYoLAB이 보안 문자를 요구합니다. HoYoLAB 앱에서 전적을 한 번 열어 주세요. 한 시간 뒤 다시 시도합니다.",
            )
        } else if e.is_too_often() {
            self.tr(
                "HoYoLAB is asked too often. Trying again in an hour.",
                "요청이 너무 잦다고 합니다. 한 시간 뒤 다시 시도합니다.",
            )
        } else if matches!(e, Error::Api { code: 10102, .. }) {
            self.tr(
                "Real-Time Notes are off. Turn them on in HoYoLAB, under Battle Chronicle settings.",
                "실시간 메모가 꺼져 있습니다. HoYoLAB 전적 설정에서 켜 주세요.",
            )
        } else {
            e.to_string()
        }
    }

    fn read_notes(&mut self) -> Result<(), Error> {
        let Some(api) = &self.api else { return Ok(()) };
        if self.state.roles.is_empty() {
            self.state.roles = api.roles()?;
            self.choose_role();
        }
        let (Some(api), Some(role)) = (&self.api, self.state.role()) else {
            return Err(Error::Network(self.tr(
                "This login has no Genshin account on a global server.",
                "이 계정에는 글로벌 서버의 원신 계정이 없습니다.",
            )));
        };
        self.state.notes = Some(api.notes(role)?);
        self.state.notes_problem = None;
        Ok(())
    }

    /// One code at a time, so that the user's clicks are not left waiting for all of them
    fn redeem(&mut self) {
        let (Some(api), Some(role)) = (&self.api, self.state.role().cloned()) else { return };
        let t = now();
        self.redeem_last = t;
        let tried = self.state.attempts.entry(role.uid.clone()).or_default();
        let problem = match redeem::next(api.as_ref(), &role, &self.state.offers, tried, t) {
            Ok(Some((code, attempt))) => {
                if attempt.outcome == redeem::Outcome::Redeemed {
                    self.redeemed.push(code.clone());
                }
                tried.insert(code, attempt);
                self.state.redeem_due = 0;
                self.state.redeem_problem = None;
                return self.save();
            }
            Ok(None) => None,
            Err(e) => {
                self.state.redeem_due = t + self.rest(&e, 10 * 60);
                if e.is_login() {
                    self.state.redeem_login = Login::Expired;
                }
                Some(self.explain(&e))
            }
        };
        self.state.redeem_problem = problem;
        self.save();
        let redeemed = std::mem::take(&mut self.redeemed);
        if !redeemed.is_empty() && self.config.notify {
            let title = self.tr("Promo codes redeemed", "리딤코드 신청 완료");
            let mail = self.tr("The rewards are in your in-game mail.", "보상은 게임 우편함에 있습니다.");
            self.platform.notify(&title, &format!("{}\n{mail}", redeemed.join(", ")));
        }
    }

    fn check_in(&mut self) {
        let Some(api) = &self.api else { return };
        let zone = jiff::tz::TimeZone::fixed(jiff::tz::offset(8));
        let today = jiff::Timestamp::now().to_zoned_datetime(zone).date().to_string();
        if self.state.checked_in.as_ref() == Some(&today) {
            return;
        }
        match api.check_in() {
            // -5003: done already today
            Ok(()) | Err(Error::Api { code: -5003, .. }) => {
                (self.state.checked_in, self.state.check_in_problem) = (Some(today), None);
            }
            Err(e) => {
                self.state.check_in_due = now() + REST;
                self.state.check_in_problem = Some(self.explain(&e));
            }
        }
        self.save();
    }

    /// Tells each thing once, and again only after it was over
    fn tell(&mut self) {
        let t = now();
        let mut news = Vec::new();
        let expired = self.state.login == Login::Expired || self.state.redeem_login == Login::Expired;
        news.push((
            "login",
            expired,
            self.tr("Log in to HoYoLAB again", "HoYoLAB에 다시 로그인해 주세요"),
            self.tr("The login has expired, so codes are not redeemed.", "로그인이 만료돼 코드 신청이 멈췄습니다."),
        ));
        if let Some(n) = &self.state.notes {
            let (c, resin) = (&self.config, n.resin_now(t));
            let away = !n.expeditions.is_empty();
            news.extend([
                (
                    "resin",
                    c.resin.on && resin >= c.resin_at.min(n.resin_max),
                    self.tr("Resin", "레진"),
                    format!("{resin} / {}", n.resin_max),
                ),
                (
                    "realm",
                    c.realm.on && n.realm_max > 0 && t >= n.realm_full_at,
                    self.tr("Realm Currency is full", "선계 주화가 가득 찼습니다"),
                    format!("{0} / {0}", n.realm_max),
                ),
                (
                    "expeditions",
                    c.expeditions.on && away && n.expeditions_done(t) == n.expeditions.len(),
                    self.tr("All expeditions are back", "탐사 파견이 모두 끝났습니다"),
                    format!("{0} / {0}", n.expeditions.len()),
                ),
                (
                    "transformer",
                    c.transformer.on && n.transformer_at.is_some_and(|at| at <= t),
                    self.tr("The Parametric Transformer is ready", "매개변수 물질 변환기를 쓸 수 있습니다"),
                    String::new(),
                ),
            ]);
        }
        let mut changed = false;
        for (key, so, title, body) in news {
            if so && self.state.told.insert(key.into()) {
                changed = true;
                if self.config.notify {
                    self.platform.notify(&title, &body);
                }
            } else if !so {
                changed |= self.state.told.remove(key);
            }
        }
        if changed {
            self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Notes, Role};
    use crate::codes::Offer;

    struct Quiet;
    impl Platform for Quiet {
        fn cookies(&self) -> Result<Option<Cookies>, String> {
            Ok(None)
        }
        fn notify(&self, _: &str, _: &str) {}
        fn korean(&self) -> bool {
            false
        }
    }

    struct Fake;
    impl Api for Fake {
        fn roles(&self) -> Result<Vec<Role>, Error> {
            let role = |uid: &str, level| Role { uid: uid.into(), region: "os_asia".into(), nickname: uid.into(), level };
            Ok(vec![role("801", 16), role("802", 60)])
        }
        /// The uid as the resin, to see whose notes these are
        fn notes(&self, role: &Role) -> Result<Notes, Error> {
            let v = serde_json::json!({"current_resin": role.uid, "max_resin": 2000, "resin_recovery_time": 9});
            Ok(Notes::parse(&v, now()).unwrap())
        }
        fn redeem(&self, _: &Role, _: &str) -> Result<(), Error> {
            Ok(())
        }
        fn check_in(&self) -> Result<(), Error> {
            unreachable!()
        }
    }

    #[test]
    fn the_account_changes_while_codes_are_left() {
        let dir = std::env::temp_dir().join(format!("resinote-worker-{}", std::process::id()));
        let mut w = Worker::new(dir.clone(), Quiet);
        w.api = Some(Box::new(Fake));
        w.codes_last = now();
        (w.state.login, w.state.redeem_login) = (Login::Good, Login::Good);
        w.state.offers = ["ONE1", "TWO2", "SIX6"]
            .map(|c| Offer {
                codes: vec![c.into()],
                rewards: String::new(),
                servers: String::new(),
                found: String::new(),
                until: None,
            })
            .into();
        w.step();
        assert_eq!((w.state.uid.as_deref(), w.state.notes.as_ref().unwrap().resin), (Some("802"), 802));
        assert_eq!(w.state.attempts["802"].len(), 1);
        w.follow(Config { uid: Some("801".into()), ..Config::default() });
        w.step();
        assert_eq!((w.state.uid.as_deref(), w.state.notes.as_ref().unwrap().resin), (Some("801"), 801));
        // the pause between two codes holds across accounts
        assert!(!w.state.attempts.contains_key("801"));
        w.redeem_last -= redeem::PAUSE;
        w.step();
        assert_eq!((w.state.attempts["801"].len(), w.state.attempts["802"].len()), (1, 1));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn each_thing_has_its_own_switch_and_interval() {
        let mut c = Config::default();
        assert_eq!(c.notes_every(), Some(600));
        c.resin.on = false;
        assert_eq!(c.notes_every(), Some(1800));
        c.expeditions.every = 0;
        assert_eq!(c.notes_every(), Some(300));
        (c.realm.on, c.expeditions.on, c.transformer.on) = (false, false, false);
        assert_eq!(c.notes_every(), None);

        // full resin is told only while resin is on
        let mut w = Worker::new(std::env::temp_dir().join(format!("resinote-tell-{}", std::process::id())), Quiet);
        let v = serde_json::json!({"current_resin": 200, "max_resin": 200, "resin_recovery_time": 0});
        w.state.notes = Notes::parse(&v, now());
        w.config.resin.on = false;
        w.tell();
        assert!(!w.state.told.contains("resin"));
        w.config.resin.on = true;
        w.tell();
        assert!(w.state.told.contains("resin"));
        std::fs::remove_dir_all(w.dir).unwrap();
    }
    #[test]
    fn a_new_run_goes_on_where_the_last_ended() {
        struct Known;
        impl Platform for Known {
            fn cookies(&self) -> Result<Option<Cookies>, String> {
                Ok(Cookies::parse("ltoken_v2=a; ltuid_v2=1; cookie_token_v2=b; account_id_v2=1"))
            }
            fn notify(&self, _: &str, _: &str) {}
            fn korean(&self) -> bool {
                false
            }
        }
        let dir = std::env::temp_dir().join(format!("resinote-start-{}", std::process::id()));
        let mut w = Worker::new(dir.clone(), Known);
        w.state.roles = Fake.roles().unwrap();
        w.state.uid = Some("802".into());
        w.state.notes = Some(Fake.notes(&w.state.roles[1]).unwrap());
        (w.state.offers_at, w.state.notes_rest) = (77, 88);
        (w.state.login, w.state.redeem_login, w.state.seen) = (Login::Expired, Login::Good, Some(0));
        w.state.told.insert("login".into());
        w.start();
        // an expired login stays so, and is not told again at each run
        assert_eq!((w.state.login, w.codes_last, w.state.notes_rest), (Login::Expired, 77, 88));
        assert!(w.api.is_some() && w.state.told.contains("login") && w.notes_last > 0);
        // a new login starts afresh
        w.config.login = 1;
        w.start();
        assert_eq!((w.state.login, w.state.seen, w.state.notes_rest, w.notes_last), (Login::Good, Some(1), 0, 0));
        assert!(w.state.roles.is_empty() && !w.state.told.contains("login"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
