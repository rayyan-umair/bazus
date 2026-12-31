// ═══════════════════════════════════════════════════════════════════════
//  bazus · desktop / commands
//  The complete list of things a page can ask this program to do.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! The page has no access to files, programs or the network. It has these
//! commands and nothing else, so reading this file is reading the whole
//! border between the two. None of them takes a path: where a file is needed,
//! the person picks it in a window that Windows draws.

use bazus_ask::Answer;
use bazus_casefile::{Contents, Redactor, Secrets};
use bazus_engine::{
    differences::{differences, Difference},
    dismiss::{Dismissal, Reason},
    watch::Watch,
};
use bazus_model::{Moment, Record, DAY};
use bazus_office::Join;
use bazus_recorder::{now, Identity, OwnCost};
use bazus_view::{opening_range, process_lines, ProcessLine, Request, Snapshot};
use serde::Serialize;
use tauri::{ipc::Invoke, AppHandle, State as Managed};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

use crate::{
    setup,
    state::{lock, State},
    tell,
};

/// Errors cross the border as one plain sentence.
type Reply<T> = Result<T, String>;

fn sentence(error: impl Into<anyhow::Error>) -> String {
    let error = error.into();
    eprintln!("bazus: {error:#}");
    error.to_string()
}

pub fn all() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        snapshot,
        live_processes,
        identify,
        end_task,
        watch,
        stop_watching,
        dismiss,
        dismissed,
        bring_back,
        hide_names,
        compare,
        save_case,
        open_case,
        close_case,
        ask,
        setup::ai_settings,
        setup::save_ai_settings,
        setup::test_ai,
        setup::setup_status,
        setup::finish_setup,
        setup::join_office,
        setup::leave_office,
        setup::create_office_here,
        setup::office_add_pc,
        setup::office_remove_pc,
        setup::office_set_person,
        setup::office_remove_person,
        setup::office_restart,
        preferences,
        start_with_windows,
        notify,
        own_cost,
    ]
}

// ── Looking ────────────────────────────────────────────────────────────

// `(async)` moves a command off the main thread. Without it, the window would
// freeze while two weeks of history are read.
#[tauri::command(async)]
fn snapshot(state: Managed<State>, range: Option<(Moment, Moment)>) -> Reply<Snapshot> {
    let (records, now, pc) = state.in_view().map_err(sentence)?;
    let problems = state.problems(&records).map_err(sentence)?;
    state.remember(&problems);
    let (from, to) = range.filter(|(from, to)| from < to).unwrap_or_else(|| opening_range(&problems, now));
    let mut watches = Vec::new();
    if !state.is_case_open() {
        let store = state.store().map_err(sentence)?;
        for watch in store.watches().map_err(sentence)? {
            let seen = store.recorded_time(watch.since, watch.until().min(now)).map_err(sentence)?;
            watches.push((watch, seen));
        }
    }
    Ok(bazus_view::snapshot(Request { pc: &pc, now, records: &records, problems, from, to, watches }))
}

#[tauri::command(async)]
fn live_processes(state: Managed<State>) -> Reply<Vec<ProcessLine>> {
    let problems = state.conclusions();
    if state.is_case_open() {
        let records = state.in_view().map_err(sentence)?.0;
        let last = records.iter().rev().find_map(|r| match r {
            Record::Sample(sample) => Some(sample.processes.as_slice()),
            _ => None,
        });
        return Ok(process_lines(last.unwrap_or_default(), &problems));
    }
    let loads = lock(&state.live).read().map_err(sentence)?;
    Ok(process_lines(&loads, &problems))
}

#[tauri::command(async)]
fn identify(state: Managed<State>, pid: u32) -> Option<Identity> {
    (!state.is_case_open()).then(|| bazus_recorder::identify(pid)).flatten()
}

// ── Doing ──────────────────────────────────────────────────────────────

#[tauri::command(async)]
fn end_task(state: Managed<State>, pids: Vec<u32>, name: String) -> Reply<()> {
    state.only_this_pc().map_err(sentence)?;
    // The button is hidden for these, but a button is not a lock.
    let listed = lock(&state.live).read().map_err(sentence)?;
    let allowed = process_lines(&listed, &[]).iter().any(|line| line.name == name && line.can_end);
    if !allowed {
        return Err(format!("{name} cannot be ended from here."));
    }
    let results: Vec<_> = pids.iter().map(|pid| bazus_recorder::end_task(*pid, &name)).collect();
    // Ending the first process of an app often ends the rest, so later ones
    // may be gone already. One success is success.
    match results.iter().any(Result::is_ok) {
        true => Ok(()),
        false => results.into_iter().next().unwrap_or(Ok(())).map_err(sentence),
    }
}

#[tauri::command(async)]
fn watch(state: Managed<State>, finding: String, headline: String) -> Reply<()> {
    state.only_this_pc().map_err(sentence)?;
    let watch = Watch { finding, headline, since: now(), days: 7 };
    state.store().and_then(|store| Ok(store.watch(&watch)?)).map_err(sentence)
}

#[tauri::command(async)]
fn stop_watching(state: Managed<State>, finding: String) -> Reply<()> {
    state.store().and_then(|store| Ok(store.stop_watching(&finding)?)).map_err(sentence)
}

#[tauri::command(async)]
fn dismiss(state: Managed<State>, finding: String, headline: String, reason: Reason) -> Reply<()> {
    state.only_this_pc().map_err(sentence)?;
    let store = state.store().map_err(sentence)?;
    if reason == Reason::Fixed {
        tell::forget(&store, &finding).map_err(sentence)?;
    }
    store.dismiss(&Dismissal { finding, headline, reason, at: now() }).map_err(sentence)
}

