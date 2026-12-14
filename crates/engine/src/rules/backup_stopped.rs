// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 22 backup-stopped
//  Silence is the symptom. Nothing fails, because nothing runs.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{gap, Confidence, Finding, FindingKind, Moment, Role, DAY, HOUR, MINUTE};

use super::shared::undo_step;
use super::Rule;
use crate::{draft::Draft, kin, suspects::describe, Window};

pub const RULE: Rule = Rule {
    number: 22,
    id: "backup-stopped",
    family: "backup",
    kind: FindingKind::Warning,
    title: "Backups have stopped",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    for (path, runs) in window.events_by_subject("TaskScheduler", &[102, 201]) {
        let task = path.rsplit('\\').next().unwrap_or(&path);
        if !task.to_lowercase().contains("backup") {
            continue;
        }
        let mut times: Vec<Moment> = runs.iter().map(|e| e.at).collect();
        // 102 and 201 describe the same run a moment apart.
        times.dedup_by(|b, a| *b - *a < 10 * MINUTE);
        // Three runs are the least that can show a habit.
        if times.len() < 3 {
            continue;
        }
        let mut gaps: Vec<Moment> = times.windows(2).map(|pair| pair[1] - pair[0]).collect();
        gaps.sort_unstable();
        let usual = gaps[gaps.len() / 2];
        let last = times[times.len() - 1];
        let silence = window.to - last;
        if usual < HOUR || silence < 3 * usual || silence < 2 * DAY {
            continue;
        }
        let draft = Draft::new(&RULE, task, format!("{task} has not run for {}", gap(silence)))
            .note(last, Role::Context, "TaskScheduler 201", "Last backup finished")
            .note(
                window.to,
                Role::Effect,
                "TaskScheduler",
                format!("Nothing since. It used to run every {}", gap(usual)),
            );
        let switched_off = window
            .changes
            .iter()
            .find(|c| c.at >= last && c.at <= last + 2 * usual && kin::related([task], [c.subject.as_str()]));
        found.push(match switched_off {
            Some(change) => draft
                .cause(Confidence::Likely, &change.subject, format!("{} and it has been quiet since", describe(change).what))
                .note(change.at, Role::Cause, "Change history", describe(change).what)
                .why("The last backup ran before that change, and none has run after it.")
                .next(undo_step(change))
                .finish(),
            None => draft
                .why("The job ran regularly and then stopped, without an error. The PC may be off at that time of day.")
                .next("Open your backup app, check its schedule, and run one now.")
                .finish(),
        });
    }
    found
}
