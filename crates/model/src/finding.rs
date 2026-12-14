// ═══════════════════════════════════════════════════════════════════════
//  bazus · model / finding
//  A conclusion, and everything needed to disagree with it.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use serde::{Deserialize, Serialize};

use crate::Moment;

/// How far Bazus is willing to go.
///
/// There is no percentage on purpose. "87% sure" implies a measured
/// probability, and nothing here measures one. Three words can be defended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Something went wrong, but the evidence does not say why.
    Unknown,
    /// The evidence points somewhere, with a gap in it.
    Possible,
    /// The evidence fits together and nothing else fits as well.
    Likely,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingKind {
    /// It already went wrong.
    Problem,
    /// It will go wrong if nothing changes.
    Warning,
}

/// The part one piece of evidence plays in the story.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The stray camel. Drawn in amber everywhere in the interface.
    Cause,
    /// What the cause led to.
    Effect,
    /// True, relevant, and not to blame.
    Context,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    pub at: Moment,
    pub what: String,
    /// Where to check it: "Service Control Manager 7034", "Change history".
    pub source: String,
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    /// Stable for the same kind of trouble and subject, so the same problem keeps the
    /// same identity tomorrow. Fix checking and the Office view rely on it.
    pub id: String,
    pub rule: String,
    pub kind: FindingKind,
    pub subject: String,
    /// What the person noticed: "Print Spooler keeps crashing".
    pub headline: String,
    /// What Bazus thinks is behind it.
    pub cause: String,
    pub confidence: Confidence,
    /// The reasoning, in plain words.
    pub why: String,
    pub next_step: String,
    pub first_at: Moment,
    pub last_at: Moment,
    /// How many times the effect was seen.
    pub count: usize,
    /// Name of the thing being blamed, when something is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub culprit: Option<String>,
    pub evidence: Vec<Evidence>,
}
