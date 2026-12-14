// ═══════════════════════════════════════════════════════════════════════
//  bazus · desktop / recording
//  Starts the threads that work while nobody is looking.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{
    sync::{atomic::Ordering, Mutex},
    thread::{sleep, spawn, JoinHandle},
    time::{Duration, Instant},
};

use anyhow::Result;
use bazus_recorder::record_this_pc;
use bazus_store::Store;
use tauri::{AppHandle, Emitter, Manager};

use crate::{
    setup,
    state::{lock, State},
    tell,
};

const THINK_EVERY: Duration = Duration::from_secs(5 * 60);

struct Threads(Mutex<Vec<JoinHandle<()>>>);

pub fn start(app: &AppHandle) -> Result<()> {
    let state = app.state::<State>();
    let database = state.home.database();
    let mut threads = Vec::new();

    // `bazus record` may already be running. Then this window only looks.
    if let Some(claim) = state.home.claim()? {
        let (store, stop) = (Store::open(&database)?, state.stop.clone());
        threads.push(spawn(move || {
            let _claim = claim;
            if let Err(error) = record_this_pc(store, &stop) {
                eprintln!("bazus: {error:#}");
            }
        }));
    }
    // Reporting to an office and serving one can start and stop while Bazus
    // runs, so they live in the setup module.
    setup::start(app, !threads.is_empty());

    let (store, stop, app_handle) = (Store::open(&database)?, state.stop.clone(), app.clone());
    threads.push(spawn(move || {
        let (mut seen, mut thought) = (0, Instant::now());
        while !stop.load(Ordering::Relaxed) {
            let latest = store.latest_news().unwrap_or(seen);
            let news = std::mem::replace(&mut seen, latest) != latest;
            if news && !app_handle.webview_windows().is_empty() {
                let _ = app_handle.emit("news", ());
            }
            // Slowdowns and leaks leave no log entry, so look now and then even
            // without news. Every five minutes keeps this far below the cost
            // of the recording itself.
            if thought.elapsed() >= THINK_EVERY {
                thought = Instant::now();
                if let Err(error) = tell::check(&app_handle, &store) {
                    eprintln!("bazus: cannot check for new problems: {error:#}");
                }
            }
            sleep(Duration::from_secs(1));
        }
    }));
    app.manage(Threads(Mutex::new(threads)));
    Ok(())
}

/// Lets the recorder finish its sentence before the program ends.
pub fn stop(app: &AppHandle) {
    setup::stop(app);
    if let Some(state) = app.try_state::<State>() {
        state.stop.store(true, Ordering::Relaxed);
    }
    if let Some(threads) = app.try_state::<Threads>() {
        let recorder = lock(&threads.0).drain(..).next();
        // Only the first thread writes. The others may be waiting for a slow
        // server, and nobody should have to wait for that.
        if let Some(thread) = recorder {
            let _ = thread.join();
        }
    }
}
