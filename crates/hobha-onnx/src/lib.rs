//! What all models that run on this computer need: the checked download, ONNX Runtime, and a process of their own.
//! Each model has its own crate, which says in its own words what went wrong.

mod files;
mod helper;

use std::path::Path;

use ort::environment::EnvironmentBuilder;

pub use files::{DownloadError, ModelFile, Source};
pub use helper::{Helper, say};

/// Finds ONNX Runtime. `folder` matters only on Windows, where it is a file next to Hobha.
#[cfg(not(windows))]
pub fn load(_: &Path) -> Result<EnvironmentBuilder, String> {
    // The one for Windows can tell Windows how it is used, unless it is told not to.
    Ok(ort::init().with_telemetry(false))
}

/// Finds ONNX Runtime in this folder.
#[cfg(windows)]
pub fn load(folder: &Path) -> Result<EnvironmentBuilder, String> {
    // Windows does not look for these in the folder of the file that needs them. Once they are loaded, it
    // finds them. If one is missing here, the computer may have its own.
    for needed in ["vcruntime140", "vcruntime140_1", "msvcp140", "msvcp140_1"] {
        let _ = ort::util::preload_dylib(folder.join(needed).with_extension("dll"));
    }
    let found = ort::init_from(folder.join("onnxruntime.dll"));
    // It can tell Windows how it is used, unless it is told not to.
    Ok(found
        .map_err(|error| error.to_string())?
        .with_telemetry(false))
}

/// Half of the processor stays free for everything else.
#[must_use]
pub fn usual_threads() -> usize {
    std::thread::available_parallelism().map_or(1, |all| (all.get() / 2).clamp(1, 6))
}
