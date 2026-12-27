//! Managing MCP servers (TOOL-07).
//!
//! Three steps lead to a tool: the user adds a server, confirms exactly the command or address that Hobha shows,
//! and chooses tools whose words they have seen. Each step is checked here, and not only on the screen.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use hobha_context::tool_size;
use hobha_domain::one_line;
use hobha_llm::ToolSpec;
use hobha_mcp::{BadConnection, Connection, Offered, Program};
use hobha_store::{AddedTool, McpServer, ServerWay, StoreError, ToolFrom};
use serde_json::Value;
use uuid::Uuid;

use crate::added::{free_name, token_key, variable_key};
use crate::api::{App, Body, Done, ItemId};
use crate::problem::{Problem, Reason};
use crate::rooms::Rooms;
use crate::saved::{in_keychain, tidy_key};
use crate::tools::taken_names;
use crate::wire::{
    ConfirmRequest, McpServerRequest, McpServerView, McpToolState, McpToolView, McpToolWords,
    McpToolsRequest, NewWay,
};

pub async fn list(State(rooms): App) -> Result<Json<Vec<McpServerView>>, Problem> {
    let servers = rooms.added.store.mcp_servers().await?;
    let tools = rooms.added.store.added_tools().await?;
    let views = servers.into_iter().map(|one| view(&rooms, one, &tools));
    Ok(Json(views.collect()))
}

pub async fn add(
    State(rooms): App,
    Body(request): Body<McpServerRequest>,
) -> Result<(StatusCode, Json<McpServerView>), Problem> {
    let _others_wait = rooms.changing.lock().await;
    let new = read(Uuid::new_v4(), request, None)?;
    rooms.added.store.add_mcp_server(&new.server).await?;
    if let Err(problem) = save_keys(&rooms, new.keys).await {
        // Half a server helps nobody. What did reach the keychain goes too, if it can.
        let _ = delete_keys(&rooms, keys_of(&new.server)).await;
        rooms.added.store.delete_mcp_server(new.server.id).await?;
        return Err(problem);
    }
    rooms.added.refresh().await?;
    let view = view(&rooms, new.server, &[]);
    Ok((StatusCode::CREATED, Json(view)))
}

pub async fn change(
    State(rooms): App,
    ItemId(id): ItemId,
    Body(request): Body<McpServerRequest>,
) -> Result<Json<McpServerView>, Problem> {
    let _others_wait = rooms.changing.lock().await;
    let old = find(&rooms, id).await?;
    let new = read(id, request, Some(&old))?;
    // First, so that nothing is ever in the keychain that no server points to.
    let mut gone = keys_of(&old);
    let kept = keys_of(&new.server);
    // If saving a new token failed, the old one would otherwise be sent to the new address.
    let has_moved = !is_same_place(&old.way, &new.server.way);
    let is_remote = matches!(old.way, ServerWay::Remote { .. });
    gone.retain(|key| (is_remote && has_moved) || !kept.contains(key));
    delete_keys(&rooms, gone).await?;
    rooms.added.store.change_mcp_server(&new.server).await?;
    let saved = save_keys(&rooms, new.keys).await;
    rooms.added.refresh().await?;
    if new.is_other {
        rooms.added.stop(id).await;
    }
    saved?;
    Ok(Json(view_now(&rooms, id).await?))
}

pub async fn delete(State(rooms): App, ItemId(id): ItemId) -> Done {
    let _others_wait = rooms.changing.lock().await;
    let server = find(&rooms, id).await?;
    delete_keys(&rooms, keys_of(&server)).await?;
    rooms.added.store.delete_mcp_server(id).await?;
    rooms.added.refresh().await?;
    rooms.added.stop(id).await;
    Ok(StatusCode::NO_CONTENT)
}

