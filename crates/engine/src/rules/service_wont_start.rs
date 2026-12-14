// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 20 service-wont-start
//  It never crashed. It never even got going.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{gap, Confidence, Finding, FindingKind, Role};

use super::shared::{change_phrase, undo_step, SCM};
use super::Rule;
use crate::{draft::Draft, suspects, Window};

pub const RULE: Rule = Rule {
    number: 20,
    id: "service-wont-start",
    family: "service-start",
    kind: FindingKind::Problem,
    title: "A service cannot start",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    // 7000 failed to start, 7001 something it needs failed, 7009 took too
    // long, 7038 could not sign in.
    for (service, failures) in window.events_by_subject(SCM, &[7000, 7001, 7009, 7038]) {
        if failures.len() < 2 {
            continue;
        }
        let times: Vec<_> = failures.iter().map(|e| e.at).collect();
        let draft =
            Draft::new(&RULE, &service, format!("{service} cannot start")).effects(&failures, |_, e| match e
                .code
            {
                7001 => format!("{service} needs something that did not start"),
                7009 => format!("{service} took too long to start"),
                7038 => format!("{service} could not sign in"),
                _ => format!("{service} failed to start"),
            });

        // 7001 names the thing that let it down, which beats any guess.
        let needed = failures.iter().filter(|e| e.code == 7001).find_map(|e| e.field(&["param2", "1"]));
        if let Some(needed) = needed {
            found.push(
                draft
                    .cause(
                        Confidence::Likely,
                        needed,
                        format!("It depends on {needed}, which is not running"),
                    )
                    .note(
                        times[0],
                        Role::Cause,
                        "Service Control Manager 7001",
                        format!("{needed} was not running"),
                    )
                    .why(format!("Windows says {service} needs {needed} first."))
                    .next(format!("Fix {needed} first. Check in Services that it is not set to Disabled."))
                    .finish(),
            );
            continue;
        }
        let suspect = suspects::find(window, &[&service], &times, &[]);
        found.push(match suspect {
            Some(suspect) if suspect.weighing.linked => {
                let change = suspect.change;
                let why = format!(
                    "It first failed {} after {} changed. {}",
                    gap(times[0] - change.at),
                    change.subject,
                    suspect.weighing.doubts().unwrap_or_default()
                );
                draft
                    .blame(&suspect, format!("{} stopped it from starting", change_phrase(change)))
                    .why(why.trim())
                    .next(undo_step(change))
                    .finish()
            }
            _ => draft
                .why("Nothing related changed shortly before it started failing.")
                .next(format!("Open Services, find {service} and start it by hand. The message it gives is usually precise."))
                .finish(),
        });
    }
    found
}
