-- Which agent of the conversation an after-talk is with (AFT-01). The agent in the after-talk is a copy with its own
-- id, so without this nobody could tell what it knew. The key names both, so it is always an agent of the parent.
ALTER TABLE sessions ADD COLUMN parent_agent_id uuid;
ALTER TABLE sessions ADD CONSTRAINT sessions_parent_agent_fkey
  FOREIGN KEY (parent_id, parent_agent_id) REFERENCES session_agents (session_id, id) ON DELETE CASCADE;
ALTER TABLE sessions ADD CONSTRAINT sessions_parent_agent_check
  CHECK ((parent_id IS NULL) = (parent_agent_id IS NULL));
CREATE INDEX sessions_parent ON sessions (parent_id);
