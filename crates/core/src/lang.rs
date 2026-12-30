//! The languages. English and Korean stand in the code, side by side; words.json has the others:
//! Japanese, simplified and traditional Chinese, by the English text. Where one English text needs
//! two translations, "text#Korean text" comes first. ci/words.py looks for what is missing.

use std::collections::BTreeMap;
use std::sync::LazyLock;

static WORDS: LazyLock<BTreeMap<String, [String; 3]>> =
    LazyLock::new(|| serde_json::from_str(include_str!("words.json")).expect("words.json"));

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Ko,
    Ja,
    /// Simplified
    ZhCn,
    /// Traditional
    ZhTw,
}

impl Lang {
    /// From what systems call it: ko-KR, zh-Hant-HK, zh_TW.UTF-8
    pub fn of(locale: &str) -> Self {
        let locale = locale.to_ascii_lowercase().replace('_', "-");
        let mut parts = locale.split(['-', '.', '@']);
        match parts.next() {
            Some("ko") => Lang::Ko,
            Some("ja") => Lang::Ja,
            Some("zh") => {
                let parts: Vec<_> = parts.collect();
                let traditional = !parts.contains(&"hans") && parts.iter().any(|p| ["hant", "tw", "hk", "mo"].contains(p));
                if traditional { Lang::ZhTw } else { Lang::ZhCn }
            }
            _ => Lang::En,
        }
    }

    /// As HoYoLAB calls it
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en-us",
            Lang::Ko => "ko-kr",
            Lang::Ja => "ja-jp",
            Lang::ZhCn => "zh-cn",
            Lang::ZhTw => "zh-tw",
        }
    }

    fn column(self) -> Option<usize> {
        match self {
            Lang::En | Lang::Ko => None,
            Lang::Ja => Some(0),
            Lang::ZhCn => Some(1),
            Lang::ZhTw => Some(2),
        }
    }

    pub fn tr<'a>(self, en: &'a str, ko: &'a str) -> &'a str {
        match self.column() {
            None if self == Lang::Ko => ko,
            None => en,
            Some(i) => WORDS.get(&format!("{en}#{ko}")).or_else(|| WORDS.get(en)).map_or(en, |w| &w[i]),
        }
    }

    /// words.json for this language alone, for the phone apps; empty for English and Korean
    pub fn words(self) -> BTreeMap<&'static str, &'static str> {
        let all = self.column().into_iter().flat_map(|i| WORDS.iter().map(move |(en, w)| (en.as_str(), w[i].as_str())));
        all.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_names_of_languages() {
        for (name, lang) in [
            ("ko-KR", Lang::Ko),
            ("ja_JP.UTF-8", Lang::Ja),
            ("zh-CN", Lang::ZhCn),
            ("zh-Hans-HK", Lang::ZhCn),
            ("zh", Lang::ZhCn),
            ("zh-Hant-TW", Lang::ZhTw),
            ("zh_HK.UTF-8", Lang::ZhTw),
            ("de-DE", Lang::En),
            ("C", Lang::En),
        ] {
            assert_eq!(Lang::of(name), lang, "{name}");
        }
    }

    #[test]
    fn translates() {
        assert_eq!(Lang::Ja.tr("Original Resin", "오리지널 레진"), "天然樹脂");
        assert_eq!((Lang::ZhCn.tr("Now", "현황"), Lang::ZhCn.tr("Now", "가능")), ("状态", "可用"));
        assert_eq!((Lang::En.tr("a", "b"), Lang::Ko.tr("a", "b"), Lang::Ja.tr("a", "b")), ("a", "b", "a"));
        assert!(Lang::Ko.words().is_empty() && Lang::ZhTw.words()["Resin"] == "樹脂");
    }
}
