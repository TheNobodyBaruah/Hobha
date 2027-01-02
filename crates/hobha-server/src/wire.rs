//! What is sent to and from the screen. `ts-rs` writes the same types for the screen's code.

use chrono::{DateTime, Utc};
use hobha_domain::{
    AgentId, AgentState, Author, Avatar, EndReason, Event, GrantMode, Grants, Progress, Role, Seq,
    Session, SessionId, SessionKind, SessionStatus, Settings, Speed, Thinking, Voice,
};
use hobha_store::{
    HttpSettings, ModelChoice, Movement, NewSession, ProviderKind, Quality, RoomTheme,
    SearchService, ServerWay, StageLook, StreamSize,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct NewSessionRequest {
    pub topic: String,
    pub terms: String,
    /// What the agents call the user in this conversation, instead of the name in the app's settings.
    pub user_name: Option<String>,
    pub settings: Settings,
    /// In the order they sit.
    pub agents: Vec<NewAgentRequest>,
    /// Files that were added before, at most 20 (CONV-03).
    pub documents: Vec<Uuid>,
}

/// A file that Hobha has read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DocumentView {
    pub id: Uuid,
    pub name: String,
    /// The search looks for pieces of the text.
    pub pieces: u32,
    /// How many of them can already be found by their meaning.
    pub read: u32,
}

/// A web page to add as a document (CONV-03).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct LinkRequest {
    pub address: String,
}

/// Who searches the web for the agents (TOOL-10). If it is Tavily, there is a key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WebSearchView {
    pub service: Option<SearchService>,
}

/// It has no `Debug` or `Serialize`, so the key cannot be printed or sent back by accident (SEC-01).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct WebSearchRequest {
    pub service: Option<SearchService>,
    /// For Tavily. Without one, the saved key stays.
    pub key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SearchRequest {
    pub documents: Vec<Uuid>,
    pub question: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchView {
    /// The best first.
    pub pieces: Vec<FoundPiece>,
    /// Or only by words, because the search model is missing.
    pub by_meaning: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FoundPiece {
    pub document: Uuid,
    pub name: String,
    pub page: Option<u32>,
    pub text: String,
}

/// Where commands of agents run (TOOL-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SandboxView {
    pub state: SandboxState,
    /// Is its system downloaded now?
    pub is_loading: bool,
    /// Why the last download did not work, for people to read.
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SandboxState {
    /// Neither Docker nor Podman is there.
    NoProgram,
    NotRunning,
    /// Docker is set to containers with Windows inside.
    WindowsContainers,
    /// The user has to download the system first.
    NoImage,
    Ready,
}

/// The model on this computer that finds text by its meaning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SearchModelView {
    pub is_here: bool,
    /// How many bytes the download has.
    pub size: u64,
    /// How many of them have come, while it is downloaded.
    pub so_far: Option<u64>,
    /// Why it does not work, for people to read.
    pub problem: Option<String>,
}

/// The voices on this computer, and those of Google.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct VoicesView {
    /// Are those of this computer downloaded?
    pub are_here: bool,
    /// How many bytes the download has.
    pub size: u64,
    /// How many of them have come, while it is downloaded.
    pub so_far: Option<u64>,
    /// Why the download failed, for people to read.
    pub problem: Option<String>,
    /// Is there a saved key that Google's voices can use?
    pub has_google_key: bool,
    /// All of them, also those that cannot speak yet. First one for each creature, then those of Google.
    pub voices: Vec<VoiceView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct VoiceView {
    pub voice: Voice,
    pub name: String,
    /// Such as "British woman".
    pub about: String,
    /// If not, whatever it says is sent to Google.
    pub is_local: bool,
    /// The creature that has it, unless the user chooses another one. Only a local voice has one.
    pub usual_for: Option<Avatar>,
}

/// The user wants to hear this voice.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SampleRequest {
    pub voice: Voice,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct NewAgentRequest {
    pub role: Role,
    pub name: String,
    pub avatar: Avatar,
    pub system_prompt: String,
    /// One of the saved ones. Without it the conversation can be saved, but not started.
    pub provider: Option<Uuid>,
    pub model: String,
    pub thinking: Thinking,
    /// How many tokens it reads in one turn (CTX-04). `None` for the usual number.
    pub reads_at_most: Option<u32>,
    /// `None` for the usual voice of its creature.
    pub voice: Option<Voice>,
    /// What it may do with tools. One that is not in here is denied (TOOL-02).
    #[serde(default)]
    pub grants: Grants,
}

/// What an agent's model is told before anything else (AGT-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PromptPreview {
    pub agent: String,
    pub prompt: String,
}

