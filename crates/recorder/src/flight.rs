// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / flight
//  A black box: remembers everything briefly, and keeps it if you crash.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! Writing a detailed sample every two seconds all day would be a lot of data
//! about nothing. Writing one every ten seconds would miss the seconds that
//! explain a freeze. So the last three minutes are always held in memory:
//!
//! ```text
//!   calm      ·    ·    ·    ·    ·           one in five reaches the disk
//!   trouble   ······················          everything does, including
//!             ▲                  ▲            the three minutes before
//!             └── from memory    └── until a minute after it ends
//! ```

use std::collections::{BTreeSet, HashMap, VecDeque};

use bazus_model::{Moment, ProcessLoad, Sample, MINUTE, SECOND};

const MEMORY: Moment = 3 * MINUTE;
const CALM_STEP: Moment = 10 * SECOND;
const AFTERMATH: Moment = MINUTE;

/// A freeze usually leaves a hole: the recorder itself could not run. A gap
/// this long between two-second samples is evidence, not an accident.
const HOLE: Moment = 8 * SECOND;
/// But nobody calls closing the laptop a freeze.
const SLEEP: Moment = 2 * MINUTE;

#[derive(Default)]
pub struct Flight {
    /// Recent samples, and whether each one has already been stored.
    recent: VecDeque<(Sample, bool)>,
    last_kept: Moment,
    trouble_until: Moment,
    /// Each running process's memory when it was first seen, so the app that
    /// keeps growing is kept from its first megabytes on, long before it is
    /// big enough to be among the largest. A leak is only provable with its
    /// beginning.
    ///
    /// By process id, with the name, because Windows reuses ids.
    first_memory: HashMap<u32, (String, f32)>,
}

impl Flight {
    /// Takes the newest sample and returns whatever should be stored now.
    pub fn push(&mut self, sample: Sample) -> Vec<Sample> {
        let at = sample.at;
        // Somebody set the clock back, or Windows corrected it. The old plans
        // lie in the future now, and waiting for them would record nothing.
        if self.recent.back().is_some_and(|(last, _)| at < last.at) {
            self.recent.clear();
            self.last_kept = 0;
            self.trouble_until = 0;
        }
        self.remember_sizes(&sample);
        let pause = self.recent.back().map_or(0, |(last, _)| at - last.at);
        let froze = (HOLE..SLEEP).contains(&pause);
        let strained = sample.cpu >= 90.0 || sample.disk >= 90.0 || sample.memory >= 93.0;

        self.recent.push_back((sample, false));
        while self.recent.front().is_some_and(|(old, _)| at - old.at > MEMORY) {
            self.recent.pop_front();
        }
        if froze || strained {
            self.trouble_until = at + AFTERMATH;
        }

        let first_memory = &self.first_memory;
        if at <= self.trouble_until {
            self.last_kept = at;
            let fresh = self.recent.iter_mut().filter(|(_, stored)| !stored);
            return fresh
                .map(|(sample, stored)| {
                    *stored = true;
                    trimmed(sample, 8, first_memory)
                })
                .collect();
        }
        if at - self.last_kept >= CALM_STEP {
            self.last_kept = at;
            let (sample, stored) = self.recent.back_mut().expect("just pushed");
            *stored = true;
            return vec![trimmed(sample, 4, first_memory)];
        }
        Vec::new()
    }
}

impl Flight {
    fn remember_sizes(&mut self, sample: &Sample) {
        let running: HashMap<u32, &str> = sample.processes.iter().map(|p| (p.pid, p.name.as_str())).collect();
        // Forget processes that ended, so a reused process id starts over.
        self.first_memory.retain(|pid, (name, _)| running.get(pid) == Some(&name.as_str()));
        for p in &sample.processes {
            self.first_memory.entry(p.pid).or_insert_with(|| (p.name.clone(), p.held_mb()));
        }
    }
}

