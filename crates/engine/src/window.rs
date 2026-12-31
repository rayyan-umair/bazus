// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / window
//  One PC, one stretch of time, sorted and easy to ask questions of.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::collections::BTreeMap;

use bazus_model::{Change, Event, Moment, ProcessLoad, Reading, ReadingKind, Record, Sample, MINUTE, SECOND};

pub struct Window<'a> {
    pub from: Moment,
    pub to: Moment,
    pub events: Vec<&'a Event>,
    pub changes: Vec<&'a Change>,
    pub samples: Vec<&'a Sample>,
    pub readings: Vec<&'a Reading>,
}

impl<'a> Window<'a> {
    pub fn new(records: &'a [Record]) -> Self {
        let mut window = Window {
            from: records.iter().map(Record::at).min().unwrap_or(0),
            to: records.iter().map(Record::at).max().unwrap_or(0),
            events: Vec::new(),
            changes: Vec::new(),
            samples: Vec::new(),
            readings: Vec::new(),
        };
        for record in records {
            match record {
                Record::Event(e) => window.events.push(e),
                Record::Change(c) => window.changes.push(c),
                Record::Sample(s) => window.samples.push(s),
                Record::Reading(r) => window.readings.push(r),
            }
        }
        window.events.sort_by_key(|e| e.at);
        window.changes.sort_by_key(|c| c.at);
        window.samples.sort_by_key(|s| s.at);
        window.readings.sort_by_key(|r| r.at);
        window
    }

    pub fn events_of(&self, source: &str, codes: &[u32]) -> Vec<&'a Event> {
        self.events.iter().copied().filter(|e| e.is(source, codes)).collect()
    }

    /// The same events, sorted into piles by what they are about.
    pub fn events_by_subject(&self, source: &str, codes: &[u32]) -> BTreeMap<String, Vec<&'a Event>> {
        let mut piles: BTreeMap<String, Vec<&Event>> = BTreeMap::new();
        for event in self.events_of(source, codes) {
            if let Some(subject) = event.subject() {
                piles.entry(subject.to_string()).or_default().push(event);
            }
        }
        piles
    }

    pub fn readings_of(&self, kind: ReadingKind) -> BTreeMap<&'a str, Vec<&'a Reading>> {
        let mut piles: BTreeMap<&str, Vec<&Reading>> = BTreeMap::new();
        for reading in self.readings.iter().copied().filter(|r| r.kind == kind) {
            piles.entry(reading.subject.as_str()).or_default().push(reading);
        }
        piles
    }

    /// Stretches of at least `minimum` in which `test` holds most of the time:
    /// for three samples in four, beginning and ending with one that passes.
    ///
    /// Not for every sample. A real disk under full load works in bursts, and
    /// the first live runs missed one that stalled for half a minute at a time
    /// because it caught its breath in between.
    ///
    /// Half a minute of rest ends a stretch, and so does a gap in the
    /// recording. Without that, a PC that was busy before lunch, asleep, and
    /// busy after lunch would look busy all through.
    pub fn runs(&self, minimum: Moment, test: impl Fn(&Sample) -> bool) -> Vec<Vec<&'a Sample>> {
        // Older history is thinned to one sample a minute, so two and a half
        // minutes is one missed sample, not a nap.
        const LONGEST_GAP: Moment = 5 * MINUTE / 2;
        const LONGEST_REST: Moment = 30 * SECOND;
        let mut stretches: Vec<Vec<(&Sample, bool)>> = vec![Vec::new()];
        let mut resting_since: Option<Moment> = None;
        let mut last: Option<Moment> = None;
        for sample in self.samples.iter().copied() {
            let missing = last.is_some_and(|last| sample.at - last > LONGEST_GAP);
            let rested = resting_since.is_some_and(|since| sample.at - since > LONGEST_REST);
            if missing || rested {
                stretches.push(Vec::new());
            }
            let passes = test(sample);
            resting_since = if passes { None } else { resting_since.or(Some(sample.at)) };
            if let Some(stretch) = stretches.last_mut() {
                stretch.push((sample, passes));
            }
            last = Some(sample.at);
        }
        stretches
            .iter()
            .map(|stretch| mostly(stretch).iter().map(|(sample, _)| *sample).collect::<Vec<_>>())
            .filter(|run| match (run.first(), run.last()) {
                (Some(first), Some(last)) => last.at - first.at >= minimum,
                _ => false,
            })
            .collect()
    }

    /// Every process as its own history, split by PID so that closing and
    /// reopening an app does not look like its memory fell and grew again.
    pub fn processes(&self) -> BTreeMap<(&'a str, u32), Vec<(Moment, &'a ProcessLoad)>> {
        let mut histories: BTreeMap<(&str, u32), Vec<(Moment, &ProcessLoad)>> = BTreeMap::new();
        for sample in self.samples.iter().copied() {
            for load in &sample.processes {
                histories.entry((load.name.as_str(), load.pid)).or_default().push((sample.at, load));
            }
        }
        histories
    }
}

