// ═══════════════════════════════════════════════════════════════════════
//  bazus · desktop / setup
//  The setup window's side of the border: joining an office, serving one,
//  and keeping the AI key where Windows keeps passwords.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! Everything here can also be done with `bazus` on the command line. The two
//! share the same code in the office crate, so they cannot drift apart.

use std::{
    net::UdpSocket,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{sleep, spawn},
    time::Duration,
};

use anyhow::{bail, Context, Result};
use bazus_ask::{try_model, Settings};
use bazus_office::{
    create_office, join_file_name, join_for, report_once, send_reports, serve, Join, Ledger, Options, Server,
};
use bazus_recorder::now;
use bazus_store::Store;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State as Managed};
use tauri_plugin_dialog::DialogExt;

use crate::state::{lock, State};

type Reply<T> = Result<T, String>;

fn sentence(error: impl Into<anyhow::Error>) -> String {
    let error = error.into();
    eprintln!("bazus: {error:#}");
    format!("{error:#}")
}

// ── What runs in the background ────────────────────────────────────────

/// The office threads, kept apart from the recorder so that joining, leaving
/// and serving take effect at once, without a restart.
#[derive(Default)]
pub struct Office {
    /// This process holds the recording claim, so it is the one that reports.
    records: AtomicBool,
    reporter: Mutex<Option<Arc<AtomicBool>>>,
    serving: AtomicBool,
    server_trouble: Mutex<Option<String>>,
}

/// Called once at start, after the recorder has claimed (or not) the right to record.
pub fn start(app: &AppHandle, records: bool) {
    let office = app.state::<Office>();
    office.records.store(records, Ordering::Relaxed);
    start_reporting(app);
    if Server::read(&app.state::<State>().home.office_server()).is_ok() {
        start_serving(app);
    }
}

