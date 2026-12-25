/// A place for passwords and keys (SEC-01). The app uses the operating system's keychain; tests use one
/// in memory, so that they never touch the keychain of the person who runs them.
///
/// Each of these may wait until the user unlocks the keychain, so never call them from async code
/// directly.
pub trait Secrets: Send + Sync {
    /// `None` means that nothing was saved under this name. Every other problem is an error.
    fn read(&self, name: &str) -> Result<Option<String>, String>;
    fn save(&self, name: &str, secret: &str) -> Result<(), String>;
    /// Deleting one that is not there is fine.
    fn delete(&self, name: &str) -> Result<(), String>;
}
