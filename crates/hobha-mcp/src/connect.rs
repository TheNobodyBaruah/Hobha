//! Opens a connection to a server, and says what is wrong if that does not work.

use std::error::Error;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use reqwest::redirect;
use rmcp::model::{ClientCapabilities, Implementation, InitializeRequestParams, ProtocolVersion};
use rmcp::service::{
    ClientInitializeError, ClientLifecycleMode, ClientServiceExt, NotificationContext,
    RunningService,
};
use rmcp::transport::child_process::process_wrap::tokio::CommandWrap;
use rmcp::transport::streamable_http_client::{
    AuthRequiredError, HttpStatusError, InsufficientScopeError,
    StreamableHttpClientTransportConfig, StreamableHttpError,
};
use rmcp::transport::{StreamableHttpClientTransport, TokioChildProcess, which_command};
use rmcp::{ClientHandler, RoleClient};
use tokio::io::AsyncReadExt;
use tokio::process::ChildStderr;
use tokio::task::JoinHandle;
use tokio::time::timeout;

use crate::connection::Secrets;
use crate::{Connection, Program};

/// The first start of a program may download it.
const START: Duration = Duration::from_secs(60);
const REACH: Duration = Duration::from_secs(10);
/// The longest message of a server, in bytes. A model could not read a tenth of it.
const LONGEST: usize = 4 * 1024 * 1024;
/// How much of what a program complains about is kept, in bytes.
const COMPLAINTS: usize = 2_000;

/// What a program gets of Hobha's own environment. Everything else could be private.
const USUAL: [&str; 28] = [
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "TERM",
    "LANG",
    "LC_ALL",
    "TMPDIR",
    // Only Windows has these. Without some of them, hardly any program starts there.
    "APPDATA",
    "LOCALAPPDATA",
    "PROGRAMDATA",
    "PROGRAMFILES",
    "PROGRAMFILES(X86)",
    "USERPROFILE",
    "USERNAME",
    "HOMEDRIVE",
    "HOMEPATH",
    "SYSTEMDRIVE",
    "SYSTEMROOT",
    "WINDIR",
    "COMSPEC",
    "PATHEXT",
    "TEMP",
    "TMP",
    "OS",
    "PROCESSOR_ARCHITECTURE",
    "NUMBER_OF_PROCESSORS",
];

/// Why there is no connection. The words are for the user. They never have a secret in them, but some repeat what
/// the server said, so they are not for models.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum McpError {
    #[error("Hobha did not find this program. Is it installed? If it is, enter its whole path.")]
    NoProgram,
    #[error("The program could not be started: {0}")]
    NotStarted(String),
    #[error("The program ended or did not answer as an MCP server does. {0}")]
    NoServer(String),
    #[error("The server did not answer within {} seconds.", .0.as_secs())]
    TooSlow(Duration),
    #[error("The server asks for a token, or refuses this one.")]
    NotAllowed,
    #[error("The server could not be reached. {0}")]
    Unreachable(String),
    /// The keychain did not open, for example.
    #[error("{0}")]
    NotReady(String),
}

/// What Hobha is for a server. It offers nothing: a server cannot ask for a model, for files or for the user.
pub(crate) struct Me {
    changed: Arc<AtomicBool>,
}

impl ClientHandler for Me {
    fn get_info(&self) -> InitializeRequestParams {
        let me = Implementation::new("Hobha", env!("CARGO_PKG_VERSION"));
        InitializeRequestParams::new(ClientCapabilities::default(), me)
    }

    async fn on_tool_list_changed(&self, _: NotificationContext<RoleClient>) {
        self.changed.store(true, Ordering::Relaxed);
    }
}

/// A connection that was opened.
pub(crate) struct Open {
    pub client: RunningService<RoleClient, Me>,
    /// The server has said that its tools are not the same any more.
    pub changed: Arc<AtomicBool>,
    pub secrets: Secrets,
}

pub(crate) async fn connect(connection: &Connection) -> Result<Open, McpError> {
    let changed = Arc::new(AtomicBool::new(false));
    let me = Me {
        changed: changed.clone(),
    };
    // The newest way to say hello, and the older one if the server does not know it.
    let hello = ClientLifecycleMode::Auto {
        preferred_versions: vec![ProtocolVersion::V_2026_07_28],
        legacy_version: None,
    };
    let result = match connection {
        Connection::Local(program) => {
            let (transport, stderr) = start(program)?;
            let complaints = Complaints::listen(stderr);
            let greeting = me.serve_with_lifecycle(transport, hello);
            match timeout(START, greeting).await {
                Ok(Ok(client)) => Ok(client),
                Ok(Err(_)) => Err(McpError::NoServer(complaints.words().await)),
                Err(_) => Err(McpError::TooSlow(START)),
            }
        }
        Connection::Remote { address, token } => {
            let transport = reach(address, token.as_deref())?;
            let greeting = me.serve_with_lifecycle(transport, hello);
            match timeout(START, greeting).await {
                Ok(Ok(client)) => Ok(client),
                Ok(Err(error)) => Err(why_unreachable(&error)),
                Err(_) => Err(McpError::TooSlow(START)),
            }
        }
    };
    let secrets = connection.secrets();
    let client = result.map_err(|error| without_secrets(error, &secrets))?;
    Ok(Open {
        client,
        changed,
        secrets,
    })
}

