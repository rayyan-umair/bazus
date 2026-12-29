// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder
//  The part that is always awake, and must never be felt.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! ```text
//!   every 2 seconds    how busy is the PC?          ─► flight ─┐
//!   every 10 seconds   anything new in the logs?    ─► sift   ─┤
//!   every 2 minutes    did anything change?         ─► notice ─┼─► store
//!   every hour         is a drive filling up?                  │
//!   twice a day        are the drives and battery well?       ─┘
//! ```
//!
//! Three promises shape the code here:
//!
//! 1. **Read only.** Nothing in this crate changes the PC in any way.
//! 2. **No administrator rights.** It runs as the person who is signed in and
//!    sees what that person could see. The Security log is never opened.
//! 3. **One quiet thread.** No busy waiting, and one system call for all
//!    processes together instead of one per process.

mod flight;
mod log_xml;
mod notice;
mod sift;

#[cfg(windows)]
mod windows;

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::Result;
use bazus_model::{Event, Fact, Moment, ProcessLoad, Reading, ReadingKind, Record, Sample};
use bazus_store::{Limits, Store};

use flight::Flight;

pub fn now() -> Moment {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as Moment)
}

/// Where everything about the PC comes from.
///
/// The loop below knows nothing about Windows, and the Windows code knows
/// nothing about timing or storage. This is the line between the two, and it
/// is also what lets the loop be tested with a PC that does not exist.
pub trait Senses {
    fn sample(&mut self, at: Moment) -> Result<Sample>;
    /// Log entries written since the last call.
    fn events(&mut self, store: &Store) -> Result<Vec<Event>>;
    fn facts(&mut self) -> Result<Vec<Fact>>;
    fn free_space(&mut self, at: Moment) -> Result<Vec<Reading>>;
    fn health(&mut self, at: Moment) -> Result<Vec<Reading>>;
    /// Apps paired with the day Windows says they were installed or updated,
    /// as `20261207`. Only asked once, on the very first look.
    fn install_days(&mut self) -> Result<Vec<(String, String)>> {
        Ok(Vec::new())
    }
}

/// A job that is due every so often.
struct Every {
    period: Duration,
    due: Instant,
}

impl Every {
    fn new(seconds: u64) -> Self {
        Every { period: Duration::from_secs(seconds), due: Instant::now() }
    }

    /// Plans from now, not from when it was due. After a night asleep the PC
    /// should catch up once, not twenty thousand times.
    fn ready(&mut self) -> bool {
        let ready = Instant::now() >= self.due;
        if ready {
            self.due = Instant::now() + self.period;
        }
        ready
    }
}

/// How long the loop can sleep before the next job is due. Never longer
/// than half a second, so that quitting is never kept waiting.
fn nap(jobs: &[&Every]) -> Duration {
    let soonest = jobs.iter().map(|job| job.due).min().unwrap_or_else(Instant::now);
    soonest
        .saturating_duration_since(Instant::now())
        .clamp(Duration::from_millis(20), Duration::from_millis(500))
}

pub struct Recorder<S: Senses> {
    senses: S,
    store: Store,
    limits: Limits,
    flight: Flight,
    /// Trouble with one sense is reported once and never stops the others.
    complained: Vec<&'static str>,
}

impl<S: Senses> Recorder<S> {
    pub fn new(senses: S, store: Store) -> Self {
        Recorder { senses, store, limits: Limits::default(), flight: Flight::default(), complained: vec![] }
    }

    /// Records until `stop` becomes true.
    pub fn run(&mut self, stop: &AtomicBool) {
        let mut load = Every::new(2);
        let mut logs = Every::new(10);
        let mut changes = Every::new(120);
        let mut space = Every::new(3_600);
        let mut health = Every::new(12 * 3_600);
        let mut tidy = Every::new(3_600);

        while !stop.load(Ordering::Relaxed) {
            if load.ready() {
                self.attempt("performance", Self::record_load);
            }
            if logs.ready() {
                self.attempt("event logs", Self::record_events);
            }
            if changes.ready() {
                self.attempt("changes", Self::record_changes);
            }
            if space.ready() {
                self.attempt("free space", |me| {
                    let readings = me.senses.free_space(now())?;
                    me.keep(readings.into_iter().map(Record::Reading).collect())
                });
            }
            if health.ready() {
                self.attempt("drive and battery health", |me| {
                    let readings = me.senses.health(now())?;
                    me.keep(readings.into_iter().map(Record::Reading).collect())
                });
            }
            if tidy.ready() {
                self.attempt("housekeeping", |me| Ok(me.store.tidy(now(), me.limits)?));
            }
            std::thread::sleep(nap(&[&load, &logs, &changes, &space, &health, &tidy]));
        }
    }

