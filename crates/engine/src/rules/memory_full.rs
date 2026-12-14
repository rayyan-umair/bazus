// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 12 memory-full
//  Not one leak, just more open than the PC can hold.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{gap, Confidence, Finding, FindingKind, Role, MINUTE};

use super::shared::{gigabytes, length, plain, HISTORY};
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 12,
    id: "memory-full",
    family: "memory-full",
    kind: FindingKind::Problem,
    title: "The PC ran out of memory",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let alarms = window.events_of("Resource-Exhaustion-Detector", &[2004]);
    let runs = window.runs(5 * MINUTE, |s| s.memory >= 93.0);
    let run = runs.iter().max_by_key(|r| length(r));
    let at = match (alarms.first(), run) {
        (Some(alarm), _) => alarm.at,
        (None, Some(run)) => run[0].at,
        (None, None) => return Vec::new(),
    };

    let mut draft = Draft::new(&RULE, "Memory", "The PC ran out of memory")
        .effects(&alarms, |_, _| "Windows warned that memory was running out".into());
    if let Some(run) = run {
        let what = format!("Over 93% of memory was in use for {}", gap(length(run)));
        draft = draft.note(run[0].at, Role::Effect, HISTORY, what);
    }

    let moment = window.samples.iter().min_by_key(|s| (s.at - at).abs());
    let mut biggest: Vec<_> = moment.map(|s| s.processes.iter().collect()).unwrap_or_default();
    biggest.sort_by(|a, b| b.memory_mb.total_cmp(&a.memory_mb));
    vec![match (biggest.first(), moment) {
        (Some(top), Some(sample)) => {
            let app = plain(&top.name);
            let next_biggest = biggest.get(1).map_or(0.0, |p| p.memory_mb);
            // One giant is a culprit. Several equals are just a busy day.
            let giant = top.memory_mb >= 2.0 * next_biggest;
            let confidence = if giant { Confidence::Likely } else { Confidence::Possible };
            draft
                .cause(confidence, &top.name, format!("{app} was the biggest user, with {}", gigabytes(top.memory_mb)))
                .note(sample.at, Role::Cause, HISTORY, format!("{app} was using {}", gigabytes(top.memory_mb)))
                .why("When memory runs out, Windows moves it to the disk, which is far slower. That is why everything crawls.")
                .next(format!("Close {app} if you can spare it. If this is a normal day, the PC needs more memory."))
                .finish()
        }
        _ => draft
            .why("Windows raised the alarm, but Bazus was not recording processes at that moment.")
            .next("Keep Bazus running so the next one can be explained.")
            .finish(),
    }]
}
