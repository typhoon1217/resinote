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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Looks for codes and redeems them
    pub codes: Watch,
    pub resin: Watch,
    pub realm: Watch,
    pub expeditions: Watch,
    pub transformer: Watch,
    pub auto_check_in: bool,
    pub notify: bool,
    /// Tell when resin reaches this
    pub resin_at: i64,
    /// Go on without the window
    pub background: bool,
    /// Which game account, where the login has several
    pub uid: Option<String>,
    /// Goes up to ask the worker to look again now, or for a changed login
    pub refresh: u64,
    pub login: u64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            codes: Watch::each(30),
            resin: Watch::each(10),
            realm: Watch::each(60),
            expeditions: Watch::each(30),
            transformer: Watch::each(60),
            auto_check_in: false,
            notify: true,
            resin_at: 180,
            background: false,
            uid: None,
            refresh: 0,
            login: 0,
        }
    }
}

impl Config {
    /// HoYoLAB sends the four together, so the shortest interval of those that are on counts
    pub fn notes_every(&self) -> Option<i64> {
        let four = [self.resin, self.realm, self.expeditions, self.transformer];
        four.iter().filter(|w| w.on).map(Watch::seconds).min()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Login {
    Missing,
    Good,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub login: Login,
    /// The redemption site has its own token, which can run out before the other
    pub redeem_login: Login,
    pub roles: Vec<Role>,
    pub uid: Option<String>,
    pub notes: Option<Notes>,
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
    /// What the user has been told and is still so
    pub told: BTreeSet<String>,
}

impl Default for State {
    fn default() -> Self {
        State {
            login: Login::Missing,
            redeem_login: Login::Missing,
            roles: Vec::new(),
            uid: None,
            notes: None,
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
            told: BTreeSet::new(),
        }
    }
}

impl State {
    pub fn role(&self) -> Option<&Role> {
        self.roles.iter().find(|r| Some(&r.uid) == self.uid.as_ref())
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
