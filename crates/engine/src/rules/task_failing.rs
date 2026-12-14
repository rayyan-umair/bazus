// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 21 task-failing
//  It runs on time, every time, and achieves nothing.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Event, Finding, FindingKind};

use super::shared::{change_phrase, times_word, undo_step};
use super::Rule;
use crate::{draft::Draft, suspects, Window};

pub const RULE: Rule = Rule {
    number: 21,
    id: "task-failing",
    family: "tasks",
    kind: FindingKind::Problem,
    title: "A scheduled job keeps failing",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    for (path, runs) in window.events_by_subject("TaskScheduler", &[201]) {
        // Windows' own jobs use result codes as messages to themselves.
        if path.starts_with("\\Microsoft\\") {
            continue;
        }
        let worked = |e: &&Event| matches!(e.field(&["ResultCode"]), None | Some("0") | Some("0x0"));
        let last_success = runs.iter().rposition(worked);
        let failures = &runs[last_success.map_or(0, |n| n + 1)..];
        if failures.len() < 2 {
            continue;
        }
        let task = path.rsplit('\\').next().unwrap_or(&path);
        let code = failures[0].field(&["ResultCode"]).unwrap_or("unknown");
        let times: Vec<_> = failures.iter().map(|e| e.at).collect();
        let draft = Draft::new(&RULE, task, format!("{task} keeps failing")).effects(failures, |_, e| {
            format!("{task} ended with result {}", e.field(&["ResultCode"]).unwrap_or("unknown"))
        });
        let suspect = suspects::find(window, &[task], &times, &[]).filter(|s| s.weighing.linked);
        found.push(match suspect {
            Some(suspect) => {
                let change = suspect.change;
                let why = format!(
                    "It has failed {} in a row, starting after {} changed. {}",
                    times_word(failures.len()),
                    change.subject,
                    suspect.weighing.doubts().unwrap_or_default()
                );
                draft
                    .blame(&suspect, format!("{} broke it", change_phrase(change)))
                    .why(why.trim())
                    .next(undo_step(change))
                    .finish()
            }
            None if code == "2147942402" || code.eq_ignore_ascii_case("0x80070002") => draft
                .cause(Confidence::Likely, task, "The file it should run no longer exists")
                .why("The result code means: file not found.")
                .next(format!("Open Task Scheduler, find {task}, and correct the path on its Actions tab."))
                .finish(),
            None => draft
                .why(format!("It has failed {} in a row with result {code}.", times_word(failures.len())))
                .next(format!("Open Task Scheduler and run {task} by hand to see what it says."))
                .finish(),
        });
    }
    found
}
