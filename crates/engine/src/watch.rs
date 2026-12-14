// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / watch
//  You changed something. Did it help?
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Finding, Moment, DAY};
use serde::{Deserialize, Serialize};

/// A promise to check back on one finding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Watch {
    pub finding: String,
    pub headline: String,
    pub since: Moment,
    pub days: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Verdict {
    /// Too early to say.
    Waiting { quiet_days: u32 },
    /// Quiet for the whole time, with Bazus there to see it.
    Held,
    /// It happened again.
    CameBack { at: Moment },
    /// Quiet, but Bazus was hardly running, so quiet means nothing.
    NotEnoughSeen,
}

impl Watch {
    pub fn until(&self) -> Moment {
        self.since + Moment::from(self.days) * DAY
    }

    /// `now` comes from outside so this stays testable. `seen` is how much of
    /// the period Bazus was actually recording.
    pub fn verdict(&self, findings: &[Finding], now: Moment, seen: Moment) -> Verdict {
        let returned = findings
            .iter()
            .filter(|f| f.id == self.finding)
            .flat_map(|f| &f.evidence)
            .filter(|e| e.role == bazus_model::Role::Effect && e.at > self.since)
            .map(|e| e.at)
            .min();
        if let Some(at) = returned {
            return Verdict::CameBack { at };
        }
        if now < self.until() {
            return Verdict::Waiting { quiet_days: ((now - self.since).max(0) / DAY) as u32 };
        }
        // An office PC is on for about a third of the day. Less than a tenth
        // of the period is not a test of anything.
        if seen * 10 < self.until() - self.since {
            return Verdict::NotEnoughSeen;
        }
        Verdict::Held
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bazus_model::{Confidence, Evidence, FindingKind, Role};

    fn finding(effect: Moment) -> Finding {
        Finding {
            id: "x.y".into(),
            rule: "x".into(),
            kind: FindingKind::Problem,
            subject: "y".into(),
            headline: String::new(),
            cause: String::new(),
            confidence: Confidence::Likely,
            why: String::new(),
            next_step: String::new(),
            first_at: effect,
            last_at: effect,
            count: 1,
            culprit: None,
            evidence: vec![Evidence {
                at: effect,
                what: String::new(),
                source: String::new(),
                role: Role::Effect,
            }],
        }
    }

    fn watch() -> Watch {
        Watch { finding: "x.y".into(), headline: String::new(), since: 10 * DAY, days: 7 }
    }

    #[test]
    fn an_old_crash_is_not_a_relapse() {
        let verdict = watch().verdict(&[finding(9 * DAY)], 12 * DAY, DAY);
        assert_eq!(verdict, Verdict::Waiting { quiet_days: 2 });
    }

    #[test]
    fn a_new_crash_is() {
        let verdict = watch().verdict(&[finding(11 * DAY)], 12 * DAY, DAY);
        assert_eq!(verdict, Verdict::CameBack { at: 11 * DAY });
    }

    #[test]
    fn silence_only_counts_if_somebody_was_listening() {
        assert_eq!(watch().verdict(&[], 18 * DAY, 3 * DAY), Verdict::Held);
        assert_eq!(watch().verdict(&[], 18 * DAY, DAY / 10), Verdict::NotEnoughSeen);
    }
}