    fn attempt(&mut self, name: &'static str, job: impl FnOnce(&mut Self) -> Result<()>) {
        if let Err(error) = job(self) {
            if !self.complained.contains(&name) {
                eprintln!("bazus: {name} cannot be recorded: {error:#}");
                self.complained.push(name);
            }
        }
    }

    fn keep(&mut self, records: Vec<Record>) -> Result<()> {
        if !records.is_empty() {
            self.store.append(&records)?;
        }
        Ok(())
    }

    fn record_load(&mut self) -> Result<()> {
        let sample = self.senses.sample(now())?;
        let worth_keeping = self.flight.push(sample);
        self.keep(worth_keeping.into_iter().map(Record::Sample).collect())
    }

    fn record_events(&mut self) -> Result<()> {
        let mut records = Vec::new();
        for event in self.senses.events(&self.store)? {
            if let Some(reading) = startup_time(&event) {
                records.push(Record::Reading(reading));
            }
            if sift::worth_keeping(&event) {
                records.push(Record::Event(event));
            }
        }
        self.keep(records)
    }

    fn record_changes(&mut self) -> Result<()> {
        const LAST_LOOK: &str = "last look at facts";
        let at = now();
        let facts = self.senses.facts()?;
        let known = self.store.facts()?;
        let last_look = self.store.note(LAST_LOOK)?.and_then(|text| text.parse().ok());
        let changes = match last_look {
            Some(last_look) => notice::differences(&known, &facts, last_look, at),
            // The very first look has nothing to compare with, or every
            // installed app would be announced as new. Windows does remember
            // the day of each install, so the past week is not lost entirely.
            None => notice::remembered(&facts, &self.senses.install_days().unwrap_or_default(), at),
        };
        self.keep(changes.into_iter().map(Record::Change).collect())?;
        if known != facts {
            self.store.replace_facts(&facts)?;
        }
        self.store.set_note(LAST_LOOK, &at.to_string())?;
        Ok(())
    }
}

/// Windows times its own startup. Event 100 carries the result.
fn startup_time(event: &Event) -> Option<Reading> {
    if !event.is("Diagnostics-Performance", &[100]) {
        return None;
    }
    let milliseconds: f64 = event.field(&["BootTime"])?.parse().ok()?;
    Some(Reading {
        at: event.at,
        kind: ReadingKind::StartupSeconds,
        subject: "Windows".into(),
        value: milliseconds / 1_000.0,
    })
}

/// Starts recording this PC, and returns when `stop` becomes true.
#[cfg(windows)]
pub fn record_this_pc(store: Store, stop: &AtomicBool) -> Result<()> {
    let senses = windows::ThisPc::open()?;
    Recorder::new(senses, store).run(stop);
    Ok(())
}

#[cfg(not(windows))]
pub fn record_this_pc(_store: Store, _stop: &AtomicBool) -> Result<()> {
    anyhow::bail!("Bazus records Windows PCs. On this system you can open case files and run the fault lab.")
}

/// Every process on this PC, right now. The interface uses this while the
/// Processes screen is open; the history keeps only those that stand out.
#[derive(Default)]
pub struct LiveProcesses {
    #[cfg(windows)]
    inner: windows::processes::Processes,
}

impl LiveProcesses {
    pub fn read(&mut self) -> Result<Vec<ProcessLoad>> {
        #[cfg(windows)]
        return self.inner.read();
        #[cfg(not(windows))]
        Ok(Vec::new())
    }
}

/// One line of `bazus doctor`.
#[derive(Debug, Clone)]
pub struct Check {
    pub name: String,
    pub status: Status,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Works,
    /// Missing, but Bazus copes without it.
    Note,
    /// Bazus will miss things on this PC until it is fixed.
    Broken,
}

/// Asks every sense once. Slow by recorder standards, a few seconds, because
/// drive health is asked of Windows itself.
#[cfg(windows)]
pub fn check_this_pc() -> Vec<Check> {
    windows::check()
}

#[cfg(not(windows))]
pub fn check_this_pc() -> Vec<Check> {
    vec![Check {
        name: "Windows".into(),
        status: Status::Broken,
        detail: "this is not Windows. Everything else works here, but recording does not".into(),
    }]
}

/// What Bazus itself costs. A monitor that hides its own weight has no
/// business judging anybody else's.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct OwnCost {
    /// Average since this program started, in percent of the whole PC.
    pub cpu: f64,
    pub memory_mb: f64,
}

#[cfg(windows)]
pub fn own_cost() -> Option<OwnCost> {
    windows::counters::own_cost()
}

#[cfg(not(windows))]
pub fn own_cost() -> Option<OwnCost> {
    None
}

/// Where a process lives, and what its file claims to be.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Identity {
    pub path: String,
    /// Written by whoever made the file. Not proof of anything.
    pub description: Option<String>,
    pub company: Option<String>,
}

#[cfg(windows)]
pub fn identify(pid: u32) -> Option<Identity> {
    windows::identity::identify(pid)
}

