// ═══════════════════════════════════════════════════════════════════════
//  bazus · view / timeline
//  Task Manager on top, Event Viewer below, one clock for both.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::collections::BTreeMap;

use bazus_engine::plain;
use bazus_model::{Finding, Moment, Record, Role, Sample, MINUTE};
use serde::{Deserialize, Serialize};

/// A screen is about this many useful pixels wide. More points would be drawn
/// on top of each other.
pub const MOST_POINTS: usize = 360;
const MOST_TRACKS: usize = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Timeline {
    pub from: Moment,
    pub to: Moment,
    pub points: Vec<Point>,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Point {
    pub at: Moment,
    pub cpu: f32,
    pub memory: f32,
    pub disk: f32,
}

/// One row below the graphs: when something was active, and when it broke.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub name: String,
    pub spans: Vec<(Moment, Moment)>,
    pub marks: Vec<Mark>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mark {
    pub at: Moment,
    pub what: String,
}

pub fn build(records: &[Record], problems: &[Finding], from: Moment, to: Moment) -> Timeline {
    let inside = |at: Moment| (from..=to).contains(&at);
    let samples: Vec<&Sample> = records
        .iter()
        .filter_map(|r| match r {
            Record::Sample(s) if inside(s.at) => Some(s),
            _ => None,
        })
        .collect();

    let mut tracks = busy_tracks(&samples, problems);

    // Things that broke get a row of their own, named after what broke.
    for finding in problems {
        let marks: Vec<Mark> = finding
            .evidence
            .iter()
            .filter(|e| e.role == Role::Effect && inside(e.at) && e.source != "Performance history")
            .map(|e| Mark { at: e.at, what: e.what.clone() })
            .collect();
        if !marks.is_empty() && tracks.iter().all(|t| t.name != plain(&finding.subject)) {
            tracks.push(Track { name: plain(&finding.subject).into(), spans: vec![], marks });
        }
    }

    let marks: Vec<Mark> = records
        .iter()
        .filter_map(|r| match r {
            Record::Change(c) if inside(c.at) => {
                Some(Mark { at: c.at, what: format!("{} changed", c.subject) })
            }
            _ => None,
        })
        .collect();
    if !marks.is_empty() {
        tracks.push(Track { name: "Changes".into(), spans: vec![], marks });
    }
    Timeline { from, to, points: thin(&samples, from, to), tracks }
}

/// Squeezes samples into at most [`MOST_POINTS`] points.
///
/// Each point keeps the *highest* value of its slice, not the average. An
/// average would smooth away the ten-second spike somebody came to find.
fn thin(samples: &[&Sample], from: Moment, to: Moment) -> Vec<Point> {
    let slice = ((to - from) / MOST_POINTS as Moment).max(1);
    let mut points: Vec<(Moment, Point)> = Vec::new();
    for s in samples {
        let place = (s.at - from) / slice;
        match points.last_mut() {
            Some((last, point)) if *last == place => {
                point.cpu = point.cpu.max(s.cpu);
                point.memory = point.memory.max(s.memory);
                point.disk = point.disk.max(s.disk);
            }
            _ => points.push((place, Point { at: s.at, cpu: s.cpu, memory: s.memory, disk: s.disk })),
        }
    }
    points.into_iter().map(|(_, point)| point).collect()
}

/// Rows for processes that did real work. Anyone named in a finding is shown
/// first, so the culprit is never the row that did not fit.
fn busy_tracks(samples: &[&Sample], problems: &[Finding]) -> Vec<Track> {
    let mut effort: BTreeMap<&str, f32> = BTreeMap::new();
    for load in samples.iter().flat_map(|s| &s.processes) {
        // A rough common currency: 5% processor, 10 MB/s or 1 GB each make a
        // process worth noticing.
        let weight = load.cpu / 5.0 + load.io_mb_s / 10.0 + load.memory_mb / 1_000.0;
        *effort.entry(&load.name).or_default() += weight;
    }
    let named = |name: &str| problems.iter().any(|f| f.culprit.as_deref() == Some(name) || f.subject == name);
    let mut order: Vec<(&str, f32)> = effort.into_iter().filter(|(_, e)| *e > 1.0).collect();
    order.sort_by(|a, b| named(b.0).cmp(&named(a.0)).then(b.1.total_cmp(&a.1)));

    order
        .into_iter()
        .take(MOST_TRACKS)
        .map(|(name, _)| Track { name: plain(name).into(), spans: spans(name, samples), marks: vec![] })
        .filter(|t| !t.spans.is_empty())
        .collect()
}

fn spans(name: &str, samples: &[&Sample]) -> Vec<(Moment, Moment)> {
    let mut spans: Vec<(Moment, Moment)> = Vec::new();
    for sample in samples {
        let active = sample
            .processes
            .iter()
            .any(|p| p.name == name && (p.cpu >= 2.0 || p.io_mb_s >= 1.0 || p.memory_mb >= 500.0));
        if !active {
            continue;
        }
        match spans.last_mut() {
            Some((_, end)) if sample.at - *end <= 2 * MINUTE => *end = sample.at,
            _ => spans.push((sample.at, sample.at)),
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;
    use bazus_model::{HOUR, SECOND};

    #[test]
    fn a_short_spike_survives_thinning() {
        let samples: Vec<Sample> = (0..6_000)
            .map(|n| Sample {
                at: n * 2 * SECOND,
                cpu: if n == 3_333 { 100.0 } else { 5.0 },
                memory: 40.0,
                disk: 1.0,
                processes: vec![],
            })
            .collect();
        let points = thin(&samples.iter().collect::<Vec<_>>(), 0, 12_000 * SECOND);
        assert!(points.len() <= MOST_POINTS + 1);
        assert_eq!(points.iter().filter(|p| p.cpu == 100.0).count(), 1);
    }

    #[test]
    fn no_samples_no_points() {
        assert!(thin(&[], 0, HOUR).is_empty());
    }
}
