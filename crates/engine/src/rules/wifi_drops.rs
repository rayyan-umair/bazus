// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 23 wifi-drops
//  Connected, disconnected, connected, disconnected.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{ChangeKind, Finding, FindingKind, HOUR, MINUTE};

use super::shared::{change_phrase, times_word, undo_step};
use super::Rule;
use crate::{draft::Draft, suspects, Window};

pub const RULE: Rule = Rule {
    number: 23,
    id: "wifi-drops",
    family: "network",
    kind: FindingKind::Problem,
    title: "Wi-Fi keeps dropping",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let all = window.events_of("WLAN-AutoConfig", &[8003]);
    // Leaving the office also disconnects. Only drops that come back quickly,
    // to the same network, are trouble.
    let returns = window.events_of("WLAN-AutoConfig", &[8001]);
    let drops: Vec<_> = all
        .into_iter()
        .filter(|d| {
            returns.iter().any(|r| r.at >= d.at && r.at - d.at < 3 * MINUTE && r.subject() == d.subject())
        })
        .collect();
    let crowded = drops.windows(3).any(|three| three[2].at - three[0].at <= 2 * HOUR);
    if !crowded {
        return Vec::new();
    }
    let times: Vec<_> = drops.iter().map(|e| e.at).collect();
    let draft = Draft::new(&RULE, "Wi-Fi", "Wi-Fi keeps dropping")
        // Without the name of the network. Evidence can travel to an office or
        // an AI service, and the Events screen has the name for whoever is here.
        .effects(&drops, |_, _| "Lost the connection and got it back".into());
    let suspect = suspects::find(
        window,
        &["wireless wifi network"],
        &times,
        &[ChangeKind::Driver, ChangeKind::Setting],
    );
    vec![match suspect {
        Some(suspect) if suspect.weighing.linked => {
            let change = suspect.change;
            let why = format!(
                "The connection dropped {} since the change, and never in the recorded time before. {}",
                times_word(drops.len()),
                suspect.weighing.doubts().unwrap_or_default()
            );
            draft
                .blame(&suspect, format!("{} is dropping the connection", change_phrase(change)))
                .why(why.trim())
                .next(undo_step(change))
                .finish()
        }
        _ => draft
            .why("Nothing about the network changed on this PC, so the signal or the router is as likely as anything here.")
            .next("Check whether other devices drop at the same time. If they do, restart the router.")
            .finish(),
    }]
}
