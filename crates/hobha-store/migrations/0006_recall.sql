-- The pieces of messages are saved when an agent first looks for something that was said (`recall`). This makes
-- sure that none is saved twice. It can do everything that the old index did.
CREATE UNIQUE INDEX chunks_message ON chunks (session_id, event_seq, ordinal);
DROP INDEX chunks_event;
