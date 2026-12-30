//! The HoYoLAB endpoints (global servers). None of them is documented; the shapes follow
//! genshin.py (MIT, https://github.com/seriaati/genshin.py).

use crate::cookie::Cookies;
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

const ROLES: &str = "https://api-os-takumi.mihoyo.com/binding/api/getUserGameRolesByCookie";
const NOTES: &str = "https://sg-public-api.hoyolab.com/event/game_record/genshin/api/dailyNote";
const CHECK_IN: &str = "https://sg-hk4e-api.hoyolab.com/event/sol/sign";
const CHECK_IN_ACT: &str = "e202102251931481";
const REDEEM: &str = "https://public-operation-hk4e.hoyoverse.com/common/apicdkey/api/webExchangeCdkey";
const SALT: &str = "6s25p5ox5y14umn1p61aqyyvbvvl3lrt";
const BROWSER: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36";

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// No answer, or one that is not what the API sends
    Network(String),
    /// HoYoLAB said no
    Api { code: i64, message: String },
}

impl Error {
    pub fn is_login(&self) -> bool {
        matches!(self, Error::Api { code: -100 | -1071 | 10001 | 10103, .. })
    }
    pub fn is_too_often(&self) -> bool {
        matches!(self, Error::Api { code: -110 | 1028 | 10101, .. })
    }
    pub fn is_captcha(&self) -> bool {
        matches!(self, Error::Api { code: 1034 | 5003 | 10035 | 10041, .. })
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::Network(e) => write!(f, "{e}"),
            Error::Api { code, message } => write!(f, "{message} ({code})"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Role {
    #[serde(alias = "game_uid")]
    pub uid: String,
    pub region: String,
    pub nickname: String,
    pub level: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notes {
    /// When this was read; the times below are absolute, so that they stay true
    pub at: i64,
    pub resin: i64,
    pub resin_max: i64,
    pub resin_full_at: i64,
    pub realm: i64,
    pub realm_max: i64,
    pub realm_full_at: i64,
    pub tasks: i64,
    pub tasks_max: i64,
    pub tasks_claimed: bool,
    pub bosses_left: i64,
    pub bosses_max: i64,
    pub expeditions_max: i64,
    /// When each one returns
    pub expeditions: Vec<i64>,
    /// None: the player has none
    pub transformer_at: Option<i64>,
}

/// One resin in seconds
const RESIN: i64 = 8 * 60;

impl Notes {
    pub fn parse(v: &Value, at: i64) -> Option<Self> {
        // some numbers come as strings
        let int = |v: &Value| v.as_i64().or_else(|| v.as_str()?.parse().ok());
        let transformer = &v["transformer"];
        Some(Notes {
            at,
            resin: int(&v["current_resin"])?,
            resin_max: int(&v["max_resin"])?,
            resin_full_at: at + int(&v["resin_recovery_time"])?,
            realm: int(&v["current_home_coin"]).unwrap_or(0),
            realm_max: int(&v["max_home_coin"]).unwrap_or(0),
            realm_full_at: at + int(&v["home_coin_recovery_time"]).unwrap_or(0),
            tasks: int(&v["finished_task_num"]).unwrap_or(0),
            tasks_max: int(&v["total_task_num"]).unwrap_or(4),
            tasks_claimed: v["is_extra_task_reward_received"].as_bool().unwrap_or(false),
            bosses_left: int(&v["remain_resin_discount_num"]).unwrap_or(0),
            bosses_max: int(&v["resin_discount_num_limit"]).unwrap_or(3),
            expeditions_max: int(&v["max_expedition_num"]).unwrap_or(5),
            expeditions: v["expeditions"]
                .as_array()
                .map(|all| all.iter().map(|e| at + int(&e["remained_time"]).unwrap_or(0)).collect())
                .unwrap_or_default(),
            transformer_at: transformer["obtained"].as_bool().unwrap_or(false).then(|| {
                let t = &transformer["recovery_time"];
                let part = |k: &str| int(&t[k]).unwrap_or(0);
                at + ((part("Day") * 24 + part("Hour")) * 60 + part("Minute")) * 60 + part("Second")
            }),
        })
    }

    /// Resin grows between two readings too
    pub fn resin_now(&self, now: i64) -> i64 {
        if self.resin >= self.resin_max {
            return self.resin;
        }
        let missing = (self.resin_full_at - now).max(0);
        (self.resin_max - (missing + RESIN - 1) / RESIN).clamp(self.resin, self.resin_max)
    }

    pub fn expeditions_done(&self, now: i64) -> usize {
        self.expeditions.iter().filter(|&&t| t <= now).count()
    }
}

/// What the worker needs from HoYoLAB; tests put something else in its place
pub trait Api {
    fn roles(&self) -> Result<Vec<Role>, Error>;
    fn notes(&self, role: &Role) -> Result<Notes, Error>;
    fn redeem(&self, role: &Role, code: &str) -> Result<(), Error>;
    fn check_in(&self) -> Result<(), Error>;
}

pub struct HoYoLab {
    agent: ureq::Agent,
    cookies: Cookies,
    lang: &'static str,
}

// marked as deprecated for lacking post-quantum algorithms; the default, aws-lc, has them but does
// not cross-compile without a lot of tools
#[allow(deprecated)]
pub(crate) fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        // the login must not follow a redirect to another host
        .max_redirects(0)
        .build()
        .into()
}

/// The signature HoYoLAB wants on requests ("DS")
fn signature(t: i64, r: &str) -> String {
    let hash = Md5::digest(format!("salt={SALT}&t={t}&r={r}"));
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    format!("{t},{r},{hex}")
}

fn unwrap(mut answer: Value) -> Result<Value, Error> {
    match answer["retcode"].as_i64() {
        Some(0) => Ok(answer["data"].take()),
        Some(code) => Err(Error::Api { code, message: answer["message"].as_str().unwrap_or("").to_owned() }),
        None => Err(Error::Network("unexpected answer from HoYoLAB".into())),
    }
}

impl HoYoLab {
    pub fn new(cookies: Cookies, korean: bool) -> Self {
        HoYoLab { agent: agent(), cookies, lang: if korean { "ko-kr" } else { "en-us" } }
    }

    fn get(&self, url: &str, query: &[(&str, &str)], origin: Option<&str>) -> Result<Value, Error> {
        let r: String = std::iter::repeat_with(fastrand::alphabetic).take(6).collect();
        let mut q = self
            .agent
            .get(url)
            .query_pairs(query.iter().copied())
            .header("Cookie", self.cookies.header())
            .header("User-Agent", BROWSER);
        q = match origin {
            Some(o) => q.header("Origin", o).header("Referer", format!("{o}/")),
            None => q
                .header("Referer", "https://act.hoyolab.com/")
                .header("x-rpc-app_version", "1.5.0")
                .header("x-rpc-client_type", "5")
                .header("x-rpc-language", self.lang)
                .header("x-rpc-lang", self.lang)
                .header("ds", signature(crate::now(), &r)),
        };
        read(q.call())
    }
}

fn read(answer: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, Error> {
    let mut answer = answer.map_err(|e| Error::Network(e.to_string()))?;
    let status = answer.status();
    let json = answer.body_mut().read_json().map_err(|e| Error::Network(format!("HTTP {status}: {e}")))?;
    unwrap(json)
}

impl Api for HoYoLab {
    fn roles(&self) -> Result<Vec<Role>, Error> {
        let mut data = self.get(ROLES, &[("game_biz", "hk4e_global")], None)?;
        serde_json::from_value(data["list"].take()).map_err(|e| Error::Network(e.to_string()))
    }

    fn notes(&self, role: &Role) -> Result<Notes, Error> {
        let data = self.get(NOTES, &[("server", &role.region), ("role_id", &role.uid)], None)?;
        Notes::parse(&data, crate::now()).ok_or_else(|| Error::Network("unexpected notes from HoYoLAB".into()))
    }

    fn redeem(&self, role: &Role, code: &str) -> Result<(), Error> {
        let query = [
            ("uid", role.uid.as_str()),
            ("region", &role.region),
            ("lang", &self.lang[..2]),
            ("cdkey", code),
            ("game_biz", "hk4e_global"),
        ];
        self.get(REDEEM, &query, Some("https://genshin.hoyoverse.com")).map(drop)
    }

    fn check_in(&self) -> Result<(), Error> {
        let answer = self
            .agent
            .post(CHECK_IN)
            .query("act_id", CHECK_IN_ACT)
            .query("lang", self.lang)
            .header("Cookie", self.cookies.header())
            .header("User-Agent", BROWSER)
            .header("Referer", "https://act.hoyolab.com/")
            .header("x-rpc-signgame", "hk4e")
            .send_json(serde_json::json!({ "act_id": CHECK_IN_ACT }));
        let data = read(answer)?;
        // retcode 0 with a captcha to solve is not a check-in
        if data["gt_result"]["is_risk"].as_bool() == Some(true) || data["gt"].as_str().is_some_and(|g| !g.is_empty()) {
            return Err(Error::Api { code: 1034, message: "captcha".into() });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signs() {
        // md5("salt=6s25p5ox5y14umn1p61aqyyvbvvl3lrt&t=1&r=abcdef"), from Python's hashlib
        assert_eq!(signature(1, "abcdef"), format!("1,abcdef,{}", include_str!("../tests/signature.txt").trim()));
    }

    fn sample() -> Value {
        json!({
            "current_resin": 100, "max_resin": 200, "resin_recovery_time": "47800",
            "current_home_coin": 1200, "max_home_coin": 2400, "home_coin_recovery_time": "144000",
            "finished_task_num": 4, "total_task_num": 4, "is_extra_task_reward_received": false,
            "remain_resin_discount_num": 1, "resin_discount_num_limit": 3, "max_expedition_num": 5,
            "expeditions": [{"remained_time": "0"}, {"remained_time": "600"}],
            "transformer": {"obtained": true, "recovery_time": {"Day": 1, "Hour": 2, "Minute": 0, "Second": 0}}
        })
    }

    #[test]
    fn reads_notes() {
        let n = Notes::parse(&sample(), 1000).unwrap();
        assert_eq!((n.resin_now(1000), n.resin_now(1000 + 280), n.resin_now(999_999)), (100, 101, 200));
        assert_eq!((n.expeditions_done(1000), n.expeditions_done(1600)), (1, 2));
        assert_eq!(n.transformer_at, Some(1000 + 26 * 3600));
        let mut v = sample();
        v["transformer"] = Value::Null;
        assert_eq!(Notes::parse(&v, 0).unwrap().transformer_at, None);
        // above the cap after using fragile resin
        v["current_resin"] = json!(260);
        v["resin_recovery_time"] = json!("0");
        assert_eq!(Notes::parse(&v, 0).unwrap().resin_now(5), 260);
        assert!(Notes::parse(&json!({}), 0).is_none());
    }
}