/// It has no `Debug` or `Serialize`, so the key cannot be printed or sent back by accident (SEC-01).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ProviderRequest {
    pub kind: ProviderKind,
    pub label: String,
    /// Only for kinds whose address Hobha does not know.
    pub address: Option<String>,
    /// Without one, the saved key stays, unless the address is a new one.
    pub key: Option<String>,
}

/// A saved provider. It says whether there is a key, and never what it is (SEC-01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProviderView {
    pub id: Uuid,
    pub kind: ProviderKind,
    pub label: String,
    pub address: String,
    pub has_key: bool,
}

/// What the user can choose about a model's thinking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ThinkingView {
    pub support: ThinkingSupport,
    /// Those that make a difference for this model.
    pub choices: Vec<Thinking>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ThinkingSupport {
    CanTurnOff,
    /// It always thinks, but can be set to a lowest level (THK-06).
    HasLowest,
    AlwaysOn,
    NeverThinks,
    /// Hobha does not know this model, and sends it no setting (THK-07).
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SavedAgentRequest {
    pub name: String,
    pub avatar: Avatar,
    pub system_prompt: String,
    pub provider: Option<Uuid>,
    pub model: String,
    pub thinking: Thinking,
    /// How many tokens it reads in one turn (CTX-04). `None` for the usual number.
    pub reads_at_most: Option<u32>,
    /// `None` for the usual voice of its creature.
    pub voice: Option<Voice>,
    /// What it may do with tools. One that is not in here has the usual mode.
    #[serde(default)]
    pub grants: Grants,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SayRequest {
    pub text: String,
    /// This agent speaks next (RUN-04).
    pub to: Option<AgentId>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PickRequest {
    pub agent: AgentId,
}

/// The user fires at an agent (ELM-14).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ShotRequest {
    pub target: AgentId,
    /// It can be empty.
    pub reason: String,
}

/// The rest of this turn is not spoken, and appears at once (VOI-06).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SkipRequest {
    /// Named, because a click can come too late, and the next turn must not be skipped.
    pub turn: Seq,
}

/// With which agent of the conversation (AFT-01).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AftertalkRequest {
    pub agent: AgentId,
}

/// Something that agents can be allowed to use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ToolView {
    pub name: String,
    /// What agents are told about it.
    pub description: String,
    pub from: ToolSource,
    /// It can do harm, so the user is told about the risk before allowing it (TOOL-03).
    pub dangerous: bool,
    /// With it, words of an agent reach more than its own provider.
    pub sends_out: bool,
    /// The mode that a new agent begins with.
    pub usual: GrantMode,
    /// If not, the user has to set something up or approve it first, and agents are not told about it.
    pub works: bool,
}

/// Who made a tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum ToolSource {
    Hobha,
    /// An MCP server that the user added.
    Server {
        label: String,
    },
    /// An address on the internet that the user entered.
    Service,
}

/// An MCP server that the user added (TOOL-07).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct McpServerView {
    pub id: Uuid,
    pub label: String,
    pub way: ServerWay,
    /// Until the user has confirmed this command or address, nothing is started or asked.
    pub confirmed: bool,
    /// Has the server said what it offers, since Hobha was started or the server was changed?
    pub looked: bool,
    /// What it offers. If nobody has asked it yet, only those that are on.
    pub tools: Vec<McpToolView>,
}

/// What a server says about one of its tools. The words can be meant to mislead.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct McpToolView {
    /// The server's own name for it.
    pub name: String,
    pub description: String,
    /// A JSON schema.
    pub input: Value,
    /// Stands for these words. It is sent back when the user approves them.
    pub mark: String,
    /// How many tokens it takes in each turn of an agent that has it.
    pub size: u32,
    pub state: McpToolState,
    /// The approved words, if the server has changed them.
    pub before: Option<McpToolWords>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum McpToolState {
    Off,
    On,
    /// It was on, and stopped because the server has changed it.
    Changed,
    /// It is on, but the server does not have it any more.
    Gone,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct McpToolWords {
    pub description: String,
    pub input: Value,
    /// Stands for these words. With it, the tool stays as it is while others are switched on.
    pub mark: String,
}

/// It has no `Debug` or `Serialize`, because it can hold secrets (SEC-01).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct McpServerRequest {
    pub label: String,
    pub way: NewWay,
}

