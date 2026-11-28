#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use regie_core::{default_platform, Engine, Palette, Report, View};
use serde::Serialize;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use tauri::{Emitter, Manager, RunEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Temps au bout duquel on considère que le démarrage s'est bien passé.
const STABLE_AFTER: Duration = Duration::from_secs(180);

struct AppState(Mutex<Engine>, Mutex<Report>);

impl AppState {
    fn engine(&self) -> MutexGuard<'_, Engine> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

#[derive(Serialize, Clone)]
struct Reply {
    view: View,
    report: Report,
}

fn reply(e: &Engine, report: Report) -> Reply {
    Reply { view: e.view(), report }
}

#[tauri::command]
fn get_view(state: tauri::State<'_, AppState>) -> Reply {
    // Au premier appel, on transmet aussi ce qui s'est passé au lancement.
    let pending = std::mem::take(&mut *state.1.lock().unwrap_or_else(|p| p.into_inner()));
    let e = state.engine();
    reply(&e, pending)
}

#[tauri::command]
async fn set_master(state: tauri::State<'_, AppState>, on: bool) -> Result<Reply, String> {
    let mut e = state.engine();
    let r = e.set_master(on);
    Ok(reply(&e, r))
}

#[tauri::command]
async fn set_module(state: tauri::State<'_, AppState>, id: String, on: bool) -> Result<Reply, String> {
    let mut e = state.engine();
    let r = e.set_module(&id, on);
    Ok(reply(&e, r))
}

#[tauri::command]
async fn set_palette(state: tauri::State<'_, AppState>, palette: Palette) -> Result<Reply, String> {
    let mut e = state.engine();
    let r = e.set_palette(palette);
    Ok(reply(&e, r))
}

#[tauri::command]
async fn set_accent(state: tauri::State<'_, AppState>, hex: String) -> Result<Reply, String> {
    let mut e = state.engine();
    let r = e.set_accent(&hex);
    Ok(reply(&e, r))
}

#[tauri::command]
async fn set_source(state: tauri::State<'_, AppState>, key: String, path: String) -> Result<Reply, String> {
    let mut e = state.engine();
    let r = e.set_source(&key, &path);
    Ok(reply(&e, r))
}

#[tauri::command]
async fn set_autostart(state: tauri::State<'_, AppState>, on: bool) -> Result<Reply, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut e = state.engine();
    let r = e.set_autostart(on, &exe);
    Ok(reply(&e, r))
}

#[tauri::command]
async fn restore_point(state: tauri::State<'_, AppState>) -> Result<Reply, String> {
    let mut e = state.engine();
    let r = e.restore_point();
    Ok(reply(&e, r))
}

#[derive(Serialize)]
struct JournalView {
    path: String,
    lines: Vec<String>,
}

#[tauri::command]
fn get_journal(state: tauri::State<'_, AppState>, lines: Option<usize>) -> JournalView {
    let e = state.engine();
    let j = e.journal();
    JournalView { path: j.path().display().to_string(), lines: j.tail(lines.unwrap_or(400)) }
}

#[tauri::command]
async fn panic(state: tauri::State<'_, AppState>) -> Result<Reply, String> {
    let mut e = state.engine();
    let r = e.panic();
    Ok(reply(&e, r))
}

fn main() {
    let engine = Engine::open(default_platform()).expect("Régie ne peut pas ouvrir son état");
    // Un plantage de Régie finit lui aussi dans le journal.
    let crash_journal = engine.journal().clone();
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        crash_journal.line("erreur", &format!("Plantage de Régie : {info}"));
        default_hook(info);
    }));
    let background = std::env::args().any(|a| a == "--background");
    let panic_key = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT), Code::KeyR);

    let app = tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed && shortcut == &panic_key {
                        let state = app.state::<AppState>();
                        let mut e = state.engine();
                        let r = e.panic();
                        let _ = app.emit("regie://update", reply(&e, r));
                    }
                })
                .build(),
        )
        .manage(AppState(Mutex::new(engine), Mutex::new(Report::default())))
        .invoke_handler(tauri::generate_handler![
            get_view,
            set_master,
            set_module,
            set_palette,
            set_accent,
            set_source,
            set_autostart,
            restore_point,
            get_journal,
            panic
        ])
        .setup(move |app| {
            // Coupure d'urgence disponible même fenêtre fermée ou cachée.
            if let Err(e) = app.global_shortcut().register(panic_key) {
                app.state::<AppState>().engine().journal().line("attention", &format!("Raccourci d'urgence indisponible : {e}"));
            }

            let state = app.state::<AppState>();
            let mut notes = Report::default();
            {
                let mut e = state.engine();
                if let Some(r) = e.boot_guard() {
                    notes.notes.extend(r.notes);
                } else {
                    notes.notes.extend(e.resume().notes);
                }
            }

            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(STABLE_AFTER);
                handle.state::<AppState>().engine().mark_stable();
            });

            if let Some(w) = app.get_webview_window("main") {
                if background {
                    let _ = w.minimize();
                }
            }
            *state.1.lock().unwrap_or_else(|p| p.into_inner()) = notes;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("échec du lancement de Régie");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            handle.state::<AppState>().engine().mark_stable();
        }
    });
}