/// The user says yes to one command or address, and sends it along. So it cannot be another one than they saw.
pub async fn confirm(
    State(rooms): App,
    ItemId(id): ItemId,
    Body(seen): Body<ConfirmRequest>,
) -> Done {
    let _others_wait = rooms.changing.lock().await;
    let mut server = find(&rooms, id).await?;
    if seen.way != server.way {
        return Err(Problem::new(
            Reason::NotTheSame,
            "This server was changed meanwhile. Look at it again before you confirm it.",
        ));
    }
    server.confirmed = true;
    rooms.added.store.change_mcp_server(&server).await?;
    rooms.added.refresh().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Starts the server, or asks it, and says what it offers now.
pub async fn look(State(rooms): App, ItemId(id): ItemId) -> Result<Json<McpServerView>, Problem> {
    let server = find(&rooms, id).await?;
    check_confirmed(&server)?;
    let looked = rooms.added.server(id).look().await;
    looked.map_err(|error| Problem::new(Reason::ServerFailed, &error.to_string()))?;
    Ok(Json(view_now(&rooms, id).await?))
}

/// These tools are on from now, and no others of this server. Each comes with the mark of the words that the user
/// saw, so that a server cannot change them at the last moment.
pub async fn choose(
    State(rooms): App,
    ItemId(id): ItemId,
    Body(McpToolsRequest { tools: chosen }): Body<McpToolsRequest>,
) -> Done {
    let _others_wait = rooms.changing.lock().await;
    let server = find(&rooms, id).await?;
    if !chosen.is_empty() {
        check_confirmed(&server)?;
    }
    let all = rooms.added.store.added_tools().await?;
    let mut taken = taken_names(&*rooms.added.store).await?;
    let saved = of_server(&all, id);
    let seen = rooms.added.server(id).seen().unwrap_or_default();

    let mut new: Vec<AddedTool> = Vec::new();
    let mut changed = Vec::new();
    for (place, choice) in chosen.iter().enumerate() {
        if chosen[..place]
            .iter()
            .any(|other| other.name == choice.name)
        {
            return Err(Problem::invalid());
        }
        let old = saved.iter().find(|one| *one.their_name == choice.name);
        let mut offered = seen.iter();
        let offered = offered.find(|one| one.name == choice.name && one.mark() == choice.mark);
        match (offered, old) {
            (Some(offered), Some(old)) => {
                changed.push(approved(id, old.tool.name.clone(), offered));
            }
            (Some(offered), None) => {
                let name = free_name(&server.label, &offered.name, &taken);
                taken.push(name.clone());
                new.push(approved(id, name, offered));
            }
            // It stays on as it was approved. Nobody has asked the server yet, or it has changed the tool.
            (None, Some(old)) if old.tool.enabled && *old.mark == choice.mark => {}
            _ => {
                return Err(Problem::new(
                    Reason::ToolChanged,
                    "The server has changed this tool meanwhile. Look at it again before you switch it on.",
                ));
            }
        }
    }
    for old in saved {
        let is_chosen = chosen.iter().any(|choice| choice.name == *old.their_name);
        if old.tool.enabled && !is_chosen {
            changed.push(AddedTool {
                enabled: false,
                ..old.tool.clone()
            });
        }
    }
    for tool in &changed {
        rooms.added.store.change_tool(tool).await?;
    }
    for tool in &new {
        rooms.added.store.add_tool(tool).await?;
    }
    rooms.added.refresh().await?;
    Ok(StatusCode::NO_CONTENT)
}

fn approved(server: Uuid, name: String, offered: &Offered) -> AddedTool {
    AddedTool {
        name,
        description: offered.description.clone(),
        input: offered.input.clone(),
        enabled: true,
        from: ToolFrom::Mcp {
            server,
            their_name: offered.name.clone(),
            mark: offered.mark(),
        },
    }
}

/// A tool of one server, as it was approved.
struct Approved<'a> {
    tool: &'a AddedTool,
    their_name: &'a String,
    mark: &'a String,
}

fn of_server(tools: &[AddedTool], id: Uuid) -> Vec<Approved<'_>> {
    let tools = tools.iter().filter_map(|tool| match &tool.from {
        ToolFrom::Mcp {
            server,
            their_name,
            mark,
        } if *server == id => Some(Approved {
            tool,
            their_name,
            mark,
        }),
        _ => None,
    });
    tools.collect()
}

