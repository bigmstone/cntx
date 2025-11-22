use std::error::Error;

use {
    anyhow::anyhow,
    serde::{Deserialize, Serialize},
    turso::{Builder, Connection},
};

use crate::openai_types::ChatMessage;

// Table Definitions
// CREATE TABLE chats (
//   id INTEGER PRIMARY KEY AUTOINCREMENT,
//   uuid TEXT NOT NULL UNIQUE,
//   title TEXT,
//   model TEXT,
//   created_at TEXT NOT NULL DEFAULT (datetime('now')),
//   last_message_at TEXT,
//   metadata TEXT
// );

// CREATE UNIQUE INDEX idx_chats_uuid ON chats(uuid);

// CREATE TABLE messages (
//   id INTEGER PRIMARY KEY AUTOINCREMENT,
//   chat_id INTEGER NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
//   role TEXT NOT NULL CHECK(role IN ('system','user','assistant','tool')),
//   content TEXT NOT NULL,
//   content_type TEXT NOT NULL DEFAULT 'text',
//   tokens INTEGER,
//   position INTEGER NOT NULL DEFAULT 0,
//   created_at TEXT NOT NULL DEFAULT (datetime('now')),
//   metadata TEXT
// );

#[derive(Serialize, Deserialize)]
pub struct ChatState {
    uuid: String,
    title: String,
    model: String,
    metadata: String,
    messages: Vec<ChatMessage>,
}

pub struct Chat {
    conn: Connection,
}

impl Chat {
    pub async fn new() -> Result<Self, Box<dyn Error>> {
        let db = Builder::new_local("./cntx.sqlite").build().await?;
        let conn = db.connect()?;

        Ok(Self { conn })
    }

    pub async fn create_conversation(
        &mut self,
        messages: &[ChatMessage],
    ) -> Result<String, Box<dyn Error>> {
        let chat_id = uuid::Uuid::new_v4().to_string();
        let mut stmt = self
            .conn
            .prepare("INSERT INTO chats (uuid, title, model, metadata) VALUES (?, ?, ?, ?)")
            .await
            .unwrap();
        stmt.execute([&chat_id, "New Chat", "gpt-5", "{}"])
            .await
            .unwrap();

        for message in messages {
            let mut msg_stmt = self
                .conn
                .prepare("INSERT INTO messages (chat_id, role, content, content_type) VALUES (?, ?, ?, ?)")
                .await
                .unwrap();
            msg_stmt
                .execute([
                    &chat_id,
                    &message.role,
                    message.content.clone().unwrap_or("".to_string()).as_str(),
                    "text",
                ])
                .await
                .unwrap();
        }

        Ok(chat_id)
    }

    pub async fn add_message(
        &mut self,
        chat_id: &str,
        role: &str,
        content: &str,
        content_type: &str,
    ) {
        let mut stmt = self
            .conn
            .prepare(
                "INSERT INTO messages (chat_id, role, content, content_type) VALUES (?, ?, ?, ?)",
            )
            .await
            .unwrap();
        stmt.execute([chat_id, role, content, content_type])
            .await
            .unwrap();
    }

    pub async fn get_chat(&self, chat_id: &str) -> Result<ChatState, Box<dyn Error>> {
        if let Some(chat_row) = self
            .conn
            .query(
                "SELECT uuid, title, model, metadata FROM chats WHERE uuid = ?",
                [chat_id],
            )
            .await?
            .next()
            .await?
        {
            let mut chat: ChatState = ChatState {
                uuid: chat_row.get::<String>(0).unwrap_or_default(),
                title: chat_row.get::<String>(1).unwrap_or_default(),
                model: chat_row.get::<String>(2).unwrap_or_default(),
                metadata: chat_row.get::<String>(3).unwrap_or_default(),
                messages: vec![],
            };

            let mut rows = self
                .conn
                .query(
                    "SELECT role, content, content_type FROM messages WHERE chat_id = ? ORDER BY position ASC",
                    [chat_id],
                )
                .await?;

            while let Some(row) = rows.next().await? {
                let role = row.get::<String>(0).unwrap_or_default();
                let row_content = row.get::<String>(1).unwrap_or_default();
                let content_type = row.get::<String>(2).unwrap_or_default();

                let content;
                let function_call;
                let tool_calls;

                if content_type == "text" {
                    content = Some(row_content.clone());
                    function_call = None;
                    tool_calls = None;
                } else if content_type == "function_call" {
                    content = None;
                    function_call = Some(serde_json::from_str(&row_content)?);
                    tool_calls = None;
                } else if content_type == "tool_calls" {
                    content = None;
                    function_call = None;
                    tool_calls = Some(serde_json::from_str(&row_content)?);
                } else {
                    return Err(anyhow!("Unknown content type: {}", content_type).into());
                }

                let message = ChatMessage {
                    role: role.clone(),
                    name: None,
                    content,
                    function_call,
                    tool_calls,
                };

                chat.messages.push(message);
            }
            Ok(chat)
        } else {
            Err(anyhow!("Chat not found").into())
        }
    }
}
