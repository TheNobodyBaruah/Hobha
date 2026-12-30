//! Spike S3: record the app's own window, with generated sound, through ffmpeg.
//!
//! `s3-capture OUT_DIR CAPTURE_CRATE ENCODER FFMPEG SCENARIO SECONDS`
//!
//! SCENARIO is `main` (full screen), `kill` (ffmpeg is killed at 8 seconds) or `edge` (a still
//! page, a covered window, new sizes and a minimised window; SECONDS is ignored).
//!
//! The second test on the owner's Mac: SCENARIO `second` with CAPTURE_CRATE `pinray-second`. A window with a title bar is
//! covered, on another Space, and minimised for a short and a long time. `S3_USUAL_OCCLUSION=1` leaves WebKit's own
//! setting as it is, to see whether the change makes the difference.
#![windows_subsystem = "windows"]

mod capture;
mod record;
#[cfg(target_os = "macos")]
mod seen;

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

use capture::{Latest, Shared};
use serde_json::{Value, json};
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

struct OutDir(PathBuf);

static TRACE: OnceLock<(PathBuf, Instant)> = OnceLock::new();

/// Adds a line to trace.txt, to show how far a stuck run got.
pub fn trace(text: &str) {
    use std::io::Write;
    if let Some((path, start)) = TRACE.get()
        && let Ok(mut file) = fs::File::options().create(true).append(true).open(path)
    {
        let _ = writeln!(file, "{:.2} s: {text}", start.elapsed().as_secs_f32());
    }
}

#[tauri::command]
fn save(out: State<OutDir>, name: String, text: String) -> Result<(), String> {
    if name != "page.json" {
        return Err(format!("unexpected file {name}"));
    }
    fs::write(out.0.join(name), text).map_err(|error| error.to_string())
}

fn window_id(window: &WebviewWindow) -> isize {
    #[cfg(windows)]
    return window.hwnd().expect("window handle").0 as isize;
    #[cfg(not(windows))]
    {
        // Only used on GitHub's machines, where the list holds nothing private.
        let title = window.title().unwrap();
        let sources = pinray::enumerate_sources().expect("list the windows");
        for source in sources {
            if let pinray::CaptureSource::Window(found) = source
                && found.title == title
            {
                return found
                    .id
                    .0
                    .trim_start_matches("window:")
                    .parse()
                    .expect("window id");
            }
        }
        panic!("the test window is not in the list");
    }
}

/// Puts the window through everything a user might do. Returns when each step began.
fn edge_cases(app: &AppHandle, window: &WebviewWindow, start: Instant) -> Vec<Value> {
    let mut steps = Vec::new();
    let mut step = |name: &str, seconds: u64| {
        steps.push(json!({ "name": name, "at": start.elapsed().as_secs_f64() }));
        thread::sleep(Duration::from_secs(seconds));
    };
    let size = |width, height| window.set_size(PhysicalSize::new(width, height)).unwrap();
    step("normal", 4);
    window.eval("window.still = true").unwrap();
    step("still", 8);
    window.eval("window.still = false").unwrap();
    step("moving again", 2);
    let cover = WebviewWindowBuilder::new(app, "cover", WebviewUrl::App("cover.html".into()))
        .title("Hobha cover (part of the test)")
        .decorations(false)
        .always_on_top(true)
        .build()
        .unwrap();
    cover
        .set_position(window.outer_position().unwrap())
        .unwrap();
    cover.set_size(window.outer_size().unwrap()).unwrap();
    step("covered", 6);
    cover.close().unwrap();
    step("uncovered", 2);
    size(1600, 900);
    step("larger", 4);
    size(960, 540);
    step("smaller", 4);
    size(1280, 720);
    step("first size again", 3);
    window.minimize().unwrap();
    step("minimised", 4);
    window.unminimize().unwrap();
    step("restored", 4);
    steps
}

/// The second test on the Mac. Returns when each step began.
fn second_test(app: &AppHandle, window: &WebviewWindow, start: Instant) -> Vec<Value> {
    let mut steps = Vec::new();
    let mut step = |name: &str, seconds: u64| {
        steps.push(json!({ "name": name, "at": start.elapsed().as_secs_f64() }));
        trace(&format!("step: {name}"));
        thread::sleep(Duration::from_secs(seconds));
    };
    let helper = |label: &str, title: &str| {
        WebviewWindowBuilder::new(app, label, WebviewUrl::App("cover.html".into()))
            .title(title)
            .inner_size(800.0, 600.0)
    };
    step("normal", 8);
    let cover = helper("cover", "Hobha cover (part of the test)")
        .decorations(false)
        .always_on_top(true)
        .build()
        .unwrap();
    cover
        .set_position(window.outer_position().unwrap())
        .unwrap();
    cover.set_size(window.outer_size().unwrap()).unwrap();
    step("covered", 20);
    cover.close().unwrap();
    step("uncovered", 4);
    // On a Mac, a window in full screen gets a Space of its own, and the Mac goes there.
    let other = helper("space", "Hobha other Space (part of the test)")
        .build()
        .unwrap();
    other.set_fullscreen(true).unwrap();
    step("going to another Space", 3);
    step("another Space", 10);
    other.set_fullscreen(false).unwrap();
    step("coming back", 3);
    other.close().unwrap();
    window.set_focus().unwrap();
    step("back", 4);
    window.minimize().unwrap();
    step("minimised for 4 s", 4);
    window.unminimize().unwrap();
    step("restored", 6);
    window.minimize().unwrap();
    step("minimised for 20 s", 20);
    window.unminimize().unwrap();
    step("restored again", 6);
    steps
}