fn check_confirmed(server: &McpServer) -> Result<(), Problem> {
    if server.confirmed {
        return Ok(());
    }
    Err(Problem::new(
        Reason::NotConfirmed,
        "Confirm this server first. Nothing is started before that.",
    ))
}

async fn find(rooms: &Rooms, id: Uuid) -> Result<McpServer, Problem> {
    let servers = rooms.added.store.mcp_servers().await?;
    let found = servers.into_iter().find(|server| server.id == id);
    Ok(found.ok_or(StoreError::NotFound)?)
}

async fn view_now(rooms: &Rooms, id: Uuid) -> Result<McpServerView, Problem> {
    let server = find(rooms, id).await?;
    let tools = rooms.added.store.added_tools().await?;
    Ok(view(rooms, server, &tools))
}

fn view(rooms: &Rooms, server: McpServer, tools: &[AddedTool]) -> McpServerView {
    let on = of_server(tools, server.id);
    let on: Vec<Approved> = on.into_iter().filter(|one| one.tool.enabled).collect();
    let seen = rooms.added.server(server.id).seen();
    let looked = seen.is_some();
    let mut views: Vec<McpToolView> = Vec::new();
    for offered in seen.into_iter().flatten() {
        let mark = offered.mark();
        let old = on.iter().find(|one| *one.their_name == offered.name);
        let (state, before) = match old {
            None => (McpToolState::Off, None),
            Some(old) if *old.mark == mark => (McpToolState::On, None),
            Some(old) => {
                let before = McpToolWords {
                    description: old.tool.description.clone(),
                    input: old.tool.input.clone(),
                    mark: old.mark.clone(),
                };
                (McpToolState::Changed, Some(before))
            }
        };
        views.push(McpToolView {
            size: size(&offered.name, &offered.description, &offered.input),
            name: offered.name,
            description: offered.description,
            input: offered.input,
            mark,
            state,
            before,
        });
    }
    let offered = views.len();
    for old in on {
        if views[..offered]
            .iter()
            .any(|view| view.name == *old.their_name)
        {
            continue;
        }
        views.push(McpToolView {
            size: size(old.their_name, &old.tool.description, &old.tool.input),
            name: old.their_name.clone(),
            description: old.tool.description.clone(),
            input: old.tool.input.clone(),
            mark: old.mark.clone(),
            state: if looked {
                McpToolState::Gone
            } else {
                McpToolState::On
            },
            before: None,
        });
    }
    McpServerView {
        id: server.id,
        label: server.label,
        way: server.way,
        confirmed: server.confirmed,
        looked,
        tools: views,
    }
}

fn size(name: &str, description: &str, input: &Value) -> u32 {
    let size = tool_size(&ToolSpec {
        name: name.to_owned(),
        description: description.to_owned(),
        input: input.clone(),
    });
    u32::try_from(size).unwrap_or(u32::MAX)
}

struct Read {
    server: McpServer,
    /// What goes into the keychain: the name of the entry, and the secret.
    keys: Vec<(String, String)>,
    /// Would it be reached in another way than before, or with another key?
    is_other: bool,
}

