//! Which promo codes exist: the Genshin wiki's table first, a community API second.

use serde::{Deserialize, Serialize};
use serde_json::Value;

const WIKI: &str = "https://genshin-impact.fandom.com/api.php?action=parse&page=Promotional_Code&prop=wikitext&format=json&formatversion=2";
const SERIA: &str = "https://hoyo-codes.seria.moe/codes?game=genshin";
const AGENT: &str = concat!("resinote/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    /// Usually one. Where there are more, an account can use only one of them
    pub codes: Vec<String>,
    pub rewards: String,
    /// As the wiki writes it: G or A for all, else NA, EU, SEA, SAR, CN
    pub servers: String,
    pub found: String,
    /// The last day (UTC), where it is known
    pub until: Option<String>,
}

impl Offer {
    pub fn is_for(&self, region: &str) -> bool {
        let mine = match region {
            "os_usa" => "NA",
            "os_euro" => "EU",
            "os_asia" => "SEA",
            "os_cht" => "SAR",
            _ => return true,
        };
        let mut named = self.servers.split(|c: char| !c.is_ascii_alphabetic()).filter(|s| !s.is_empty()).peekable();
        named.peek().is_none() || named.any(|s| matches!(s, "G" | "A") || s == mine)
    }

    pub fn is_over(&self, today: &str) -> bool {
        self.until.as_deref().is_some_and(|day| day < today)
    }
}