/// Stage Manager on a Mac: what happens when the window is minimised, and when another app comes to the front?
fn strip_test(window: &WebviewWindow, start: Instant) -> Vec<Value> {
    let mut steps = Vec::new();
    let mut step = |name: &str, seconds: u64| {
        steps.push(json!({ "name": name, "at": start.elapsed().as_secs_f64() }));
        trace(&format!("step: {name}"));
        thread::sleep(Duration::from_secs(seconds));
    };
    let app = |arguments: &[&str]| {
        let done = process::Command::new("open").args(arguments).status();
        trace(&format!("open {arguments:?}: {done:?}"));
    };
    step("normal", 8);
    app(&["-a", "TextEdit"]);
    step("another app", 10);
    window.set_focus().unwrap();
    step("clicked again", 8);
    window.minimize().unwrap();
    step("minimised", 10);
    window.unminimize().unwrap();
    step("unminimised", 5);
    window.set_focus().unwrap();
    step("and focused", 6);
    steps
}

/// WebKit stops a page that it believes to be covered. This asks it not to look. Apple does not document it, so the web
/// view is asked first whether it knows it.
#[cfg(target_os = "macos")]
fn keep_drawing_while_covered(window: &WebviewWindow, change: bool) {
    let asked = window.with_webview(move |webview| {
        use objc2::runtime::AnyObject;
        use objc2::{msg_send, sel};
        // SAFETY: Tauri gives us its WKWebView here, on the main thread, and it lives as long as the window.
        unsafe {
            let view: &AnyObject = &*webview.inner().cast();
            let sets: bool = msg_send![view, respondsToSelector: sel!(_setWindowOcclusionDetectionEnabled:)];
            let tells: bool = msg_send![view, respondsToSelector: sel!(_windowOcclusionDetectionEnabled)];
            let value = || -> Option<bool> {
                tells.then(|| msg_send![view, _windowOcclusionDetectionEnabled])
            };
            let before = value();
            if sets && change {
                let _: () = msg_send![view, _setWindowOcclusionDetectionEnabled: false];
            }
            trace(&format!(
                "occlusion detection: can be set {sets}, can be read {tells}, changed {change}, before {before:?}, after {:?}",
                value()
            ));
        }
    });
    if let Err(error) = asked {
        trace(&format!("occlusion detection: {error}"));
    }
}

