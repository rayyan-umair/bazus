// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / suspects
//  Something broke. What changed just before?
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Change, ChangeKind, Evidence, Moment, Role, DAY, HOUR};

use crate::{kin, weigh::Weighing, Window};

/// How far back a change can be and still be blamed. Most breakage shows up
/// within hours, but a driver may wait until somebody finally prints.
const MEMORY: Moment = 3 * DAY;

/// An unrelated change is only worth mentioning if it was this close.
const COINCIDENCE: Moment = 2 * HOUR;

/// How long things must have been fine before a change for "it was fine
/// before" to mean anything.
const QUIET_BEFORE: Moment = DAY;

pub struct Suspect<'a> {
    pub change: &'a Change,
    pub weighing: Weighing,
}

/// Looks for the change that best explains a series of effects.
///
/// `names` is everything the broken thing is known by. `effects` are the
/// moments it broke, oldest first. Returns `None` rather than a weak guess.
pub fn find<'a>(
    window: &Window<'a>,
    names: &[&str],
    effects: &[Moment],
    kinds: &[ChangeKind],
) -> Option<Suspect<'a>> {
    let first = *effects.first()?;

    let before: Vec<&Change> = window
        .changes
        .iter()
        .copied()
        .filter(|c| kinds.is_empty() || kinds.contains(&c.kind))
        // A cause cannot come after its effect. The earliest it could have
        // happened is what counts, because Bazus may have noticed it late.
        .filter(|c| c.not_before.unwrap_or(c.at) <= first && first - c.at <= MEMORY)
        .collect();

    let (kin, strangers): (Vec<&Change>, Vec<&Change>) = before.into_iter().partition(|c| {
        let known_as = std::iter::once(c.subject.as_str()).chain(c.hints.iter().map(String::as_str));
        kin::related(names.iter().copied(), known_as)
    });

    let (change, linked, rivals) = if let Some(nearest) = nearest(&kin, first) {
        (nearest, true, others(&kin, nearest))
    } else {
        let close: Vec<&Change> =
            strangers.into_iter().filter(|c| (first - c.at).abs() <= COINCIDENCE).collect();
        let nearest = nearest(&close, first)?;
        (nearest, false, others(&close, nearest))
    };

    Some(Suspect {
        change,
        weighing: Weighing {
            linked,
            // "Fine before" needs a before. If the recording starts an hour
            // ahead of the change, silence proves nothing. When only a range
            // is known, the day must fit before its earliest end.
            clean_before: window.from + QUIET_BEFORE <= change.not_before.unwrap_or(change.at),
            repeats: effects.len(),
            rivals,
            timing_known: change.at <= first,
        },
    })
}

fn nearest<'a>(changes: &[&'a Change], to: Moment) -> Option<&'a Change> {
    changes.iter().copied().min_by_key(|c| (to - c.at).abs())
}

/// Rivals are other *things* that changed. The same driver updated twice in a
/// week is still one suspect.
fn others(changes: &[&Change], chosen: &Change) -> usize {
    let mut names: Vec<&str> = changes.iter().map(|c| c.subject.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    names.into_iter().filter(|name| *name != chosen.subject).count()
}

/// Says what changed, as a line of evidence.
pub fn describe(change: &Change) -> Evidence {
    let what = match (&change.before, &change.after) {
        (Some(before), Some(after)) => format!("{} changed from {before} to {after}", change.subject),
        (None, Some(after)) if after.is_empty() => format!("{} was added", change.subject),
        (None, Some(after)) => format!("{} was added ({after})", change.subject),
        (Some(_), None) => format!("{} was removed", change.subject),
        (None, None) => format!("{} changed", change.subject),
    };
    Evidence { at: change.at, what, source: "Change history".into(), role: Role::Cause }
}
