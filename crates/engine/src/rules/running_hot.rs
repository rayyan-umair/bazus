// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 15 running-hot
//  The firmware put its foot on the brake.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Finding, FindingKind, MINUTE};

use super::shared::pressure_at;
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 15,
    id: "running-hot",
    family: "heat",
    kind: FindingKind::Problem,
    title: "The processor is being slowed down",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let limits = window.events_of("Kernel-Processor-Power", &[37]);
    if limits.is_empty() {
        return Vec::new();
    }
    // Windows writes one of these for every processor core, so eight at once
    // is one incident, not eight.
    let mut incidents: Vec<&bazus_model::Event> = Vec::new();
    for event in limits {
        if incidents.last().is_none_or(|last| event.at - last.at > 10 * MINUTE) {
            incidents.push(event);
        }
    }
    if incidents.len() < 2 {
        return Vec::new();
    }
    let loaded = incidents.iter().filter(|e| pressure_at(window, e.at, |s| s.cpu) >= 70.0).count();
    let draft = Draft::new(&RULE, "Processor speed", "The processor is being slowed down")
        .effects(&incidents, |_, _| "The firmware limited the processor speed".into());
    vec![if loaded * 2 > incidents.len() {
        draft
            .cause(Confidence::Possible, "Cooling", "The PC is probably getting too hot under load")
            .why("The limits arrive while the processor is working hard, which is what overheating looks like. Bazus does not read temperatures, so it cannot be certain.")
            .next("Clean the fans and vents, and keep laptops off soft surfaces.")
            .finish()
    } else {
        draft
            .why("The limits also arrive while the PC is idle, so heat is not the obvious answer. A weak charger or a power setting in the firmware can do this.")
            .next("On a laptop, use the original charger. Then check for a firmware update from the maker.")
            .finish()
    }]
}