#[tauri::command(async)]
fn dismissed(state: Managed<State>) -> Reply<Vec<Dismissal>> {
    state.store().and_then(|store| Ok(store.dismissed()?)).map_err(sentence)
}

#[tauri::command(async)]
fn bring_back(state: Managed<State>, finding: String) -> Reply<()> {
    state.store().and_then(|store| Ok(store.bring_back(&finding)?)).map_err(sentence)
}

/// For reports that are pasted somewhere public.
#[tauri::command(async)]
fn hide_names(text: String) -> String {
    Redactor::new(&Secrets::of_this_pc()).text(&text)
}

// ── Cases ──────────────────────────────────────────────────────────────

const CASE: (&str, &[&str]) = ("Bazus case", &["bazuscase"]);
/// A file that was renamed on its way here, by a mail program say, can still
/// be chosen. What is inside decides whether it is accepted.
pub const ANY: (&str, &[&str]) = ("All files", &["*"]);

#[tauri::command(async)]
fn save_case(app: AppHandle, state: Managed<State>, note: String) -> Reply<Option<String>> {
    state.only_this_pc().map_err(sentence)?;
    let chosen = app
        .dialog()
        .file()
        .add_filter(CASE.0, CASE.1)
        .set_file_name("problem.bazuscase")
        .blocking_save_file();
    let Some(path) = chosen else { return Ok(None) };
    let path = path.into_path().map_err(sentence)?;
    let store = state.store().map_err(sentence)?;
    // As much as the Problems screen is made from, or a problem could be on
    // the screen and missing from the file.
    let records = store.records(now() - 14 * DAY, now()).map_err(sentence)?;
    let facts = store.facts().map_err(sentence)?;
    let contents = Contents { records: &records, facts: &facts, note: &note, now: now() };
    bazus_casefile::write(&path, &contents, &Secrets::of_this_pc()).map_err(sentence)?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command(async)]
fn open_case(app: AppHandle, state: Managed<State>) -> Reply<bool> {
    let chosen = app.dialog().file().add_filter(CASE.0, CASE.1).add_filter(ANY.0, ANY.1).blocking_pick_file();
    let Some(path) = chosen else { return Ok(false) };
    let case = bazus_casefile::read(&path.into_path().map_err(sentence)?).map_err(sentence)?;
    state.show_case(Some(case));
    Ok(true)
}

#[derive(Serialize)]
struct Comparison {
    here: String,
    there: String,
    differences: Vec<Difference>,
}

#[tauri::command(async)]
fn compare(app: AppHandle, state: Managed<State>) -> Reply<Option<Comparison>> {
    let chosen = app.dialog().file().add_filter(CASE.0, CASE.1).add_filter(ANY.0, ANY.1).blocking_pick_file();
    let Some(path) = chosen else { return Ok(None) };
    let path = path.into_path().map_err(sentence)?;
    let other = bazus_casefile::read(&path).map_err(sentence)?;
    let here = if state.is_case_open() { "The open case" } else { "This PC" };
    Ok(Some(Comparison {
        here: here.into(),
        there: path.file_stem().map_or("The other PC".into(), |name| name.to_string_lossy().into_owned()),
        differences: differences(&state.facts().map_err(sentence)?, &other.facts, &state.conclusions()),
    }))
}

#[tauri::command]
fn close_case(state: Managed<State>) {
    state.show_case(None);
}

// ── Asking ─────────────────────────────────────────────────────────────

#[tauri::command(async)]
fn ask(state: Managed<State>, finding: String, question: String) -> Reply<Answer> {
    let finding = state.finding(&finding).map_err(sentence)?;
    let model = setup::read_settings(&state).open_with_key(setup::ai_key()).map_err(sentence)?;
    bazus_ask::ask(&*model, &finding, &question).map_err(sentence)
}

// ── Preferences ────────────────────────────────────────────────────────

#[derive(Serialize)]
struct Preferences {
    notifications: bool,
    start_with_windows: bool,
    office_server: Option<String>,
}

#[tauri::command(async)]
fn preferences(app: AppHandle, state: Managed<State>) -> Preferences {
    Preferences {
        notifications: state.store().and_then(|store| tell::is_on(&store)).unwrap_or(true),
        start_with_windows: app.autolaunch().is_enabled().unwrap_or(false),
        office_server: Join::read(&state.home.office()).ok().map(|join| join.server),
    }
}

#[tauri::command(async)]
fn start_with_windows(app: AppHandle, on: bool) -> Reply<()> {
    let launch = app.autolaunch();
    if on { launch.enable() } else { launch.disable() }.map_err(sentence)
}

#[tauri::command(async)]
fn notify(state: Managed<State>, on: bool) -> Reply<()> {
    state.store().and_then(|store| tell::switch(&store, on)).map_err(sentence)
}

#[derive(Serialize)]
struct Cost {
    /// `None` where the system does not say.
    running: Option<OwnCost>,
    history_mb: f64,
}

#[tauri::command(async)]
fn own_cost(state: Managed<State>) -> Reply<Cost> {
    let bytes = state.store().and_then(|store| Ok(store.size()?)).map_err(sentence)?;
    Ok(Cost { running: bazus_recorder::own_cost(), history_mb: bytes as f64 / 1e6 })
}