pub fn stop(app: &AppHandle) {
    if let Some(office) = app.try_state::<Office>() {
        if let Some(flag) = lock(&office.reporter).take() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

fn start_reporting(app: &AppHandle) {
    let (office, state) = (app.state::<Office>(), app.state::<State>());
    if !office.records.load(Ordering::Relaxed) {
        return;
    }
    let Ok(join) = Join::read(&state.home.office()) else { return };
    let Ok(store) = Store::open_to_read(&state.home.database()) else { return };
    let flag = Arc::new(AtomicBool::new(false));
    if let Some(old) = lock(&office.reporter).replace(flag.clone()) {
        old.store(true, Ordering::Relaxed);
    }
    spawn(move || send_reports(&join, &store, &flag));
}

fn start_serving(app: &AppHandle) {
    let office = app.state::<Office>();
    if office.serving.swap(true, Ordering::Relaxed) {
        return;
    }
    let folder = app.state::<State>().home.office_server();
    let pages = app.path().resource_dir().map(|dir| dir.join("office-pages")).unwrap_or_default();
    let app = app.clone();
    spawn(move || {
        let result =
            Server::read(&folder).and_then(|server| serve(Options { folder, pages, listen: server.listen }));
        // `serve` only returns when something went wrong, like a port in use.
        let trouble = match result {
            Ok(()) => "The office server stopped.".to_string(),
            Err(error) => format!("{error:#}"),
        };
        eprintln!("bazus: {trouble}");
        let office = app.state::<Office>();
        *lock(&office.server_trouble) = Some(trouble);
        office.serving.store(false, Ordering::Relaxed);
    });
}

// ── The AI key ─────────────────────────────────────────────────────────

/// Windows Credential Manager, under "Bazus". Never a file, never the page.
mod key {
    #[cfg(windows)]
    fn entry() -> keyring::Result<keyring::Entry> {
        keyring::Entry::new("Bazus", "ai-key")
    }

    #[cfg(windows)]
    pub fn read() -> Option<String> {
        entry().ok()?.get_password().ok()
    }

    #[cfg(windows)]
    pub fn write(key: &str) -> anyhow::Result<()> {
        Ok(entry()?.set_password(key)?)
    }

    #[cfg(windows)]
    pub fn forget() -> anyhow::Result<()> {
        match entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    #[cfg(not(windows))]
    pub fn read() -> Option<String> {
        None
    }

    #[cfg(not(windows))]
    pub fn write(_: &str) -> anyhow::Result<()> {
        anyhow::bail!("Keys can only be kept on Windows. Use BAZUS_AI_KEY instead.")
    }

    #[cfg(not(windows))]
    pub fn forget() -> anyhow::Result<()> {
        Ok(())
    }
}

/// The saved key, or the one from the environment for people who prefer it.
pub fn ai_key() -> Option<String> {
    key::read().or_else(|| std::env::var("BAZUS_AI_KEY").ok()).filter(|key| !key.trim().is_empty())
}

pub fn read_settings(state: &State) -> Settings {
    std::fs::read_to_string(state.home.ai_settings())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

#[derive(Serialize)]
pub struct Ai {
    settings: Settings,
    /// Whether a key is saved. The key itself never goes back to the page.
    has_key: bool,
    /// Off means "Ask" is switched off altogether.
    on: bool,
}

#[tauri::command(async)]
pub fn ai_settings(state: Managed<State>) -> Ai {
    Ai { settings: read_settings(&state), has_key: ai_key().is_some(), on: state.home.ai_settings().exists() }
}

/// What to do with the key: keep the saved one, replace it, or forget it.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "do", content = "key")]
pub enum KeyChange {
    Keep,
    Set(String),
    Forget,
}

fn chosen_key(change: &KeyChange) -> Option<String> {
    match change {
        KeyChange::Keep => ai_key(),
        KeyChange::Set(key) => Some(key.clone()),
        KeyChange::Forget => None,
    }
}

#[tauri::command(async)]
pub fn save_ai_settings(state: Managed<State>, settings: Option<Settings>, key: KeyChange) -> Reply<()> {
    let Some(settings) = settings else {
        // Off: forget everything, so nothing can be sent by mistake.
        key::forget().map_err(sentence)?;
        let _ = std::fs::remove_file(state.home.ai_settings());
        return Ok(());
    };
    // Opening checks the rules about addresses without contacting anybody.
    settings.open_with_key(chosen_key(&key)).map_err(sentence)?;
    match &key {
        KeyChange::Keep => {}
        KeyChange::Set(new) if !new.trim().is_empty() => key::write(new.trim()).map_err(sentence)?,
        KeyChange::Set(_) | KeyChange::Forget => key::forget().map_err(sentence)?,
    }
    let text = serde_json::to_string_pretty(&settings).map_err(sentence)?;
    std::fs::write(state.home.ai_settings(), text).map_err(sentence)
}

/// One tiny question to the model, before anybody relies on it.
#[tauri::command(async)]
pub fn test_ai(settings: Settings, key: KeyChange) -> Reply<String> {
    let model = settings.open_with_key(chosen_key(&key)).map_err(sentence)?;
    try_model(&*model).map_err(sentence)?;
    Ok(if model.is_local() {
        format!("{} answered. Nothing leaves this PC.", settings.model)
    } else {
        format!("{} answered. Questions will be sent there with names hidden.", settings.model)
    })
}

// ── Status ─────────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct Status {
    /// The setup window was finished at least once.
    done: bool,
    computer: String,
    /// What other PCs on the network could use to reach this one.
    addresses: Vec<String>,
    /// The office this PC reports to.
    joined: Option<String>,
    serving: Option<Serving>,
}

#[derive(Serialize)]
pub struct Serving {
    address: String,
    port: u16,
    running: bool,
    trouble: Option<String>,
    people: Vec<String>,
    pcs: Vec<bazus_office::Pc>,
}

fn computer_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "This PC".into())
}

/// The address this PC uses on its network. Connecting a UDP socket sends
/// nothing; it only makes the system choose the way out.
fn addresses() -> Vec<String> {
    let mut found = vec![computer_name().to_lowercase()];
    let socket =
        UdpSocket::bind("0.0.0.0:0").and_then(|socket| socket.connect("192.0.2.1:9").map(|()| socket));
    if let Ok(address) = socket.and_then(|socket| socket.local_addr()) {
        if !address.ip().is_unspecified() && !address.ip().is_loopback() {
            found.push(address.ip().to_string());
        }
    }
    found
}

fn serving(app: &AppHandle, state: &State) -> Result<Option<Serving>> {
    let folder = state.home.office_server();
    let Ok(server) = Server::read(&folder) else { return Ok(None) };
    let ledger = Ledger::open(&folder.join("office.db"))?;
    let office = app.state::<Office>();
    let trouble = lock(&office.server_trouble).clone();
    Ok(Some(Serving {
        address: server.address,
        port: server.listen.port(),
        running: office.serving.load(Ordering::Relaxed),
        trouble,
        people: ledger.people()?,
        pcs: ledger.everything()?.0,
    }))
}

#[tauri::command(async)]
pub fn setup_status(app: AppHandle, state: Managed<State>) -> Reply<Status> {
    Ok(Status {
        done: state.home.setup().exists(),
        computer: computer_name(),
        addresses: addresses(),
        joined: Join::read(&state.home.office()).ok().map(|join| join.server),
        serving: serving(&app, &state).map_err(sentence)?,
    })
}

#[derive(Serialize, Deserialize)]
struct Finished {
    at: i64,
    how: String,
}

#[tauri::command(async)]
pub fn finish_setup(state: Managed<State>, how: String) -> Reply<()> {
    let text = serde_json::to_string_pretty(&Finished { at: now(), how }).map_err(sentence)?;
    std::fs::write(state.home.setup(), text).map_err(sentence)
}

// ── Joining ────────────────────────────────────────────────────────────

const JOIN: (&str, &[&str]) = ("Bazus join file", &["bazusjoin"]);

fn join_with(app: &AppHandle, state: &State, join: &Join) -> Result<()> {
    // Tried first and stored only after it worked, so a bad file cannot break
    // a good setup.
    report_once(join, &Store::open(&state.home.database())?)?;
    std::fs::write(state.home.office(), serde_json::to_string_pretty(join)?)?;
    start_reporting(app);
    Ok(())
}

/// Returns the server's address, or nothing if the person cancelled.
#[tauri::command(async)]
pub fn join_office(app: AppHandle, state: Managed<State>) -> Reply<Option<String>> {
    let Some(path) = app
        .dialog()
        .file()
        .add_filter(JOIN.0, JOIN.1)
        .add_filter(crate::commands::ANY.0, crate::commands::ANY.1)
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(sentence)?;
    let join = Join::read(&path).map_err(sentence)?;
    join_with(&app, &state, &join).map_err(sentence)?;
    // The file holds a secret that is now stored. Nobody needs the copy.
    let _ = std::fs::remove_file(&path);
    Ok(Some(join.server))
}

#[tauri::command(async)]
pub fn leave_office(app: AppHandle, state: Managed<State>) -> Reply<()> {
    stop(&app);
    match std::fs::remove_file(state.home.office()) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(sentence(error)),
        _ => Ok(()),
    }
}

