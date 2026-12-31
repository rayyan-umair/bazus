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
    /// By process id, with the name, because Windows reuses ids.
    first_memory: HashMap<u32, (String, f32)>,
}

impl Flight {
    /// Takes the newest sample and returns whatever should be stored now.
    pub fn push(&mut self, sample: Sample) -> Vec<Sample> {
        let at = sample.at;
        self.remember_sizes(&sample);
        let pause = self.recent.back().map_or(0, |(last, _)| at - last.at);
        let froze = (HOLE..SLEEP).contains(&pause);
        let strained = sample.cpu >= 90.0 || sample.disk >= 95.0 || sample.memory >= 93.0;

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
            self.first_memory.entry(p.pid).or_insert_with(|| (p.name.clone(), p.memory_mb));
        }
    }
}

/// Keeps the processes that stand out in *any* way.
///
/// Sorting by processor time alone would drop the app that quietly holds nine
/// gigabytes, which is exactly the one the engine needs to see.
fn trimmed(sample: &Sample, each: usize, first_memory: &HashMap<u32, (String, f32)>) -> Sample {
    let grown = |p: &ProcessLoad| match first_memory.get(&p.pid) {
        Some((name, first)) if *name == p.name => p.memory_mb - first,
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
    fn the_quiet_giant_is_kept() {
        let process = |n: u32, cpu: f32, memory_mb: f32| ProcessLoad {
            pid: n,
            parent: 0,
            name: format!("p{n}"),
            cpu,
            memory_mb,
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
}
