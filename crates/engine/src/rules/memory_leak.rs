// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 11 memory-leak
//  It borrows and never gives back.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{gap, Confidence, Finding, FindingKind, Role, HOUR};

use super::shared::{gigabytes, plain, steady_growth, HISTORY};
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 11,
    id: "memory-leak",
    family: "memory",
    kind: FindingKind::Problem,
    title: "An app keeps taking memory",
    check,
};

/// Growth smaller than this is an app doing its job.
const SMALLEST_LEAK_MB: f32 = 1_000.0;

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    for ((file, _pid), history) in window.processes() {
        let points: Vec<(i64, f32)> = history.iter().map(|(at, p)| (*at, p.held_mb())).collect();
        let Some(growth) = steady_growth(&points, HOUR) else { continue };
        if growth.to - growth.from < SMALLEST_LEAK_MB || growth.to < 2.0 * growth.from {
            continue;
        }
        // A small leak and a busy hour look alike. Only large growth, far from
        // where it began, earns the stronger word.
        let obvious = growth.to >= 3.0 * growth.from && growth.to - growth.from >= 2.0 * SMALLEST_LEAK_MB;
        let confidence = if obvious { Confidence::Likely } else { Confidence::Possible };
        let app = plain(file);
        let (start, end) = (points[0].0, points[points.len() - 1].0);
        let middle = points[points.len() / 2];
        // Windows moves memory nobody touches out of sight. Say so, or Task
        // Manager seems to prove Bazus wrong.
        let in_sight = history.last().map_or(0.0, |(_, p)| p.memory_mb);
        let hidden = if in_sight < 0.7 * growth.to {
            " Task Manager may show less, because Windows has set part of it aside."
        } else {
            ""
        };
        found.push(
            Draft::new(&RULE, file, format!("{app} is using {}", gigabytes(growth.to)))
                .cause(confidence, file, format!("{app} is not giving memory back"))
                .note(start, Role::Cause, HISTORY, format!("{app} was using {}", gigabytes(growth.from)))
                .note(middle.0, Role::Effect, HISTORY, format!("It had grown to {}", gigabytes(middle.1)))
                .note(end, Role::Effect, HISTORY, format!("It reached {}", gigabytes(growth.to)))
                .why(format!(
                    "Its memory grew from {} to {} over {} and never dropped back. That pattern usually means a memory leak.{hidden}",
                    gigabytes(growth.from),
                    gigabytes(growth.to),
                    gap(end - start)
                ))
                .next(format!("Save your work and restart {app}. Check whether a newer version exists."))
                .finish(),
        );
    }
    found
}
