// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / settle
//  Twenty-five rules talk at once. This decides who gets heard.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::cmp::Reverse;

use bazus_model::{Finding, FindingKind};

use crate::RULES;

fn family_and_rank(finding: &Finding) -> (&'static str, usize) {
    RULES
        .iter()
        .position(|r| r.id == finding.rule)
        .map(|place| (RULES[place].family, place))
        .unwrap_or(("", usize::MAX))
}

/// Keeps one finding per family and subject, then puts what matters on top.
pub fn settle(mut findings: Vec<Finding>) -> Vec<Finding> {
    // Best first: surer, then more specific. `dedup` would need neighbours,
    // so the survivors are collected by hand.
    findings.sort_by_key(|f| (Reverse(f.confidence), family_and_rank(f).1));
    let mut kept: Vec<Finding> = Vec::new();
    for finding in findings {
        let family = family_and_rank(&finding).0;
        let told = kept.iter().any(|k| family_and_rank(k).0 == family && k.subject == finding.subject);
        if !told {
            kept.push(finding);
        }
    }
    // Problems before warnings, then whatever happened most recently.
    kept.sort_by_key(|f| (f.kind == FindingKind::Warning, Reverse(f.last_at)));
    kept
}
