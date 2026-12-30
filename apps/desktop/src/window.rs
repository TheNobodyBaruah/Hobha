//! The window, and what a recording has to know about it (REC-01).

use std::sync::Arc;

use hobha_app::AppWindow;
use tauri::utils::config::BackgroundThrottlingPolicy;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::{ORIGIN, WINDOW};

/// Opens it, and tells `recorded` which window it is and how large.
pub fn open(app: &AppHandle, recorded: Arc<AppWindow>) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::default())
        .title("Hobha")
        .inner_size(1280.0, 800.0)
        .min_inner_size(800.0, 500.0)
        // While another app is in front of it, a recording needs the page to go on.
        .background_throttling(BackgroundThrottlingPolicy::Disabled)
        // The window never shows anything but our own page (SEC-07).
        .on_navigation(|url| {
            url.as_str()
                .strip_prefix(ORIGIN)
                .is_some_and(|rest| rest.starts_with('/'))
        })
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()?;
    #[cfg(target_os = "macos")]
    mac::keep_drawing_while_covered(&window);

    // Without this, only recording does not work. It says so when the user tries it.
    if let (Some(id), Ok(size), Ok(scale)) =
        (number(&window), window.outer_size(), window.scale_factor())
    {
        recorded.opened(id, size.into(), scale);
    }
    let same = window.clone();
    window.on_window_event(move |event| {
        let is_away = match event {
            // A minimised window has the size 0 here on Windows, but not when it is asked.
            WindowEvent::Resized(size) => size.width == 0 || size.height == 0,
            WindowEvent::ScaleFactorChanged { .. } => false,
            _ => return,
        };
        if let (Ok(size), Ok(scale)) = (same.outer_size(), same.scale_factor()) {
            recorded.resized(if is_away { (0, 0) } else { size.into() }, scale);
        }
    });
    Ok(())
}

/// The number that the system has for the window.
#[cfg(windows)]
fn number(window: &tauri::WebviewWindow) -> Option<isize> {
    window.hwnd().ok().map(|handle| handle.0 as isize)
}

#[cfg(target_os = "macos")]
use mac::number;

/// Hobha cannot record there yet.
#[cfg(not(any(windows, target_os = "macos")))]
fn number(_: &tauri::WebviewWindow) -> Option<isize> {
    None
}

#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "these are objects of the system, and Rust cannot know how long they live"
)]
mod mac {
    use objc2::runtime::AnyObject;
    use objc2::{msg_send, sel};
    use tauri::WebviewWindow;

    pub fn number(window: &WebviewWindow) -> Option<isize> {
        let window = window.ns_window().ok()?.cast::<AnyObject>();
        // SAFETY: Tauri gives us its NSWindow, on the main thread, and it lives as long as `window`.
        let number: isize = unsafe { msg_send![window.as_ref()?, windowNumber] };
        (number > 0).then_some(number)
    }

    /// WebKit stops a page that it believes to be covered. This asks it not to look. Apple does not document it and can take
    /// it away, so the web view is asked first whether it knows it. Tried on 2026-12-30.
    pub fn keep_drawing_while_covered(window: &WebviewWindow) {
        let asked = window.with_webview(|webview| {
            let view = webview.inner().cast::<AnyObject>();
            // SAFETY: Tauri gives us its WKWebView here, on the main thread, and it lives as long as the window.
            unsafe {
                let Some(view) = view.as_ref() else {
                    return;
                };
                let knows_it: bool =
                    msg_send![view, respondsToSelector: sel!(_setWindowOcclusionDetectionEnabled:)];
                if knows_it {
                    let _: () = msg_send![view, _setWindowOcclusionDetectionEnabled: false];
                }
            }
        });
        if let Err(error) = asked {
            eprintln!("A covered window may stand still in a recording: {error}");
        }
    }
}
