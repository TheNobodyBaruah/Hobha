//! How a server is reached.

use std::fmt;

use url::{Host, Url};

/// It holds secrets, so `Debug` leaves them out (SEC-01).
#[derive(Clone, PartialEq, Eq)]
pub enum Connection {
    Local(Program),
    Remote {
        address: String,
        /// Sent only to this address.
        token: Option<String>,
    },
}

/// A program that Hobha starts. It can do everything that the user can do.
#[derive(Clone, PartialEq, Eq)]
pub struct Program {
    /// A name, such as `npx`, or a whole path.
    pub program: String,
    /// Each one by itself. No shell reads them, so nothing in them has a special meaning.
    pub arguments: Vec<String>,
    /// What the program finds in its environment, such as a key, beside a few usual things.
    pub variables: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BadConnection {
    #[error("this is not an address such as https://example.com/mcp")]
    Address,
    #[error("the address is not encrypted, so others could read the token")]
    NotEncrypted,
    #[error("the program is missing")]
    Program,
    #[error(
        "a variable needs a name of letters, digits and _, and each name can be there only once"
    )]
    Variable,
}

impl fmt::Debug for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Connection::Local(program) => {
                let names = program.variables.iter().map(|(name, _)| name);
                f.debug_struct("Local")
                    .field("program", &program.program)
                    .field("arguments", &program.arguments)
                    .field("variables", &names.collect::<Vec<_>>())
                    .finish()
            }
            Connection::Remote { address, token } => f
                .debug_struct("Remote")
                .field("address", address)
                .field("has_token", &token.is_some())
                .finish(),
        }
    }
}

impl Connection {
    /// Could it work at all? This starts nothing and asks nobody.
    pub fn check(&self) -> Result<(), BadConnection> {
        match self {
            Connection::Local(program) => program.check(),
            Connection::Remote { address, token } => {
                let url = Url::parse(address).map_err(|_| BadConnection::Address)?;
                let no_password = url.username().is_empty() && url.password().is_none();
                if !matches!(url.scheme(), "http" | "https") || !url.has_host() || !no_password {
                    return Err(BadConnection::Address);
                }
                if token.is_some() && !is_private_enough(&url) {
                    return Err(BadConnection::NotEncrypted);
                }
                Ok(())
            }
        }
    }

    /// Everything in it that nobody may see. A very short value, such as `1`, is no secret, and would stand in
    /// every other word.
    pub(crate) fn secrets(&self) -> Secrets {
        let all: Vec<&String> = match self {
            Connection::Local(program) => {
                program.variables.iter().map(|(_, value)| value).collect()
            }
            Connection::Remote { token, .. } => token.iter().collect(),
        };
        let long = all.into_iter().filter(|one| one.len() >= SHORTEST);
        let mut secrets: Vec<String> = long.cloned().collect();
        // The longest first, because a short one could be a part of it.
        secrets.sort_by_key(|secret| std::cmp::Reverse(secret.len()));
        Secrets(secrets)
    }
}

const SHORTEST: usize = 6;

/// To hide them in what a server says: it may repeat a key (SEC-01).
pub(crate) struct Secrets(Vec<String>);

impl Secrets {
    pub fn are_in(&self, words: &str) -> bool {
        self.0.iter().any(|secret| words.contains(secret))
    }

    pub fn hide(&self, mut words: String) -> String {
        for secret in &self.0 {
            words = words.replace(secret, "•••");
        }
        words
    }
}

impl Program {
    fn check(&self) -> Result<(), BadConnection> {
        // An operating system takes an invisible zero as the end.
        let has_zero = |text: &String| text.contains('\0');
        if self.program.trim().is_empty()
            || has_zero(&self.program)
            || self.arguments.iter().any(has_zero)
        {
            return Err(BadConnection::Program);
        }
        let mut names = Vec::new();
        for (name, value) in &self.variables {
            let letters = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
            let begins_well = !name.starts_with(|first: char| first.is_ascii_digit());
            // For Windows, `KEY` and `key` are the same.
            let same = name.to_ascii_uppercase();
            if name.is_empty()
                || !begins_well
                || !name.chars().all(letters)
                || has_zero(value)
                || names.contains(&same)
            {
                return Err(BadConnection::Variable);
            }
            names.push(same);
        }
        Ok(())
    }
}

/// Can nobody on the way read what is sent there?
#[must_use]
pub fn is_private_enough(url: &Url) -> bool {
    url.scheme() == "https"
        || match url.host() {
            Some(Host::Domain(name)) => name == "localhost",
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            None => false,
        }
}