pub fn valid(code: &str) -> bool {
    (4..=32).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn day(text: &str) -> Option<String> {
    let day = text.get(..10)?;
    day.parse::<jiff::civil::Date>().ok().map(|_| day.to_owned())
}

/// Takes out every `open`...`close`
fn without(text: &str, open: &str, close: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once(open) {
        out.push_str(before);
        rest = after.split_once(close).map_or("", |(_, r)| r);
    }
    out + rest
}

/// The parts of a template, from after its `{{` to its `}}`; links and templates inside stay whole
fn parts(text: &str) -> Vec<String> {
    let (mut parts, mut depth, mut rest) = (vec![String::new()], 0, text);
    while let Some(c) = rest.chars().next() {
        let pair = rest.get(..2).unwrap_or("");
        let step = match pair {
            "}}" if depth == 0 => break,
            "{{" | "[[" => {
                depth += 1;
                2
            }
            "}}" | "]]" => {
                depth -= 1;
                2
            }
            _ => c.len_utf8(),
        };
        if c == '|' && depth <= 0 {
            parts.push(String::new());
        } else {
            parts.last_mut().unwrap().push_str(&rest[..step]);
        }
        rest = &rest[step..];
    }
    parts
}

/// The rows of the wiki's table of active codes
pub fn parse_wiki(wikitext: &str) -> Vec<Offer> {
    let text = without(wikitext, "<!--", "-->");
    let Some((_, active)) = text.split_once("==Active Codes==").or_else(|| text.split_once("== Active Codes =="))
    else {
        return Vec::new();
    };
    let active = active.split_once("\n==").map_or(active, |(a, _)| a);
    let mut offers = Vec::new();
    for row in active.split("{{Code Row").skip(1) {
        let (mut plain, mut is_code) = (Vec::new(), true);
        let all = parts(row);
        if !all[0].trim().is_empty() {
            continue; // {{Code Row/Header}}
        }
        for part in &all[1..] {
            match part.split_once('=') {
                Some((key, value)) if !key.trim().is_empty() && key.trim().bytes().all(|b| b.is_ascii_alphanumeric()) => {
                    if key.trim() == "notacode" && value.trim() == "yes" {
                        is_code = false;
                    }
                }
                _ => plain.push(part.trim()),
            }
        }
        let at = |i: usize| plain.get(i).copied().unwrap_or("");
        let codes: Vec<String> =
            at(0).split(';').map(|c| c.trim().to_ascii_uppercase()).filter(|c| valid(c)).collect();
        if is_code && !codes.is_empty() {
            offers.push(Offer {
                codes,
                rewards: at(2).to_owned(),
                servers: at(1).to_owned(),
                found: at(3).to_owned(),
                until: day(at(4)),
            });
        }
    }
    offers
}

fn parse_seria(v: &Value) -> Option<Vec<Offer>> {
    let ok = v["codes"].as_array()?.iter().filter(|c| c["status"] == "OK");
    let offers = ok.filter_map(|c| {
        let code = c["code"].as_str()?.to_ascii_uppercase();
        valid(&code).then(|| Offer {
            codes: vec![code],
            rewards: c["rewards"].as_str().unwrap_or("").to_owned(),
            servers: String::new(),
            found: String::new(),
            until: None,
        })
    });
    Some(offers.collect())
}

/// Adds what the first list does not have
pub fn merge(mut first: Vec<Offer>, second: Vec<Offer>) -> Vec<Offer> {
    for o in second {
        if !first.iter().any(|f| f.codes.iter().any(|c| o.codes.contains(c))) {
            first.push(o);
        }
    }
    first
}

/// Both lists together. One of the two sites may be down
pub fn fetch() -> Result<Vec<Offer>, String> {
    let agent = crate::api::agent();
    let get = |url: &str| -> Result<Value, String> {
        let mut answer = agent.get(url).header("User-Agent", AGENT).call().map_err(|e| e.to_string())?;
        if answer.status() != 200 {
            return Err(format!("HTTP {}", answer.status()));
        }
        answer.body_mut().read_json().map_err(|e| e.to_string())
    };
    let wiki = get(WIKI).and_then(|v| {
        let offers = parse_wiki(v["parse"]["wikitext"].as_str().unwrap_or(""));
        // the table always has rows: none means that the page is written differently now
        if offers.is_empty() { Err("no codes found on the page".into()) } else { Ok(offers) }
    });
    let seria = get(SERIA).and_then(|v| parse_seria(&v).ok_or_else(|| "unexpected answer".to_owned()));
    match (wiki, seria) {
        (Err(a), Err(b)) => Err(format!("wiki: {a}; hoyo-codes: {b}")),
        (a, b) => Ok(merge(a.unwrap_or_default(), b.unwrap_or_default())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_real_page() {
        let v: Value = serde_json::from_str(include_str!("../tests/wiki.json")).unwrap();
        let offers = parse_wiki(v["parse"]["wikitext"].as_str().unwrap());
        assert_eq!(offers.len(), 11, "{offers:#?}");
        assert_eq!(offers[0].codes, ["TSARITSA"]);
        assert_eq!((offers[0].found.as_str(), &offers[0].until), ("2026-12-29", &None));
        let arms = offers.iter().find(|o| o.codes[0] == "TSARITSASCALLTOARMS").unwrap();
        assert_eq!(arms.until.as_deref(), Some("2027-01-15"));
        assert!(!arms.is_over("2027-01-15") && arms.is_over("2027-01-16"));
        let group = offers.iter().find(|o| o.codes[0] == "GS73XIABBB").unwrap();
        assert_eq!(group.codes.len(), 5);
    }

    #[test]
    fn skips_rows_that_are_no_code() {
        let page = "==Active Codes==\n{{Code Row/Header}}\n{{Code Row|[https://x.y/?a=b Prime]|G|notacode=yes|a}}\n\
            {{Code Row|GOODCODE|NA;EU|{{Item|Mora|5}}*1|2026-01-01|2026-02-01}}\n==Expired Codes==\n{{Code Row|OLDCODE|G|x}}";
        let offers = parse_wiki(page);
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].rewards, "{{Item|Mora|5}}*1");
        assert!(offers[0].is_for("os_euro") && !offers[0].is_for("os_asia"));
        assert!(parse_wiki("").is_empty());
    }

    #[test]
    fn merges_by_code() {
        let o = |c: &[&str]| Offer {
            codes: c.iter().map(|c| c.to_string()).collect(),
            rewards: String::new(),
            servers: String::new(),
            found: String::new(),
            until: None,
        };
        assert_eq!(merge(vec![o(&["AAAA", "BBBB"])], vec![o(&["BBBB"]), o(&["CCCC"])]).len(), 2);
    }
}
