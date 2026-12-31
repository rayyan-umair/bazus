// ═══════════════════════════════════════════════════════════════════════
//  bazus · casefile / redact
//  Hides who you are, keeps what went wrong.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! Replacing every private value with `[hidden]` would be safe and useless:
//! "somebody's app failed for somebody". Instead each value gets a stand-in
//! that stays the same throughout the file. `user-1` in one line is `user-1`
//! in the next, so the story still holds together.
//!
//! This is a careful filter and not a guarantee. An app can write anything in
//! a log, in any form. The interface says so before a case is shared.

use std::collections::HashMap;

use regex::{Captures, Regex};
use serde_json::Value;

/// Names that only this PC knows to be private.
#[derive(Debug, Clone, Default)]
pub struct Secrets {
    pub user: String,
    pub computer: String,
}

impl Secrets {
    pub fn of_this_pc() -> Self {
        let read = |name| std::env::var(name).unwrap_or_default();
        Secrets { user: read("USERNAME"), computer: read("COMPUTERNAME") }
    }
}

pub struct Redactor {
    rules: Vec<(&'static str, Regex)>,
    stand_ins: HashMap<(&'static str, String), String>,
    counts: HashMap<&'static str, usize>,
    /// Short texts seen before, and what became of them. The same few hundred
    /// process names appear in every sample, half a million times in a case.
    /// A stand-in never changes, so neither does the answer.
    seen: HashMap<String, String>,
}

impl Redactor {
    pub fn new(secrets: &Secrets) -> Self {
        let rule = |kind, pattern: &str| (kind, Regex::new(pattern).expect("a fixed pattern"));
        let mut rules = vec![
            rule("user", r"(?i)(?P<keep>[a-z]:\\+users\\+)(?P<hide>[^\\/:*?<>|\r\n]+)"),
            rule("account", r"(?P<hide>S-1-5-21(?:-\d+){3,})"),
            rule("email", r"(?i)(?P<hide>[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,})"),
            rule("link", r#"(?i)(?P<hide>\b(?:https?|ftp)://[^\s"'<>]+)"#),
            rule("share", r"(?P<hide>\\\\[A-Za-z0-9._-]{2,}\\[^\s\\]+)"),
            rule("device", r"(?i)(?P<hide>\b(?:[0-9a-f]{2}[:-]){5}[0-9a-f]{2}\b)"),
            rule("address", r"(?P<hide>\b(?:\d{1,3}\.){3}\d{1,3}\b)"),
            rule("address", r"(?i)(?P<hide>\b(?:[0-9a-f]{1,4}:){3,7}[0-9a-f]{1,4}\b)"),
        ];
        // Names without a pattern can only be found by knowing them. Very
        // short ones are skipped: a user called "al" would shred every word.
        for (kind, name) in [("computer", &secrets.computer), ("user", &secrets.user)] {
            if name.chars().count() >= 3 {
                let pattern =
                    format!(r"(?i)(?P<before>^|[^\p{{L}}\p{{N}}])(?P<hide>{})", regex::escape(name));
                rules.push(rule(kind, &pattern));
            }
        }
        Redactor { rules, stand_ins: HashMap::new(), counts: HashMap::new(), seen: HashMap::new() }
    }

    /// Cleans every piece of text inside a JSON value, however deep.
    pub fn clean(&mut self, value: &mut Value) {
        match value {
            Value::String(text) => *text = self.text(text),
            Value::Array(items) => items.iter_mut().for_each(|item| self.clean(item)),
            Value::Object(fields) => {
                for (name, field) in fields.iter_mut() {
                    // The name of a wireless network is an address in disguise,
                    // and so is every name this PC looked up.
                    let (kind, secret) = match name.as_str() {
                        "SSID" | "ProfileName" => ("network", true),
                        "BSSID" | "PeerMac" | "LocalMac" => ("device", true),
                        "QueryName" => ("site", true),
                        _ => ("", false),
                    };
                    match field {
                        Value::String(text) if secret && !text.is_empty() => {
                            *text = self.stand_in(kind, text);
                        }
                        other => self.clean(other),
                    }
                }
            }
            _ => {}
        }
    }

    pub fn text(&mut self, text: &str) -> String {
        const SHORT: usize = 80;
        const MOST: usize = 20_000;
        if let Some(known) = self.seen.get(text) {
            return known.clone();
        }
        let result = self.replace(text);
        if text.len() <= SHORT && self.seen.len() < MOST {
            self.seen.insert(text.into(), result.clone());
        }
        result
    }

    fn replace(&mut self, text: &str) -> String {
        let mut result = text.to_string();
        for place in 0..self.rules.len() {
            let (kind, pattern) = (self.rules[place].0, self.rules[place].1.clone());
            result = pattern
                .replace_all(&result, |found: &Captures| {
                    let part = |name| found.name(name).map_or("", |m| m.as_str());
                    format!("{}{}{}", part("keep"), part("before"), self.stand_in(kind, part("hide")))
                })
                .into_owned();
        }
        result
    }

    /// The same, with `user-1` and `user-2` both as `user`.
    pub fn without_numbers(&mut self, text: &str) -> String {
        let mut result = self.text(text);
        for stand_in in self.stand_ins.values() {
            let plain = stand_in.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('-');
            result = result.replace(stand_in.as_str(), plain);
        }
        result
    }

    fn stand_in(&mut self, kind: &'static str, value: &str) -> String {
        // Already a stand-in from an earlier rule.
        if value.strip_prefix(kind).is_some_and(|rest| {
            rest.strip_prefix('-').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        }) {
            return value.to_string();
        }
        let count = &mut self.counts;
        self.stand_ins
            .entry((kind, value.to_lowercase()))
            .or_insert_with(|| {
                let next = count.entry(kind).or_default();
                *next += 1;
                format!("{kind}-{next}")
            })
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn redactor() -> Redactor {
        Redactor::new(&Secrets { user: "leila".into(), computer: "FRONT-DESK".into() })
    }

    #[test]
    fn private_things_go() {
        let text = redactor().text(
            r"C:\Users\omar.k\a.txt leila@example.com 10.0.0.7 S-1-5-21-11-22-33-1001 \\files01\payroll on front-desk, https://example.com/x?token=1",
        );
        for secret in ["omar", "leila", "10.0.0.7", "S-1-5-21", "files01", "front-desk", "token"] {
            assert!(!text.to_lowercase().contains(&secret.to_lowercase()), "{secret} is still in: {text}");
        }
        assert!(text.contains("a.txt"));
    }

    #[test]
    fn the_same_person_stays_the_same_person() {
        let mut r = redactor();
        let first = r.text(r"C:\Users\omar\one");
        let second = r.text(r"C:\Users\OMAR\two");
        let other = r.text(r"C:\Users\priya\three");
        assert_eq!(first.replace("one", ""), second.replace("two", ""));
        assert_ne!(first.replace("one", ""), other.replace("three", ""));
    }

    #[test]
    fn useful_things_stay() {
        let text = r"spoolsv.exe crashed in C:\Windows\System32\ctslz4ui.dll with 0x80070070";
        assert_eq!(redactor().text(text), text);
    }

    #[test]
    fn network_names_are_found_by_their_field() {
        let mut value =
            json!({ "fields": { "SSID": "Leila Home 5G", "QueryName": "clinic.example" }, "n": 3 });
        redactor().clean(&mut value);
        assert_eq!(value, json!({ "fields": { "SSID": "network-1", "QueryName": "site-1" }, "n": 3 }));
    }

    #[test]
    fn version_numbers_with_four_parts_are_a_known_loss() {
        // 31.0.15.5222 is safe because an address part has at most three
        // digits. 1.2.3.4 is not, and hiding it is the right mistake to make.
        assert_eq!(redactor().text("driver 31.0.15.5222"), "driver 31.0.15.5222");
        assert_eq!(redactor().text("version 1.2.3.4"), "version address-1");
    }
}
