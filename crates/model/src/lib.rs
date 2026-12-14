// ═══════════════════════════════════════════════════════════════════════
//  bazus · model
//  The shared vocabulary. Nothing in here does any work.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! Bazus watches four kinds of thing and draws one kind of conclusion:
//!
//! ```text
//!   Event    something Windows wrote in a log
//!   Change   something on the PC became different     ──►  Finding
//!   Sample   how busy the PC was at one instant             (with Evidence)
//!   Reading  a slow-moving health number
//! ```
//!
//! The recorder writes the first four. The engine reads them and writes
//! findings. The desktop app, case files and the Office server only ever
//! pass these types around, which is why this crate has no logic beyond a
//! few lookups and no dependency beyond `serde`.

mod finding;
mod record;
mod span;

pub use finding::{Confidence, Evidence, Finding, FindingKind, Role};
pub use record::{Change, ChangeKind, Event, Fact, Level, ProcessLoad, Reading, ReadingKind, Record, Sample};
pub use span::{gap, Moment, DAY, HOUR, MINUTE, SECOND};
