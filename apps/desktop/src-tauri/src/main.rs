// ═══════════════════════════════════════════════════════════════════════
//  bazus · desktop
//  Lives in the tray. Opens when somebody asks what just happened.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! A web page needs a browser engine, and a browser engine needs memory. So
//! the windows here are not hidden when they are closed. They are destroyed,
//! and what stays behind is a small Rust program with a tray icon. Opening
//! the window again takes a moment. Using 200 MB all day to save that moment
//! would be a strange thing for this of all programs to do.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod recording;
mod setup;
mod state;
mod tell;

use tauri::{
    menu::{MenuBuilder, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    utils::config::WindowEffectsConfig,
    window::Effect,
    AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::{Builder as Shortcuts, ShortcutState};

use state::State;

/// "B" for Bazus. Alt and Ctrl together are rarely taken.
const HOTKEY: &str = "ctrl+alt+b";
/// Passed when Windows starts Bazus, so that no window jumps up at sign-in.
const QUIET: &str = "--quiet";

fn main() {
    let app = tauri::Builder::default()
        // Must come first: a second start only brings up the first one.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| open_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![QUIET])))
        .invoke_handler(commands::all())
        .setup(|app| {
            app.manage(State::open()?);
            app.manage(setup::Office::default());
            recording::start(app.handle())?;
            tray(app.handle())?;
            // Another program may own the hotkey. Bazus works without it.
            if let Err(error) = hotkey(app.handle()) {
                eprintln!("bazus: the hotkey {HOTKEY} is not available: {error}");
            }
            if !std::env::args().any(|argument| argument == QUIET) {
                open_main(app.handle());
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Bazus could not start");

    app.run(|app, event| match event {
        // No window left is the normal state here, not a reason to leave.
        // "Quit" in the tray menu passes a code, and that is respected.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => recording::stop(app),
        _ => {}
    });
}

// ── Windows ────────────────────────────────────────────────────────────

fn glass() -> WindowEffectsConfig {
    // Windows uses the first one it supports: Mica on 11, acrylic on 10.
    WindowEffectsConfig { effects: vec![Effect::MicaDark, Effect::Acrylic], ..Default::default() }
}

fn open_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
        return;
    }
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("Bazus")
        .inner_size(1280.0, 860.0)
        .min_inner_size(480.0, 480.0)
        .theme(Some(tauri::Theme::Dark))
        .transparent(true)
        .effects(glass())
        .center()
        .build();
    if let Err(error) = window {
        eprintln!("bazus: the window could not be opened: {error}");
    }
}

/// The small panel. The same hotkey opens and closes it, and so does looking
/// elsewhere.
fn toggle_panel(app: &AppHandle) {
    if let Some(panel) = app.get_webview_window("panel") {
        let _ = panel.destroy();
        return;
    }
    let panel = WebviewWindowBuilder::new(app, "panel", WebviewUrl::App("index.html#panel".into()))
        .title("What just happened?")
        .inner_size(460.0, 480.0)
        .theme(Some(tauri::Theme::Dark))
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .transparent(true)
        .effects(glass())
        .center()
        .build();
    match panel {
        Ok(panel) => {
            let itself = panel.clone();
            panel.on_window_event(move |event| {
                if matches!(event, WindowEvent::Focused(false)) {
                    let _ = itself.destroy();
                }
            });
        }
        Err(error) => eprintln!("bazus: the panel could not be opened: {error}"),
    }
}

// ── Ways in ────────────────────────────────────────────────────────────

fn hotkey(app: &AppHandle) -> tauri::Result<()> {
    let plugin = Shortcuts::new()
        .with_shortcuts([HOTKEY])
        .map_err(|error| tauri::Error::Anyhow(error.into()))?
        .with_handler(|app, _, event| {
            if event.state() == ShortcutState::Pressed {
                toggle_panel(app);
            }
        })
        .build();
    app.plugin(plugin)
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItemBuilder::with_id("open", "Open Bazus").build(app)?;
    let panel = MenuItemBuilder::with_id("panel", "What just happened?").accelerator(HOTKEY).build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Quit and stop recording").build(app)?;
    let menu = MenuBuilder::new(app).items(&[&open, &panel]).separator().item(&quit).build()?;

    let mut tray =
        TrayIconBuilder::with_id("bazus").tooltip("Bazus").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(|app, event| match event.id().as_ref() {
        "open" => open_main(app),
        "panel" => toggle_panel(app),
        "quit" => app.exit(0),
        _ => {}
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left, button_state: MouseButtonState::Up, ..
        } = event
        {
            open_main(tray.app_handle());
        }
    })
    .build(app)?;
    Ok(())
}
