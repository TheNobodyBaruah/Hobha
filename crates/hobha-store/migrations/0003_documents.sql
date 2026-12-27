-- The documents of a conversation, in the order in which the user added them.
ALTER TABLE session_documents ADD COLUMN place int NOT NULL DEFAULT 0;

-- To find the conversations of a document, and the pieces of a document or of a message. Without these,
-- deleting would read the whole table each time.
CREATE INDEX session_documents_document ON session_documents (document_id);
CREATE INDEX chunks_document ON chunks (document_id, ordinal);
CREATE INDEX chunks_event ON chunks (session_id, event_seq);
