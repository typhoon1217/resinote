//! The loop behind it all. Window and background program may both run it: a lock file lets one of
//! them work, and the window shows what is in state.json whoever wrote it.

use crate::api::{Api, Error, HoYoLab, Role};
use crate::cookie::Cookies;
use crate::lang::Lang;
use crate::redeem;
use crate::state::{self, Config, Login, Prefs, State};
use crate::{codes, now};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::PathBuf;
use std::time::Duration;

/// After HoYoLAB said that it is asked too often, or wants a captcha
const REST: i64 = 60 * 60;
/// Before the list of accounts is asked for again, if it could not be had
const ROLES_AGAIN: i64 = 10 * 60;

/// What differs from one system to the next
pub trait Platform {
    /// The login, from wherever this system keeps secrets
    fn cookies(&self) -> Result<Option<Cookies>, String>;
    fn notify(&self, title: &str, body: &str);
    fn lang(&self) -> Lang;
}

pub struct Worker<P> {
    pub dir: PathBuf,
    pub platform: P,
    config: Config,
    state: State,
    api: Option<Box<dyn Api>>,
    /// When it was last tried; 0, or no entry for the account, to try again now
    notes_last: BTreeMap<String, i64>,
    roles_last: i64,
    codes_last: i64,
    codes_extra: i64,
    redeem_last: i64,
    /// Not yet told to the user, by uid
    redeemed: BTreeMap<String, Vec<String>>,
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
            notes_last: BTreeMap::new(),
            roles_last: 0,
            codes_last: 0,
            codes_extra: 0,
            redeem_last: 0,
            redeemed: BTreeMap::new(),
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
            let t = now();
            let more = self.notes_next(t).is_some() || self.redeem_next(t).is_some();
            if !more || !go() || std::time::Instant::now() > end {
                return Ok(());
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    /// Goes on where the last run ended, unless the login is another one now
    fn start(&mut self) {
        let refresh = self.state.refreshed.replace(self.config.refresh).is_some_and(|r| r != self.config.refresh);
        self.resume();
        if refresh {
            self.refresh();
        }
    }

    fn resume(&mut self) {
        let same = self.state.seen == Some(self.config.login) && self.state.login != Login::Missing;
        let Some(cookies) = self.platform.cookies().ok().flatten().filter(|_| same) else {
            return self.log_in();
        };
        self.api = Some(Box::new(HoYoLab::new(cookies, self.platform.lang())));
        self.codes_last = self.state.offers_at;
        let read = self.state.accounts.iter().filter_map(|(uid, a)| Some((uid.clone(), a.notes.as_ref()?.at)));
        self.notes_last = read.collect();
        self.choose_role();
    }

    fn tr(&self, en: &str, ko: &str) -> String {
        self.platform.lang().tr(en, ko).to_owned()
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
            self.save();
        }
        if old.refresh != self.config.refresh {
            self.refresh();
        }
        for (uid, account) in &mut self.state.accounts {
            if old.prefs(Some(uid)).codes.on != self.config.prefs(Some(uid)).codes.on {
                account.redeem_due = 0;
            }
        }
        if old.auto_check_in != self.config.auto_check_in {
            self.state.check_in_due = 0;
        }
    }

