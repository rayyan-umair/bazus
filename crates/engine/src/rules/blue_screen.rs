// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 06 blue-screen
//  Windows gave up on purpose, and left a note.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{gap, ChangeKind, Confidence, Finding, FindingKind, Role};

use super::shared::{change_phrase, undo_step};
use super::Rule;
use crate::{
    draft::Draft,
    suspects::{self, describe},
    Window,
};

pub const RULE: Rule = Rule {
    number: 6,
    id: "blue-screen",
    family: "restart",
    kind: FindingKind::Problem,
    title: "Windows stopped with a blue screen",
    check,
};

/// Stop codes worth naming. The rest are shown as numbers, because a wrong
/// explanation is worse than a code somebody can look up.
fn meaning(code: &str) -> Option<&'static str> {
    Some(match code {
        "0x0000000a" => "a driver used memory it was not allowed to",
        "0x000000d1" => "a driver used memory it was not allowed to",
        "0x00000050" => "something asked for memory that does not exist",
        "0x0000001a" => "Windows found its memory records damaged",
        "0x00000116" => "the graphics driver stopped answering",
        "0x00000124" => "the hardware itself reported an error",
        "0x0000009f" => "a driver got stuck while sleeping or waking",
        "0x00000133" => "a driver kept the processor busy for too long",
        _ => return None,
    })
}

fn check(window: &Window) -> Vec<Finding> {
    let stops = window.events_of("WER-SystemErrorReporting", &[1001]);
    let Some(latest) = stops.last() else { return Vec::new() };
    let times: Vec<_> = stops.iter().map(|e| e.at).collect();

    // The first field reads "0x000000d1 (0x..., 0x..., ...)".
    let code = latest
        .field(&["param1", "0"])
        .and_then(|text| text.split_whitespace().next())
        .unwrap_or("an unknown code")
        .to_lowercase();
    let told = meaning(&code);
    let graphics = code == "0x00000116";
    let hardware = code == "0x00000124";

    let draft = Draft::new(&RULE, "Windows", "Windows stopped with a blue screen")
        .effects(&stops, |_, _| format!("Windows stopped with code {code}"));
    let explained = match told {
        Some(words) => format!("Code {code} means {words}."),
        None => format!("The stop code was {code}."),
    };

    let names: &[&str] = if graphics { &["display graphics"] } else { &["driver"] };
    let suspect = suspects::find(window, names, &times, &[ChangeKind::Driver]);
    vec![match suspect {
        // A hardware error is not a driver's fault, however recent the driver.
        Some(suspect) if !hardware && suspect.weighing.rivals == 0 => {
            let change = suspect.change;
            // Only the graphics code names its culprit. For every other code
            // a new driver is a fair suspicion and nothing more.
            let confidence = if graphics { suspect.weighing.confidence() } else { Confidence::Possible };
            draft
                .cause(confidence, &change.subject, format!("{} is a suspect", change_phrase(change)))
                .note(change.at, Role::Cause, "Change history", describe(change).what)
                .why(format!(
                    "{explained} {} changed {} before the first one.",
                    change.subject,
                    gap(times[0] - change.at)
                ))
                .next(undo_step(change))
                .finish()
        }
        _ if hardware => draft
            .cause(Confidence::Possible, "Hardware", "A part of the PC itself reported a fault")
            .why(format!(
                "{explained} That points at the processor, memory, power or heat rather than software."
            ))
            .next("Undo any overclocking, check that fans spin, and run Windows Memory Diagnostic.")
            .finish(),
        _ => draft
            .why(format!("{explained} No driver changed shortly before, so Bazus cannot name one."))
            .next(
                "If it happens again, keep the file in C:\\Windows\\Minidump. It names the driver involved.",
            )
            .finish(),
    }]
}
