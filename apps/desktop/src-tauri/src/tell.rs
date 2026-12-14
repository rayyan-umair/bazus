// ═══════════════════════════════════════════════════════════════════════
//  bazus · desktop / tell
//  Taps you on the shoulder once. Never twice for the same thing.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use anyhow::Result;
use bazus_engine::{dismiss::without_dismissed, investigate};
use bazus_model::{Finding, Moment, DAY};
use bazus_recorder::now;
use bazus_store::Store;
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

const TOLD: &str = "already told";
const SILENT: &str = "notifications off";

/// Something that happened last week is for the list, not for an interruption.
const FRESH: Moment = DAY;

pub fn is_on(store: &Store) -> Result<bool> {
    Ok(store.note(SILENT)?.as_deref() != Some("yes"))
}

pub fn switch(store: &Store, on: bool) -> Result<()> {
    Ok(store.set_note(SILENT, if on { "no" } else { "yes" })?)
}

fn told(store: &Store) -> Result<Option<Vec<String>>> {
    Ok(store.note(TOLD)?.and_then(|text| serde_json::from_str(&text).ok()))
}

/// Lets Bazus speak up again if a problem that was called fixed comes back.
pub fn forget(store: &Store, finding: &str) -> Result<()> {
    let mut known = told(store)?.unwrap_or_default();
    known.retain(|id| id != finding);
    Ok(store.set_note(TOLD, &serde_json::to_string(&known)?)?)
}

pub fn check(app: &AppHandle, store: &Store) -> Result<()> {
    let findings = investigate(&store.records(now() - 14 * DAY, now())?);
    let findings = without_dismissed(findings, &store.dismissed()?);
    let known = told(store)?;
    let news = what_is_new(&findings, known.as_deref(), now());

    if let (Some((title, body)), true) = (announce(&news), is_on(store)?) {
        app.notification().builder().title(title).body(body).show()?;
    }
    // Remembered even when notifications are off. Switching them on later
    // should not release a flood of old news.
    let ids: Vec<&str> = findings.iter().map(|f| f.id.as_str()).collect();
    let mut all: Vec<&str> =
        known.iter().flatten().map(String::as_str).filter(|id| !ids.contains(id)).collect();
    all.extend(ids);
    let all = &all[all.len().saturating_sub(500)..];
    Ok(store.set_note(TOLD, &serde_json::to_string(all)?)?)
}

/// `None` for `known` means Bazus has never looked before. Everything is new
/// then, so nothing is news. The window shows it all anyway.
fn what_is_new<'a>(findings: &'a [Finding], known: Option<&[String]>, now: Moment) -> Vec<&'a Finding> {
    let Some(known) = known else { return Vec::new() };
    findings.iter().filter(|f| !known.contains(&f.id) && now - f.last_at < FRESH).collect()
}

/// One message, however much went wrong at once.
fn announce(news: &[&Finding]) -> Option<(String, String)> {
    match news {
        [] => None,
        [one] => Some((one.headline.clone(), one.cause.clone())),
        more => Some((
            format!("{} things went wrong", more.len()),
            more.iter().take(3).map(|f| f.headline.as_str()).collect::<Vec<_>>().join("\n"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bazus_model::{Confidence, FindingKind};

    fn finding(id: &str, last_at: Moment) -> Finding {
        Finding {
            id: id.into(),
            rule: String::new(),
            kind: FindingKind::Problem,
            subject: String::new(),
            headline: format!("{id} broke"),
            cause: "Because".into(),
            confidence: Confidence::Likely,
            why: String::new(),
            next_step: String::new(),
            first_at: 0,
            last_at,
            count: 1,
            culprit: None,
            evidence: vec![],
        }
    }

    #[test]
    fn the_first_look_is_silent_and_old_news_stays_old() {
        let all = [finding("a", 10 * DAY), finding("b", 10 * DAY), finding("old", 5 * DAY)];
        assert!(what_is_new(&all, None, 10 * DAY).is_empty());
        let new = what_is_new(&all, Some(&["a".to_string()]), 10 * DAY);
        assert_eq!(new.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["b"]);
    }

    #[test]
    fn many_problems_make_one_message() {
        let (a, b) = (finding("a", 0), finding("b", 0));
        assert_eq!(announce(&[]), None);
        assert_eq!(announce(&[&a]).unwrap().0, "a broke");
        assert_eq!(announce(&[&a, &b]).unwrap().0, "2 things went wrong");
    }
}
