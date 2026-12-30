//! Redeems what has not been redeemed yet, and remembers how each code went.

use crate::api::{Api, Error, Role};
use crate::codes::Offer;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The site refuses a second code within about five seconds
pub const PAUSE: i64 = 6;
const HOUR: i64 = 3600;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Redeemed,
    /// Used before, here or in the game
    Already,
    /// Expired, used up, or not a code: never tried again
    Refused,
    /// Tried again later
    Later,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attempt {
    pub outcome: Outcome,
    pub at: i64,
    pub tries: u32,
    /// Not before this, for `Later`
    pub next: i64,
    /// What HoYoverse said
    pub message: String,
}

pub type Attempts = BTreeMap<String, Attempt>;

fn judge(error: &Error, tries: u32) -> Option<(Outcome, i64)> {
    if error.is_login() || error.is_too_often() || error.is_captcha() {
        return None;
    }
    let Error::Api { code, .. } = error else { return None };
    Some(match code {
        -2017 | -2018 => (Outcome::Already, 0),
        -1065 | -2001 | -2003 | -2004 | -2006 | -2008 => (Outcome::Refused, 0),
        // no game account
        -1073 => return None,
        // the adventure rank is too low yet
        -2011 | -2021 => (Outcome::Later, 24 * HOUR),
        // not active yet
        -2014 => (Outcome::Later, HOUR),
        // too soon after another code
        -2016 => (Outcome::Later, 60),
        // something new: a few more times, and then no more
        _ if tries >= 5 => (Outcome::Refused, 0),
        _ => (Outcome::Later, 6 * HOUR),
    })
}

/// Whether there is something to do for this offer
pub fn is_open(offer: &Offer, attempts: &Attempts) -> bool {
    let of = |c: &String| attempts.get(c).map(|a| a.outcome);
    !offer.codes.iter().any(|c| matches!(of(c), Some(Outcome::Redeemed | Outcome::Already)))
        && offer.codes.iter().any(|c| of(c) != Some(Outcome::Refused))
}

/// Tries the next code that is due, and returns it with how it went; None when none is. The caller
/// waits `PAUSE` before the next one. An error is one that concerns all codes, such as an expired
/// login; the code stays open.
pub fn next(
    api: &dyn Api,
    role: &Role,
    offers: &[Offer],
    attempts: &Attempts,
    now: i64,
) -> Result<Option<(String, Attempt)>, Error> {
    let today = jiff::Timestamp::from_second(now).unwrap_or_default().strftime("%Y-%m-%d").to_string();
    let due = |c: &&String| attempts.get(*c).is_none_or(|a| a.outcome != Outcome::Refused && a.next <= now);
    let offers = offers.iter().filter(|o| o.is_for(&role.region) && !o.is_over(&today) && is_open(o, attempts));
    let Some(code) = offers.flat_map(|o| &o.codes).find(due) else { return Ok(None) };
    let tries = attempts.get(code).map_or(0, |a| a.tries) + 1;
    let (outcome, wait, message) = match api.redeem(role, code) {
        Ok(()) => (Outcome::Redeemed, 0, String::new()),
        Err(e) => match judge(&e, tries) {
            Some((outcome, wait)) => (outcome, wait, e.to_string()),
            None => return Err(e),
        },
    };
    Ok(Some((code.clone(), Attempt { outcome, at: now, tries, next: now + wait, message })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Notes;
    use std::cell::RefCell;

    /// Answers with a retcode per code, and notes what was asked
    struct Fake(BTreeMap<&'static str, i64>, RefCell<Vec<String>>);
    impl Api for Fake {
        fn roles(&self) -> Result<Vec<Role>, Error> {
            unreachable!()
        }
        fn notes(&self, _: &Role) -> Result<Notes, Error> {
            unreachable!()
        }
        fn check_in(&self) -> Result<(), Error> {
            unreachable!()
        }
        fn redeem(&self, _: &Role, code: &str) -> Result<(), Error> {
            self.1.borrow_mut().push(code.into());
            match self.0.get(code) {
                None | Some(0) => Ok(()),
                Some(&code) => Err(Error::Api { code, message: "no".into() }),
            }
        }
    }

    fn offer(codes: &[&str], until: Option<&str>, servers: &str) -> Offer {
        Offer {
            codes: codes.iter().map(|c| c.to_string()).collect(),
            rewards: "Primogem*60".into(),
            servers: servers.into(),
            found: String::new(),
            until: until.map(Into::into),
        }
    }

    fn run(
        answers: &[(&'static str, i64)],
        offers: &[Offer],
        tried: &mut Attempts,
        now: i64,
    ) -> (Result<Vec<String>, Error>, Vec<String>) {
        let api = Fake(answers.iter().copied().collect(), RefCell::default());
        let role = Role { uid: "800000000".into(), region: "os_asia".into(), nickname: "x".into(), level: 60 };
        let mut redeemed = Vec::new();
        let result = loop {
            match next(&api, &role, offers, tried, now) {
                Ok(Some((code, a))) => {
                    if a.outcome == Outcome::Redeemed {
                        redeemed.push(code.clone());
                    }
                    tried.insert(code, a);
                }
                Ok(None) => break Ok(redeemed),
                Err(e) => break Err(e),
            }
        };
        (result, api.1.into_inner())
    }

    #[test]
    fn redeems_each_code_once() {
        let offers = [offer(&["ONE1"], None, "G"), offer(&["USED"], None, "G"), offer(&["GONE"], None, "G")];
        let mut tried = Attempts::new();
        let (r, asked) = run(&[("USED", -2017), ("GONE", -2001)], &offers, &mut tried, 0);
        assert_eq!((r.unwrap().len(), asked.len()), (1, 3));
        assert_eq!(run(&[], &offers, &mut tried, i64::from(u32::MAX)).1.len(), 0);
    }

    #[test]
    fn a_group_gives_one() {
        let offers = [offer(&["GRP1", "GRP2", "GRP3"], None, "G")];
        let mut tried = Attempts::new();
        assert_eq!(run(&[("GRP1", -2006)], &offers, &mut tried, 0).1, ["GRP1", "GRP2"]);
    }

    #[test]
    fn leaves_out_expired_and_foreign() {
        let offers = [offer(&["PAST"], Some("2026-01-01"), "G"), offer(&["CHINA"], None, "CN")];
        assert!(run(&[], &offers, &mut Attempts::new(), 1_798_000_000).1.is_empty());
    }

    #[test]
    fn an_expired_login_loses_no_code() {
        let offers = [offer(&["ONE1"], None, "G"), offer(&["TWO2"], None, "G")];
        let mut tried = Attempts::new();
        let (r, asked) = run(&[("ONE1", -1071)], &offers, &mut tried, 0);
        assert!(r.unwrap_err().is_login());
        assert_eq!((asked.len(), tried.len()), (1, 0));
        assert_eq!(run(&[], &offers, &mut tried, 1).0.unwrap(), ["ONE1", "TWO2"]);
    }

    #[test]
    fn waits_before_trying_again_and_gives_up_on_the_unknown() {
        let offers = [offer(&["ODD1"], None, "G")];
        let (mut tried, mut asked) = (Attempts::new(), 0);
        for hour in 0..100 {
            asked += run(&[("ODD1", -9999)], &offers, &mut tried, hour * HOUR).1.len();
        }
        assert_eq!((asked, tried["ODD1"].outcome), (5, Outcome::Refused));
    }
}