#[cfg(not(windows))]
pub fn identify(_pid: u32) -> Option<Identity> {
    None
}

/// Ends one process, after the interface has asked the person twice. The only
/// function in Bazus that changes anything, so it sits here in plain sight.
///
/// `name` must still match: a PID is reused quickly, and the app somebody
/// meant to close may already be gone.
#[cfg(windows)]
pub fn end_task(pid: u32, name: &str) -> Result<()> {
    windows::processes::end(pid, name)
}

#[cfg(not(windows))]
pub fn end_task(_pid: u32, _name: &str) -> Result<()> {
    anyhow::bail!("Ending a task works on Windows only.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use bazus_model::{ChangeKind, Level};
    use std::sync::Arc;

    /// A PC where one app gets updated between two looks.
    #[derive(Default)]
    struct PretendPc {
        looks: u32,
        /// The day Windows says Ledger was installed, if it says anything.
        installed: Option<String>,
    }

    impl Senses for PretendPc {
        fn sample(&mut self, at: Moment) -> Result<Sample> {
            Ok(Sample { at, cpu: 5.0, memory: 40.0, disk: 1.0, processes: vec![] })
        }
        fn events(&mut self, _: &Store) -> Result<Vec<Event>> {
            anyhow::bail!("this PC has no logs")
        }
        fn facts(&mut self) -> Result<Vec<Fact>> {
            self.looks += 1;
            let value = if self.looks == 1 { "11" } else { "12" };
            Ok(vec![Fact {
                kind: ChangeKind::App,
                subject: "Ledger".into(),
                value: value.into(),
                hints: vec![],
            }])
        }
        fn free_space(&mut self, _: Moment) -> Result<Vec<Reading>> {
            Ok(vec![])
        }
        fn health(&mut self, _: Moment) -> Result<Vec<Reading>> {
            Ok(vec![])
        }
        fn install_days(&mut self) -> Result<Vec<(String, String)>> {
            Ok(self.installed.iter().map(|day| ("Ledger".to_string(), day.clone())).collect())
        }
    }

    #[test]
    fn the_first_look_remembers_a_recent_install() {
        let today = today_as_windows_writes_it();
        let mut recorder = Recorder::new(
            PretendPc { installed: Some(today), ..Default::default() },
            Store::in_memory().unwrap(),
        );
        recorder.record_changes().unwrap();
        let records = recorder.store.records(0, i64::MAX).unwrap();
        let [Record::Change(change)] = records.as_slice() else { panic!("{records:?}") };
        assert_eq!(change.subject, "Ledger");
        assert!(change.not_before.is_some(), "the hour is unknown, and must be admitted");
    }

    /// Today as Windows writes it, worked out from the clock in UTC.
    fn today_as_windows_writes_it() -> String {
        let mut days = now() / bazus_model::DAY;
        // Civil date from days, the inverse of the one in notice.
        days += 719_468;
        let era = days.div_euclid(146_097);
        let day_of_era = days - era * 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_index = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month_index + 2) / 5 + 1;
        let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        format!("{year:04}{month:02}{day:02}")
    }

    #[test]
    fn the_first_look_is_silent_and_the_second_is_not() {
        let mut recorder = Recorder::new(PretendPc::default(), Store::in_memory().unwrap());
        recorder.record_changes().unwrap();
        assert!(recorder.store.records(0, i64::MAX).unwrap().is_empty());
        recorder.record_changes().unwrap();
        let records = recorder.store.records(0, i64::MAX).unwrap();
        let [Record::Change(change)] = records.as_slice() else { panic!("{records:?}") };
        assert_eq!((change.before.as_deref(), change.after.as_deref()), (Some("11"), Some("12")));
        assert_eq!(change.not_before, None);
        recorder.record_changes().unwrap();
        assert_eq!(recorder.store.records(0, i64::MAX).unwrap().len(), 1);
    }

    #[test]
    fn one_broken_sense_does_not_stop_the_rest() {
        let stop = Arc::new(AtomicBool::new(false));
        let signal = stop.clone();
        let mut recorder = Recorder::new(PretendPc::default(), Store::in_memory().unwrap());
        let timer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(600));
            signal.store(true, Ordering::Relaxed);
        });
        recorder.run(&stop);
        timer.join().unwrap();
        assert_eq!(recorder.complained, ["event logs"]);
        assert!(!recorder.store.records(0, i64::MAX).unwrap().is_empty());
    }

    #[test]
    fn startup_time_is_read_from_the_log() {
        let event = Event {
            at: 1,
            source: "Diagnostics-Performance".into(),
            code: 100,
            channel: String::new(),
            level: Level::Warning,
            message: String::new(),
            fields: [("BootTime".to_string(), "31500".to_string())].into(),
        };
        assert_eq!(startup_time(&event).unwrap().value, 31.5);
    }
}