// ── Serving ────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct NewOffice {
    names: Vec<String>,
    port: u16,
    person: String,
    password: String,
    /// This PC reports to its own office too.
    include_this_pc: bool,
}

#[tauri::command(async)]
pub fn create_office_here(app: AppHandle, state: Managed<State>, office: NewOffice) -> Reply<String> {
    let folder = state.home.office_server();
    let server = create_office(&folder, &office.names, office.port, office.person.trim(), &office.password)
        .map_err(sentence)?;
    start_serving(&app);
    if office.include_this_pc {
        let address = format!("https://localhost:{}", office.port);
        let join = join_for(&folder, &computer_name(), &address).map_err(sentence)?;
        // The server needs a moment to open its port.
        let mut tries = 0;
        loop {
            match join_with(&app, &state, &join) {
                Ok(()) => break,
                Err(_) if tries < 10 => {
                    tries += 1;
                    sleep(Duration::from_millis(500));
                }
                Err(error) => {
                    let trouble = lock(&app.state::<Office>().server_trouble).clone();
                    return Err(sentence(
                        error.context(trouble.unwrap_or_else(|| "The office did not answer".into())),
                    ));
                }
            }
        }
    }
    Ok(server.address)
}

/// Writes a join file where the person chooses. Returns where, or nothing.
#[tauri::command(async)]
pub fn office_add_pc(app: AppHandle, state: Managed<State>, name: String) -> Reply<Option<String>> {
    let folder = state.home.office_server();
    let server = Server::read(&folder).map_err(sentence)?;
    let name = name.trim().to_string();
    let chosen = app
        .dialog()
        .file()
        .add_filter(JOIN.0, JOIN.1)
        .set_file_name(join_file_name(&name))
        .blocking_save_file();
    let Some(path) = chosen else { return Ok(None) };
    let path: PathBuf = path.into_path().map_err(sentence)?;
    let join = join_for(&folder, &name, &server.address).map_err(sentence)?;
    std::fs::write(&path, serde_json::to_string_pretty(&join).map_err(sentence)?)
        .with_context(|| format!("cannot write {}", path.display()))
        .map_err(sentence)?;
    Ok(Some(path.display().to_string()))
}

fn ledger(state: &State) -> Result<Ledger> {
    let folder = state.home.office_server();
    if Server::read(&folder).is_err() {
        bail!("This PC does not serve an office.");
    }
    Ledger::open(&folder.join("office.db"))
}

#[tauri::command(async)]
pub fn office_remove_pc(state: Managed<State>, name: String) -> Reply<()> {
    ledger(&state).and_then(|ledger| ledger.remove_pc(&name)).map_err(sentence)
}

#[tauri::command(async)]
pub fn office_set_person(state: Managed<State>, name: String, password: String) -> Reply<()> {
    ledger(&state).and_then(|ledger| ledger.set_person(name.trim(), &password)).map_err(sentence)
}

#[tauri::command(async)]
pub fn office_remove_person(state: Managed<State>, name: String) -> Reply<()> {
    let ledger = ledger(&state).map_err(sentence)?;
    if ledger.people().map_err(sentence)?.len() <= 1 {
        return Err("Keep at least one person who can sign in.".into());
    }
    ledger.remove_person(&name).map_err(sentence)
}

#[tauri::command(async)]
pub fn office_restart(app: AppHandle) {
    *lock(&app.state::<Office>().server_trouble) = None;
    start_serving(&app);
}
