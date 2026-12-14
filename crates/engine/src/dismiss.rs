// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / dismiss
//  "This isn't a problem." Bazus takes the hint, and remembers why.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Finding, Moment};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// It is true, and it does not bother anybody here.
    Normal,
    /// Bazus got it wrong.
    WrongCause,
    /// It was a problem, and somebody dealt with it.
    Fixed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dismissal {
    pub finding: String,
    pub headline: String,
    pub reason: Reason,
    pub at: Moment,
}

impl Dismissal {
    /// "Fixed" is a claim that can turn out to be untrue, so a fixed problem
    /// comes back when it happens again. The other two are opinions about the
    /// problem itself, and repeating it would be nagging.
    pub fn hides(&self, finding: &Finding) -> bool {
        self.finding == finding.id && (self.reason != Reason::Fixed || finding.last_at <= self.at)
    }
}

pub fn without_dismissed(mut findings: Vec<Finding>, dismissed: &[Dismissal]) -> Vec<Finding> {
    findings.retain(|finding| !dismissed.iter().any(|d| d.hides(finding)));
    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use bazus_model::{Confidence, FindingKind};

    fn finding(last_at: Moment) -> Finding {
        Finding {
            id: "a.b".into(),
            rule: "a".into(),
            kind: FindingKind::Problem,
            subject: "b".into(),
            headline: String::new(),
            cause: String::new(),
            confidence: Confidence::Likely,
            why: String::new(),
            next_step: String::new(),
            first_at: 0,
            last_at,
            count: 1,
            culprit: None,
            evidence: vec![],
        }
    }

    fn left(reason: Reason, last_at: Moment) -> usize {
        let dismissal = Dismissal { finding: "a.b".into(), headline: String::new(), reason, at: 100 };
        without_dismissed(vec![finding(last_at)], &[dismissal]).len()
    }

    #[test]
    fn a_fixed_problem_may_return_and_an_accepted_one_may_not() {
        assert_eq!((left(Reason::Fixed, 90), left(Reason::Fixed, 110)), (0, 1));
        assert_eq!((left(Reason::Normal, 110), left(Reason::WrongCause, 110)), (0, 0));
    }
}
