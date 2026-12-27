-- How many tokens an agent reads at most in one turn (CTX-04). Empty if the user has not chosen a number.
ALTER TABLE agents ADD COLUMN reads_at_most int CHECK (reads_at_most > 0);
ALTER TABLE session_agents ADD COLUMN reads_at_most int CHECK (reads_at_most > 0);
