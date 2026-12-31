// ═══════════════════════════════════════════════════════════════════════
//  bazus · lab / judge
//  Marks the engine's homework, and is hardest on confident mistakes.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Finding, Moment, Role, DAY};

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

/// What to expect from a PC whose history begins at `history_from`.
///
/// The engine wants a quiet day before a change until it says "likely". On a
/// machine that is minutes old there is no such day, and "possible" is the
/// right answer, not a lucky one: "likely" would be marked wrong there.
pub fn expected_here(expected: &Expected, findings: &[Finding], history_from: Moment) -> Expected {
    let cause = findings
        .iter()
        .find(|f| f.rule == expected.rule)
        .and_then(|f| f.evidence.iter().find(|e| e.role == Role::Cause));
    let mut here = expected.clone();
    if let (Some(cause), Some(careful)) = (cause, expected.on_a_new_pc) {
        if history_from + DAY > cause.at {
            here.confidence = careful;
        }
    }
    here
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

#[cfg(test)]
mod tests {
    use super::*;
    use bazus_engine::investigate;
    use bazus_model::{Change, ChangeKind, Event, Level, Record, HOUR, MINUTE};

    /// The live fault 01: an app appears, and four crashes follow it.
    fn live_fault(history_before: Moment) -> (Moment, Vec<Finding>) {
        let changed = 100 * DAY;
        let start = changed - history_before;
        let crash = |n: i64| {
            Record::Event(Event {
                at: changed + 2 * MINUTE + n * MINUTE,
                source: "Service Control Manager".into(),
                code: 7034,
                channel: String::new(),
                level: Level::Error,
                message: String::new(),
                fields: [("param1".to_string(), "Bazus Lab Widget".to_string())].into(),
            })
        };
        let change = |at, subject: &str| {
            Record::Change(Change {
                at,
                not_before: None,
                kind: ChangeKind::App,
                subject: subject.into(),
                before: None,
                after: Some("2.0".into()),
                hints: vec![],
            })
        };
        let mut records = vec![change(start, "Paint"), change(changed, "Bazus Lab Widget")];
        records.extend((0..4).map(crash));
        (start, investigate(&records))
    }

    #[test]
    fn possible_is_right_on_a_new_pc_and_wrong_on_an_old_one() {
        let expected = Expected {
            rule: "service-crash-after-change".into(),
            culprit: Some("Bazus Lab Widget".into()),
            confidence: Confidence::Likely,
            on_a_new_pc: Some(Confidence::Possible),
        };
        for (before, says) in [(HOUR, Confidence::Possible), (2 * DAY, Confidence::Likely)] {
            let (from, findings) = live_fault(before);
            let here = expected_here(&expected, &findings, from);
            assert_eq!(here.confidence, says);
            assert_eq!(judge(Some(&here), &findings), Mark::Right, "{findings:?}");
        }
        // An old PC gets no discount, and a new one may not overstate.
        let (_, unsure) = live_fault(HOUR);
        assert_ne!(judge(Some(&expected_here(&expected, &unsure, 0)), &unsure), Mark::Right);
        let (_, sure) = live_fault(2 * DAY);
        assert_ne!(judge(Some(&expected_here(&expected, &sure, 100 * DAY - HOUR)), &sure), Mark::Right);
    }
}
