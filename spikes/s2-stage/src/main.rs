//! Spike S2: how fast is the 3D stage inside a Tauri window?
//!
//! `s2-stage OUT_DIR [BROWSER_ARGS]` opens a full-screen window, measures four scenes, writes
//! `result.json` and one picture per scene to OUT_DIR, and closes. BROWSER_ARGS is Windows only.
#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::time::Duration;
use std::{env, fs, process, thread};

use tauri::{AppHandle, State, WebviewUrl, WebviewWindowBuilder};

struct OutDir(PathBuf);

#[tauri::command]
fn save(out: State<OutDir>, name: String, text: String) -> Result<(), String> {
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    {
        return Err(format!("bad file name {name}"));
    }
    fs::write(out.0.join(name), text).map_err(|error| error.to_string())
}

#[tauri::command]
fn finish(app: AppHandle) {
    app.exit(0);
}

fn main() {
    let mut args = env::args().skip(1);
    let out = PathBuf::from(args.next().expect("usage: s2-stage OUT_DIR [BROWSER_ARGS]"));
    let browser_args = args.next().unwrap_or_default();
    fs::create_dir_all(&out).expect("create the output folder");
    let out = std::path::absolute(out).expect("output folder path");

    // Never leave a full-screen window behind if the page gets stuck.
    let stuck = out.join("stuck.txt");
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(100));
        let _ = fs::write(stuck, "the page did not finish within 100 seconds");
        process::exit(2);
    });

    let profile = out.join("profile");
    tauri::Builder::default()
        .manage(OutDir(out))
        .invoke_handler(tauri::generate_handler![save, finish])
        .setup(move |app| {
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Hobha 3D speed test (closes by itself)")
                .fullscreen(true)
                .always_on_top(true)
                .focused(true)
                // Its own folder, because WebView2 refuses to share one between different arguments.
                .data_directory(profile);
            #[cfg(windows)]
            let window = window.additional_browser_args(&format!(
                "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection {browser_args}"
            ));
            #[cfg(not(windows))]
            let _ = &browser_args;
            window.build()?.set_focus()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("run the app");
}
