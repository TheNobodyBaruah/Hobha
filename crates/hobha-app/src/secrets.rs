use std::sync::Arc;

use keyring::{Entry, Error};
use tokio::task::spawn_blocking;
use uuid::Uuid;

use crate::Failure;

/// The name of Hobha's entries in the keychain. Changing it would lock everyone out of their database.
const SERVICE: &str = "Hobha";
const DATABASE_PASSWORD: &str = "database-password";

/// A place for passwords and keys (SEC-01). The app uses [`Keychain`]; tests use one in memory, so that
/// they never touch the keychain of the person who runs them.
pub trait Secrets: Send + Sync {
    /// `None` means that nothing was saved under this name. Every other problem is an error.
    fn read(&self, name: &str) -> Result<Option<String>, String>;
    fn save(&self, name: &str, secret: &str) -> Result<(), String>;
}

/// The operating system's own: Credential Manager on Windows, Keychain on macOS, Secret Service on Linux.
pub struct Keychain;

impl Secrets for Keychain {
    fn read(&self, name: &str) -> Result<Option<String>, String> {
        match entry(name)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(text(&error)),
        }
    }

    fn save(&self, name: &str, secret: &str) -> Result<(), String> {
        entry(name)?
            .set_password(secret)
            .map_err(|error| text(&error))
    }
}

fn entry(name: &str) -> Result<Entry, String> {
    if let Err(error) = Entry::store_status() {
        return Err(text(error));
    }
    Entry::new(SERVICE, name).map_err(|error| text(&error))
}

/// Two of the errors carry the secret itself in their `Debug` form, so only `Display` is used.
fn text(error: &Error) -> String {
    error.to_string()
}

/// The password of Hobha's own database. It is saved before the database is made, because a database
/// without its password is lost.
pub(crate) async fn database_password(
    secrets: Arc<dyn Secrets>,
    has_database: bool,
) -> Result<String, Failure> {
    // The keychain may ask the user for permission, and this thread then waits for the answer.
    let work = move || match secrets.read(DATABASE_PASSWORD)? {
        Some(password) => Ok(Some(password)),
        None if has_database => Ok(None),
        None => {
            let password = Uuid::new_v4().simple().to_string();
            secrets.save(DATABASE_PASSWORD, &password)?;
            Ok(Some(password))
        }
    };
    match spawn_blocking(work).await {
        Ok(Ok(Some(password))) => Ok(password),
        Ok(Ok(None)) => Err(Failure::PasswordLost),
        Ok(Err(problem)) => Err(Failure::Keychain(problem)),
        Err(panic) => Err(Failure::Keychain(panic.to_string())),
    }
}
