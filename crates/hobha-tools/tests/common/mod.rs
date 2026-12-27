#![allow(dead_code)] // each test file uses only some of them

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, process};

use hobha_tools::{Answer, GrantPolicy, Granted, Mode, Output, Tool, ToolError};
use serde_json::Value;

/// A folder that goes away with this value.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new() -> Folder {
        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("hobha-tools-{}-{number}", process::id());
        let folder = env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn granted(tool: &str, input: Value) -> Granted {
    let mut policy = GrantPolicy::default();
    policy.set(1, tool, Mode::Allow);
    match policy.check(&1, tool, input) {
        Answer::Granted(granted) => granted,
        other => panic!("{other:?}"),
    }
}

/// Uses a tool that is allowed.
pub async fn call(tool: &dyn Tool, input: Value) -> Result<Output, ToolError> {
    tool.call(granted(&tool.about().name, input)).await
}
