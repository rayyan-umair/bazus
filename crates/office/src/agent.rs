// ═══════════════════════════════════════════════════════════════════════
//  bazus · office / agent
//  The side that runs on each PC and calls out, never in.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use anyhow::{ensure, Context, Result};
use bazus_casefile::{share_facts, Redactor, Secrets};
use bazus_engine::{dismiss::without_dismissed, investigate};
use bazus_model::{Record, DAY};
use bazus_store::Store;
use serde::{Deserialize, Serialize};
use ureq::{
    tls::{Certificate, RootCerts, TlsConfig},
    Agent,
};

use crate::{now, Report};

const EVERY: Duration = Duration::from_secs(5 * 60);

/// Everything a PC needs to join an office, in one small file. It contains a
/// secret, so it should be carried over and then deleted, not emailed around.
#[derive(Clone, Serialize, Deserialize)]
pub struct Join {
    pub server: String,
    pub token: String,
    /// The office's own authority. The only one this PC will believe.
    pub authority: String,
}

impl Join {
    pub fn read(path: &Path) -> Result<Self> {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("cannot open {}", path.display()))?;
        let join: Join = serde_json::from_str(&text).context("this is not a Bazus join file")?;
        ensure!(join.server.starts_with("https://"), "the server address must start with https://");
        Ok(join)
    }

    fn agent(&self) -> Result<Agent> {
        let authority = Certificate::from_pem(self.authority.as_bytes())?;
        let tls = TlsConfig::builder().root_certs(RootCerts::new_with_certs(&[authority])).build();
        Ok(Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(Duration::from_secs(30)))
            .max_redirects(0)
            .build()
            .into())
    }
}

/// Puts together what the server may know, and nothing else.
fn prepare(store: &Store, secrets: &Secrets) -> Result<Report> {
    let records = store.records(now() - 14 * DAY, now())?;
    let report = Report {
        findings: without_dismissed(investigate(&records), &store.dismissed()?),
        changes: records
            .into_iter()
            .filter_map(|r| match r {
                Record::Change(change) => Some(change),
                _ => None,
            })
            .collect(),
        facts: Vec::new(),
    };
    let mut value = serde_json::to_value(report)?;
    Redactor::new(secrets).clean(&mut value);
    Ok(Report { facts: share_facts(&store.facts()?, secrets), ..serde_json::from_value(value)? })
}

pub fn report_once(join: &Join, store: &Store) -> Result<()> {
    let report = prepare(store, &Secrets::of_this_pc())?;
    join.agent()?
        .post(format!("{}/api/report", join.server.trim_end_matches('/')))
        .header("Authorization", format!("Bearer {}", join.token))
        .send_json(&report)
        .context("the office server did not accept the report")?;
    Ok(())
}

/// Reports until `stop` becomes true. A server that is down is not an
/// emergency: the next report replaces this one anyway.
pub fn send_reports(join: &Join, store: &Store, stop: &AtomicBool) {
    let mut due = Instant::now();
    let mut complained = false;
    while !stop.load(Ordering::Relaxed) {
        if Instant::now() >= due {
            due = Instant::now() + EVERY;
            match report_once(join, store) {
                Ok(()) => complained = false,
                Err(error) if !complained => {
                    eprintln!("bazus: {error:#}");
                    complained = true;
                }
                Err(_) => {}
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
