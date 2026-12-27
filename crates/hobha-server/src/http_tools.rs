//! Managing HTTP tools (TOOL-08).

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use hobha_domain::one_line;
use hobha_store::{AddedTool, HttpSettings, StoreError, ToolFrom};
use hobha_tools::BadHttpTool;

use crate::added::{http_key, plain_name, service};
use crate::api::{App, Body, Done};
use crate::problem::{Problem, Reason};
use crate::rooms::Rooms;
use crate::saved::in_keychain;
use crate::tools::taken_names;
use crate::wire::{HttpToolRequest, HttpToolView};

type Name = Result<Path<String>, PathRejection>;

pub async fn list(State(rooms): App) -> Result<Json<Vec<HttpToolView>>, Problem> {
    let tools = rooms.added.store.added_tools().await?;
    Ok(Json(tools.into_iter().filter_map(view).collect()))
}

pub async fn add(
    State(rooms): App,
    Body(request): Body<HttpToolRequest>,
) -> Result<(StatusCode, Json<HttpToolView>), Problem> {
    let _others_wait = rooms.changing.lock().await;
    let new = read(request, None)?;
    let mut taken = taken_names(&*rooms.added.store).await?.into_iter();
    if taken.any(|name| name.eq_ignore_ascii_case(&new.view.name)) {
        return Err(StoreError::NameTaken.into());
    }
    // The key first. If the tool had to be deleted because its key could not be saved, its name would be used up.
    save_key(&rooms, &new).await?;
    if let Err(error) = rooms.added.store.add_tool(&new.tool()).await {
        let _ = delete_key(&rooms, &new.view.name).await;
        return Err(error.into());
    }
    rooms.added.refresh().await?;
    Ok((StatusCode::CREATED, Json(new.view)))
}

/// Everything but the name, because grants point to it.
pub async fn change(
    State(rooms): App,
    name: Name,
    Body(request): Body<HttpToolRequest>,
) -> Result<Json<HttpToolView>, Problem> {
    let _others_wait = rooms.changing.lock().await;
    let old = find(&rooms, name).await?;
    let new = read(request, Some(&old.settings))?;
    if new.view.name != old.name {
        return Err(Problem::invalid());
    }
    if old.settings.header.is_some() && !keeps_key(&old.settings, &new.view.settings) {
        delete_key(&rooms, &old.name).await?;
    }
    rooms.added.store.change_tool(&new.tool()).await?;
    let saved = save_key(&rooms, &new).await;
    rooms.added.refresh().await?;
    saved?;
    Ok(Json(new.view))
}

pub async fn delete(State(rooms): App, name: Name) -> Done {
    let _others_wait = rooms.changing.lock().await;
    let old = find(&rooms, name).await?;
    if old.settings.header.is_some() {
        delete_key(&rooms, &old.name).await?;
    }
    rooms.added.store.delete_tool(&old.name).await?;
    rooms.added.refresh().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn find(rooms: &Rooms, name: Name) -> Result<HttpToolView, Problem> {
    let Ok(Path(name)) = name else {
        return Err(Problem::invalid());
    };
    let tools = rooms.added.store.added_tools().await?;
    let mut tools = tools.into_iter().filter_map(view);
    let found = tools.find(|tool| tool.name == name);
    Ok(found.ok_or(StoreError::NotFound)?)
}

fn view(tool: AddedTool) -> Option<HttpToolView> {
    match tool.from {
        ToolFrom::Http(settings) => Some(HttpToolView {
            name: tool.name,
            description: tool.description,
            settings,
        }),
        ToolFrom::Mcp { .. } => None,
    }
}

struct Read {
    view: HttpToolView,
    /// Only if there is a new one.
    key: Option<String>,
}

impl Read {
    fn tool(&self) -> AddedTool {
        let settings = &self.view.settings;
        AddedTool {
            name: self.view.name.clone(),
            description: self.view.description.clone(),
            input: service(settings).input(),
            enabled: true,
            from: ToolFrom::Http(settings.clone()),
        }
    }
}

/// Checks what the user wrote. A key that was left empty stays as it is.
fn read(request: HttpToolRequest, old: Option<&HttpSettings>) -> Result<Read, Problem> {
    let tidy = |text: &str| text.replace('\0', "").trim().to_owned();
    let name = plain_name(request.name.trim()).to_lowercase();
    let description = tidy(&request.description);
    if name.is_empty() || description.is_empty() {
        return Err(Problem::new(
            Reason::NoLabel,
            "Give this tool a name with letters from a to z, and say what it does. Agents read that.",
        ));
    }
    let mut settings = request.settings;
    settings.address = one_line(&settings.address);
    settings.header = settings.header.map(|header| header.trim().to_owned());
    settings.header = settings.header.filter(|header| !header.is_empty());
    for parameter in &mut settings.parameters {
        parameter.name = tidy(&parameter.name);
        parameter.description = tidy(&parameter.description);
    }
    service(&settings).check().map_err(bad)?;

    let key = request.key.unwrap_or_default().trim().to_owned();
    let is_plain = |letter: char| letter.is_ascii_graphic() || letter == ' ';
    let has_old = old.is_some_and(|old| keeps_key(old, &settings));
    let needs_key = settings.header.is_some();
    if !key.chars().all(is_plain) || (needs_key && key.is_empty() && !has_old) {
        return Err(Problem::new(
            Reason::BadKey,
            "Enter what the header contains, such as “Bearer” and your key. For another address, enter it again.",
        ));
    }
    Ok(Read {
        view: HttpToolView {
            name,
            description,
            settings,
        },
        key: (needs_key && !key.is_empty()).then_some(key),
    })
}

/// A key belongs to one place. Sent to another, it would be in a stranger's hands.
fn keeps_key(old: &HttpSettings, new: &HttpSettings) -> bool {
    let same_header = old.header.is_some() && old.header == new.header;
    same_header && service(old).origin() == service(new).origin()
}

fn bad(why: BadHttpTool) -> Problem {
    let (reason, message) = match why {
        BadHttpTool::Address => (
            Reason::BadAddress,
            "This address cannot be used. It should look like https://api.example.com/weather, without a password.",
        ),
        BadHttpTool::NotEncrypted => (
            Reason::NotEncrypted,
            "This address is not encrypted, so others could read the key. Use one that begins with https.",
        ),
        BadHttpTool::Header => (Reason::BadHeader, "This header cannot be used."),
        BadHttpTool::Place => (
            Reason::BadParameter,
            "A parameter in { } can only stand after the host, so that an agent cannot change where the tool goes.",
        ),
        BadHttpTool::UnknownParameter => (
            Reason::BadParameter,
            "The address has a name in { } that is not among the parameters.",
        ),
        BadHttpTool::Parameter => (
            Reason::BadParameter,
            "The name of a parameter has only letters, digits, _, - and ., and each can be there only once.",
        ),
    };
    Problem::new(reason, message)
}

async fn save_key(rooms: &Rooms, new: &Read) -> Result<(), Problem> {
    let Some(key) = new.key.clone() else {
        return Ok(());
    };
    let entry = http_key(&new.view.name);
    in_keychain(rooms, move |secrets| secrets.save(&entry, &key)).await
}

async fn delete_key(rooms: &Rooms, tool: &str) -> Result<(), Problem> {
    let entry = http_key(tool);
    in_keychain(rooms, move |secrets| secrets.delete(&entry)).await
}
