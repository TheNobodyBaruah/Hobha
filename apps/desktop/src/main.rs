//! The app window. Everything behind it is in `hobha-app`.

// Without this, Windows opens a black window next to ours.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::path::PathBuf;
use std::sync::Arc;

use hobha_app::{App, Connection, Database, Keychain, OpenProblem, Setup};
use hobha_orchestrator::Providers;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder};

const WINDOW: &str = "main";
/// Where the bundled page comes from. The local API accepts no other page (SEC-02).
const ORIGIN: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

/// The page calls this first, and again when the user tries again. It is the only command: after it,
/// the page talks to the local API.
#[tauri::command]
async fn connect(app: State<'_, App>) -> Result<Connection, OpenProblem> {
    Ok(app.connection().await?)
}

fn main() {
    let app = tauri::Builder::default()
        // First, so that a second Hobha ends before it does anything else.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_window(app);
        }))
        .invoke_handler(tauri::generate_handler![connect])
        .setup(|app| {
            app.manage(App::new(setup(app.handle())?));
            open_window(app.handle())?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the window could not be opened");
    app.run(|app, event| {
        // This is the last event on every system, however the app is closed.
        if matches!(event, RunEvent::Exit) {
            close(app);
        }
    });
}

fn setup(app: &AppHandle) -> tauri::Result<Setup> {
    let database = match env::var("HOBHA_DATABASE_URL") {
        Ok(address) => Database::External(address),
        Err(_) => Database::Managed {
            programs: match env::var_os("HOBHA_POSTGRES_DIR") {
                Some(folder) => PathBuf::from(folder),
                None => app.path().resource_dir()?.join("postgres"),
            },
            // The "local" folder, because Windows may copy the other one to other computers.
            home: app.path().app_local_data_dir()?.join("database"),
            secrets: Arc::new(Keychain),
        },
    };
    Ok(Setup {
        database,
        connect: Arc::new(Providers::new()), // until M2.3 there is no place to enter a key
        allowed_origins: vec![ORIGIN.to_owned()],
    })
}

fn open_window(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::default())
        .title("Hobha")
        .inner_size(1280.0, 800.0)
        .min_inner_size(800.0, 500.0)
        // The window never shows anything but our own page (SEC-07).
        .on_navigation(|url| {
            url.as_str()
                .strip_prefix(ORIGIN)
                .is_some_and(|rest| rest.starts_with('/'))
        })
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()?;
    Ok(())
}

fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn close(app: &AppHandle) {
    // Closing takes a moment. Someone who opens Hobha again meanwhile gets a new one, which waits.
    tauri_plugin_single_instance::destroy(app);
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.hide();
    }
    tauri::async_runtime::block_on(app.state::<App>().close());
}
