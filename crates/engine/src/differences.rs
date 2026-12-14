// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / differences
//  "It works on her PC, but not on mine." So what is different?
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::collections::{BTreeMap, BTreeSet};

use bazus_model::{ChangeKind, Fact, Finding};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Difference {
    pub kind: ChangeKind,
    pub subject: String,
    /// `None` means that PC does not have it at all.
    pub here: Option<String>,
    pub there: Option<String>,
    /// The headline of a problem on this PC that already blames this.
    pub suspected_of: Option<String>,
}

/// Compares this PC with another one. What is the same is left out, because
/// on two ordinary PCs that is nearly everything.
pub fn differences(here: &[Fact], there: &[Fact], problems: &[Finding]) -> Vec<Difference> {
    type Key<'a> = (ChangeKind, &'a str);
    fn by_key(facts: &[Fact]) -> BTreeMap<Key<'_>, &str> {
        facts.iter().map(|f| ((f.kind, f.subject.as_str()), f.value.as_str())).collect()
    }
    let (mine, theirs) = (by_key(here), by_key(there));
    let keys: BTreeSet<Key> = mine.keys().chain(theirs.keys()).copied().collect();
    let mut found: Vec<Difference> = keys
        .into_iter()
        .filter(|key| mine.get(key) != theirs.get(key))
        .map(|key| Difference {
            kind: key.0,
            subject: key.1.into(),
            here: mine.get(&key).map(|v| v.to_string()),
            there: theirs.get(&key).map(|v| v.to_string()),
            suspected_of: problems
                .iter()
                .find(|f| f.culprit.as_deref() == Some(key.1))
                .map(|f| f.headline.clone()),
        })
        .collect();
    // Suspects first. Then things both PCs have in different versions, which
    // say more than things only one of them has.
    found.sort_by_key(|d| (d.suspected_of.is_none(), d.here.is_none() || d.there.is_none(), d.kind));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(kind: ChangeKind, subject: &str, value: &str) -> Fact {
        Fact { kind, subject: subject.into(), value: value.into(), hints: vec![] }
    }

    #[test]
    fn only_differences_and_the_telling_ones_first() {
        use ChangeKind::{App, Driver};
        let here = [fact(App, "Only here", "1"), fact(App, "Same", "1"), fact(Driver, "Laser", "3.3")];
        let there = [fact(App, "Same", "1"), fact(Driver, "Laser", "3.2"), fact(App, "Only there", "1")];
        let found = differences(&here, &there, &[]);
        let names: Vec<_> = found.iter().map(|d| d.subject.as_str()).collect();
        assert_eq!(names, ["Laser", "Only here", "Only there"]);
        assert_eq!((found[1].there.as_deref(), found[2].here.as_deref()), (None, None));
        assert!(differences(&here, &here, &[]).is_empty());
    }
}
