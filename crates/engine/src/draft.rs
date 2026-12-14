// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / draft
//  Takes the repetition out of writing up a finding.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Event, Evidence, Finding, Moment, Role};

use crate::{rules::Rule, suspects, suspects::Suspect};

/// The same trouble with the same subject is the same problem, today and next
/// week. It is named after the rule's *family*, so that a problem keeps its
/// identity when better evidence lets a more specific rule take over.
/// Letters and digits only, so it is safe in a URL or a file name.
pub fn finding_id(family: &str, subject: &str) -> String {
    let mut slug = String::new();
    for c in subject.to_lowercase().chars() {
        if c.is_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    format!("{family}.{}", slug.trim_end_matches('-'))
}

pub struct Draft(Finding);

impl Draft {
    pub fn new(rule: &Rule, subject: &str, headline: impl Into<String>) -> Self {
        Draft(Finding {
            id: finding_id(rule.family, subject),
            rule: rule.id.into(),
            kind: rule.kind,
            subject: subject.into(),
            headline: headline.into(),
            cause: "The cause is not clear yet".into(),
            confidence: Confidence::Unknown,
            why: String::new(),
            next_step: String::new(),
            first_at: 0,
            last_at: 0,
            count: 0,
            culprit: None,
            evidence: Vec::new(),
        })
    }

    pub fn cause(mut self, confidence: Confidence, culprit: &str, cause: impl Into<String>) -> Self {
        self.0.confidence = confidence;
        self.0.culprit = Some(culprit.into());
        self.0.cause = cause.into();
        self
    }

    /// Blames a change, but only as strongly as the weighing allows. When it
    /// allows nothing, the change is still shown, as context.
    pub fn blame(mut self, suspect: &Suspect, cause: impl Into<String>) -> Self {
        let confidence = suspect.weighing.confidence();
        let mut evidence = suspects::describe(suspect.change);
        if confidence == Confidence::Unknown {
            evidence.role = Role::Context;
            self.0.evidence.push(evidence);
            return self;
        }
        self.0.evidence.push(evidence);
        self.cause(confidence, &suspect.change.subject, cause)
    }

    pub fn why(mut self, why: impl Into<String>) -> Self {
        self.0.why = why.into();
        self
    }

    pub fn next(mut self, step: impl Into<String>) -> Self {
        self.0.next_step = step.into();
        self
    }

    pub fn note(mut self, at: Moment, role: Role, source: &str, what: impl Into<String>) -> Self {
        self.0.evidence.push(Evidence { at, what: what.into(), source: source.into(), role });
        self
    }

    /// Adds events as effects. Fifty identical lines help nobody, so a long
    /// series keeps its beginning and its end.
    pub fn effects(mut self, events: &[&Event], describe: impl Fn(usize, &Event) -> String) -> Self {
        const SHOWN: usize = 5;
        for (n, event) in events.iter().enumerate() {
            if events.len() <= SHOWN || n < SHOWN - 1 || n == events.len() - 1 {
                self.0.evidence.push(Evidence {
                    at: event.at,
                    what: describe(n, event),
                    source: format!("{} {}", event.source, event.code),
                    role: Role::Effect,
                });
            }
        }
        self.0.count = events.len();
        self
    }

    pub fn finish(mut self) -> Finding {
        let finding = &mut self.0;
        finding.evidence.sort_by_key(|e| e.at);
        let effects = || finding.evidence.iter().filter(|e| e.role == Role::Effect).map(|e| e.at);
        let all = || finding.evidence.iter().map(|e| e.at);
        finding.first_at = effects().min().or(all().min()).unwrap_or(0);
        finding.last_at = effects().max().or(all().max()).unwrap_or(0);
        finding.count = finding.count.max(effects().count()).max(1);
        // A finding with no evidence would be an opinion.
        debug_assert!(!finding.evidence.is_empty(), "{} has no evidence", finding.rule);
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::finding_id;

    #[test]
    fn ids_are_stable_and_safe() {
        assert_eq!(finding_id("app-crash", "Ledger 2026.exe"), "app-crash.ledger-2026-exe");
        assert_eq!(finding_id("x", "C:\\"), "x.c");
    }
}
