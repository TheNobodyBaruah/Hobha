use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use hobha_store::Secrets;

/// Stands in for the keychain.
#[derive(Default)]
pub struct Notebook {
    pub saved: Mutex<HashMap<String, String>>,
    pub broken: AtomicBool,
    /// Like a keychain that asks the user to unlock it, and gets no answer for 3 seconds.
    pub waits: AtomicBool,
}

impl Notebook {
    fn open(&self) -> Result<(), String> {
        if self.waits.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_secs(3));
        }
        if self.broken.load(Ordering::Relaxed) {
            return Err("it is locked".into());
        }
        Ok(())
    }
}

impl Secrets for Notebook {
    fn read(&self, name: &str) -> Result<Option<String>, String> {
        self.open()?;
        Ok(self.saved.lock().unwrap().get(name).cloned())
    }

    fn save(&self, name: &str, secret: &str) -> Result<(), String> {
        self.open()?;
        let mut saved = self.saved.lock().unwrap();
        saved.insert(name.into(), secret.into());
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), String> {
        self.open()?;
        self.saved.lock().unwrap().remove(name);
        Ok(())
    }
}
