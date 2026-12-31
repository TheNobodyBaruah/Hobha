-- What the user has held back from the videos of a conversation (LIV-07). A later recording must not show it either.
CREATE TABLE held_back (
  session_id uuid NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  from_seq bigint NOT NULL CHECK (from_seq > 0),
  to_seq bigint,                      -- nothing while the holding screen is on, and after a crash
  PRIMARY KEY (session_id, from_seq)
);