/// Checks what the user wrote. A secret that was left empty stays as it is.
fn read(id: Uuid, request: McpServerRequest, old: Option<&McpServer>) -> Result<Read, Problem> {
    let label = one_line(&request.label);
    if label.is_empty() {
        return Err(Problem::new(Reason::NoLabel, "Give this server a name."));
    }
    let old_way = old.map(|old| &old.way);
    let (way, connection, keys) = match request.way {
        NewWay::Local {
            program,
            arguments,
            variables,
        } => {
            let program = program.trim().to_owned();
            if program.contains(char::is_control) {
                return Err(bad(BadConnection::Program));
            }
            let mut names = Vec::new();
            let mut values = Vec::new();
            let mut keys = Vec::new();
            for variable in variables {
                let name = variable.name.trim().to_owned();
                let value = variable.value.unwrap_or_default();
                let has_old = matches!(old_way,
                    Some(ServerWay::Local { variables, .. }) if variables.contains(&name));
                if !value.is_empty() {
                    keys.push((variable_key(id, &name), value.clone()));
                } else if !has_old {
                    let message = format!("Enter the value of “{name}”.");
                    return Err(Problem::new(Reason::BadKey, &message));
                }
                names.push(name.clone());
                values.push((name, value));
            }
            let way = ServerWay::Local {
                program: program.clone(),
                arguments: arguments.clone(),
                variables: names,
            };
            let connection = Connection::Local(Program {
                program,
                arguments,
                variables: values,
            });
            (way, connection, keys)
        }
        NewWay::Remote { address, token } => {
            let address = one_line(&address);
            let token = tidy_key(token)?;
            // A token belongs to one address. Sent to another, it would be in a stranger's hands.
            let keeps_old = matches!(old_way,
                Some(ServerWay::Remote { address: old, has_token: true }) if *old == address);
            let has_token = token.is_some() || keeps_old;
            let way = ServerWay::Remote {
                address: address.clone(),
                has_token,
            };
            let connection = Connection::Remote {
                address,
                token: has_token.then(|| token.clone().unwrap_or_default()),
            };
            let keys = token.map(|token| (token_key(id), token));
            (way, connection, keys.into_iter().collect())
        }
    };
    connection.check().map_err(bad)?;
    // A variable can change what a program does. A new token only goes to the address that was confirmed.
    let same_values = keys.is_empty() || matches!(way, ServerWay::Remote { .. });
    let is_same = old_way.is_some_and(|old| is_same_place(old, &way)) && same_values;
    Ok(Read {
        is_other: old_way != Some(&way) || !keys.is_empty(),
        server: McpServer {
            id,
            label,
            way,
            confirmed: is_same && old.is_some_and(|old| old.confirmed),
        },
        keys,
    })
}

/// Whether there is a token does not change where a server is.
fn is_same_place(one: &ServerWay, other: &ServerWay) -> bool {
    match (one, other) {
        (ServerWay::Remote { address: one, .. }, ServerWay::Remote { address: other, .. }) => {
            one == other
        }
        _ => one == other,
    }
}

fn bad(why: BadConnection) -> Problem {
    let (reason, message) = match why {
        BadConnection::Address => (
            Reason::BadAddress,
            "This address cannot be used. It should look like https://example.com/mcp, without a password in it.",
        ),
        BadConnection::NotEncrypted => (
            Reason::NotEncrypted,
            "This address is not encrypted, so others could read the token. Use one that begins with https.",
        ),
        BadConnection::Program => (
            Reason::BadProgram,
            "Enter the program, such as npx, or its whole path.",
        ),
        BadConnection::Variable => (
            Reason::BadVariable,
            "The name of a variable has only letters, digits and _, and each can be there only once.",
        ),
    };
    Problem::new(reason, message)
}

fn keys_of(server: &McpServer) -> Vec<String> {
    match &server.way {
        ServerWay::Local { variables, .. } => {
            let keys = variables.iter().map(|name| variable_key(server.id, name));
            keys.collect()
        }
        ServerWay::Remote {
            has_token: true, ..
        } => vec![token_key(server.id)],
        ServerWay::Remote { .. } => Vec::new(),
    }
}

async fn save_keys(rooms: &Rooms, keys: Vec<(String, String)>) -> Result<(), Problem> {
    if keys.is_empty() {
        return Ok(()); // or a locked keychain would ask the user for nothing
    }
    in_keychain(rooms, move |secrets| {
        let mut keys = keys.iter();
        keys.try_for_each(|(name, key)| secrets.save(name, key))
    })
    .await
}

async fn delete_keys(rooms: &Rooms, names: Vec<String>) -> Result<(), Problem> {
    if names.is_empty() {
        return Ok(());
    }
    in_keychain(rooms, move |secrets| {
        names.iter().try_for_each(|name| secrets.delete(name))
    })
    .await
}
