-- The starting schema, from PRD section 8.

CREATE EXTENSION IF NOT EXISTS vector;

CREATE TABLE providers (
  id uuid PRIMARY KEY,
  kind text NOT NULL,
  label text NOT NULL,
  base_url text,
  key_ref text,                       -- name of the keychain entry, never the key
  created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE agents (                 -- saved, reusable agents
  id uuid PRIMARY KEY,
  name text NOT NULL,
  avatar_id text NOT NULL,
  system_prompt text NOT NULL,
  provider_id uuid REFERENCES providers(id) ON DELETE SET NULL,
  model text NOT NULL,
  thinking text NOT NULL DEFAULT 'default',
  voice_id text,
  updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE sessions (
  id uuid PRIMARY KEY,
  kind text NOT NULL DEFAULT 'conversation'
    CHECK (kind IN ('conversation', 'aftertalk')),
  parent_id uuid REFERENCES sessions(id) ON DELETE CASCADE,
  topic text NOT NULL,
  terms text NOT NULL DEFAULT '',
  status text NOT NULL DEFAULT 'draft'
    CHECK (status IN ('draft', 'running', 'paused', 'ending', 'ended')),
  end_reason text,
  floor_policy text NOT NULL DEFAULT 'round_robin',
  overlap boolean NOT NULL DEFAULT false,
  thinking_off_all boolean NOT NULL DEFAULT false,
  elimination boolean NOT NULL DEFAULT false,
  user_takes_part boolean NOT NULL DEFAULT false,
  settings jsonb NOT NULL DEFAULT '{}',        -- limits, elimination options, voices
  active_ms bigint NOT NULL DEFAULT 0,         -- running time without pauses
  created_at timestamptz NOT NULL DEFAULT now(),
  started_at timestamptz,
  ended_at timestamptz,
  CHECK ((kind = 'aftertalk') = (parent_id IS NOT NULL)),
  CHECK ((status = 'ended') = (ended_at IS NOT NULL))
);
-- Only one conversation may run at a time (HIST-05).
CREATE UNIQUE INDEX one_running_conversation ON sessions ((true))
  WHERE kind = 'conversation' AND status IN ('running', 'ending');

CREATE TABLE session_agents (         -- a copy of each agent's settings (AGT-04)
  id uuid PRIMARY KEY,
  session_id uuid NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  source_agent_id uuid REFERENCES agents(id) ON DELETE SET NULL,
  seat smallint NOT NULL CHECK (seat BETWEEN 0 AND 9),    -- at most 10 agents
  role text NOT NULL DEFAULT 'speaker' CHECK (role IN ('speaker', 'moderator')),
  name text NOT NULL,
  avatar_id text NOT NULL,
  system_prompt text NOT NULL,
  provider_id uuid REFERENCES providers(id) ON DELETE SET NULL,
  model text NOT NULL,
  thinking text NOT NULL DEFAULT 'default',
  voice_id text,
  state text NOT NULL DEFAULT 'active'
    CHECK (state IN ('active', 'silenced', 'eliminated')),
  state_seq bigint,                   -- event that changed the state
  UNIQUE (session_id, seat),
  UNIQUE (session_id, avatar_id),
  UNIQUE (session_id, id),
  CHECK ((state = 'active') = (state_seq IS NULL))
);
CREATE UNIQUE INDEX one_moderator ON session_agents (session_id)
  WHERE role = 'moderator';

CREATE TABLE events (                 -- append-only
  session_id uuid NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  seq bigint NOT NULL CHECK (seq > 0),
  at timestamptz NOT NULL DEFAULT now(),
  kind text NOT NULL,
  agent_id uuid,
  visibility text NOT NULL CHECK (visibility IN ('public', 'user_only', 'internal')),
  payload jsonb NOT NULL,
  PRIMARY KEY (session_id, seq),
  FOREIGN KEY (session_id, agent_id) REFERENCES session_agents (session_id, id)
);
CREATE INDEX events_message_text ON events
  USING gin (to_tsvector('simple', payload->>'text'))
  WHERE kind = 'MessageCommitted';

-- Events cannot be edited. They can only be deleted along with their session.
CREATE FUNCTION events_are_append_only() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF TG_OP = 'DELETE' AND pg_trigger_depth() > 1 THEN
    RETURN OLD;                       -- cascade from deleting the session
  END IF;
  RAISE EXCEPTION 'events are append-only';
END $$;
CREATE TRIGGER events_append_only BEFORE UPDATE OR DELETE ON events
  FOR EACH ROW EXECUTE FUNCTION events_are_append_only();

CREATE TABLE documents (
  id uuid PRIMARY KEY,
  title text NOT NULL,
  source text NOT NULL,               -- file name or web address
  sha256 text NOT NULL UNIQUE,
  text text NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE session_documents (
  session_id uuid REFERENCES sessions(id) ON DELETE CASCADE,
  document_id uuid REFERENCES documents(id) ON DELETE CASCADE,
  PRIMARY KEY (session_id, document_id)
);
CREATE TABLE chunks (                 -- pieces of documents and of past messages
  id uuid PRIMARY KEY,
  document_id uuid REFERENCES documents(id) ON DELETE CASCADE,
  session_id uuid,
  event_seq bigint,
  ordinal int NOT NULL DEFAULT 0,
  page int,
  text text NOT NULL,
  search tsvector GENERATED ALWAYS AS (to_tsvector('simple', text)) STORED,
  embedding vector(384),
  embedding_model text,
  FOREIGN KEY (session_id, event_seq) REFERENCES events (session_id, seq) ON DELETE CASCADE,
  CHECK ((document_id IS NOT NULL) <> (session_id IS NOT NULL AND event_seq IS NOT NULL))
);
CREATE INDEX chunks_search ON chunks USING gin (search);
CREATE INDEX chunks_embedding ON chunks USING hnsw (embedding vector_cosine_ops);

CREATE TABLE mcp_servers (
  id uuid PRIMARY KEY,
  label text NOT NULL,
  transport text NOT NULL CHECK (transport IN ('stdio', 'http')),
  config jsonb NOT NULL,              -- secrets as keychain references only
  enabled boolean NOT NULL DEFAULT false
);
CREATE TABLE tools (
  id text PRIMARY KEY,                -- e.g. 'web_search', 'mcp:github:create_issue'
  kind text NOT NULL CHECK (kind IN ('builtin', 'mcp', 'http')),
  mcp_server_id uuid REFERENCES mcp_servers(id) ON DELETE CASCADE,
  description text NOT NULL,
  input_schema jsonb NOT NULL,
  approved_hash text,                 -- approve again when the description changes
  dangerous boolean NOT NULL DEFAULT false
);
CREATE TABLE tool_grants (            -- no row means deny
  session_id uuid NOT NULL,
  agent_id uuid NOT NULL,
  tool_id text NOT NULL REFERENCES tools(id) ON DELETE CASCADE,
  mode text NOT NULL CHECK (mode IN ('allow', 'ask', 'deny')),
  PRIMARY KEY (session_id, agent_id, tool_id),
  FOREIGN KEY (session_id, agent_id)
    REFERENCES session_agents (session_id, id) ON DELETE CASCADE
);
CREATE TABLE audit_log (              -- kept even if the session is deleted
  id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  at timestamptz NOT NULL DEFAULT now(),
  session_id uuid,
  agent_id uuid,
  action text NOT NULL,
  detail jsonb NOT NULL DEFAULT '{}'
);

CREATE TABLE recordings (
  id uuid PRIMARY KEY,
  session_id uuid REFERENCES sessions(id) ON DELETE SET NULL,
  path text NOT NULL,
  started_at timestamptz NOT NULL,
  ended_at timestamptz,
  bytes bigint
);
CREATE TABLE broadcasts (
  id uuid PRIMARY KEY,
  session_id uuid REFERENCES sessions(id) ON DELETE SET NULL,
  youtube_id text,
  title text NOT NULL,
  privacy text NOT NULL DEFAULT 'unlisted'
    CHECK (privacy IN ('private', 'unlisted', 'public')),
  status text NOT NULL,
  started_at timestamptz,
  ended_at timestamptz
);
