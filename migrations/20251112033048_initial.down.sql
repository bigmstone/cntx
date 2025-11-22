PRAGMA foreign_keys = OFF;

DROP INDEX idx_messages_chat_position;
DROP INDEX idx_messages_chat_created_at;
DROP INDEX idx_messages_chat_id;
DROP TABLE messages;

DROP INDEX idx_chats_uuid;
DROP TABLE chats;

DROP INDEX idx_users_username;
DROP INDEX idx_users_email;
DROP INDEX idx_users_uuid;
DROP TABLE users;

PRAGMA foreign_keys = ON;