#[derive(Deserialize, TS)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum NewWay {
    Local {
        program: String,
        arguments: Vec<String>,
        variables: Vec<NewVariable>,
    },
    Remote {
        address: String,
        /// Without one, the saved token stays, if the address is still the same.
        token: Option<String>,
    },
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct NewVariable {
    pub name: String,
    /// Without one, the saved value stays.
    pub value: Option<String>,
}

/// The user has seen exactly this, and says yes.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ConfirmRequest {
    pub way: ServerWay,
}

/// All tools of a server that should be on.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct McpToolsRequest {
    pub tools: Vec<ApprovedTool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ApprovedTool {
    /// The server's own name for it.
    pub name: String,
    /// It stands for the words that the user saw.
    pub mark: String,
}

/// A tool that asks one address on the internet (TOOL-08). If there is a header, its key is in the keychain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct HttpToolView {
    pub name: String,
    pub description: String,
    pub settings: HttpSettings,
}

/// It has no `Debug` or `Serialize`, because it can hold a key (SEC-01).
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct HttpToolRequest {
    pub name: String,
    pub description: String,
    pub settings: HttpSettings,
    /// What the header contains. Without it, the saved one stays, if the host is still the same.
    pub key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct GrantRequest {
    pub agent: AgentId,
    pub tool: String,
    pub mode: GrantMode,
}

/// The answer to the question whether an agent may use a tool this time.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ApprovalRequest {
    pub allow: bool,
}

/// The user's choices for the whole app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AppChoices {
    /// What agents call the user in new conversations.
    pub user_name: Option<String>,
    /// Does Stop ask first (RUN-06)?
    pub confirm_stop: bool,
    pub look: StageLook,
    /// Is the 3D room drawn in the realistic look (STG-16)?
    pub realistic: bool,
    pub quality: Quality,
    pub movement: Movement,
    pub room: RoomTheme,
    /// Does the camera of the 3D room go to whoever speaks (STG-09)?
    pub automatic_camera: bool,
    /// Are the words of the menu at the side seen (UI-08)? A small window does not ask this.
    pub menu_open: bool,
    /// Which model writes summaries (CTX-03). Without one, it is the cheapest that is in the conversation.
    pub summary_model: Option<ModelChoice>,
    /// How loud Hobha is, from 0 to 100 (VOI-06).
    pub volume: u8,
    pub muted: bool,
    /// Are the sounds of a shot heard (VOI-13)?
    pub sound_effects: bool,
    /// One for all voices (VOI-06).
    pub voice_speed: Speed,
}

/// A conversation as it is now. Its messages come from the event stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct SessionView {
    pub id: SessionId,
    pub kind: SessionKind,
    /// Only for an after-talk.
    pub aftertalk: Option<AftertalkView>,
    pub topic: String,
    pub terms: String,
    pub user_name: Option<String>,
    pub status: SessionStatus,
    pub end_reason: Option<EndReason>,
    /// With every change made so far.
    pub settings: Settings,
    pub agents: Vec<AgentView>,
    pub created_at: DateTime<Utc>,
    /// How long it has been running, in thousandths of a second. Time that does not count towards a
    /// limit is left out (RUN-07).
    pub running_ms: i64,
    /// Is that time going on now?
    pub clock_runs: bool,
    /// Every turn that began, including those that failed.
    pub turns: u32,
    /// How many files and links the user has added.
    pub documents: u32,
    /// How many files there are that agents wrote.
    pub files_written: u32,
    /// Its videos, oldest first (REC-03).
    pub recordings: Vec<RecordingView>,
    /// The newest event this includes.
    pub last_seq: Seq,
}

/// A video of a conversation. The page never hears where it is: it names it, and the app opens it (SEC-07).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RecordingView {
    pub id: Uuid,
    pub started_at: DateTime<Utc>,
    /// In thousandths of a second. Nothing if it is not known yet.
    pub length_ms: Option<i64>,
    pub bytes: Option<u64>,
    pub state: VideoState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum VideoState {
    /// It is being recorded, or made into an MP4.
    Unfinished,
    Ready,
    /// It is not where Hobha has saved it. The user has moved or deleted it.
    Missing,
}

/// What the recorder does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RecorderView {
    /// Not on Linux yet (REC-01).
    pub is_possible: bool,
    pub running: Option<RunningView>,
    /// How many videos are being made into an MP4.
    pub finishing: u32,
    /// The last one that ended since Hobha was started.
    pub last: Option<LastRecording>,
    /// Why the last stream ended by itself, for people to read (LIV-08).
    pub stream_broke: Option<String>,
}