/// The longest part in which at least three in four pass, from a pass to a
/// pass. Quiet samples around the trouble are left out instead of diluting it.
fn mostly<T>(stretch: &[(T, bool)]) -> &[(T, bool)] {
    // A pass earns one point and a miss costs three, so a part qualifies when
    // its points do not sum below zero. `total[n]` is the sum before item `n`.
    let mut total = vec![0i64];
    for (_, passes) in stretch {
        total.push(total[total.len() - 1] + if *passes { 1 } else { -3 });
    }
    // Only a start with a lower total than every start before it can win.
    let mut starts: Vec<usize> = Vec::new();
    for (n, (_, passes)) in stretch.iter().enumerate() {
        if *passes && starts.last().is_none_or(|&s| total[n] < total[s]) {
            starts.push(n);
        }
    }
    // Ends are tried from the right. Once a start has found its end, any end
    // further left would only make it shorter.
    let mut best = 0..0;
    for end in (1..=stretch.len()).rev().filter(|&end| stretch[end - 1].1) {
        while let Some(&start) = starts.last() {
            if start >= end {
                starts.pop();
            } else if total[end] >= total[start] {
                if end - start > best.len() {
                    best = start..end;
                }
                starts.pop();
            } else {
                break;
            }
        }
    }
    &stretch[best]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn busy(at: Moment, disk: f32) -> Record {
        Record::Sample(Sample { at, cpu: 10.0, memory: 40.0, disk, processes: vec![] })
    }

    #[test]
    fn a_recording_gap_splits_a_run() {
        let mut records: Vec<Record> = (0..12).map(|n| busy(n * 10 * SECOND, 100.0)).collect();
        records.extend((0..12).map(|n| busy(30 * MINUTE + n * 10 * SECOND, 100.0)));
        let window = Window::new(&records);
        assert_eq!(window.runs(MINUTE, |s| s.disk > 95.0).len(), 2);
        assert!(window.runs(5 * MINUTE, |s| s.disk > 95.0).is_empty());
    }

    #[test]
    fn mostly_busy_is_busy_and_half_busy_is_not() {
        let run = |disk: fn(i64) -> f32| {
            let records: Vec<Record> = (0..150).map(|n| busy(n * 2 * SECOND, disk(n))).collect();
            Window::new(&records).runs(2 * MINUTE, |s| s.disk >= 90.0).len()
        };
        assert_eq!(run(|n| if n % 15 == 7 { 40.0 } else { 100.0 }), 1, "one dip every half minute");
        assert_eq!(run(|n| if n % 30 < 6 { 40.0 } else { 100.0 }), 1, "twelve seconds in every minute");
        assert_eq!(run(|n| if n % 2 == 0 { 5.0 } else { 100.0 }), 0, "busy only half the time");
        assert_eq!(run(|n| if n % 60 < 20 { 5.0 } else { 100.0 }), 0, "eighty seconds, then a rest");
    }

    #[test]
    fn scattered_blips_before_the_trouble_do_not_hide_it() {
        // A blip every twenty seconds for four minutes, then the real thing.
        let disk = |n: i64| if n >= 120 || n % 10 == 0 { 100.0 } else { 5.0 };
        let records: Vec<Record> = (0..200).map(|n| busy(n * 2 * SECOND, disk(n))).collect();
        let runs = Window::new(&records).runs(2 * MINUTE, |s| s.disk >= 90.0);
        assert_eq!(runs.len(), 1);
        assert!(runs[0].len() >= 80, "{}", runs[0].len());
    }

    #[test]
    fn the_longest_part_is_really_the_longest() {
        // Every pattern of twelve, against the slow and obvious way.
        for pattern in 0u32..1 << 12 {
            let items: Vec<((), bool)> = (0..12).map(|n| ((), pattern >> n & 1 == 1)).collect();
            let good = |from: usize, to: usize| {
                let passed = items[from..to].iter().filter(|(_, p)| *p).count();
                items[from].1 && items[to - 1].1 && passed * 4 >= (to - from) * 3
            };
            let longest = (0..12)
                .flat_map(|from| (from + 1..=12).map(move |to| (from, to)))
                .filter(|&(from, to)| good(from, to))
                .map(|(from, to)| to - from)
                .max()
                .unwrap_or(0);
            assert_eq!(mostly(&items).len(), longest, "{pattern:012b}");
        }
    }

    #[test]
    fn an_empty_recording_is_not_a_crash() {
        let window = Window::new(&[]);
        assert!(window.runs(0, |_| true).is_empty());
    }
}
