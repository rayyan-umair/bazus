// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / windows
//  The only folder in the project that talks to Windows directly.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! Every `unsafe` block in Bazus is in this folder. Each one wraps a single
//! Windows call, and says why it is sound.

pub mod counters;
mod doctor;
mod event_log;
mod facts;
mod health;
pub mod identity;
pub mod processes;

use anyhow::Result;
use bazus_model::{Event, Fact, Moment, Reading, Sample};
use bazus_store::Store;

use crate::Senses;

pub struct ThisPc {
    counters: counters::Counters,
    processes: processes::Processes,
    logs: event_log::EventLogs,
}

impl ThisPc {
    pub fn open() -> Result<Self> {
        Ok(ThisPc {
            counters: counters::Counters::open()?,
            processes: processes::Processes::default(),
            logs: event_log::EventLogs::new(),
        })
    }
}

impl Senses for ThisPc {
    fn sample(&mut self, at: Moment) -> Result<Sample> {
        let load = self.counters.read()?;
        Ok(Sample {
            at,
            cpu: load.cpu,
            memory: load.memory,
            disk: load.disk,
            processes: self.processes.read()?,
        })
    }

    fn events(&mut self, store: &Store) -> Result<Vec<Event>> {
        self.logs.read_new(store)
    }

    fn facts(&mut self) -> Result<Vec<Fact>> {
        Ok(facts::collect())
    }

    fn free_space(&mut self, at: Moment) -> Result<Vec<Reading>> {
        Ok(health::free_space(at))
    }

    fn health(&mut self, at: Moment) -> Result<Vec<Reading>> {
        health::drives_and_battery(at)
    }

    fn install_days(&mut self) -> Result<Vec<(String, String)>> {
        Ok(facts::install_days())
    }
}

pub use doctor::check;

/// Windows wants text as UTF-16 with a zero at the end.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
