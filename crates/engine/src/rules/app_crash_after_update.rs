// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 03 app-crash-after-update
//  An app that was fine, a new version, and then it was not.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{gap, Finding, FindingKind};

use super::shared::{app_crashes, change_phrase, crash_line, modules_of, plain, times_word, undo_step};
use super::Rule;
use crate::{draft::Draft, suspects, Window};

pub const RULE: Rule = Rule {
    number: 3,
    id: "app-crash-after-update",
    family: "app-crash",
    kind: FindingKind::Problem,
    title: "An app started crashing after a change",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    for (file, crashes) in app_crashes(window) {
        let app = plain(&file);
        let times: Vec<_> = crashes.iter().map(|e| e.at).collect();
        let modules = modules_of(&crashes);
        let mut names = vec![file.as_str()];
        names.extend(modules.iter().map(String::as_str));

        let Some(suspect) = suspects::find(window, &names, &times, &[]) else { continue };
        // Apps crash on their own more than services do, so a mere
        // coincidence in time is not enough here: the names must be related.
        if !suspect.weighing.linked || crashes.len() < 2 {
            continue;
        }
        let change = suspect.change;
        let mut why = format!(
            "{app} crashed for the first time {} after {} changed, and {} in total.",
            gap(times[0] - change.at),
            change.subject,
            times_word(crashes.len()),
        );
        if let Some(doubt) = suspect.weighing.doubts() {
            why += " ";
            why += doubt;
        }
        found.push(
            Draft::new(&RULE, &file, format!("{app} keeps crashing"))
                .blame(&suspect, format!("{} is making {app} crash", change_phrase(change)))
                .effects(&crashes, |_, e| crash_line(app, e))
                .why(why)
                .next(undo_step(change))
                .finish(),
        );
    }
    found
}

#[cfg(test)]
mod tests {
    use bazus_model::{Change, ChangeKind, Confidence, Event, Level, Moment, Record, DAY, HOUR};

    use crate::investigate;

    /// The first look found Ledger, installed some time in the 38 hours before.
    const FIRST_LOOK: Moment = 10 * DAY;

    fn remembered() -> Record {
        Record::Change(Change {
            at: FIRST_LOOK,
            not_before: Some(FIRST_LOOK - 38 * HOUR),
            kind: ChangeKind::App,
            subject: "Ledger".into(),
            before: None,
            after: Some("12.1".into()),
            hints: vec![],
        })
    }

    fn crash(at: Moment) -> Record {
        Record::Event(Event {
            at,
            source: "Application Error".into(),
            code: 1000,
            channel: "Application".into(),
            level: Level::Error,
            message: String::new(),
            fields: [("AppName".to_string(), "ledger.exe".to_string())].into(),
        })
    }

    /// A week of event logs, read on the first day, with nothing wrong in it.
    fn a_quiet_week() -> Record {
        Record::Event(Event {
            at: FIRST_LOOK - 6 * DAY,
            source: "EventLog".into(),
            code: 6005,
            channel: "System".into(),
            level: Level::Info,
            message: String::new(),
            fields: Default::default(),
        })
    }

    fn verdict(records: &[Record]) -> Option<(Confidence, Option<String>)> {
        investigate(records)
            .into_iter()
            .find(|f| f.rule == "app-crash-after-update")
            .map(|f| (f.confidence, f.culprit))
    }

    #[test]
    fn an_install_from_before_bazus_can_be_blamed() {
        let records = [a_quiet_week(), remembered(), crash(FIRST_LOOK + HOUR), crash(FIRST_LOOK + 2 * HOUR)];
        assert_eq!(verdict(&records), Some((Confidence::Likely, Some("Ledger".into()))));
    }

    #[test]
    fn a_crash_on_the_install_day_itself_stays_possible() {
        // Which came first that day, the install or the crash, nobody knows.
        let records = [a_quiet_week(), remembered(), crash(FIRST_LOOK - HOUR), crash(FIRST_LOOK + HOUR)];
        assert_eq!(verdict(&records).map(|v| v.0), Some(Confidence::Possible));
    }
}
