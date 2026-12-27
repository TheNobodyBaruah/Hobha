-- MCP servers and HTTP tools that the user adds (TOOL-07, TOOL-08).

-- `enabled` means: the user has confirmed exactly what is in `config`. Nothing is started or asked before that.
ALTER TABLE mcp_servers ADD COLUMN created_at timestamptz NOT NULL DEFAULT now();

-- `id` is the name that models use. For a tool of an MCP server, `description` and `input_schema` are what the user
-- has approved, and `approved_hash` stands for them.
ALTER TABLE tools
  ADD COLUMN their_name text,                        -- what the MCP server calls it
  ADD COLUMN config jsonb,                           -- what an HTTP tool asks; its key is only in the keychain
  ADD COLUMN enabled boolean NOT NULL DEFAULT true,  -- if not, it stays here because conversations point to it
  ADD COLUMN created_at timestamptz NOT NULL DEFAULT now(),
  ADD CONSTRAINT tools_mcp CHECK ((kind = 'mcp') = (mcp_server_id IS NOT NULL)),
  ADD CONSTRAINT tools_approved CHECK ((kind = 'mcp') = (their_name IS NOT NULL AND approved_hash IS NOT NULL)),
  ADD CONSTRAINT tools_http CHECK ((kind = 'http') = (config IS NOT NULL)),
  ADD CONSTRAINT tools_once UNIQUE (mcp_server_id, their_name);
