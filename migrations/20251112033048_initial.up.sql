PRAGMA foreign_keys = ON;

CREATE TABLE chats (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  uuid TEXT NOT NULL UNIQUE,
  title TEXT,
  model TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  last_message_at TEXT,
  metadata TEXT
);

CREATE UNIQUE INDEX idx_chats_uuid ON chats(uuid);

CREATE TABLE messages (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  chat_id INTEGER NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK(role IN ('system','user','assistant','tool')),
  content TEXT NOT NULL,
  content_type TEXT NOT NULL DEFAULT 'text',
  tokens INTEGER,
  position INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  metadata TEXT
);

CREATE INDEX idx_messages_chat_id ON messages(chat_id);
CREATE INDEX idx_messages_chat_created_at ON messages(chat_id, created_at);
CREATE INDEX idx_messages_chat_position ON messages(chat_id, position);

CREATE TABLE users (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  uuid TEXT NOT NULL UNIQUE,
  email TEXT NOT NULL UNIQUE,
  username TEXT UNIQUE,
  password_hash TEXT NOT NULL,         -- PHC string (Argon2id recommended) stored as TEXT
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX  idx_users_email ON users(email);
CREATE INDEX  idx_users_username ON users(username);
CREATE UNIQUE INDEX idx_users_uuid ON users(uuid);
