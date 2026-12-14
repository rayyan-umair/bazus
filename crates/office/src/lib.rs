// ═══════════════════════════════════════════════════════════════════════
//  bazus · office
//  Four PCs have the problem. What do those four have in common?
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! ```text
//!   each PC ── every 5 minutes, outwards ──►  Office  ◄── a browser, signed in
//!              findings, changes, facts                   read only
//! ```
//!
//! What was decided before the first line of code:
//!
//! * **There is no button that does anything to a PC.** The server cannot
//!   reach into a PC, because PCs only ever call out. If the server is broken
//!   into, the PCs are not.
//! * **No request works without proof of who is asking.** The sign-in page and
//!   its files are the only exception.
//! * **Encrypted from the first byte**, with a certificate authority that is
//!   made during setup and handed to each PC together with its own token.
//! * **Conclusions travel, raw data stays.** No process lists, no performance
//!   history, no log text beyond what a finding quotes, and names are hidden.

mod agent;
mod guard;
mod ledger;
mod server;
mod setup;
mod tls;

use bazus_model::{Change, Fact, Finding, Moment};
use serde::{Deserialize, Serialize};

pub use agent::{report_once, send_reports, Join};
pub use ledger::Ledger;
pub use server::{router, serve, Options};
pub use setup::{create_office, exists, join_file_name, join_for, Server};
pub use tls::create as create_certificates;

/// What one PC sends.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub changes: Vec<Change>,
    pub facts: Vec<Fact>,
}

/// What the server knows about one PC.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pc {
    pub name: String,
    /// `None` until it reports for the first time.
    pub last_seen: Option<Moment>,
    pub problems: usize,
}

fn now() -> Moment {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |d| d.as_millis() as Moment)
}
