// ═══════════════════════════════════════════════════════════════════════
//  bazus · view
//  Everything a screen needs, already decided.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! The interface draws. It does not think. Which events belong together, what
//! a service is called in plain words, whether a process is worth a look: all
//! of that is settled here, in tested Rust, and arrives as one [`Snapshot`].
//!
//! The desktop app, an opened case file and the browser demo all show the
//! same structure, so a screen cannot tell them apart and does not need to.

mod events;
mod phrasebook;
mod processes;
mod timeline;

use std::collections::BTreeMap;

use bazus_engine::watch::{Verdict, Watch};
use bazus_model::{Change, Finding, Moment, Record, Role, HOUR, MINUTE};
use serde::{Deserialize, Serialize};

pub use events::{EventKind, EventLine};
pub use processes::{process_lines, ProcessLine};
pub use timeline::{Mark, Point, Timeline, Track};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub pc: String,
    pub taken_at: Moment,
    /// How far back the records go.
    pub recorded_from: Moment,
    pub problems: Vec<Finding>,
    pub events: Vec<EventLine>,
    pub changes: Vec<ChangeLine>,
    pub timeline: Timeline,
    pub processes: Vec<ProcessLine>,
    pub watches: Vec<WatchLine>,
    /// How busy the PC was, one entry per half hour. A half hour without any
    /// sample is left out: unknown must not be drawn as if it had been quiet.
    pub week: Vec<HalfHour>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct HalfHour {
    pub at: Moment,
    /// Processor or disk, whichever was busier, as an average in percent.
    pub busy: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeLine {
    #[serde(flatten)]
    pub change: Change,
    /// The problem this change is blamed for, if any.
    pub blamed_for: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchLine {
    #[serde(flatten)]
    pub watch: Watch,
    pub verdict: Verdict,
}

pub struct Request<'a> {
    pub pc: &'a str,
    pub now: Moment,
    pub records: &'a [Record],
    /// What the engine made of those records, minus what was dismissed. It is
    /// passed in, because the caller needs it too, and thinking twice about
    /// two weeks of history would double the wait.
    pub problems: Vec<Finding>,
    /// The stretch the timeline should cover.
    pub from: Moment,
    pub to: Moment,
    /// Each watch, and how much of its period was really recorded.
    pub watches: Vec<(Watch, Moment)>,
}

pub fn snapshot(request: Request) -> Snapshot {
    let Request { pc, now, records, problems, from, to, watches } = request;
    let latest = records.iter().rev().find_map(|r| match r {
        Record::Sample(s) => Some(s.processes.as_slice()),
        _ => None,
    });
    let mut changes: Vec<ChangeLine> = records
        .iter()
        .filter_map(|r| match r {
            Record::Change(change) => Some(ChangeLine {
                blamed_for: blamed_for(change, &problems).map(|f| f.headline.clone()),
                change: change.clone(),
            }),
            _ => None,
        })
        .collect();
    changes.sort_by_key(|c| std::cmp::Reverse(c.change.at));

    Snapshot {
        pc: pc.into(),
        taken_at: now,
        recorded_from: records.iter().map(Record::at).min().unwrap_or(now),
        events: events::lines(records, &problems),
        changes,
        timeline: timeline::build(records, &problems, from, to),
        processes: process_lines(latest.unwrap_or_default(), &problems),
        watches: watches
            .into_iter()
            .map(|(watch, seen)| WatchLine { verdict: watch.verdict(&problems, now, seen), watch })
            .collect(),
        week: half_hours(records),
        problems,
    }
}

fn half_hours(records: &[Record]) -> Vec<HalfHour> {
    const LENGTH: Moment = 30 * MINUTE;
    let mut sums: BTreeMap<Moment, (f32, f32)> = BTreeMap::new();
    for record in records {
        if let Record::Sample(sample) = record {
            let (total, count) = sums.entry(sample.at / LENGTH * LENGTH).or_default();
            // Whichever was busier. A PC that waits for its disk is working
            // hard, even while its processor has nothing to do.
            *total += sample.cpu.max(sample.disk);
            *count += 1.0;
        }
    }
    sums.into_iter().map(|(at, (total, count))| HalfHour { at, busy: total / count }).collect()
}

fn blamed_for<'a>(change: &Change, problems: &'a [Finding]) -> Option<&'a Finding> {
    problems.iter().find(|f| {
        f.culprit.as_ref() == Some(&change.subject)
            && f.evidence.iter().any(|e| e.role == Role::Cause && e.at == change.at)
    })
}

/// A good stretch to open the timeline on: the latest problem with some room
/// around it, or simply the last two hours.
pub fn opening_range(problems: &[Finding], now: Moment) -> (Moment, Moment) {
    let recent = problems.iter().find(|f| now - f.last_at < 24 * HOUR);
    match recent {
        Some(finding) => {
            let first = finding.evidence.iter().map(|e| e.at).min().unwrap_or(finding.first_at);
            let first = first.max(finding.last_at - 6 * HOUR);
            (first - 20 * MINUTE, (finding.last_at + 20 * MINUTE).min(now))
        }
        None => (now - 2 * HOUR, now),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bazus_engine::investigate;
    use std::path::Path;

    /// Every lab story goes through the whole view. Nothing may panic, and
    /// every screen must be able to find its words.
    #[test]
    fn every_fault_can_be_drawn() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lab/faults");
        for fault in bazus_lab::load(&folder).unwrap() {
            let records = fault.replay().unwrap();
            let now = records.last().unwrap().at();
            let problems = investigate(&records);
            let (from, to) = opening_range(&problems, now);
            assert!(from < to, "{}", fault.title);
            let shown =
                snapshot(Request { pc: "Test", now, records: &records, problems, from, to, watches: vec![] });
            assert!(!shown.problems.is_empty(), "{}", fault.title);
            assert!(shown.timeline.points.len() <= timeline::MOST_POINTS + 1);
            assert!(shown.events.iter().all(|e| !e.title.is_empty() && !e.means.is_empty()));
            serde_json::to_string(&shown).unwrap();
        }
    }
}
