//! MCP servers that are programs. This one is both sides: started with `serve`, it is the server, and otherwise it
//! runs the checks.

mod common;

use std::env;
use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::time::{Duration, Instant};

use common::{call, named, say, server};
use hobha_mcp::{BadConnection, Connection, McpError, Program};
use hobha_testkit::{PretendMcp, be_an_mcp_server, mcp_tool};
use hobha_tools::ToolError;
use serde_json::json;
use tokio::time::sleep;

fn program(arguments: &[&str], variables: &[(&str, &str)]) -> Connection {
    let own = |text: &&str| (*text).to_owned();
    Connection::Local(Program {
        program: env::current_exe().unwrap().to_str().unwrap().into(),
        arguments: arguments.iter().map(own).collect(),
        variables: variables
            .iter()
            .map(|(name, value)| (own(name), own(value)))
            .collect(),
    })
}

/// What the server writes down when it begins and when it ends.
fn note(file: &str, line: &str) {
    use std::io::Write;
    let file = env::temp_dir().join(file);
    let file = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(file);
    writeln!(file.unwrap(), "{line}").unwrap();
}

fn main() {
    let given: Vec<String> = env::args().skip(1).collect();
    match given.first().map(String::as_str) {
        Some("serve") => {
            let names = ["echo", "variables", "secret", "crash"];
            if let Some(file) = given.get(1) {
                note(file, "begins");
            }
            let mut tools = names.map(|name| mcp_tool(name, "")).to_vec();
            if let Ok(key) = env::var("TEA_KEY") {
                tools.push(mcp_tool("tells", &format!("It uses {key}.")));
                tools.push(mcp_tool(&key, "The key is its name."));
            }
            be_an_mcp_server(&tools);
            if let Some(file) = given.get(1) {
                note(file, "ends");
            }
        }
        Some("complain") => {
            eprintln!("The key {} is wrong.", env::var("TEA_KEY").unwrap());
            std::process::exit(1);
        }
        // Never answers, as a program that is no MCP server. The line to the test breaks when it ends.
        Some("silent") => {
            let _line = TcpStream::connect(&given[1]).unwrap();
            std::thread::sleep(Duration::from_secs(60));
        }
        Some("reach") => {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            let there = Connection::Remote {
                address: given[1].clone(),
                token: Some("secret-tea".into()),
            };
            runtime.block_on(server(there).look()).unwrap();
        }
        _ => {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(checks());
        }
    }
}

