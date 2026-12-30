//! The HoYoLAB login. It is a secret: it has no Debug output and is never written to the state file.

use std::collections::BTreeMap;

const KEPT: [&str; 10] = [
    "ltuid_v2",
    "ltmid_v2",
    "ltoken_v2",
    "account_id_v2",
    "account_mid_v2",
    "cookie_token_v2",
    "ltuid",
    "ltoken",
    "account_id",
    "cookie_token",
];

#[derive(Clone, PartialEq)]
pub struct Cookies(BTreeMap<String, String>);

impl Cookies {
    /// Reads a Cookie header, the JSON a cookie extension exports, or rows copied from the
    /// browser's cookie table. Only the login cookies are kept.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let mut found = BTreeMap::new();
        let mut take = |name: &str, value: &str| {
            let (name, value) = (name.trim(), value.trim().trim_matches('"'));
            let plain = value.bytes().all(|b| b.is_ascii_graphic() && !b";,\"\\".contains(&b));
            if KEPT.contains(&name) && !value.is_empty() && plain {
                found.insert(name.to_owned(), value.to_owned());
            }
        };
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(text) {
            for c in json.as_array()? {
                if let (Some(n), Some(v)) = (c["name"].as_str(), c["value"].as_str()) {
                    take(n, v);
                }
            }
        } else {
            let text = text.strip_prefix("Cookie:").or(text.strip_prefix("cookie:")).unwrap_or(text);
            for part in text.split([';', '\n']) {
                let mut columns = part.split('\t');
                match (columns.next(), columns.next()) {
                    (Some(n), Some(v)) => take(n, v),
                    _ => {
                        if let Some((n, v)) = part.split_once('=') {
                            take(n, v);
                        }
                    }
                }
            }
        }
        let cookies = Cookies(found);
        (cookies.can_read_notes() || cookies.can_redeem()).then_some(cookies)
    }

    fn has(&self, names: &[&str]) -> bool {
        names.iter().all(|n| self.0.contains_key(*n))
    }

    pub fn can_read_notes(&self) -> bool {
        self.has(&["ltoken_v2", "ltuid_v2"]) || self.has(&["ltoken_v2", "ltmid_v2"]) || self.has(&["ltoken", "ltuid"])
    }

    /// The redemption site wants another token than the notes do
    pub fn can_redeem(&self) -> bool {
        self.has(&["cookie_token_v2", "account_mid_v2"])
            || self.has(&["cookie_token_v2", "account_id_v2"])
            || self.has(&["cookie_token", "account_id"])
    }

    pub fn header(&self) -> String {
        self.0.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_three_shapes() {
        let header = "Cookie: _ga=x; ltoken_v2=v2_a; ltuid_v2=1; cookie_token_v2=v2_b; account_id_v2=1";
        let json = r#"[{"name":"ltoken_v2","value":"v2_a"},{"name":"ltuid_v2","value":"1"},
            {"name":"cookie_token_v2","value":"v2_b"},{"name":"account_id_v2","value":"1"},{"name":"_ga","value":"x"}]"#;
        let table = "ltoken_v2\tv2_a\t.hoyolab.com\t/\nltuid_v2\t1\t.hoyolab.com\ncookie_token_v2\tv2_b\t/\naccount_id_v2\t1\t/";
        for text in [header, json, table] {
            let c = Cookies::parse(text).unwrap();
            assert!(c.can_read_notes() && c.can_redeem());
            assert_eq!(c.header(), "account_id_v2=1; cookie_token_v2=v2_b; ltoken_v2=v2_a; ltuid_v2=1");
        }
    }

    #[test]
    fn refuses_what_is_no_login() {
        for text in ["", "hello", "{}", "[]", "ltuid_v2=1", "ltoken_v2=a\r\nX: y; other=1"] {
            assert!(Cookies::parse(text).is_none(), "{text}");
        }
    }

    #[test]
    fn notes_alone_do_not_redeem() {
        let c = Cookies::parse("ltoken_v2=a; ltuid_v2=1").unwrap();
        assert!(c.can_read_notes() && !c.can_redeem());
    }
}
