-- The names of tools that the user has deleted. Conversations remember by name what they allow (TOOL-02), so a new
-- tool with such a name would get what the user allowed another one.
CREATE TABLE deleted_tools (
  name text PRIMARY KEY
);
