// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / window
//  One PC, one stretch of time, sorted and easy to ask questions of.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::collections::BTreeMap;

use bazus_model::{Change, Event, Moment, ProcessLoad, Reading, ReadingKind, Record, Sample, MINUTE};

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

    /// Unbroken runs of samples that satisfy `test` for at least `minimum`.
    ///
    /// A gap in the recording ends a run. Without that, a PC that was busy
    /// before lunch, asleep, and busy after lunch would look busy all through.
    pub fn runs(&self, minimum: Moment, test: impl Fn(&Sample) -> bool) -> Vec<Vec<&'a Sample>> {
        // Older history is thinned to one sample a minute, so two and a half
        // minutes is one missed sample, not a nap.
        const LONGEST_GAP: Moment = 5 * MINUTE / 2;
        let mut runs = Vec::new();
        let mut current: Vec<&Sample> = Vec::new();
        for sample in self.samples.iter().copied() {
            let broken = current.last().is_some_and(|last| sample.at - last.at > LONGEST_GAP);
            if broken || !test(sample) {
                runs.push(std::mem::take(&mut current));
            }
            if test(sample) {
                current.push(sample);
            }
        }
        runs.push(current);
        runs.retain(|run| match (run.first(), run.last()) {
            (Some(first), Some(last)) => last.at - first.at >= minimum,
            _ => false,
        });
        runs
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

#[cfg(test)]
mod tests {
    use super::*;
    use bazus_model::SECOND;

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
    fn an_empty_recording_is_not_a_crash() {
        let window = Window::new(&[]);
        assert!(window.runs(0, |_| true).is_empty());
    }
}
