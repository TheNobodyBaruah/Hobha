-- What a saved agent may do with tools, such as {"web_search": "ask"} (TOOL-02). A tool that is not in it has
-- the mode that new agents begin with.
ALTER TABLE agents ADD COLUMN grants jsonb NOT NULL DEFAULT '{}';
-- `tool_grants` has what a conversation began with. Later changes are in its events, as with the settings.
