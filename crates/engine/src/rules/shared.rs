// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / shared
//  Small things more than one rule needs.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::collections::BTreeMap;

use bazus_model::{Change, ChangeKind, Event, Moment, ProcessLoad, Sample, MINUTE};

use crate::Window;

pub const SCM: &str = "Service Control Manager";
pub const SERVICE_CRASHED: &[u32] = &[7031, 7034];

/// How performance data is credited in evidence.
pub const HISTORY: &str = "Performance history";

// ── Words ──────────────────────────────────────────────────────────────

/// "ledger.exe" is a file. "ledger" is what people call it. And nobody calls
/// anything "MsMpEng".
pub fn plain(file: &str) -> &str {
    const KNOWN: &[(&str, &str)] = &[
        ("msmpeng.exe", "Microsoft Defender"),
        ("msedge.exe", "Microsoft Edge"),
        ("chrome.exe", "Google Chrome"),
        ("firefox.exe", "Mozilla Firefox"),
        ("winword.exe", "Microsoft Word"),
        ("excel.exe", "Microsoft Excel"),
        ("outlook.exe", "Outlook"),
        ("explorer.exe", "Windows Explorer"),
        ("searchindexer.exe", "Windows Search"),
        ("tiworker.exe", "Windows Update"),
    ];
    if let Some((_, name)) = KNOWN.iter().find(|(known, _)| file.eq_ignore_ascii_case(known)) {
        return name;
    }
    let cut = file.len().saturating_sub(4);
    match file.get(cut..) {
        Some(end) if cut > 0 && end.eq_ignore_ascii_case(".exe") => &file[..cut],
        _ => file,
    }
}

pub fn times_word(count: usize) -> String {
    match count {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{n} times"),
    }
}

pub fn gigabytes(megabytes: f32) -> String {
    if megabytes >= 1_000.0 {
        format!("{:.1} GB", megabytes / 1_000.0)
    } else {
        format!("{megabytes:.0} MB")
    }
}

/// How long after a change something first went wrong, in words.
///
/// A change Bazus only knows from Windows' install date has no exact time,
/// so an effect on that same day may have come first. Then it says so,
/// instead of "0 seconds after".
pub fn since_change(change: &Change, first: Moment) -> String {
    if first >= change.at {
        format!("{} after {} changed", bazus_model::gap(first - change.at), change.subject)
    } else {
        let what = if change.before.is_none() { "was installed" } else { "changed" };
        format!("on or near the day {} {what}", change.subject)
    }
}

/// How a change is named at the start of a sentence.
pub fn change_phrase(change: &Change) -> String {
    let (name, new) = (&change.subject, change.before.is_none());
    match change.kind {
        ChangeKind::Driver => format!("The new driver for {name}"),
        ChangeKind::WindowsUpdate => "The latest Windows update".into(),
        ChangeKind::App if !new => format!("The new version of {name}"),
        ChangeKind::Setting => format!("The new value of {name}"),
        kind if new => format!("The new {} {name}", kind.word()),
        kind => format!("The change to the {} {name}", kind.word()),
    }
}

/// What a person can do to take a change back. Bazus never does it for them.
pub fn undo_step(change: &Change) -> String {
    let name = &change.subject;
    match change.kind {
        ChangeKind::Driver => {
            format!("Open Device Manager, find {name}, and choose Roll Back Driver. If that is greyed out, install the older version from the maker.")
        }
        ChangeKind::WindowsUpdate => {
            format!("Open Settings, Windows Update, Update history, Uninstall updates, and remove {name}.")
        }
        ChangeKind::App => {
            format!("Install the previous version of {name}, or check whether a newer one fixes it.")
        }
        ChangeKind::Startup => format!("Turn {name} off under Settings, Apps, Startup."),
        ChangeKind::Service | ChangeKind::Setting => match &change.before {
            Some(before) => format!("Set {name} back to {before}."),
            None => format!("Remove {name}, or turn it off."),
        },
    }
}

// ── Crashes ────────────────────────────────────────────────────────────

/// Where crashes surface, not where they start.
pub fn is_messenger(module: &str) -> bool {
    const MESSENGERS: &[&str] =
        &["ntdll.dll", "kernelbase.dll", "kernel32.dll", "ucrtbase.dll", "msvcrt.dll", "unknown"];
    MESSENGERS.iter().any(|m| module.eq_ignore_ascii_case(m))
}

/// The distinct files named by crash reports. One entry means they agree.
pub fn modules_of(crashes: &[&Event]) -> Vec<String> {
    let mut modules: Vec<String> =
        crashes.iter().filter_map(|e| e.field(&["ModuleName", "3"])).map(str::to_string).collect();
    modules.sort_unstable();
    modules.dedup();
    modules
}

/// A service crash says nothing about its reason. The crash report that
/// Windows writes beside it, in another log, does.
pub fn faulting_modules_near(window: &Window, times: &[Moment]) -> Vec<String> {
    let reports: Vec<&Event> = window
        .events_of("Application Error", &[1000])
        .into_iter()
        .filter(|e| times.iter().any(|t| (e.at - t).abs() <= MINUTE))
        .collect();
    let mut modules = modules_of(&reports);
    modules.retain(|m| !is_messenger(m));
    modules
}