/// What others see of this window: a recording, or a stream with or without one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RunningView {
    /// Of the recording, or of the stream if there is one.
    pub id: Uuid,
    pub session: SessionId,
    /// How long it goes on already, in thousandths of a second.
    pub length_ms: u64,
    /// A video is being written. This can only be untrue for a stream.
    pub records: bool,
    pub live: Option<LiveView>,
    /// For how long there is still space on the disk (REC-05). Nothing if nobody knows.
    pub seconds_left: Option<u64>,
    /// Why there are no new pictures, for people to read. The sound goes on.
    pub problem: Option<String>,
    /// The holding screen, if it is on (LIV-07).
    pub holding: Option<HoldingView>,
    /// What may not be seen in this video, also from earlier recordings.
    pub hidden: Vec<HiddenView>,
}

/// A stream to YouTube, as Hobha knows it. What the viewers really see, only YouTube knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LiveView {
    pub link: StreamLink,
    /// What is wrong with the connection, for people to read.
    pub why: Option<String>,
    /// How fast it is sent, in thousands of bits per second.
    pub speed: u32,
    /// Everybody sees it about 10 seconds later.
    pub delayed: bool,
    /// The conversation is over, and the viewers see the holding screen until the user ends the stream.
    pub rests: bool,
    /// The user has ended it, and the last seconds are still sent.
    pub ends: bool,
    /// Why no recording began together with it, for people to read.
    pub no_video: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum StreamLink {
    /// For the first time.
    Connecting,
    Good,
    /// The internet connection is too slow, so a part is left out.
    Slow,
    /// It broke off, and Hobha tries again.
    Again,
    /// Hobha has given up until the user wants to try again.
    Lost,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct GoLiveRequest {
    pub session: SessionId,
    /// A recording begins together with the stream (LIV-04).
    pub record: bool,
    /// The user has looked in YouTube Studio at what Hobha cannot know: channel, title and privacy (LIV-03).
    pub looked: bool,
}

/// The holding screen is in the video, and silence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HoldingView {
    /// Whoever wants to come back names it.
    pub number: u64,
    /// The user wants to come back, and it goes when the message that is being spoken is over.
    pub returns: bool,
}

/// The turns that began in this part, and the other events in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HiddenView {
    pub from: Seq,
    /// The last one. Nothing while the holding screen is on: then the video shows nothing at all.
    pub to: Option<Seq>,
}

/// The answer to the holding screen and to the way back. Both cover the recording as well.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Held {
    pub recorder: RecorderView,
    /// See [`Covered`].
    pub ticket: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ComeBackRequest {
    /// Of the holding screen that the user sees.
    pub number: u64,
    /// The user lets the thoughts of the agents into this video. Then they have to be hidden like words.
    pub thoughts: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LastRecording {
    pub id: Uuid,
    pub session: SessionId,
    /// Why it ended by itself, or is no MP4, for people to read.
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct RecordRequest {
    pub session: SessionId,
}

/// The recording is covered now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Covered {
    /// It opens the recording again, but only as long as nobody has covered it anew.
    pub ticket: u64,
}

/// Only the recorded conversation is on the screen now, and nothing else (LIV-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct UncoverRequest {
    pub ticket: u64,
}

/// How the user streams to YouTube (LIV-01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StreamView {
    /// The key itself never leaves the keychain (SEC-01).
    pub has_key: bool,
    /// Of YouTube's server. Empty if the user has not entered one.
    pub address: String,
    pub size: StreamSize,
    /// Everybody sees it about 10 seconds later (LIV-07).
    pub delayed: bool,
}

/// It has no `Debug`, because there can be a key in it.
#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StreamRequest {
    pub address: String,
    /// Without one, the saved key stays.
    pub key: Option<String>,
    pub size: StreamSize,
    pub delayed: bool,
}

/// The conversation that an after-talk follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AftertalkView {
    pub parent: SessionId,
    /// Who its agent was there.
    pub agent: AgentId,
    pub knows: Knows,
    /// Its answers come from another model than in the conversation (AFT-07).
    pub other_model: bool,
}

/// What the agent of an after-talk knows of the conversation (AFT-02, AFT-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Knows {
    Everything,
    /// It was shot. The user can let it read the rest.
    UntilRemoved,
    /// It was shot, and the user has let it read the rest.
    TheRestToo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct AgentView {
    pub id: AgentId,
    pub role: Role,
    pub name: String,
    pub avatar: Avatar,
    pub system_prompt: String,
    pub provider: Option<Uuid>,
    pub model: String,
    /// Its own setting, which "off for all" does not change.
    pub thinking: Thinking,
    /// How many tokens it reads in one turn (CTX-04). `None` for the usual number.
    pub reads_at_most: Option<u32>,
    pub voice: Voice,
    /// With every change made so far. A tool that is not in here is denied.
    pub grants: Grants,
    pub state: AgentState,
}

