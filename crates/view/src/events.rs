// ═══════════════════════════════════════════════════════════════════════
//  bazus · view / events
//  Event Viewer, for people who would rather not open Event Viewer.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::cmp::Reverse;

use bazus_model::{Event, Evidence, Finding, Level, Moment, Record, HOUR};
use serde::{Deserialize, Serialize};

use crate::phrasebook;

/// Enough for a long scroll. Older entries stay in the database.
const MOST_LINES: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Problem,
    Change,
    Normal,
}

/// One thing that happened, however many times Windows wrote it down.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventLine {
    pub kind: EventKind,
    pub title: String,
    pub means: String,
    pub matters: String,
    pub count: usize,
    pub first_at: Moment,
    pub last_at: Moment,
    pub near: Vec<Evidence>,
    /// The latest original entry, untouched.
    pub original: Event,
}

/// Folds repeats together and explains each thing once, newest first.
pub fn lines(records: &[Record], problems: &[Finding]) -> Vec<EventLine> {
    let mut events: Vec<&Event> = records
        .iter()
        .filter_map(|r| match r {
            Record::Event(e) => Some(e),
            _ => None,
        })
        .collect();
    events.sort_by_key(|e| e.at);

    let mut lines: Vec<EventLine> = Vec::new();
    for event in events {
        let words = phrasebook::explain(event);
        // Fold only within a day. "It happened again this week" is news, and
        // a counter that never resets would hide it.
        let again = lines.iter_mut().rev().find(|line| {
            line.title == words.title
                && line.original.code == event.code
                && event.at - line.last_at < 24 * HOUR
        });
        if let Some(line) = again {
            line.count += 1;
            line.last_at = event.at;
            line.original = event.clone();
            continue;
        }
        lines.push(EventLine {
            kind: kind_of(event),
            title: words.title,
            means: words.means,
            matters: String::new(),
            count: 1,
            first_at: event.at,
            last_at: event.at,
            near: Vec::new(),
            original: event.clone(),
        });
    }
    for line in &mut lines {
        relate(line, problems);
    }
    lines.sort_by_key(|line| Reverse(line.last_at));
    lines.truncate(MOST_LINES);
    lines
}

fn kind_of(event: &Event) -> EventKind {
    let change = event.is("WindowsUpdateClient", &[19])
        || event.is("PrintService", &[316])
        || event.is("MsiInstaller", &[1033, 1034, 11707, 11724])
        || event.is("Service Control Manager", &[7040, 7045]);
    if change {
        EventKind::Change
    } else if event.level <= Level::Warning {
        EventKind::Problem
    } else {
        EventKind::Normal
    }
}

/// Says whether an event matters, by checking if any finding rests on it.
fn relate(line: &mut EventLine, problems: &[Finding]) {
    let source = format!("{} {}", line.original.source, line.original.code);
    let finding = problems.iter().find(|f| {
        f.evidence.iter().any(|e| e.source == source && (line.first_at..=line.last_at).contains(&e.at))
    });
    if let Some(finding) = finding {
        line.matters = format!("Yes. It is part of: {}.", finding.headline);
        line.near = finding.evidence.iter().filter(|e| e.source != source).take(4).cloned().collect();
        return;
    }
    line.matters = match (line.kind, line.count) {
        (EventKind::Normal, _) => "No. This is ordinary activity.",
        (EventKind::Change, _) => "Nothing has gone wrong that Bazus can connect to it.",
        (EventKind::Problem, 1) => "Probably not. It happened once, and nothing followed.",
        (EventKind::Problem, _) => {
            "Maybe. It repeats, but Bazus has not connected it to a problem you would notice."
        }
    }
    .into();
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn repeats_fold_within_a_day_but_not_across_weeks() {
        let records = [crash(0), crash(HOUR), crash(2 * HOUR), crash(200 * HOUR)];
        let lines = lines(&records, &[]);
        assert_eq!(lines.iter().map(|l| l.count).collect::<Vec<_>>(), [1, 3]);
        assert_eq!(lines[1].title, "ledger crashed");
    }
}