fn test(app: &AppHandle, window: &WebviewWindow, out: PathBuf, args: &[String]) {
    let [crate_name, encoder, ffmpeg, scenario, seconds] = args else {
        panic!("missing arguments")
    };
    thread::sleep(Duration::from_secs(4)); // let the page load and settle
    trace("page has had time to load");
    let shared = Arc::new(Shared {
        latest: Latest::default(),
        stop: false.into(),
        resized: false.into(),
        minimised: false.into(),
        refused: 0.into(),
        notes: Vec::new().into(),
    });
    let for_resize = shared.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Resized(_)) {
            for_resize.resized.store(true, Ordering::Relaxed);
        }
    });
    let (for_minimised, watched) = (shared.clone(), window.clone());
    let id = window_id(window);
    thread::spawn(move || {
        #[cfg(target_os = "macos")]
        let mut last_line = String::new();
        while !for_minimised.stop.load(Ordering::Relaxed) {
            #[allow(unused_mut)]
            let mut now = watched.is_minimized().unwrap_or(false);
            #[cfg(target_os = "macos")]
            if let Some((rect, on_screen)) = u32::try_from(id).ok().and_then(seen::shown) {
                let scale = watched.scale_factor().unwrap_or(1.0);
                let own = watched
                    .outer_size()
                    .unwrap_or_default()
                    .to_logical::<f64>(scale);
                let line = format!(
                    "the Mac shows {:.0}x{:.0} at {:.0},{:.0}, on the screen: {on_screen}; the window says {:.0}x{:.0}, minimised {now}",
                    rect.size.width,
                    rect.size.height,
                    rect.origin.x,
                    rect.origin.y,
                    own.width,
                    own.height
                );
                if line != last_line {
                    trace(&line);
                    last_line = line;
                }
                if env::var_os("S3_STRIP_RAW").is_none() {
                    now |=
                        rect.size.width < own.width * 0.95 || rect.size.height < own.height * 0.95;
                }
            }
            if for_minimised.minimised.swap(now, Ordering::Relaxed) != now {
                trace(&format!("the window says: minimised = {now}"));
            }
            thread::sleep(Duration::from_millis(15));
        }
    });
    trace(&format!(
        "found the window id; window {:?}, screen {:?}",
        window.inner_size().unwrap(),
        window.current_monitor().unwrap().map(|m| *m.size())
    ));
    let capture = capture::start(crate_name, id, shared.clone());
    let deadline = Instant::now() + Duration::from_secs(5);
    while shared.latest.get().0 == 0 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    trace(&format!("{} pictures so far", shared.latest.get().0));
    window.eval("window.frameTimes = []").unwrap();

    let recorder = {
        let (shared, out, encoder) = (shared.clone(), out.clone(), encoder.clone());
        let (ffmpeg, kill) = (
            PathBuf::from(ffmpeg),
            (scenario == "kill").then_some(Duration::from_secs(8)),
        );
        thread::spawn(move || record::record(&shared, &ffmpeg, &encoder, &out, kill))
    };
    let start = Instant::now();
    let steps = if scenario == "edge" {
        edge_cases(app, window, start)
    } else if scenario == "second" {
        second_test(app, window, start)
    } else if scenario == "strip" {
        strip_test(window, start)
    } else {
        let end = Duration::from_secs(seconds.parse().unwrap());
        while start.elapsed() < end && !shared.stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(50));
        }
        Vec::new()
    };
    trace("asking the page for its report");
    window.eval("window.report()").unwrap();
    shared.stop.store(true, Ordering::Relaxed);
    trace("waiting for the recorder");
    let mut result = recorder.join().expect("recorder");
    trace("waiting for the capture");
    capture.join().expect("capture");
    trace("done");
    result["crate"] = json!(crate_name);
    result["encoder"] = json!(encoder);
    result["steps"] = json!(steps);
    result["refused"] = json!(shared.refused.load(Ordering::Relaxed));
    result["notes"] = json!(*shared.notes.lock().unwrap());
    fs::write(out.join("result.json"), result.to_string()).unwrap();
    thread::sleep(Duration::from_millis(500));
    app.exit(0);
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let out = std::path::absolute(args.first().expect("an output folder")).unwrap();
    fs::create_dir_all(&out).unwrap();
    let edge = args.get(4).is_some_and(|scenario| scenario == "edge");
    let second = args
        .get(4)
        .is_some_and(|scenario| scenario == "second" || scenario == "strip");

    let _ = TRACE.set((out.join("trace.txt"), Instant::now()));
    let trouble = out.join("trouble.txt");
    let for_panic = trouble.clone();
    std::panic::set_hook(Box::new(move |info| {
        let _ = fs::write(&for_panic, info.to_string());
        process::exit(3);
    }));
    let seconds: u64 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(0);
    // Never leave a window behind if something gets stuck.
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(match (edge, second) {
            (true, _) => 110,
            (_, true) => 200,
            _ => seconds + 65,
        }));
        let _ = fs::write(trouble, "did not finish in time");
        process::exit(2);
    });

    let profile = out.join("profile");
    tauri::Builder::default()
        .manage(OutDir(out.clone()))
        .invoke_handler(tauri::generate_handler![save])
        .setup(move |app| {
            let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Hobha recording test (closes by itself)")
                // The second test has the title bar and the shadow of the real Hobha.
                .decorations(second)
                .shadow(second)
                .inner_size(1280.0, 800.0)
                .initialization_script(if env::var_os("S3_LIGHT").is_some() {
                    "window.light = true"
                } else {
                    ""
                })
                // Keep the page moving while another window covers it (macOS pauses it).
                .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled)
                .data_directory(profile);
            let window = builder.build()?;
            #[cfg(target_os = "macos")]
            if second {
                let change = env::var_os("S3_USUAL_OCCLUSION").is_none();
                keep_drawing_while_covered(&window, change);
            }
            if second {
                window.set_position(PhysicalPosition::new(120, 120))?;
            } else if edge {
                window.set_size(PhysicalSize::new(1280, 720))?;
                window.set_position(PhysicalPosition::new(60, 60))?;
            } else {
                window.set_fullscreen(true)?;
            }
            window.set_focus()?;
            let app = app.app_handle().clone();
            thread::spawn(move || test(&app, &window, out, &args[1..]));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("run the app");
}