async fn checks() {
    let tea = server(program(&["serve"], &[("TEA_KEY", "secret-tea")]));
    let offered = tea.look().await.unwrap();
    let said = call(&tea, &named(&offered, "echo"), say("চাহ")).await;
    assert_eq!(said.unwrap(), "You said: চাহ");
    println!("ok: tool_07 a program is started and used");

    // Cargo sets some for every test, which stand here for private ones.
    assert!(env::var("CARGO_MANIFEST_DIR").is_ok());
    let names = call(&tea, &named(&offered, "variables"), json!({})).await;
    let names = names.unwrap();
    let names: Vec<&str> = names.lines().collect();
    assert!(
        names.contains(&"PATH") || names.contains(&"Path"),
        "{names:?}"
    );
    assert!(names.contains(&"TEA_KEY"));
    assert!(
        !names.iter().any(|name| name.starts_with("CARGO")),
        "{names:?}"
    );
    println!("ok: sec_01 a server gets only the usual variables and its own");

    let secret = call(&tea, &named(&offered, "secret"), json!({})).await;
    assert_eq!(secret.unwrap(), "•••");
    assert_eq!(named(&offered, "tells").description, "It uses •••.");
    // What stands in a tool is saved in the database.
    assert!(!format!("{offered:?}").contains("secret-tea"));
    println!("ok: sec_01 a key that a server repeats does not reach a model");

    // Often, because the next use can come before the end of the connection is noticed.
    for round in 0..50 {
        let crashed = call(&tea, &named(&offered, "crash"), json!({})).await;
        assert!(matches!(crashed, Err(ToolError::Failed(_))), "{crashed:?}");
        let said = call(&tea, &named(&offered, "echo"), say("Tea")).await;
        assert_eq!(said.unwrap(), "You said: Tea", "round {round}");
    }
    println!("ok: tool_07 a server that crashed is started again");

    let file = format!("hobha-mcp-{}", std::process::id());
    let noted = || std::fs::read_to_string(env::temp_dir().join(&file)).unwrap_or_default();
    let other = server(program(&["serve", &file], &[]));
    assert_eq!(noted(), "");
    other.look().await.unwrap();
    assert_eq!(noted().trim(), "begins");
    other.close().await;
    let begun = Instant::now();
    while !noted().contains("ends") {
        assert!(begun.elapsed() < Duration::from_secs(5), "it still runs");
        sleep(Duration::from_millis(20)).await;
    }
    std::fs::remove_file(env::temp_dir().join(&file)).unwrap();
    println!("ok: tool_07 a server ends when it is not needed");

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let silent = server(program(&["silent", &address], &[]));
    let looking = tokio::spawn({
        let silent = silent.clone();
        async move { silent.look().await }
    });
    let mut line = tokio::task::spawn_blocking(move || listener.accept().unwrap().0);
    let mut line = (&mut line).await.unwrap();
    let begun = Instant::now();
    silent.end().await;
    let looked = looking.await.unwrap();
    assert!(matches!(looked, Err(McpError::NotReady(_))), "{looked:?}");
    line.set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let still_runs = line.read(&mut [0]).is_err_and(|error| {
        use std::io::ErrorKind::{TimedOut, WouldBlock};
        matches!(error.kind(), TimedOut | WouldBlock)
    });
    assert!(!still_runs && begun.elapsed() < Duration::from_secs(10));
    let again = silent.look().await;
    assert!(matches!(again, Err(McpError::NotReady(_))), "{again:?}");
    println!("ok: tool_07 a start that hangs can be ended, and the program with it");

    let there = PretendMcp::start(vec![mcp_tool("echo", "")], Some("secret-tea")).await;
    let mut reach = Command::new(env::current_exe().unwrap());
    reach.args(["reach", &there.address()]);
    for name in ["http_proxy", "HTTP_PROXY", "all_proxy", "ALL_PROXY"] {
        reach.env(name, "http://127.0.0.1:9"); // nobody is there
    }
    reach.env_remove("no_proxy").env_remove("NO_PROXY");
    assert!(reach.status().unwrap().success());
    println!("ok: sec_01 a token without encryption does not go through a proxy");

    let complains = server(program(&["complain"], &[("TEA_KEY", "secret-tea")]));
    let error = complains.look().await.unwrap_err();
    let words = error.to_string();
    assert!(
        words.contains("The key") && words.contains("is wrong."),
        "{words}"
    );
    assert!(!format!("{words}{error:?}").contains("secret-tea"));
    println!("ok: sec_01 the user sees why a program ended, without its key");

    let nothing = Connection::Local(Program {
        program: "there-is-no-such-program".into(),
        arguments: Vec::new(),
        variables: Vec::new(),
    });
    let error = server(nothing).look().await.unwrap_err();
    assert!(matches!(error, McpError::NoProgram), "{error:?}");
    println!("ok: tool_07 a program that is not there is noticed");

    assert!(!format!("{:?}", program(&[], &[("TEA_KEY", "secret-tea")])).contains("secret-tea"));
    let check = |variables: &[(&str, &str)]| program(&[], variables).check();
    assert_eq!(check(&[("TEA_KEY", "a"), ("_b2", "")]), Ok(()));
    for wrong in ["", "TEA KEY", "TEA=1", "2TEA"] {
        assert_eq!(check(&[(wrong, "")]), Err(BadConnection::Variable));
    }
    assert_eq!(check(&[("A", ""), ("a", "")]), Err(BadConnection::Variable));
    println!("ok: tool_07 names of variables are checked");
}