/// App crashes, without the ones that were really a service going down.
/// Windows writes those twice, in two logs, and telling one story twice
/// would make it look like two problems.
pub fn app_crashes<'a>(window: &Window<'a>) -> BTreeMap<String, Vec<&'a Event>> {
    let services = window.events_of(SCM, SERVICE_CRASHED);
    let mut piles = window.events_by_subject("Application Error", &[1000]);
    piles.retain(|_, crashes| {
        crashes.retain(|c| !services.iter().any(|s| (s.at - c.at).abs() <= MINUTE));
        !crashes.is_empty()
    });
    piles
}

pub fn crash_line(app: &str, event: &Event) -> String {
    match event.field(&["ModuleName", "3"]) {
        Some(module) if !is_messenger(module) => format!("{app} crashed in {module}"),
        _ => format!("{app} crashed"),
    }
}

// ── Load ───────────────────────────────────────────────────────────────

pub fn length(run: &[&Sample]) -> Moment {
    match (run.first(), run.last()) {
        (Some(first), Some(last)) => last.at - first.at,
        _ => 0,
    }
}

/// The highest value within half a minute of a moment. Zero when nothing was
/// recorded, so that missing data never looks like pressure.
pub fn pressure_at(window: &Window, at: Moment, of: impl Fn(&Sample) -> f32) -> f32 {
    window.samples.iter().filter(|s| (s.at - at).abs() <= MINUTE / 2).map(|s| of(s)).fold(0.0, f32::max)
}

/// Who did how much of the work, biggest first, as fractions of one.
pub fn shares_of(run: &[&Sample], of: impl Fn(&ProcessLoad) -> f32) -> Vec<(String, f32)> {
    let mut totals: BTreeMap<&str, f32> = BTreeMap::new();
    for load in run.iter().flat_map(|s| &s.processes) {
        *totals.entry(&load.name).or_default() += of(load);
    }
    let all: f32 = totals.values().sum();
    if all <= 0.0 {
        return Vec::new();
    }
    let mut shares: Vec<(String, f32)> =
        totals.into_iter().map(|(name, total)| (name.to_string(), total / all)).collect();
    shares.sort_by(|a, b| b.1.total_cmp(&a.1));
    shares
}

// ── Growth ─────────────────────────────────────────────────────────────

pub struct Growth {
    pub from: f32,
    pub to: f32,
}

/// Recognises something that climbs and never comes back down.
///
/// The history is cut into eight equal parts, and the *lowest* point of each
/// part must be at least as high as the one before. Looking at the low points
/// is the trick: a healthy app spikes and recovers, so its low points stay
/// flat. A leak lifts the floor.
pub fn steady_growth(points: &[(Moment, f32)], shortest: Moment) -> Option<Growth> {
    const PARTS: usize = 8;
    let (first, last) = (points.first()?, points.last()?);
    if last.0 - first.0 < shortest || points.len() < PARTS * 3 {
        return None;
    }
    let floors: Vec<f32> = points
        .chunks(points.len().div_ceil(PARTS))
        .map(|part| part.iter().map(|p| p.1).fold(f32::INFINITY, f32::min))
        .collect();
    let rising = floors.windows(2).all(|pair| pair[1] >= pair[0] * 0.98);
    // Most parts must actually rise. Otherwise one big file opened once, and
    // kept open, would be called a leak.
    let steps = floors.windows(2).filter(|pair| pair[1] > pair[0] * 1.03).count();
    // And it must still be climbing at the end. A browser fills up over the
    // morning and then stays there. A leak has no "there".
    let still_climbing = floors.len() > 3 && *floors.last()? > floors[floors.len() - 3] * 1.05;
    let end = floors.last()?.max(last.1);
    (rising && still_climbing && steps >= PARTS / 2).then_some(Growth { from: floors[0], to: end })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bazus_model::HOUR;

    fn history(shape: impl Fn(usize) -> f32) -> Vec<(Moment, f32)> {
        (0..120).map(|n| (n as Moment * 2 * MINUTE, shape(n))).collect()
    }

    #[test]
    fn an_effect_before_an_inexact_install_is_not_after_it() {
        let change = Change {
            at: 10 * HOUR,
            not_before: Some(0),
            kind: ChangeKind::App,
            subject: "Microsoft Edge".into(),
            before: None,
            after: Some("159".into()),
            hints: vec![],
        };
        assert_eq!(since_change(&change, 2 * HOUR), "on or near the day Microsoft Edge was installed");
        assert_eq!(since_change(&change, 10 * HOUR + 13 * MINUTE), "13 minutes after Microsoft Edge changed");
    }

    #[test]
    fn a_leak_is_growth() {
        assert!(steady_growth(&history(|n| 1_000.0 + n as f32 * 60.0), HOUR).is_some());
    }

    #[test]
    fn spikes_that_recover_are_not() {
        let sawtooth = history(|n| 1_000.0 + (n % 20) as f32 * 300.0);
        assert!(steady_growth(&sawtooth, HOUR).is_none());
    }

    #[test]
    fn filling_up_and_settling_is_not() {
        let browser = history(|n| 900.0 + (n.min(75) * 16) as f32);
        assert!(steady_growth(&browser, HOUR).is_none());
    }

    #[test]
    fn one_big_step_is_not() {
        let step = history(|n| if n < 60 { 1_000.0 } else { 6_000.0 });
        assert!(steady_growth(&step, HOUR).is_none());
    }

    #[test]
    fn file_names_become_names() {
        assert_eq!(plain("ledger.EXE"), "ledger");
        assert_eq!(plain("Registry"), "Registry");
        assert_eq!(plain("é.exe"), "é");
        assert_eq!(plain(".exe"), ".exe");
    }
}
