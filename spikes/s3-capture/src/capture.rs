//! Three ways to capture one window. Each keeps putting the newest picture in a `Latest`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Four bytes per pixel: blue, green, red, unused.
    pub bgra: Vec<u8>,
}

#[derive(Default)]
pub struct Latest {
    picture: Mutex<(u64, Option<Arc<Picture>>)>,
}

impl Latest {
    pub fn put(&self, picture: Picture) {
        let mut slot = self.picture.lock().unwrap();
        slot.0 += 1;
        slot.1 = Some(Arc::new(picture));
    }

    /// The number of pictures so far, and the newest.
    pub fn get(&self) -> (u64, Option<Arc<Picture>>) {
        let slot = self.picture.lock().unwrap();
        (slot.0, slot.1.clone())
    }
}

pub struct Shared {
    pub latest: Latest,
    pub stop: AtomicBool,
    /// Set when the window has a new size.
    pub resized: AtomicBool,
    pub notes: Mutex<Vec<String>>,
}

impl Shared {
    pub fn note(&self, text: impl Into<String>) {
        self.notes.lock().unwrap().push(text.into());
    }
}

/// `window` is the system's own id for the window to capture.
pub fn start(crate_name: &str, window: isize, shared: Arc<Shared>) -> JoinHandle<()> {
    let run: fn(isize, &Arc<Shared>) -> Result<(), String> = match crate_name {
        "pinray" => |window, shared| pinray(window, shared, false),
        "pinray-restart" => |window, shared| {
            // A minimised window can end the capture, so try again until told to stop.
            while let Err(error) = pinray(window, shared, true) {
                shared.note(format!("capture restarted: {error}"));
                thread::sleep(Duration::from_millis(250));
                if shared.stop.load(Ordering::Relaxed) {
                    break;
                }
            }
            Ok(())
        },
        #[cfg(windows)]
        "windows-capture" => windows_capture::run,
        #[cfg(windows)]
        "xcap" => xcap,
        _ => panic!("unknown capture crate {crate_name}"),
    };
    thread::spawn(move || {
        if let Err(error) = run(window, &shared) {
            shared.note(format!("capture failed: {error}"));
        }
    })
}

fn pinray(window: isize, shared: &Arc<Shared>, restart_on_resize: bool) -> Result<(), String> {
    use pinray::*;
    let backend = if cfg!(windows) {
        BackendPreference::WindowsWgc
    } else if cfg!(target_os = "macos") {
        BackendPreference::MacScreenCaptureKit
    } else {
        BackendPreference::LinuxX11
    };
    let id = if cfg!(target_os = "macos") {
        window.to_string()
    } else {
        format!("window:{window}")
    };
    let mut last_size = (0, 0);
    while !shared.stop.load(Ordering::Relaxed) {
        let mut session = CaptureSession::builder()
            .backend_preference(backend)
            .video_target(VideoCaptureTarget::Window(SourceId::new(&id)))
            .pixel_format(PixelFormat::Bgra8888)
            .frame_rate(Some(60))
            .build()
            .map_err(|e| e.to_string())?;
        shared.note(format!("backend {:?}", session.backend_info().kind));
        session.start().map_err(|e| e.to_string())?;
        while !shared.stop.load(Ordering::Relaxed) {
            if restart_on_resize && shared.resized.swap(false, Ordering::Relaxed) {
                break;
            }
            match session.next_event(Some(Duration::from_millis(100))) {
                Ok(CaptureEvent::Video(frame)) => {
                    let bgra = frame.to_tight_bytes().ok_or("frame is not in memory")?;
                    let (width, height) = (frame.width as usize, frame.height as usize);
                    if last_size != (width, height) {
                        last_size = (width, height);
                        crate::trace(&format!("pictures are now {width}x{height}"));
                    }
                    shared.latest.put(Picture {
                        width,
                        height,
                        bgra,
                    });
                }
                Ok(CaptureEvent::End) => return Err("the capture ended".into()),
                Ok(_) | Err(PinrayError::Timeout(_)) => {} // a still window sends nothing
                Err(error) => return Err(error.to_string()),
            }
        }
        session.stop().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(windows)]
fn xcap(window: isize, shared: &Arc<Shared>) -> Result<(), String> {
    let windows = ::xcap::Window::all().map_err(|e| e.to_string())?;
    let window = windows
        .into_iter()
        .find(|w| w.id().is_ok_and(|id| id == window as u32))
        .ok_or("window not found")?;
    while !shared.stop.load(Ordering::Relaxed) {
        let image = window.capture_image().map_err(|e| e.to_string())?;
        let (width, height) = (image.width() as usize, image.height() as usize);
        let mut bgra = image.into_raw();
        bgra.chunks_exact_mut(4).for_each(|pixel| pixel.swap(0, 2));
        shared.latest.put(Picture {
            width,
            height,
            bgra,
        });
    }
    Ok(())
}

#[cfg(windows)]
mod windows_capture {
    use super::*;
    use ::windows_capture::capture::{Context, GraphicsCaptureApiHandler};
    use ::windows_capture::frame::Frame;
    use ::windows_capture::graphics_capture_api::InternalCaptureControl;
    use ::windows_capture::settings::*;
    use ::windows_capture::window::Window;

    struct Handler(Arc<Shared>);

    impl GraphicsCaptureApiHandler for Handler {
        type Flags = Arc<Shared>;
        type Error = Box<dyn std::error::Error + Send + Sync>;

        fn new(context: Context<Self::Flags>) -> Result<Self, Self::Error> {
            Ok(Self(context.flags))
        }

        fn on_frame_arrived(
            &mut self,
            frame: &mut Frame,
            _control: InternalCaptureControl,
        ) -> Result<(), Self::Error> {
            let (width, height) = (frame.width() as usize, frame.height() as usize);
            let buffer = frame.buffer()?;
            let mut bgra = Vec::new();
            if buffer.has_padding() {
                let _ = buffer.as_nopadding_buffer(&mut bgra);
            } else {
                let mut buffer = buffer;
                bgra = buffer.as_raw_buffer().to_vec();
            }
            bgra.truncate(width * height * 4);
            self.0.latest.put(Picture {
                width,
                height,
                bgra,
            });
            Ok(())
        }
    }

    pub fn run(window: isize, shared: &Arc<Shared>) -> Result<(), String> {
        let settings = Settings::new(
            Window::from_raw_hwnd(window as *mut _),
            CursorCaptureSettings::WithCursor,
            DrawBorderSettings::WithoutBorder,
            SecondaryWindowSettings::Default,
            MinimumUpdateIntervalSettings::Default,
            DirtyRegionSettings::Default,
            ColorFormat::Bgra8,
            shared.clone(),
        );
        // `start_free_threaded` needs a value it can move to its thread, which a window id is not.
        let control = Handler::start_free_threaded(settings).map_err(|e| e.to_string())?;
        while !shared.stop.load(Ordering::Relaxed) && !control.is_finished() {
            thread::sleep(Duration::from_millis(20));
        }
        control.stop().map_err(|e| e.to_string())
    }
}
