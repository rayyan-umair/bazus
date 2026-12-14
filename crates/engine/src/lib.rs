// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine
//  From "what was recorded" to "what went wrong, and why".
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! The engine is pure: records go in, findings come out, and nothing here
//! touches the clock, the disk or the network. The same input always gives
//! the same answer, which is what makes the fault lab possible.
//!
//! ```text
//!   records ─► Window ─► 25 rules ─► Draft ─► settle ─► findings
//!                          │
//!                          ├─ kin      are these two names related?
//!                          ├─ suspects which change came before this?
//!                          └─ weigh    how sure are we allowed to be?
//! ```
//!
//! No language model is involved in any of it. The optional "Ask why" feature
//! explains a finding after the fact; it can never create one.

pub mod differences;
pub mod dismiss;
mod draft;
pub mod fleet;
mod kin;
mod rules;
mod settle;
mod suspects;
pub mod watch;
mod weigh;
mod window;

pub use draft::finding_id;
pub use rules::{shared::plain, Rule, RULES};
pub use window::Window;

use bazus_model::{Finding, Record};

/// Runs every rule over one PC's records.
pub fn investigate(records: &[Record]) -> Vec<Finding> {
    let window = Window::new(records);
    let findings = RULES.iter().flat_map(|rule| (rule.check)(&window)).collect();
    settle::settle(findings)
}
