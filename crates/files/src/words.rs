//! Plenty Files' words: `words/en.json` (0.20.4's strings exactly, by their names, made by `tools/words.py`),
//! `words/changed.json` (the ones the design handover rewords on purpose, each replacing 0.20.4's under its name) and
//! `words/new.json` (the rewrite's new words, never replacing one of 0.20.4's). Every word the engine gives a person
//! comes from here.

use std::collections::HashMap;
use std::sync::OnceLock;

fn read(text: &str) -> HashMap<String, String> {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| v.get("words").and_then(|w| w.as_object()).cloned())
        .map(|o| {
            o.into_iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

fn table() -> &'static HashMap<String, String> {
    static T: OnceLock<HashMap<String, String>> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = read(include_str!("../words/en.json"));
        t.extend(read(include_str!("../words/changed.json")));
        for (k, v) in read(include_str!("../words/new.json")) {
            t.entry(k).or_insert(v);
        }
        t
    })
}

/// Whether there's a word for `key`.
pub fn has(key: &str) -> bool {
    table().contains_key(key)
}

/// A word by its key. A missing key gives the key itself (a mistake a test catches, never a crash).
pub fn w(key: &str) -> String {
    table().get(key).cloned().unwrap_or_else(|| key.to_string())
}

/// A word with its blanks filled: `%1$s`, `%2$d`… by number, then plain `%s` and `%d` in turn.
pub fn fill(key: &str, args: &[&str]) -> String {
    fill_text(&w(key), args)
}

/// [`fill`] for text already looked up.
pub fn fill_text(text: &str, args: &[&str]) -> String {
    let mut s = text.to_string();
    let mut numbered = false;
    for (i, a) in args.iter().enumerate() {
        for f in ["s", "d"] {
            let mark = format!("%{}${f}", i + 1);
            if s.contains(&mark) {
                numbered = true;
                s = s.replace(&mark, a);
            }
        }
    }
    if numbered {
        return s;
    }
    let mut out = String::with_capacity(s.len());
    let mut next = args.iter();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' && matches!(chars.peek(), Some('s') | Some('d')) {
            chars.next();
            out.push_str(next.next().copied().unwrap_or(""));
        } else {
            out.push(c);
        }
    }
    out
}

/// A counted word: `key#one` for 1, else `key#other`, with the number filled in.
pub fn count(key: &str, n: i64) -> String {
    let k = if n == 1 {
        format!("{key}#one")
    } else {
        format!("{key}#other")
    };
    fill(&k, &[&n.to_string()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_fill_and_count() {
        assert_eq!(w("app_home_name"), "Files");
        assert_eq!(w("f_this_phone"), "This phone");
        assert_eq!(w("f_tab_browse"), "Browse");
        assert_eq!(w("nope_never"), "nope_never");
    }

    #[test]
    fn every_word_the_engine_asks_for_is_there() {
        let re = regex::Regex::new(
            r#""((?:f|fs|fn|k|c|ps|sh|fi|dv|ar|df|ho|ts|pdf|s|ix|mv)_[a-z0-9_]+)""#,
        )
        .unwrap();
        let mut missing = Vec::new();
        for src in crate::SOURCES.iter() {
            for c in re.captures_iter(src) {
                let k = &c[1];
                if !has(k) && !has(&format!("{k}#other")) {
                    missing.push(k.to_string());
                }
            }
        }
        assert!(missing.is_empty(), "missing words: {missing:?}");
    }

    #[test]
    fn new_words_never_replace_0_20_4s() {
        let en = read(include_str!("../words/en.json"));
        let new = read(include_str!("../words/new.json"));
        let clash: Vec<&String> = new.keys().filter(|k| en.contains_key(*k)).collect();
        assert!(clash.is_empty(), "{clash:?}");
        let changed = read(include_str!("../words/changed.json"));
        assert!(
            changed.keys().all(|k| en.contains_key(k)),
            "changed words must be 0.20.4's"
        );
    }
}
