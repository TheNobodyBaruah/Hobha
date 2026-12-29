//! The app window. Everything behind it is in `hobha-app`.

// Without this, Windows opens a black window next to ours.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use hobha_app::{
    App, Connection, ConversationId, Database, Helpers, Keychain, OpenProblem, Player, Setup,
};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

const WINDOW: &str = "main";
/// Where the bundled page comes from. The local API accepts no other page (SEC-02).
const ORIGIN: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

/// The page calls this first, and again when the user tries again. After it, the page talks to the local
/// API.
#[tauri::command]
async fn connect(app: State<'_, App>) -> Result<Connection, OpenProblem> {
    Ok(app.connection().await?)
}

/// Asks the user where to save a conversation, and writes it there (HIST-07). The answer is the name of the
/// file, or nothing if the user changed their mind. The page cannot choose the place or the content (SEC-07).
#[tauri::command]
async fn export_conversation(
    window: WebviewWindow,
    app: State<'_, App>,
    id: ConversationId,
) -> Result<Option<String>, OpenProblem> {
    let exported = app.export(id).await?;
    let (send, mut chosen) = tauri::async_runtime::channel(1);
    window
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Export conversation")
        .set_file_name(exported.file_name)
        .add_filter("JSON", &["json"])
        // If nobody waits for the answer any more, Hobha is closing.
        .save_file(move |place| drop(send.blocking_send(place)));
    let Some(place) = chosen.recv().await.flatten() else {
        return Ok(None);
    };
    let failed = |details: String| OpenProblem {
        message: "The file could not be saved.".into(),
        details: Some(details),
    };
    let place = place
        .into_path()
        .map_err(|error| failed(error.to_string()))?;
    fs::write(&place, exported.json).map_err(|error| failed(error.to_string()))?;
    let name = place.file_name().unwrap_or_default();
    Ok(Some(name.to_string_lossy().into_owned()))
}

/// Shows the folder with the files that agents wrote (TOOL-05). The page names only the conversation, so it
/// cannot open anything else (SEC-07).
#[tauri::command]
async fn open_folder(
    window: WebviewWindow,
    app: State<'_, App>,
    id: ConversationId,
) -> Result<(), OpenProblem> {
    let folder = app.folder(id).await?;
    let opened = window
        .opener()
        .open_path(folder.to_string_lossy(), None::<&str>);
    opened.map_err(|error| OpenProblem {
        message: "The folder could not be opened.".into(),
        details: Some(error.to_string()),
    })
}

fn main() {
    // First of all, because a helper never opens a window.
    if hobha_app::was_helper() {
        return;
    }
    let app = tauri::Builder::default()
        // First, so that a second Hobha ends before it does anything else.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_window(app);
        }))
        // Only for `export_conversation`. The page has no permission to use it.
        .plugin(tauri_plugin_dialog::init())
        // Only for `open_folder`, in the same way. By itself, it would also open links in the browser.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            connect,
            export_conversation,
            open_folder
        ])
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
            programs: beside(app, "HOBHA_POSTGRES_DIR", "postgres")?,
            // The "local" folder, because Windows may copy the other one to other computers.
            home: app.path().app_local_data_dir()?.join("database"),
        },
    };
    Ok(Setup {
        database,
        secrets: Arc::new(Keychain),
        allowed_origins: vec![ORIGIN.to_owned()],
        workspaces: app.path().app_local_data_dir()?.join("workspaces"),
        speakers: Arc::new(Player::default()),
        helpers: Helpers {
            program: env::current_exe()?,
            runtime: beside(app, "HOBHA_ONNXRUNTIME_DIR", "onnxruntime")?,
            search_model: app.path().app_local_data_dir()?.join("search-model"),
            voices: app.path().app_local_data_dir()?.join("voices"),
        },
    })
}

/// A folder that comes with Hobha. For development, a variable can point to another one.
fn beside(app: &AppHandle, variable: &str, folder: &str) -> tauri::Result<PathBuf> {
    match env::var_os(variable) {
        Some(other) => Ok(other.into()),
        None => Ok(app.path().resource_dir()?.join(folder)),
    }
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
