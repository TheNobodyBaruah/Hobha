use std::fs;
use std::path::Path;

use tauri_build::{AppManifest, Attributes};

fn main() {
    // The page is built by `npm --prefix ui run build`. Without it nothing here would compile, not even
    // for someone who only wants to run the tests.
    let page = Path::new("../../ui/dist/index.html");
    if !page.exists() {
        fs::create_dir_all("../../ui/dist").expect("create ui/dist");
        fs::write(page, "<p>Run this first: npm --prefix ui run build</p>").expect("write a page");
    }
    // Naming the commands here means that a window may only use the ones its capability lists (SEC-07).
    let commands = AppManifest::new().commands(&[
        "connect",
        "export_conversation",
        "open_folder",
        "open_video",
        "show_video",
        "videos_folder",
        "choose_videos_folder",
    ]);
    tauri_build::try_build(Attributes::new().app_manifest(commands)).expect("prepare the app");
}