fn start(program: &Program) -> Result<(TokioChildProcess, Option<ChildStderr>), McpError> {
    // Looks it up as a terminal does, because on Windows `npx` is really `npx.cmd`.
    let mut command = which_command(&program.program).map_err(|_| McpError::NoProgram)?;
    let usual = std::env::vars_os().filter(|(name, _)| {
        let name = name.to_string_lossy();
        USUAL.iter().any(|usual| name.eq_ignore_ascii_case(usual))
    });
    let usual: Vec<_> = usual.collect();
    command.args(&program.arguments).env_clear().envs(usual);
    command.envs(program.variables.iter().map(|(name, value)| (name, value)));
    // Not in Hobha's own folder.
    if let Some(home) = std::env::home_dir().filter(|home| home.is_dir()) {
        command.current_dir(home);
    }
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut command = CommandWrap::from(command);
    #[cfg(windows)]
    {
        use rmcp::transport::child_process::process_wrap::tokio::CreationFlags;
        command.wrap(CreationFlags(0x0800_0000)); // no black window
    }
    // When it ends, everything that it has started ends too.
    TokioChildProcess::builder(command)
        .stderr(Stdio::piped())
        .max_line_length(LONGEST)
        .spawn()
        .map_err(|error| McpError::NotStarted(error.kind().to_string()))
}

fn reach(
    address: &str,
    token: Option<&str>,
) -> Result<StreamableHttpClientTransport<reqwest::Client>, McpError> {
    // Without encryption, a proxy could read the token. It could not reach a server at home either.
    let is_encrypted = reqwest::Url::parse(address).is_ok_and(|url| url.scheme() == "https");
    let mut client = reqwest::Client::builder()
        // The user has confirmed this address and no other one. The token would go along, too.
        .redirect(redirect::Policy::none())
        .referer(false)
        .connect_timeout(REACH)
        .pool_max_idle_per_host(0);
    if !is_encrypted {
        client = client.no_proxy();
    }
    let client = client
        .build()
        .map_err(|_| McpError::Unreachable(String::new()))?;
    let mut config = StreamableHttpClientTransportConfig::with_uri(address);
    config.auth_header = token.map(Into::into);
    config.max_json_response_size = LONGEST;
    config.max_sse_event_size = LONGEST;
    Ok(StreamableHttpClientTransport::with_client(client, config))
}

fn why_unreachable(error: &ClientInitializeError) -> McpError {
    match error {
        ClientInitializeError::LegacyFallbackFailed { fallback, .. } => why_unreachable(fallback),
        ClientInitializeError::TransportError { error, .. } => {
            let mut inner: Option<&(dyn Error + 'static)> = Some(error.error.as_ref());
            while let Some(error) = inner {
                let status = status_of(error);
                if error.is::<AuthRequiredError>()
                    || error.is::<InsufficientScopeError>()
                    || matches!(status, Some(401 | 403))
                {
                    return McpError::NotAllowed;
                }
                if let Some(status) = status {
                    return McpError::Unreachable(format!("It answered with error {status}."));
                }
                inner = error.source();
            }
            McpError::Unreachable(String::new())
        }
        _ => McpError::NoServer(String::new()),
    }
}

fn status_of(error: &(dyn Error + 'static)) -> Option<u16> {
    if let Some(error) = error.downcast_ref::<HttpStatusError>() {
        return Some(error.status);
    }
    // For most errors, rmcp only says it in words: "HTTP 404 Not Found: …".
    match error.downcast_ref::<StreamableHttpError<reqwest::Error>>()? {
        StreamableHttpError::UnexpectedServerResponse(words) => {
            words.strip_prefix("HTTP ")?.get(..3)?.parse().ok()
        }
        _ => None,
    }
}

/// The last things that a program wrote for people to read.
struct Complaints {
    last: Arc<Mutex<Vec<u8>>>,
    reading: JoinHandle<()>,
}

impl Complaints {
    /// Goes on reading as long as the program runs. Otherwise it would get stuck once nobody takes its words.
    fn listen(stderr: Option<ChildStderr>) -> Complaints {
        let last = Arc::new(Mutex::new(Vec::new()));
        let kept = last.clone();
        let reading = tokio::spawn(async move {
            let Some(mut stderr) = stderr else { return };
            let mut some = [0; 1024];
            while let Ok(read @ 1..) = stderr.read(&mut some).await {
                let mut kept = kept.lock().unwrap();
                kept.extend_from_slice(&some[..read]);
                let too_much = kept.len().saturating_sub(COMPLAINTS);
                kept.drain(..too_much);
            }
        });
        Complaints { last, reading }
    }

    async fn words(self) -> String {
        // It has ended, but its last words may still be on their way.
        let _ = timeout(Duration::from_millis(500), self.reading).await;
        let last = self.last.lock().unwrap();
        let words = String::from_utf8_lossy(&last).trim().to_owned();
        if words.is_empty() {
            return words;
        }
        format!("It said:\n{words}")
    }
}

fn without_secrets(error: McpError, secrets: &Secrets) -> McpError {
    match error {
        McpError::NoServer(words) => McpError::NoServer(secrets.hide(words)),
        other => other,
    }
}
