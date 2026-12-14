// ═══════════════════════════════════════════════════════════════════════
//  bazus · desktop / state
//  What the window is looking at: this PC, or somebody's case.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::sync::{atomic::AtomicBool, Arc, Mutex, MutexGuard};

use anyhow::{bail, Result};
use bazus_casefile::{share_facts, Case, Secrets};
use bazus_engine::{dismiss::without_dismissed, investigate};
use bazus_model::{Fact, Finding, Moment, Record, DAY};
use bazus_recorder::{now, LiveProcesses};
use bazus_store::{Home, Store};

pub struct State {
    pub home: Home,
    /// When this is set, every screen shows the case instead of this PC.
    case: Mutex<Option<Case>>,
    pub live: Mutex<LiveProcesses>,
    /// The latest conclusions, kept so that the Processes screen can refresh
    /// every two seconds without reading two weeks of history each time.
    conclusions: Mutex<Vec<Finding>>,
    pub stop: Arc<AtomicBool>,
}

/// A panic in one command must not make the next one fail as well.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl State {
    pub fn open() -> Result<Self> {
        let home = Home::find()?;
        // Creates the tables on the very first start, before anybody reads.
        Store::open(&home.database())?;
        Ok(State {
            home,
            case: Mutex::default(),
            live: Mutex::default(),
            conclusions: Mutex::default(),
            stop: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Opened to write only for small things like a watch. The recorder has a
    /// connection of its own.
    pub fn store(&self) -> Result<Store> {
        Ok(Store::open(&self.home.database())?)
    }

    /// The records in view, the moment they are about, and whose they are.
    pub fn in_view(&self) -> Result<(Vec<Record>, Moment, String)> {
        if let Some(case) = &*lock(&self.case) {
            return Ok((case.records.clone(), case.manifest.made_at, "A case file".into()));
        }
        let now = now();
        let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "This PC".into());
        Ok((self.store()?.records(now - 14 * DAY, now)?, now, name))
    }

    /// What is wrong in those records, minus what the person waved away. A
    /// case from somebody else is shown complete.
    pub fn problems(&self, records: &[Record]) -> Result<Vec<Finding>> {
        let findings = investigate(records);
        if self.is_case_open() {
            return Ok(findings);
        }
        Ok(without_dismissed(findings, &self.store()?.dismissed()?))
    }

    pub fn finding(&self, id: &str) -> Result<Finding> {
        let found = self.problems(&self.in_view()?.0)?.into_iter().find(|f| f.id == id);
        found.ok_or_else(|| anyhow::anyhow!("That problem is no longer on the list."))
    }

    /// Drivers, apps and settings of the PC in view, with names hidden.
    pub fn facts(&self) -> Result<Vec<Fact>> {
        if let Some(case) = &*lock(&self.case) {
            return Ok(case.facts.clone());
        }
        Ok(share_facts(&self.store()?.facts()?, &Secrets::of_this_pc()))
    }

    pub fn remember(&self, problems: &[Finding]) {
        *lock(&self.conclusions) = problems.to_vec();
    }

    pub fn conclusions(&self) -> Vec<Finding> {
        lock(&self.conclusions).clone()
    }

    pub fn show_case(&self, case: Option<Case>) {
        *lock(&self.case) = case;
    }

    pub fn is_case_open(&self) -> bool {
        lock(&self.case).is_some()
    }

    /// Some things make no sense while looking at another PC.
    pub fn only_this_pc(&self) -> Result<()> {
        if self.is_case_open() {
            bail!("You are looking at a case file. Go back to this PC first.");
        }
        Ok(())
    }
}