    fn refresh(&mut self) {
        self.state.refreshed = Some(self.config.refresh);
        if self.state.login == Login::Expired || self.state.redeem_login == Login::Expired {
            self.log_in();
        }
        self.notes_last.clear();
        (self.roles_last, self.state.notes_rest, self.codes_last) = (0, 0, 0);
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
            self.state.accounts.clear();
            self.state.uid = None;
        }
        for account in self.state.accounts.values_mut() {
            (account.notes_problem, account.redeem_problem, account.redeem_due) = (None, None, 0);
        }
        self.state.seen = Some(self.config.login);
        let lang = self.platform.lang();
        self.api = cookies.map(|c| Box::new(HoYoLab::new(c, lang)) as Box<dyn Api>);
        self.notes_last.clear();
        (self.roles_last, self.state.notes_rest) = (0, 0);
        (self.state.redeem_due, self.state.check_in_due) = (0, 0);
        self.save();
    }

    /// The account the user chose to see, or else the one played most
    fn choose_role(&mut self) {
        let chosen = self.state.roles.iter().find(|r| Some(&r.uid) == self.config.uid.as_ref());
        self.state.uid = chosen.or(self.state.roles.iter().max_by_key(|r| r.level)).map(|r| r.uid.clone());
    }

    fn prefs(&self, uid: &str) -> &Prefs {
        self.config.prefs(Some(uid))
    }

    /// The account whose notes are due, the one that has waited longest first
    fn notes_next(&self, t: i64) -> Option<Role> {
        if self.state.login != Login::Good || t < self.state.notes_rest {
            return None;
        }
        let last = |r: &&Role| self.notes_last.get(&r.uid).copied().unwrap_or(0);
        let due = |r: &&Role| self.prefs(&r.uid).notes_every().is_some_and(|every| t >= last(r) + every);
        self.state.roles.iter().filter(due).min_by_key(last).cloned()
    }

    /// The first account that may have codes left to try
    fn redeem_next(&self, t: i64) -> Option<Role> {
        if self.state.redeem_login != Login::Good || t < self.state.redeem_due {
            return None;
        }
        let due = |uid: &str| self.state.accounts.get(uid).is_none_or(|a| a.redeem_due <= t);
        self.state.roles.iter().find(|r| self.prefs(&r.uid).codes.on && due(&r.uid)).cloned()
    }

    /// Codes are the same for all accounts, so the shortest interval counts
    fn codes_every(&self) -> Option<i64> {
        let of = |p: &Prefs| p.codes.on.then(|| p.codes.seconds());
        match self.state.roles.is_empty() {
            true => of(&self.config.base),
            false => self.state.roles.iter().filter_map(|r| of(self.prefs(&r.uid))).min(),
        }
    }

    fn step(&mut self) {
        let t = now();
        if let Some(every) = self.codes_every().filter(|every| t >= self.codes_last + every + self.codes_extra) {
            // not all copies of the app at the same moment
            (self.codes_last, self.codes_extra) = (t, fastrand::i64(0..every / 10));
            match codes::fetch() {
                Ok(offers) => {
                    (self.state.offers, self.state.offers_at, self.state.offers_problem) = (offers, now(), None);
                }
                Err(e) => self.state.offers_problem = Some(e),
            }
            self.save();
        }
        let good = self.state.login == Login::Good && t >= self.state.notes_rest;
        if good && self.state.roles.is_empty() && t >= self.roles_last + ROLES_AGAIN {
            self.roles_last = t;
            self.read_roles();
            self.save();
        }
        // one account at a time, for HoYoLAB's sake
        if let Some(role) = self.notes_next(t) {
            self.notes_last.insert(role.uid.clone(), t);
            self.read_notes(&role);
            self.save();
        }
        self.tell();
        if t >= self.redeem_last + redeem::PAUSE
            && let Some(role) = self.redeem_next(t)
        {
            self.redeem(&role);
        }
        if t >= self.state.check_in_due && self.config.auto_check_in && self.state.login == Login::Good {
            self.state.check_in_due = t + 10 * 60;
            self.check_in();
        }
    }

    /// Whether it would be the same for the other accounts of the login
    fn concerns_all(e: &Error) -> bool {
        e.is_login() || e.is_too_often() || e.is_captcha()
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

    fn read_roles(&mut self) {
        let Some(api) = &self.api else { return };
        match api.roles() {
            Ok(roles) if roles.is_empty() => {
                self.state.notes_problem = Some(self.tr(
                    "This login has no Genshin account on a global server.",
                    "이 계정에는 글로벌 서버의 원신 계정이 없습니다.",
                ));
            }
            Ok(roles) => {
                self.state.accounts.retain(|uid, _| roles.iter().any(|r| &r.uid == uid));
                for r in &roles {
                    self.state.accounts.entry(r.uid.clone()).or_default();
                }
                (self.state.roles, self.state.notes_problem) = (roles, None);
                self.choose_role();
            }
            Err(e) => self.notes_failed(&e),
        }
    }

    fn read_notes(&mut self, role: &Role) {
        let Some(api) = &self.api else { return };
        match api.notes(role) {
            Ok(notes) => {
                let account = self.state.accounts.entry(role.uid.clone()).or_default();
                (account.notes, account.notes_problem) = (Some(notes), None);
                self.state.notes_problem = None;
            }
            Err(e) if Self::concerns_all(&e) => self.notes_failed(&e),
            Err(e) => {
                let problem = Some(self.explain(&e));
                self.state.accounts.entry(role.uid.clone()).or_default().notes_problem = problem;
            }
        }
    }

    fn notes_failed(&mut self, e: &Error) {
        self.state.notes_rest = now() + self.rest(e, 0);
        if e.is_login() {
            self.state.login = Login::Expired;
        }
        self.state.notes_problem = Some(self.explain(e));
    }

    /// One code at a time, so that the user's clicks are not left waiting for all of them
    fn redeem(&mut self, role: &Role) {
        let Some(api) = &self.api else { return };
        let t = now();
        let tried = self.state.attempts.entry(role.uid.clone()).or_default();
        let result = redeem::next(api.as_ref(), role, &self.state.offers, tried, t);
        // the site counts the seconds between two codes for the login, not for each account
        if !matches!(result, Ok(None)) {
            self.redeem_last = t;
        }
        let (mut due, mut problem) = (t + 60, None);
        match result {
            Ok(Some((code, attempt))) => {
                if attempt.outcome == redeem::Outcome::Redeemed {
                    self.redeemed.entry(role.uid.clone()).or_default().push(code.clone());
                }
                tried.insert(code, attempt);
                self.state.redeem_problem = None;
                let account = self.state.accounts.entry(role.uid.clone()).or_default();
                (account.redeem_due, account.redeem_problem) = (0, None);
                return self.save();
            }
            Ok(None) => {}
            Err(e) => {
                let wait = t + self.rest(&e, 10 * 60);
                if e.is_login() {
                    self.state.redeem_login = Login::Expired;
                }
                if Self::concerns_all(&e) {
                    (self.state.redeem_due, self.state.redeem_problem) = (wait, Some(self.explain(&e)));
                } else {
                    (due, problem) = (wait, Some(self.explain(&e)));
                }
            }
        }
        let account = self.state.accounts.entry(role.uid.clone()).or_default();
        (account.redeem_due, account.redeem_problem) = (due, problem);
        self.save();
        let redeemed = self.redeemed.remove(&role.uid).unwrap_or_default();
        if !redeemed.is_empty() && self.prefs(&role.uid).notify {
            let title = self.tr("Promo codes redeemed", "리딤코드 신청 완료") + &self.whose(role);
            let mail = self.tr("The rewards are in your in-game mail.", "보상은 게임 우편함에 있습니다.");
            self.platform.notify(&title, &format!("{}\n{mail}", redeemed.join(", ")));
        }
    }

    /// For the title of a notification, where there are several accounts. Android shows one for each
    /// title, so no two accounts may have the same
    fn whose(&self, role: &Role) -> String {
        match self.state.roles.iter().filter(|r| r.nickname == role.nickname).count() {
            _ if self.state.roles.len() < 2 => String::new(),
            0 | 1 => format!(" · {}", role.nickname),
            _ => format!(" · {} ({})", role.nickname, role.uid),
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
        let expired = self.state.login == Login::Expired || self.state.redeem_login == Login::Expired;
        let mut changed = false;
        if !expired {
            changed = self.state.told.remove("login");
        } else if self.state.told.insert("login".into()) {
            changed = true;
            let roles = &self.state.roles;
            if roles.iter().any(|r| self.prefs(&r.uid).notify) || roles.is_empty() && self.config.base.notify {
                self.platform.notify(
                    &self.tr("Log in to HoYoLAB again", "HoYoLAB에 다시 로그인해 주세요"),
                    &self.tr("The login has expired, so codes are not redeemed.", "로그인이 만료돼 코드 신청이 멈췄습니다."),
                );
            }
        }
        for role in self.state.roles.clone() {
            changed |= self.tell_of(&role, t);
        }
        if changed {
            self.save();
        }
    }

    fn tell_of(&mut self, role: &Role, t: i64) -> bool {
        let c = self.prefs(&role.uid).clone();
        let Some(n) = self.state.accounts.get(&role.uid).and_then(|a| a.notes.as_ref()) else { return false };
        let resin = n.resin_now(t);
        let away = !n.expeditions.is_empty();
        let news = [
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
        ];
        let whose = self.whose(role);
        let told = &mut self.state.accounts.entry(role.uid.clone()).or_default().told;
        let mut changed = false;
        for (key, so, title, body) in news {
            if so && told.insert(key.into()) {
                changed = true;
                if c.notify {
                    self.platform.notify(&(title + &whose), &body);
                }
            } else if !so {
                changed |= told.remove(key);
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Notes;
    use crate::codes::Offer;

    struct Quiet;
    impl Platform for Quiet {
        fn cookies(&self) -> Result<Option<Cookies>, String> {
            Ok(None)
        }
        fn notify(&self, _: &str, _: &str) {}
        fn lang(&self) -> Lang {
            Lang::En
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

    fn offers(codes: &[&str]) -> Vec<Offer> {
        let offer = |c: &&str| Offer {
            codes: vec![c.to_string()],
            rewards: String::new(),
            servers: String::new(),
            found: String::new(),
            until: None,
        };
        codes.iter().map(offer).collect()
    }

    fn worker<P: Platform>(name: &str, platform: P) -> Worker<P> {
        let dir = std::env::temp_dir().join(format!("resinote-{name}-{}", std::process::id()));
        let mut w = Worker::new(dir, platform);
        w.api = Some(Box::new(Fake));
        w.codes_last = now();
        (w.state.login, w.state.redeem_login) = (Login::Good, Login::Good);
        w
    }

    #[test]
    fn every_account_is_looked_after_as_it_wants() {
        let mut w = worker("worker", Quiet);
        w.state.offers = offers(&["ONE1", "TWO2"]);
        w.config.prefs_mut(Some("801")).codes.on = false;
        w.step();
        w.step();
        let resin = |w: &Worker<Quiet>, uid| w.state.accounts[uid].notes.as_ref().unwrap().resin;
        assert_eq!((w.state.uid.as_deref(), resin(&w, "801"), resin(&w, "802")), (Some("802"), 801, 802));
        assert!(w.notes_next(now()).is_none());
        // one code, and then the pause
        assert_eq!((w.state.attempts.contains_key("801"), w.state.attempts["802"].len()), (false, 1));

        // switched on for the other one too, which has to wait for the same pause
        let mut c = w.config.clone();
        c.prefs_mut(Some("801")).codes.on = true;
        c.uid = Some("801".into());
        w.follow(c);
        w.step();
        assert_eq!((w.state.uid.as_deref(), w.state.attempts.contains_key("801")), (Some("801"), false));
        for _ in 0..8 {
            w.redeem_last = 0;
            w.step();
        }
        assert_eq!((w.state.attempts["801"].len(), w.state.attempts["802"].len()), (2, 2));
        assert!(w.redeem_next(now()).is_none());

        // nothing to watch: not asked any more
        w.notes_last.clear();
        let p = w.config.prefs_mut(Some("801"));
        (p.resin.on, p.realm.on, p.expeditions.on, p.transformer.on) = (false, false, false, false);
        assert_eq!(w.notes_next(now()).unwrap().uid, "802");
        std::fs::remove_dir_all(w.dir).unwrap();
    }

    #[test]
    fn one_account_in_trouble_does_not_stop_the_other() {
        struct Trouble(i64);
        impl Api for Trouble {
            fn roles(&self) -> Result<Vec<Role>, Error> {
                Fake.roles()
            }
            fn notes(&self, role: &Role) -> Result<Notes, Error> {
                if role.uid == "801" { Err(Error::Api { code: self.0, message: "no".into() }) } else { Fake.notes(role) }
            }
            fn redeem(&self, _: &Role, _: &str) -> Result<(), Error> {
                Ok(())
            }
            fn check_in(&self) -> Result<(), Error> {
                unreachable!()
            }
        }
        // Real-Time Notes are off
        let mut w = worker("trouble", Quiet);
        w.api = Some(Box::new(Trouble(10102)));
        w.step();
        w.step();
        assert!(w.state.accounts["801"].notes_problem.is_some() && w.state.notes_problem.is_none());
        assert!(w.state.accounts["802"].notes.is_some());
        // a captcha: nobody is asked for a while
        w.api = Some(Box::new(Trouble(1034)));
        w.notes_last.clear();
        w.step();
        assert!(w.state.notes_problem.is_some() && w.notes_next(now()).is_none());
        std::fs::remove_dir_all(w.dir).unwrap();
    }

    #[test]
    fn each_thing_has_its_own_switch_and_interval() {
        let mut c = Prefs::default();
        assert_eq!(c.notes_every(), Some(600));
        c.resin.on = false;
        assert_eq!(c.notes_every(), Some(1800));
        c.expeditions.every = 0;
        assert_eq!(c.notes_every(), Some(300));
        (c.realm.on, c.expeditions.on, c.transformer.on) = (false, false, false);
        assert_eq!(c.notes_every(), None);
    }

    #[test]
    fn tells_of_each_account_what_it_wants() {
        #[derive(Default)]
        struct Loud(std::cell::RefCell<Vec<String>>);
        impl Platform for &Loud {
            fn cookies(&self) -> Result<Option<Cookies>, String> {
                Ok(None)
            }
            fn notify(&self, title: &str, _: &str) {
                self.0.borrow_mut().push(title.into());
            }
            fn lang(&self) -> Lang {
                Lang::En
            }
        }
        let loud = Loud::default();
        let mut w = worker("tell", &loud);
        w.state.roles = Fake.roles().unwrap();
        let v = serde_json::json!({"current_resin": 150, "max_resin": 200, "resin_recovery_time": 24000});
        for uid in ["801", "802"] {
            w.state.accounts.entry(uid.into()).or_default().notes = Notes::parse(&v, now());
        }
        w.config.prefs_mut(Some("801")).resin_at = 120;
        w.tell();
        w.tell();
        assert_eq!(*loud.0.borrow(), ["Resin · 801"]);
        // the same for both now, but one is off
        w.config.prefs_mut(Some("802")).resin_at = 120;
        w.config.prefs_mut(Some("802")).resin.on = false;
        w.tell();
        assert!(!w.state.accounts["802"].told.contains("resin"));
        // two of the same name are told apart
        w.config.prefs_mut(Some("802")).resin.on = true;
        w.state.roles[0].nickname = "802".into();
        w.tell();
        assert_eq!(loud.0.borrow().last().unwrap(), "Resin · 802 (802)");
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
            fn lang(&self) -> Lang {
                Lang::En
            }
        }
        let dir = std::env::temp_dir().join(format!("resinote-start-{}", std::process::id()));
        let mut w = Worker::new(dir.clone(), Known);
        w.state.roles = Fake.roles().unwrap();
        w.state.uid = Some("802".into());
        let notes = Fake.notes(&w.state.roles[1]).unwrap();
        w.state.accounts.entry("802".into()).or_default().notes = Some(notes);
        (w.state.offers_at, w.state.notes_rest) = (77, 88);
        (w.state.login, w.state.redeem_login, w.state.seen) = (Login::Expired, Login::Good, Some(0));
        w.state.told.insert("login".into());
        w.start();
        // an expired login stays so, and is not told again at each run
        assert_eq!((w.state.login, w.codes_last, w.state.notes_rest), (Login::Expired, 77, 88));
        assert!(w.api.is_some() && w.state.told.contains("login") && w.notes_last["802"] > 0);
        // asked for while no worker was running
        w.state.login = Login::Good;
        w.config.refresh = 1;
        w.start();
        assert_eq!((w.codes_last, w.notes_last.len(), w.state.notes_rest, w.state.refreshed), (0, 0, 0, Some(1)));
        // a new login starts afresh
        w.config.login = 1;
        w.start();
        assert_eq!((w.state.login, w.state.seen, w.state.notes_rest, w.notes_last.len()), (Login::Good, Some(1), 0, 0));
        assert!(w.state.roles.is_empty() && !w.state.told.contains("login"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
