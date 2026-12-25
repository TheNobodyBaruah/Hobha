-- The user's choices for the whole app, such as their name. Always one row, so new settings need no
-- new migration. Never keys or tokens: those live in the keychain (SEC-01).
CREATE TABLE app_settings (
  only_row boolean PRIMARY KEY DEFAULT true CHECK (only_row),
  settings jsonb NOT NULL
);
