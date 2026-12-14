// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / fleet
//  Four PCs cannot print. What do those four have that the other nine lack?
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! One PC can only say "it broke after this changed". Several PCs can say
//! something stronger, because the healthy ones are the control group.
//!
//! For every problem, each known fact (this driver, that app version) splits
//! the office into four numbers:
//!
//! ```text
//!                     has it    lacks it
//!        broken         a          b
//!        healthy        c          d
//! ```
//!
//! Fisher's exact test then answers one question: if the fact had nothing to
//! do with it, how often would chance alone deal a split this lopsided? It is
//! the right test here because it stays honest with tiny numbers, and an
//! office of thirteen PCs is nothing but tiny numbers.

use std::collections::{BTreeMap, BTreeSet};

use bazus_model::{Confidence, Fact, Finding};
use serde::{Deserialize, Serialize};

/// What the Office server knows about one PC.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Machine {
    pub name: String,
    pub facts: Vec<Fact>,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shared {
    pub fact: Fact,
    /// PCs with the fact: broken first, then healthy.
    pub with_broken: Vec<String>,
    pub with_healthy: Vec<String>,
    pub without_broken: Vec<String>,
    pub without_healthy: Vec<String>,
    /// The chance of a split this lopsided if the fact did not matter.
    pub chance: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FleetFinding {
    pub id: String,
    pub headline: String,
    pub next_step: String,
    pub broken: Vec<String>,
    pub healthy: Vec<String>,
    pub confidence: Confidence,
    pub shared: Option<Shared>,
    /// Other facts that split the office in exactly the same way. If there
    /// are any, nobody can tell them apart from here.
    pub ties: Vec<Fact>,
}

/// Groups the same problem across PCs and looks for what they share.
pub fn compare(machines: &[Machine]) -> Vec<FleetFinding> {
    let mut groups: BTreeMap<&str, Vec<(&Machine, &Finding)>> = BTreeMap::new();
    for machine in machines {
        for finding in &machine.findings {
            groups.entry(&finding.id).or_default().push((machine, finding));
        }
    }
    let mut result: Vec<FleetFinding> =
        groups.into_iter().map(|(id, cases)| examine(id, &cases, machines)).collect();
    result.sort_by(|a, b| b.broken.len().cmp(&a.broken.len()).then(b.confidence.cmp(&a.confidence)));
    result
}

fn examine(id: &str, cases: &[(&Machine, &Finding)], machines: &[Machine]) -> FleetFinding {
    let broken: BTreeSet<&str> = cases.iter().map(|(m, _)| m.name.as_str()).collect();
    let healthy: BTreeSet<&str> =
        machines.iter().map(|m| m.name.as_str()).filter(|n| !broken.contains(n)).collect();

    // One broken PC shares everything with itself, and an office where every
    // PC is broken has nobody to compare with.
    let mut candidates: Vec<Shared> = if broken.len() >= 2 && !healthy.is_empty() {
        let facts: BTreeSet<&Fact> =
            machines.iter().filter(|m| broken.contains(m.name.as_str())).flat_map(|m| &m.facts).collect();
        facts.into_iter().map(|fact| split(fact, &broken, machines)).collect()
    } else {
        Vec::new()
    };
    // Only facts that lean the right way: more common among the broken.
    candidates.retain(|s| {
        let rate = |yes: usize, all: usize| yes as f64 / all.max(1) as f64;
        rate(s.with_broken.len(), broken.len()) > rate(s.with_healthy.len(), healthy.len())
    });
    candidates.sort_by(|a, b| a.chance.total_cmp(&b.chance));

    let best = candidates.first().filter(|s| s.chance < 0.05).cloned();
    let ties: Vec<Fact> = best
        .iter()
        .flat_map(|best| {
            candidates[1..]
                .iter()
                .filter(move |s| s.with_broken == best.with_broken && s.with_healthy == best.with_healthy)
        })
        .map(|s| s.fact.clone())
        .collect();
    let confidence = match &best {
        None => Confidence::Unknown,
        // Every broken PC has it and no healthy one does.
        Some(s) if s.without_broken.is_empty() && s.with_healthy.is_empty() && ties.is_empty() => {
            Confidence::Likely
        }
        Some(_) => Confidence::Possible,
    };
    FleetFinding {
        id: id.into(),
        headline: cases[0].1.headline.clone(),
        next_step: cases[0].1.next_step.clone(),
        broken: broken.iter().map(|n| n.to_string()).collect(),
        healthy: healthy.iter().map(|n| n.to_string()).collect(),
        confidence,
        shared: best,
        ties,
    }
}

fn split(fact: &Fact, broken: &BTreeSet<&str>, machines: &[Machine]) -> Shared {
    let mut shared = Shared {
        fact: fact.clone(),
        with_broken: vec![],
        with_healthy: vec![],
        without_broken: vec![],
        without_healthy: vec![],
        chance: 1.0,
    };
    for machine in machines {
        // Compare kind, subject and value. Hints vary with the hardware.
        let has = machine
            .facts
            .iter()
            .any(|f| f.kind == fact.kind && f.subject == fact.subject && f.value == fact.value);
        let pile = match (has, broken.contains(machine.name.as_str())) {
            (true, true) => &mut shared.with_broken,
            (true, false) => &mut shared.with_healthy,
            (false, true) => &mut shared.without_broken,
            (false, false) => &mut shared.without_healthy,
        };
        pile.push(machine.name.clone());
    }
    shared.chance = fisher(
        shared.with_broken.len(),
        shared.without_broken.len(),
        shared.with_healthy.len(),
        shared.without_healthy.len(),
    );
    shared
}

/// Fisher's exact test, one-sided: the probability of seeing `a` or more
/// broken PCs with the fact, when the row and column totals are fixed.
fn fisher(a: usize, b: usize, c: usize, d: usize) -> f64 {
    let (broken, with, all) = (a + b, a + c, a + b + c + d);
    (a..=broken.min(with))
        .filter(|hit| with - hit <= c + d)
        .map(|hit| {
            (ln_choose(broken, hit) + ln_choose(all - broken, with - hit) - ln_choose(all, with)).exp()
        })
        .sum::<f64>()
        .min(1.0)
}

/// ln(n choose k). Logarithms keep fifty PCs from overflowing anything.
fn ln_choose(n: usize, k: usize) -> f64 {
    (1..=k).map(|i| ((n - k + i) as f64).ln() - (i as f64).ln()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bazus_model::{ChangeKind, FindingKind};

    fn fact(subject: &str, value: &str) -> Fact {
        Fact { kind: ChangeKind::Driver, subject: subject.into(), value: value.into(), hints: vec![] }
    }

    fn pc(name: &str, facts: &[(&str, &str)], broken: bool) -> Machine {
        let finding = Finding {
            id: "service-crash-after-change.print-spooler".into(),
            rule: "service-crash-after-change".into(),
            kind: FindingKind::Problem,
            subject: "Print Spooler".into(),
            headline: "Print Spooler keeps crashing".into(),
            cause: String::new(),
            confidence: Confidence::Possible,
            why: String::new(),
            next_step: String::new(),
            first_at: 0,
            last_at: 0,
            count: 1,
            culprit: None,
            evidence: vec![],
        };
        Machine {
            name: name.into(),
            facts: facts.iter().map(|(s, v)| fact(s, v)).collect(),
            findings: if broken { vec![finding] } else { vec![] },
        }
    }

    #[test]
    fn fisher_matches_the_textbook() {
        // Fisher's tea-tasting lady: 3 of 4 right gives 17/70.
        assert!((fisher(3, 1, 1, 3) - 17.0 / 70.0).abs() < 1e-9);
        // All four right gives 1/70.
        assert!((fisher(4, 0, 0, 4) - 1.0 / 70.0).abs() < 1e-9);
        assert!((fisher(0, 4, 4, 0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn the_shared_driver_is_found() {
        let mut office: Vec<Machine> =
            (0..4).map(|n| pc(&format!("broken-{n}"), &[("Laser", "3.3.1"), ("Chat", "9")], true)).collect();
        office.extend((0..9).map(|n| pc(&format!("fine-{n}"), &[("Laser", "3.2.0"), ("Chat", "9")], false)));
        let found = &compare(&office)[0];
        assert_eq!(found.confidence, Confidence::Likely);
        assert_eq!(found.shared.as_ref().unwrap().fact, fact("Laser", "3.3.1"));
    }

    #[test]
    fn two_things_in_common_is_one_too_many() {
        let mut office: Vec<Machine> =
            (0..4).map(|n| pc(&format!("b{n}"), &[("Laser", "3.3.1"), ("Audio", "7")], true)).collect();
        office.extend((0..9).map(|n| pc(&format!("f{n}"), &[("Laser", "3.2.0")], false)));
        let found = &compare(&office)[0];
        assert_eq!(found.confidence, Confidence::Possible);
        assert_eq!(found.ties.len(), 1);
    }

    #[test]
    fn a_single_broken_pc_proves_nothing_about_the_office() {
        let mut office = vec![pc("b", &[("Laser", "3.3.1")], true)];
        office.extend((0..9).map(|n| pc(&format!("f{n}"), &[("Laser", "3.2.0")], false)));
        assert_eq!(compare(&office)[0].confidence, Confidence::Unknown);
    }

    #[test]
    fn everyone_broken_leaves_no_control_group() {
        let office: Vec<Machine> = (0..5).map(|n| pc(&format!("b{n}"), &[("Laser", "3")], true)).collect();
        assert!(compare(&office)[0].shared.is_none());
    }
}
