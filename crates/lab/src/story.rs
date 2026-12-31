// ═══════════════════════════════════════════════════════════════════════
//  bazus · lab / story
//  A week on a PC, written on one page.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! A real recording of one fault is megabytes of samples that nobody will
//! ever review. A story says the same in twenty lines, and this file turns
//! it into the records a PC would have produced:
//!
//! ```json
//! { "at": "5d 14:06", "event": { "source": "Display", "code": 4101 }, "every": "20m", "times": 3 }
//! { "from": "6d 09:00", "to": "6d 12:00", "load": { "memory": [40, 85], "processes": [ … ] } }
//! ```
//!
//! A number may be written as `[from, to]`, which means a straight climb.
//! Every value gets a little noise, because real PCs never draw flat lines
//! and a rule that only works on flat lines does not work.

use std::collections::BTreeMap;

use anyhow::{bail, Context, Result};
use bazus_model::{
    Change, ChangeKind, Confidence, Event, Level, Moment, ProcessLoad, Reading, ReadingKind, Record, Sample,
    DAY, HOUR, MINUTE, SECOND,
};
use serde::Deserialize;

/// Midnight, Monday 2 March 2026, UTC. Any fixed day would do.
const DAY_ONE: Moment = 1_772_409_600_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// `run.ps1` makes it really happen, on a test machine.
    Induced,
    /// `run.ps1` writes the log entry Windows would write.
    Injected,
    /// Only the story exists. Nobody should break a real disk for a test.
    Replay,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Case {
    pub number: u8,
    pub title: String,
    pub what_happens: String,
    pub method: Method,
    /// How long the PC was recorded, like `"8d"`.
    pub length: String,
    /// `None` for a decoy: nobody may be blamed with certainty.
    #[serde(default)]
    pub expect: Option<Expected>,
    /// What to look for after `run.ps1`, when it differs from the story.
    #[serde(default)]
    pub live: Option<Expected>,
    pub story: Vec<Line>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Expected {
    pub rule: String,
    /// `None` means the honest answer is "not enough evidence".
    #[serde(default)]
    pub culprit: Option<String>,
    pub confidence: Confidence,
    /// The right answer on a PC with less than a day of history, where Bazus
    /// must not say "likely" about a change. Only used when a fault is caused
    /// for real; replays always have the history they need.
    #[serde(default)]
    pub on_a_new_pc: Option<Confidence>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Line {
    Event { at: String, event: EventLine, every: Option<String>, times: Option<u32> },
    Change { at: String, change: ChangeLine },
    Reading { at: String, reading: ReadingLine },
    Load { from: String, to: String, load: LoadLine },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventLine {
    source: String,
    code: u32,
    #[serde(default = "error")]
    level: Level,
    #[serde(default)]
    fields: BTreeMap<String, String>,
}

fn error() -> Level {
    Level::Error
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeLine {
    kind: ChangeKind,
    subject: String,
    before: Option<String>,
    after: Option<String>,
    #[serde(default)]
    hints: Vec<String>,
    not_before: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadingLine {
    kind: ReadingKind,
    subject: String,
    value: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LoadLine {
    cpu: Option<Amount>,
    memory: Option<Amount>,
    disk: Option<Amount>,
    processes: Vec<ProcessLine>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessLine {
    name: String,
    #[serde(default)]
    pid: u32,
    #[serde(default)]
    cpu: Amount,
    #[serde(default)]
    memory_mb: Amount,
    #[serde(default)]
    io_mb_s: Amount,
    #[serde(default)]
    handles: Amount,
}

/// `7`, or `[7, 30]` for a climb from one to the other.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged)]
enum Amount {
    Flat(f32),
    Ramp(f32, f32),
}

impl Default for Amount {
    fn default() -> Self {
        Amount::Flat(0.0)
    }
}

impl Amount {
    fn at(self, progress: f32) -> f32 {
        match self {
            Amount::Flat(value) => value,
            Amount::Ramp(from, to) => from + (to - from) * progress,
        }
    }
}

impl Case {
    /// Turns the story into records.
    pub fn replay(&self) -> Result<Vec<Record>> {
        let length = duration(&self.length)?;
        let mut noise = Noise(u32::from(self.number).wrapping_mul(2_654_435_761) | 1);
        let mut records = Vec::new();
        let mut busy: Vec<(Moment, Moment)> = Vec::new();

        for line in &self.story {
            match line {
                Line::Event { at, event, every, times } => {
                    let start = clock(at)?;
                    let step = every.as_deref().map(duration).transpose()?.unwrap_or(0);
                    for n in 0..Moment::from(times.unwrap_or(1)) {
                        records.push(Record::Event(Event {
                            at: start + n * step,
                            source: event.source.clone(),
                            code: event.code,
                            channel: String::new(),
                            level: event.level,
                            message: String::new(),
                            fields: event.fields.clone(),
                        }));
                    }
                }
                Line::Change { at, change } => records.push(Record::Change(Change {
                    at: clock(at)?,
                    not_before: change.not_before.as_deref().map(clock).transpose()?,
                    kind: change.kind,
                    subject: change.subject.clone(),
                    before: change.before.clone(),
                    after: change.after.clone(),
                    hints: change.hints.clone(),
                })),
                Line::Reading { at, reading } => records.push(Record::Reading(Reading {
                    at: clock(at)?,
                    kind: reading.kind,
                    subject: reading.subject.clone(),
                    value: reading.value,
                })),
                Line::Load { from, to, load } => {
                    let (from, to) = (clock(from)?, clock(to)?);
                    if to <= from {
                        bail!("a load must end after it starts");
                    }
                    busy.push((from, to));
                    // Detail where it is short, one a minute where it is long,
                    // which is what the real database would have kept.
                    let step = if to - from <= HOUR { 10 * SECOND } else { MINUTE };
                    let mut at = from;
                    while at <= to {
                        let progress = (at - from) as f32 / (to - from) as f32;
                        records.push(Record::Sample(load.sample(at, progress, &mut noise)));
                        at += step;
                    }
                }
            }
        }

        // The rest of the time the PC was on and nothing much happened.
        let quiet = LoadLine::default();
        let mut at = DAY_ONE;
        while at <= DAY_ONE + length {
            if !busy.iter().any(|(from, to)| (*from..=*to).contains(&at)) {
                records.push(Record::Sample(quiet.sample(at, 0.0, &mut noise)));
            }
            at += 10 * MINUTE;
        }
        records.sort_by_key(Record::at);
        Ok(records)
    }
}

impl LoadLine {
    fn sample(&self, at: Moment, progress: f32, noise: &mut Noise) -> Sample {
        let mut percent = |amount: Option<Amount>, usual: f32| {
            (amount.map_or(usual, |a| a.at(progress)) + noise.wobble(1.5)).clamp(0.0, 100.0)
        };
        let (cpu, memory, disk) =
            (percent(self.cpu, 8.0), percent(self.memory, 45.0), percent(self.disk, 4.0));
        let processes = self
            .processes
            .iter()
            .enumerate()
            .map(|(n, p)| {
                let mut value = |amount: Amount| {
                    let exact = amount.at(progress);
                    (exact + noise.wobble(exact * 0.01)).max(0.0)
                };
                ProcessLoad {
                    pid: if p.pid == 0 { 4_000 + n as u32 * 4 } else { p.pid },
                    parent: 900,
                    name: p.name.clone(),
                    cpu: value(p.cpu),
                    memory_mb: value(p.memory_mb),
                    io_mb_s: value(p.io_mb_s),
                    committed_mb: 0.0,
                    handles: value(p.handles) as u32,
                }
            })
            .collect();
        Sample { at, cpu, memory, disk, processes }
    }
}

/// A tiny generator (xorshift). Repeatable on purpose: a test that fails only
/// on Tuesdays is not a test.
struct Noise(u32);

impl Noise {
    fn wobble(&mut self, size: f32) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32 - 0.5) * 2.0 * size
    }
}

/// `"5d 14:06"` is six minutes past two on the fifth day. `"14:06:30"` works
/// too, and means the first day.
fn clock(text: &str) -> Result<Moment> {
    let (day, time) = text.split_once(' ').unwrap_or(("1d", text));
    let day: Moment = day.trim_end_matches('d').parse().with_context(|| format!("bad day in {text:?}"))?;
    let mut parts = time.split(':').map(str::parse::<Moment>);
    let mut next = || parts.next().unwrap_or(Ok(0)).with_context(|| format!("bad time in {text:?}"));
    Ok(DAY_ONE + (day - 1) * DAY + next()? * HOUR + next()? * MINUTE + next()? * SECOND)
}

/// `"20m"`, `"3h"`, `"8d"`.
fn duration(text: &str) -> Result<Moment> {
    let (number, unit) = text.split_at(text.len().saturating_sub(1));
    let unit = match unit {
        "s" => SECOND,
        "m" => MINUTE,
        "h" => HOUR,
        "d" => DAY,
        _ => bail!("{text:?} needs a unit: s, m, h or d"),
    };
    Ok(number.parse::<Moment>().with_context(|| format!("bad length {text:?}"))? * unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks_and_lengths() {
        assert_eq!(clock("1d 00:00").unwrap(), DAY_ONE);
        assert_eq!(clock("2d 14:06").unwrap(), DAY_ONE + DAY + 14 * HOUR + 6 * MINUTE);
        assert_eq!(duration("20m").unwrap(), 20 * MINUTE);
        assert!(duration("20").is_err());
        assert!(clock("noon").is_err());
    }
}
