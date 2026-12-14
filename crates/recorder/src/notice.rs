// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / notice
//  Spot the difference, played every two minutes.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::collections::BTreeMap;

use bazus_model::{Change, ChangeKind, Fact, Moment, DAY, HOUR, MINUTE};

type Key<'a> = (ChangeKind, &'a str);

fn by_key(facts: &[Fact]) -> BTreeMap<Key<'_>, &Fact> {
    facts.iter().map(|f| ((f.kind, f.subject.as_str()), f)).collect()
}

/// Compares two pictures of the PC. `last_look` is when the first was taken.
pub fn differences(before: &[Fact], after: &[Fact], last_look: Moment, at: Moment) -> Vec<Change> {
    let (old, new) = (by_key(before), by_key(after));
    let change = |fact: &Fact, before: Option<&Fact>, after: Option<&Fact>| Change {
        at,
        // A normal two-minute gap is precise enough to count as exact. Anything
        // longer is admitted, because the engine treats it differently.
        not_before: (at - last_look > 5 * MINUTE).then_some(last_look),
        kind: fact.kind,
        subject: fact.subject.clone(),
        before: before.map(|f| f.value.clone()),
        after: after.map(|f| f.value.clone()),
        hints: fact.hints.clone(),
    };

    let mut changes = Vec::new();
    for (key, now) in &new {
        match old.get(key) {
            Some(was) if was.value != now.value => changes.push(change(now, Some(was), Some(now))),
            None => changes.push(change(now, None, Some(now))),
            _ => {}
        }
    }
    for (key, was) in &old {
        if !new.contains_key(key) {
            changes.push(change(was, Some(was), None));
        }
    }
    changes
}

/// How far back an install date is still worth remembering. Event logs are
/// read for the same week, so the effects and their causes line up.
const REMEMBERED: Moment = 7 * DAY;

/// Windows writes down the *day* an app was installed, as `20261207`, and not
/// the hour or the time zone. Time zones move a date by up to fourteen hours
/// either way, so the day is widened by that much. A wide window is honest:
/// the engine then knows it cannot prove the order of two things that day.
pub fn install_window(day: &str, now: Moment) -> Option<(Moment, Moment)> {
    if day.len() != 8 || !day.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (year, month, date): (i64, i64, i64) =
        (day[..4].parse().ok()?, day[4..6].parse().ok()?, day[6..].parse().ok()?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&date) {
        return None;
    }
    let midnight = days_since_1970(year, month, date) * DAY;
    let (from, to) = (midnight - 14 * HOUR, (midnight + DAY + 14 * HOUR).min(now));
    (from < to).then_some((from, to))
}

/// Days from 1 January 1970 to a date, by Howard Hinnant's method.
fn days_since_1970(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// What the very first look can still learn about the past week.
///
/// The first look has nothing of its own to compare with. Without this, an
/// app updated the day before Bazus arrived could never be blamed, and that
/// is exactly the update people install Bazus to find. `days` pairs an app's
/// name with the day Windows says it was installed or last updated.
pub fn remembered(facts: &[Fact], days: &[(String, String)], now: Moment) -> Vec<Change> {
    let apps = by_key(facts);
    let mut changes: Vec<Change> = days
        .iter()
        .filter_map(|(subject, day)| {
            let fact = apps.get(&(ChangeKind::App, subject.as_str()))?;
            let (from, to) = install_window(day, now)?;
            (now - to <= REMEMBERED).then(|| Change {
                at: to,
                not_before: Some(from),
                kind: ChangeKind::App,
                subject: fact.subject.clone(),
                // Installed or updated, Windows does not say which.
                before: None,
                after: Some(fact.value.clone()),
                hints: fact.hints.clone(),
            })
        })
        .collect();
    changes.sort_by(|a, b| (a.at, &a.subject).cmp(&(b.at, &b.subject)));
    changes.dedup_by(|a, b| a.subject == b.subject);
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, version: &str) -> Fact {
        Fact { kind: ChangeKind::App, subject: name.into(), value: version.into(), hints: vec![] }
    }

    #[test]
    fn added_changed_removed_and_untouched() {
        let before = [app("Ledger", "11"), app("Paint", "1"), app("Chess", "4")];
        let after = [app("Ledger", "12"), app("Paint", "1"), app("Music", "2")];
        let mut found: Vec<_> = differences(&before, &after, 0, MINUTE)
            .into_iter()
            .map(|c| (c.subject, c.before.is_some(), c.after.is_some()))
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                ("Chess".to_string(), true, false),
                ("Ledger".to_string(), true, true),
                ("Music".to_string(), false, true),
            ]
        );
    }

    #[test]
    fn a_long_absence_is_admitted() {
        let find = |gap| differences(&[], &[app("Ledger", "1")], 1_000, 1_000 + gap)[0].not_before;
        assert_eq!(find(2 * MINUTE), None);
        assert_eq!(find(600 * MINUTE), Some(1_000));
    }

    #[test]
    fn an_install_day_becomes_a_window() {
        let now = days_since_1970(2026, 12, 9) * DAY + 10 * HOUR;
        let (from, to) = install_window("20261207", now).unwrap();
        assert_eq!(from, days_since_1970(2026, 12, 7) * DAY - 14 * HOUR);
        assert_eq!(to, days_since_1970(2026, 12, 8) * DAY + 14 * HOUR);
        // Today's installs end now, not tomorrow.
        assert_eq!(install_window("20261209", now).unwrap().1, now);
        for nonsense in ["", "2026127", "2026-12-07", "20261307", "20261200"] {
            assert_eq!(install_window(nonsense, now), None, "{nonsense}");
        }
        assert_eq!(days_since_1970(1970, 1, 1), 0);
        assert_eq!(days_since_1970(2000, 3, 1), 11_017);
    }

    #[test]
    fn the_first_look_remembers_last_week() {
        let now = days_since_1970(2026, 12, 9) * DAY;
        let facts = [app("Ledger", "12"), app("Paint", "1"), app("Chess", "4")];
        let days = [
            ("Ledger".to_string(), "20261207".to_string()),
            ("Ledger".to_string(), "20261207".to_string()),
            ("Paint".to_string(), "20250101".to_string()),
            ("Gone".to_string(), "20261208".to_string()),
        ];
        let found = remembered(&facts, &days, now);
        assert_eq!(found.len(), 1, "{found:?}");
        let ledger = &found[0];
        assert_eq!((ledger.subject.as_str(), ledger.after.as_deref()), ("Ledger", Some("12")));
        assert!(ledger.not_before.is_some_and(|from| from < ledger.at));
    }
}
