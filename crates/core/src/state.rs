//! Two files: config.json is what the user chose, state.json what the worker found out.
//! Neither holds the login.

use crate::api::{Notes, Role};
use crate::codes::Offer;
use crate::redeem::Attempts;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

pub const CONFIG: &str = "config.json";
pub const STATE: &str = "state.json";

/// Whether something is looked after, and how often
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Watch {
    pub on: bool,
    /// In minutes
    pub every: i64,
}

impl Watch {
    const fn each(every: i64) -> Self {
        Watch { on: true, every }
    }

    /// In seconds. The file can be edited by hand; HoYoLAB must not be asked all the time
    pub fn seconds(&self) -> i64 {
        self.every.clamp(5, 24 * 60) * 60
    }
}

/// What can be chosen for each game account
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Looks for codes and redeems them
    pub codes: Watch,
    pub resin: Watch,
    pub realm: Watch,
    pub expeditions: Watch,
    pub transformer: Watch,
    pub notify: bool,
    /// Tell when resin reaches this
    pub resin_at: i64,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            codes: Watch::each(30),
            resin: Watch::each(10),
            realm: Watch::each(60),
            expeditions: Watch::each(30),
            transformer: Watch::each(60),
            notify: true,
            resin_at: 180,
        }
    }
}

impl Prefs {
    /// HoYoLAB sends the four together, so the shortest interval of those that are on counts
    pub fn notes_every(&self) -> Option<i64> {
        let four = [self.resin, self.realm, self.expeditions, self.transformer];
        four.iter().filter(|w| w.on).map(Watch::seconds).min()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// For accounts without their own. At the top level of the file, where 0.1.0 had its only ones
    #[serde(flatten)]
    pub base: Prefs,
    /// By uid
    pub accounts: BTreeMap<String, Prefs>,
    /// Once for the login, not for each game account
    pub auto_check_in: bool,
    /// Go on without the window
    pub background: bool,
    /// Which game account is shown, where the login has several
    pub uid: Option<String>,
    /// Goes up to ask the worker to look again now, or for a changed login
    pub refresh: u64,
    pub login: u64,
}

impl Config {
    pub fn prefs(&self, uid: Option<&str>) -> &Prefs {
        uid.and_then(|uid| self.accounts.get(uid)).unwrap_or(&self.base)
    }

    /// To change them for this account alone; before any is known, for all to come
    pub fn prefs_mut(&mut self, uid: Option<&str>) -> &mut Prefs {
        match uid {
            Some(uid) => self.accounts.entry(uid.to_owned()).or_insert_with(|| self.base.clone()),
            None => &mut self.base,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Login {
    Missing,
    Good,
    Expired,
}

/// What was found out about one game account
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub notes: Option<Notes>,
    pub notes_problem: Option<String>,
    pub redeem_problem: Option<String>,
    pub redeem_due: i64,
    /// What the user has been told and is still so
    pub told: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub login: Login,
    /// The redemption site has its own token, which can run out before the other
    pub redeem_login: Login,
    pub roles: Vec<Role>,
    /// The one shown, if the user has not chosen
    pub uid: Option<String>,
    /// By uid
    pub accounts: BTreeMap<String, Account>,
    /// This and `redeem_problem` concern the login, and so all accounts
    pub notes_problem: Option<String>,
    pub offers: Vec<Offer>,
    pub offers_at: i64,
    pub offers_problem: Option<String>,
    pub redeem_problem: Option<String>,
    /// Per game account
    pub attempts: BTreeMap<String, Attempts>,
    /// The day (China time, as HoYoLAB counts) of the last check-in
    pub checked_in: Option<String>,
    pub check_in_problem: Option<String>,
    /// Not before these times: after an error, or because there is nothing to do yet
    pub notes_rest: i64,
    pub redeem_due: i64,
    pub check_in_due: i64,
    /// The `Config::login` all this belongs to
    pub seen: Option<u64>,
    /// The `Config::refresh` that has been followed
    pub refreshed: Option<u64>,
    /// As in `Account`, for the login
    pub told: BTreeSet<String>,
}

impl Default for State {
    fn default() -> Self {
        State {
            login: Login::Missing,
            redeem_login: Login::Missing,
            roles: Vec::new(),
            uid: None,
            accounts: BTreeMap::new(),
            notes_problem: None,
            offers: Vec::new(),
            offers_at: 0,
            offers_problem: None,
            redeem_problem: None,
            attempts: BTreeMap::new(),
            checked_in: None,
            check_in_problem: None,
            notes_rest: 0,
            redeem_due: 0,
            check_in_due: 0,
            seen: None,
            refreshed: None,
            told: BTreeSet::new(),
        }
    }
}

/// A missing file is the default; a broken one is an error, so that it is not written over
pub fn load<T: DeserializeOwned + Default>(file: &Path) -> io::Result<T> {
    match std::fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::from),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}

/// All or nothing: a reader never sees half a file
pub fn save<T: Serialize>(file: &Path, value: &T) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = file.with_extension(format!("{}.part", std::process::id()));
    std::fs::write(&part, serde_json::to_vec_pretty(value)?)?;
    std::fs::rename(part, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_of_0_1_0_hold_for_every_account() {
        let old = r#"{"codes":{"on":false,"every":60},"resin_at":120,"auto_check_in":true,"uid":"801","login":3}"#;
        let mut c: Config = serde_json::from_str(old).unwrap();
        assert_eq!((c.auto_check_in, c.login, c.uid.as_deref()), (true, 3, Some("801")));
        assert_eq!((c.prefs(Some("801")).resin_at, c.prefs(Some("802")).codes.on), (120, false));
        assert!(c.prefs(None).notify);

        // a change starts from them, and stays with its account
        c.prefs_mut(Some("801")).notify = false;
        let c: Config = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!((c.prefs(Some("801")).resin_at, c.prefs(Some("801")).notify), (120, false));
        assert!(c.prefs(Some("802")).notify && c.base.notify);
    }
}