/// Keeps the processes that stand out in *any* way.
///
/// Sorting by processor time alone would drop the app that quietly holds nine
/// gigabytes, which is exactly the one the engine needs to see.
fn trimmed(sample: &Sample, each: usize, first_memory: &HashMap<u32, (String, f32)>) -> Sample {
    let grown = |p: &ProcessLoad| match first_memory.get(&p.pid) {
        Some((name, first)) if *name == p.name => p.held_mb() - first,
        _ => 0.0,
    };
    let measures: [&dyn Fn(&ProcessLoad) -> f32; 5] =
        [&|p| p.cpu, &|p| p.memory_mb, &grown, &|p| p.io_mb_s, &|p| p.handles as f32];
    let mut chosen = BTreeSet::new();
    for measure in measures {
        // Each value once, not once per comparison.
        let values: Vec<f32> = sample.processes.iter().map(measure).collect();
        let mut order: Vec<usize> = (0..values.len()).filter(|n| values[*n] > 0.0).collect();
        order.sort_by(|a, b| values[*b].total_cmp(&values[*a]));
        chosen.extend(order.into_iter().take(each));
    }
    Sample { processes: chosen.into_iter().map(|n| sample.processes[n].clone()).collect(), ..*sample }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: Moment, disk: f32) -> Sample {
        Sample { at: seconds * SECOND, cpu: 5.0, memory: 40.0, disk, processes: vec![] }
    }

    fn fly(flight: &mut Flight, seconds: std::ops::Range<Moment>, disk: f32) -> Vec<Moment> {
        seconds.step_by(2).flat_map(|s| flight.push(at(s, disk))).map(|s| s.at / SECOND).collect()
    }

    #[test]
    fn calm_flight_keeps_one_in_five() {
        let kept = fly(&mut Flight::default(), 100..200, 3.0);
        assert_eq!(kept, (100..200).step_by(10).collect::<Vec<_>>());
    }

    #[test]
    fn trouble_brings_back_the_minutes_before_it() {
        let mut flight = Flight::default();
        let calm = fly(&mut flight, 100..600, 3.0);
        let trouble = flight.push(at(600, 100.0));
        let first = trouble.first().unwrap().at / SECOND;
        assert!((418..=424).contains(&first), "{first}");
        // Together they cover every two seconds, and nothing is stored twice.
        let mut all: Vec<_> = calm.into_iter().chain(trouble.iter().map(|s| s.at / SECOND)).collect();
        let before = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), before);
    }

    #[test]
    fn detail_continues_for_a_minute_afterwards() {
        let mut flight = Flight::default();
        fly(&mut flight, 100..200, 3.0);
        flight.push(at(200, 100.0));
        assert_eq!(fly(&mut flight, 202..260, 3.0).len(), 29);
        assert!(fly(&mut flight, 262..300, 3.0).len() <= 4);
    }

    #[test]
    fn a_hole_is_a_freeze_but_a_night_is_not() {
        let mut flight = Flight::default();
        fly(&mut flight, 100..200, 3.0);
        assert!(flight.push(at(215, 3.0)).len() > 10);
        let mut flight = Flight::default();
        fly(&mut flight, 100..200, 3.0);
        assert_eq!(flight.push(at(30_000, 3.0)).len(), 1);
    }

    #[test]
    fn a_clock_set_back_does_not_stop_the_recording() {
        let mut flight = Flight::default();
        fly(&mut flight, 10_000..10_100, 3.0);
        flight.push(at(10_100, 100.0));
        // An hour back: calm samples again, one in five, from the first on.
        assert_eq!(fly(&mut flight, 6_500..6_600, 3.0), (6_500..6_600).step_by(10).collect::<Vec<_>>());
    }

    #[test]
    fn the_quiet_giant_is_kept() {
        let process = |n: u32, cpu: f32, memory_mb: f32| ProcessLoad {
            pid: n,
            parent: 0,
            name: format!("p{n}"),
            cpu,
            memory_mb,
            committed_mb: 0.0,
            io_mb_s: 0.0,
            handles: 1,
        };
        let mut processes: Vec<_> = (0..50).map(|n| process(n, 5.0, 10.0)).collect();
        processes.push(process(99, 0.0, 9_000.0));
        let kept = trimmed(&Sample { processes, ..at(1, 1.0) }, 4, &HashMap::new());
        assert!(kept.processes.iter().any(|p| p.pid == 99));
        assert!(kept.processes.len() <= 20);
    }

    #[test]
    fn a_small_app_that_keeps_growing_is_kept_from_the_start() {
        let process = |n: u32, memory_mb: f32| ProcessLoad {
            pid: n,
            parent: 0,
            name: format!("p{n}"),
            cpu: 0.0,
            memory_mb,
            committed_mb: 0.0,
            io_mb_s: 0.0,
            handles: 1,
        };
        let mut flight = Flight::default();
        let mut kept_leak = Vec::new();
        for minute in 0..10 {
            // Ten big, steady apps, and one small app that grows 40 MB a minute.
            let mut processes: Vec<_> = (0..10).map(|n| process(n, 2_000.0 + n as f32)).collect();
            processes.push(process(99, 100.0 + minute as f32 * 40.0));
            let stored = flight.push(Sample { processes, ..at(minute * 60, 1.0) });
            kept_leak.extend(stored.iter().filter(|s| s.processes.iter().any(|p| p.pid == 99)).map(|s| s.at));
        }
        // From the second minute on, every stored sample has it.
        assert!(kept_leak.len() >= 9, "{kept_leak:?}");
    }

    // ── From sample to verdict ─────────────────────────────────────────
    // The fault lab replays tidy stories. These two are untidy in the ways
    // that made the first live runs miss what the stories did not.

    /// An ordinary PC with 140 processes, and one that matters.
    fn busy_pc(second: Moment, disk: f32, suspect: Option<ProcessLoad>) -> Sample {
        let mut processes: Vec<_> = (0..140u32)
            .map(|n| ProcessLoad {
                pid: 100 + n,
                parent: 0,
                name: format!("app{n}.exe"),
                cpu: ((second + Moment::from(n) * 7) % 13) as f32 * 0.05,
                memory_mb: 5.0 + n as f32 * 2.0,
                committed_mb: 8.0 + n as f32 * 3.0,
                io_mb_s: ((second + Moment::from(n)) % 11) as f32 * 0.01,
                handles: 100 + n * 20,
            })
            .collect();
        processes.extend(suspect);
        Sample { at: second * SECOND, cpu: 10.0, memory: 17.0, disk, processes }
    }

    fn suspect(memory_mb: f32, committed_mb: f32, io_mb_s: f32) -> ProcessLoad {
        let name = "powershell.exe".into();
        ProcessLoad { pid: 9_999, parent: 1, name, cpu: 0.1, memory_mb, committed_mb, io_mb_s, handles: 600 }
    }

    fn verdicts(samples: impl Iterator<Item = Sample>) -> Vec<(String, bazus_model::Confidence)> {
        let mut flight = Flight::default();
        let mut store = bazus_store::Store::in_memory().unwrap();
        for sample in samples {
            let kept: Vec<_> = flight.push(sample).into_iter().map(bazus_model::Record::Sample).collect();
            store.append(&kept).unwrap();
        }
        let records = store.records(0, Moment::MAX).unwrap();
        bazus_engine::investigate(&records).into_iter().map(|f| (f.rule, f.confidence)).collect()
    }

    #[test]
    fn a_leak_is_found_even_when_windows_hides_the_memory() {
        // 40 MB a minute for 75 minutes, of which hardly any stays in RAM.
        let day = (0..80 * 60).step_by(2).map(|second| {
            let taken = second as f32 / 60.0 * 40.0;
            let leak = (second < 75 * 60).then(|| suspect(60.0 + taken * 0.02, 70.0 + taken, 0.0));
            busy_pc(1_000_000 + second, 1.0, leak)
        });
        assert_eq!(verdicts(day), [("memory-leak".into(), bazus_model::Confidence::Likely)]);
    }

    #[test]
    fn a_full_disk_that_breathes_is_still_full() {
        // Four minutes of writing, with a pause between files twice a minute.
        let day = (0..11 * 60).step_by(2).map(|second| {
            let writing = (300..540).contains(&second);
            let disk = match (writing, second % 30) {
                (false, _) => 1.0,
                (true, 0) => 55.0,
                (true, _) => 97.0,
            };
            busy_pc(1_000_000 + second, disk, Some(suspect(80.0, 90.0, if writing { 120.0 } else { 0.0 })))
        });
        assert_eq!(verdicts(day), [("disk-contention".into(), bazus_model::Confidence::Likely)]);
    }
}
