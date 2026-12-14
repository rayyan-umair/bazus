// ═══════════════════════════════════════════════════════════════════════
//  bazus · lab / judge
//  Marks the engine's homework, and is hardest on confident mistakes.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Finding};

use crate::story::Expected;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    /// The right cause, or an honest "not enough evidence" where that is right.
    Right,
    /// The right cause, but surer or less sure than it should be.
    WrongConfidence { said: Confidence },
    /// It noticed the trouble and named somebody else, or nobody.
    WrongCause { said: Option<String> },
    /// It said nothing.
    Missed,
    /// It was certain about something that is not true.
    FalseBlame { said: String },
}

impl Mark {
    pub fn word(&self) -> &'static str {
        match self {
            Mark::Right => "right",
            Mark::WrongConfidence { .. } => "wrong confidence",
            Mark::WrongCause { .. } => "wrong cause",
            Mark::Missed => "missed",
            Mark::FalseBlame { .. } => "false blame",
        }
    }
}

/// Compares what the engine said with what really happened.
pub fn judge(expected: Option<&Expected>, findings: &[Finding]) -> Mark {
    // Being certain and wrong outranks everything else, even when the right
    // answer is also on the list.
    let stray = findings
        .iter()
        .find(|f| f.confidence == Confidence::Likely && expected.is_none_or(|e| f.rule != e.rule));
    if let Some(finding) = stray {
        return Mark::FalseBlame { said: format!("{}: {}", finding.rule, finding.cause) };
    }
    let Some(expected) = expected else { return Mark::Right };
    let Some(finding) = findings.iter().find(|f| f.rule == expected.rule) else { return Mark::Missed };

    if finding.culprit != expected.culprit {
        return Mark::WrongCause { said: finding.culprit.clone() };
    }
    if finding.confidence != expected.confidence {
        return Mark::WrongConfidence { said: finding.confidence };
    }
    Mark::Right
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Score {
    pub right: usize,
    pub total: usize,
    pub false_blame: usize,
}

impl Score {
    pub fn of<'a>(marks: impl IntoIterator<Item = &'a Mark>) -> Self {
        let mut score = Score::default();
        for mark in marks {
            score.total += 1;
            score.right += usize::from(*mark == Mark::Right);
            score.false_blame += usize::from(matches!(mark, Mark::FalseBlame { .. }));
        }
        score
    }
}