impl SessionView {
    pub fn new(
        setup: NewSession,
        session: &Session,
        progress: Progress,
        aftertalk: Option<AftertalkView>,
        files_written: u32,
        recordings: Vec<RecordingView>,
        now: DateTime<Utc>,
    ) -> SessionView {
        let agents = setup.agents.into_iter().map(|agent| AgentView {
            state: session
                .seat(agent.id)
                .map_or(AgentState::Active, |seat| seat.state),
            id: agent.id,
            role: agent.role,
            name: agent.name,
            avatar: agent.avatar,
            provider: agent.provider,
            system_prompt: agent.system_prompt,
            model: agent.model,
            thinking: agent.thinking,
            reads_at_most: agent.reads_at_most,
            voice: agent.voice,
            grants: agent.grants,
        });
        SessionView {
            id: setup.id,
            kind: setup.kind,
            aftertalk,
            topic: setup.topic,
            terms: setup.terms,
            user_name: setup.user_name,
            status: session.status,
            end_reason: session.end_reason,
            running_ms: progress.running_time(now).num_milliseconds(),
            clock_runs: !progress.clock_stands_still(),
            turns: progress.turns,
            settings: progress.settings,
            agents: agents.collect(),
            created_at: setup.at,
            documents: u32::try_from(setup.documents.len()).unwrap_or(u32::MAX),
            files_written,
            recordings,
            last_seq: session.last_seq,
        }
    }
}

/// Conversations for the library, newest first (HIST-02).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct LibraryPage {
    pub conversations: Vec<LibraryEntry>,
    /// Are there older ones? Ask for them with `older_than` and the last one here.
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct LibraryEntry {
    pub session: SessionView,
    /// The first message that has the words that were searched for.
    pub message: Option<FoundMessage>,
    /// Its after-talks in which something was said (AFT-05).
    pub private_talks: Vec<PrivateTalkView>,
}

/// An after-talk in the library. Its name and its avatar are those of the agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct PrivateTalkView {
    pub id: SessionId,
    /// Who its agent was in the conversation.
    pub agent: AgentId,
    pub messages: u32,
    /// When something was said last.
    pub last_at: DateTime<Utc>,
    /// How many files the agent wrote in it. They are deleted with it (HIST-08).
    pub files_written: u32,
    /// The first message that has the words that were searched for.
    pub message: Option<FoundMessage>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct FoundMessage {
    pub seq: Seq,
    pub author: Author,
    pub text: String,
}

/// One message of the event stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Update {
    /// Something that has been saved. To continue after losing the connection, ask for what came
    /// after its `seq`. Some numbers are missing, because a few events never leave the backend.
    Event { event: Event },
    /// The next words of the message being written. The whole text follows in an event.
    Text {
        agent: AgentId,
        turn: Seq,
        text: String,
    },
    /// The next words of a message that is spoken aloud. Their voice begins now (VOI-08).
    Sentence {
        agent: AgentId,
        turn: Seq,
        text: String,
        /// From 0 to 100, 20 numbers for each second. Empty if nothing of it is spoken, such as code.
        loudness: Vec<u8>,
        /// Words that the voice cannot say (VOI-12).
        unspoken: Vec<String>,
    },
    /// The voice does not work, so the rest of this turn is only written (VOI-07).
    VoiceFailed {
        agent: AgentId,
        turn: Seq,
        why: String,
    },
    /// The next words of the agent's thinking. Never shown as something it said (THK-03).
    Thought {
        agent: AgentId,
        turn: Seq,
        text: String,
    },
    /// The model failed, and will be asked again. Forget the words and thoughts of this turn.
    Retrying {
        agent: AgentId,
        turn: Seq,
        seconds: u64,
        /// It only waits for its provider's rate limit, so nothing is wrong (RUN-11).
        rate_limit: bool,
        why: String,
    },
    /// Nobody speaks until the user picks an agent or writes to one. If only one agent is left, any
    /// message will do. True until the next event.
    WaitingForUser,
    /// The conversation has become long, and a model writes a summary of its older part (CTX-03). True until
    /// the next event.
    WritingSummary,
    /// Some words of the turn going on now were missed. The whole text still follows in an event.
    Gap,
    /// Something could not be saved, so the conversation stopped working. It can be resumed once the
    /// pause that follows has been saved.
    Halted,
}
