//! The copilot's conversations, as one JSON file in the app's own folder.
//!
//! `.metamind/ai/chats.json` — not `.obsidian/`, which is the vault's settings and is written by
//! other Obsidian builds, and not a note, which would show up in search and the graph. The file is
//! written whole every time something changes, which is what a chat is: a few dozen turns of text,
//! not a database.
//!
//! # What is stored, and what is not
//!
//! A conversation keeps its turns, the reasoning each answer showed (so an old answer can be
//! read the way it was written), the tokens it burned and its title. The API key lives in
//! `.obsidian/app.json` with the rest of the settings and never here. A tool result is kept as
//! the text the model got: it is what the model will be shown if the turn is continued.
//!
//! A file that cannot be read is left where it is: the panel works in memory and refuses to
//! overwrite a history it could not parse, so a bug in this module cannot erase a conversation.

use crate::ai::{Message, ToolCall};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Where the conversations live, relative to the vault.
pub const CHATS_PATH: &str = ".metamind/ai/chats.json";
/// Bumped when the shape changes in a way older builds cannot read. A file with a newer version
/// is left alone instead of being half-read.
pub const VERSION: u64 = 1;

/// One conversation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chat {
    /// Milliseconds since the epoch when it started: unique enough to point at a conversation
    /// from the menu, and the only id that survives a rewrite of the file.
    pub id: u64,
    /// The first question, cut short, or what the reader renamed it to.
    pub title: String,
    pub created_ms: u64,
    pub updated_ms: u64,
    pub messages: Vec<Message>,
}

impl Chat {
    /// An empty conversation that starts at `now`.
    pub fn new(now: u64) -> Chat {
        Chat { id: now, title: String::new(), created_ms: now, updated_ms: now, messages: Vec::new() }
    }

    /// The name the history menu shows: the reader's, or the first question, or a placeholder.
    pub fn label(&self) -> String {
        if !self.title.trim().is_empty() {
            return self.title.clone();
        }
        let first = self.messages.iter().find(|m| m.role == "user").map(|m| m.content.as_str());
        match first {
            Some(q) if !q.trim().is_empty() => crate::ai::title_of(q),
            _ => "Conversación vacía".to_string(),
        }
    }

    /// How many turns it has, not counting the tool traffic: the number the menu shows.
    pub fn user_turns(&self) -> usize {
        self.messages.iter().filter(|m| m.role == "user").count()
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "title": self.title,
            "created": self.created_ms,
            "updated": self.updated_ms,
            "messages": self.messages.iter().map(message_json).collect::<Vec<_>>(),
        })
    }

    /// Read a conversation, skipping what cannot be read instead of failing the whole file.
    pub fn from_json(v: &Value) -> Option<Chat> {
        let id = v.get("id").and_then(Value::as_u64)?;
        let text = |key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_string();
        let messages = v
            .get("messages")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(message_from_json).collect())
            .unwrap_or_default();
        Some(Chat {
            id,
            title: text("title"),
            created_ms: v.get("created").and_then(Value::as_u64).unwrap_or(id),
            updated_ms: v.get("updated").and_then(Value::as_u64).unwrap_or(id),
            messages,
        })
    }
}

/// The conversation store as it sits on disk.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Db {
    pub chats: Vec<Chat>,
    /// The id of the conversation that was on screen.
    pub active: u64,
}

fn message_json(m: &Message) -> Value {
    let mut out = json!({ "role": m.role, "content": m.content });
    if !m.reasoning.is_empty() {
        out["reasoning"] = json!(m.reasoning);
        out["reasoning_ms"] = json!(m.reasoning_ms);
    }
    // A folded reasoning stays folded when the conversation comes back.
    if !m.thinking_open {
        out["thinking_open"] = json!(false);
    }
    if m.tokens_in > 0 || m.tokens_out > 0 {
        out["tokens_in"] = json!(m.tokens_in);
        out["tokens_out"] = json!(m.tokens_out);
    }
    if let Some(cost) = m.cost.filter(|c| *c > 0.0) {
        out["cost"] = json!(cost);
    }
    if !m.tool_calls.is_empty() {
        out["tool_calls"] = json!(m
            .tool_calls
            .iter()
            .map(|c| json!({ "id": c.id, "name": c.name, "arguments": c.arguments }))
            .collect::<Vec<_>>());
    }
    if let Some(id) = &m.tool_call_id {
        out["tool_call_id"] = json!(id);
    }
    out
}

fn message_from_json(v: &Value) -> Option<Message> {
    let role = v.get("role").and_then(Value::as_str)?.to_string();
    if !matches!(role.as_str(), "user" | "assistant" | "tool") {
        return None;
    }
    let text = |key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    let tool_calls = v
        .get("tool_calls")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|c| {
                    Some(ToolCall {
                        id: c.get("id").and_then(Value::as_str)?.to_string(),
                        name: c.get("name").and_then(Value::as_str)?.to_string(),
                        arguments: c.get("arguments").and_then(Value::as_str).unwrap_or("").to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Message {
        role,
        content: text("content"),
        reasoning: text("reasoning"),
        reasoning_ms: v.get("reasoning_ms").and_then(Value::as_u64).unwrap_or(0),
        thinking_open: v.get("thinking_open").and_then(Value::as_bool).unwrap_or(true),
        tokens_in: v.get("tokens_in").and_then(Value::as_u64).unwrap_or(0),
        tokens_out: v.get("tokens_out").and_then(Value::as_u64).unwrap_or(0),
        cost: v.get("cost").and_then(Value::as_f64),
        tool_calls,
        tool_call_id: v.get("tool_call_id").and_then(Value::as_str).map(str::to_string),
    })
}

/// The file the conversations are read from and written to.
pub fn path(root: &Path) -> PathBuf {
    root.join(CHATS_PATH)
}

/// Read the store. `None` when there is no file or it cannot be read: the caller keeps whatever
/// it has instead of starting from nothing.
pub fn read(root: &Path) -> Option<Db> {
    let text = std::fs::read_to_string(path(root)).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let version = v.get("version").and_then(Value::as_u64).unwrap_or(0);
    if version > VERSION {
        return None;
    }
    let chats: Vec<Chat> =
        v.get("chats").and_then(Value::as_array)?.iter().filter_map(Chat::from_json).collect();
    if chats.is_empty() {
        return None;
    }
    let active = v.get("active").and_then(Value::as_u64).unwrap_or(chats[0].id);
    Some(Db { chats, active })
}

/// Write the store, creating `.metamind/ai/` when it is not there.
///
/// It writes a sibling and renames it over the file: a crash in the middle leaves the previous
/// conversation history whole instead of a truncated file.
pub fn write(root: &Path, db: &Db) -> std::io::Result<()> {
    let path = path(root);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let body = json!({
        "version": VERSION,
        "active": db.active,
        "chats": db.chats.iter().map(Chat::to_json).collect::<Vec<_>>(),
    })
    .to_string();
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, body.as_bytes())?;
    std::fs::rename(&tmp, &path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(id: u64, question: &str, answer: &str) -> Chat {
        Chat {
            id,
            title: String::new(),
            created_ms: id,
            updated_ms: id + 5,
            messages: vec![Message::user(question), Message::assistant(answer)],
        }
    }

    #[test]
    fn a_conversation_roundtrips_with_its_reasoning_and_its_price() {
        let mut c = chat(1, "¿Qué es un eigenvalor?", "Un vector que no gira.");
        let mut answer = Message::assistant("No gira.");
        answer.reasoning = "Primero pienso en la definición.".into();
        answer.reasoning_ms = 4200;
        answer.thinking_open = false;
        answer.tokens_in = 1200;
        answer.tokens_out = 300;
        answer.cost = Some(0.00042);
        c.messages.push(answer);
        c.messages.push(Message::tool("call_1", "{\"ok\":true}"));
        let back = Chat::from_json(&c.to_json()).expect("a conversation reads back");
        assert_eq!(back, c);
        assert!(!back.messages[2].thinking_open, "a folded reasoning stays folded");
        assert_eq!(back.messages[2].cost, Some(0.00042));
    }

    #[test]
    fn the_file_is_written_whole_and_read_back() {
        let d = tempfile::tempdir().unwrap();
        let db = Db { chats: vec![chat(10, "uno", "dos"), chat(20, "tres", "cuatro")], active: 20 };
        write(d.path(), &db).unwrap();
        let text = std::fs::read_to_string(path(d.path())).unwrap();
        assert!(text.contains("\"version\":1"), "{text}");
        assert!(!text.contains("sk-"), "no key is written with the chats");
        assert_eq!(read(d.path()).unwrap(), db);
        assert_eq!(db.chats[1].label(), "tres", "the label is the first question");
    }

    #[test]
    fn a_broken_file_is_not_a_history() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".metamind/ai")).unwrap();
        std::fs::write(path(d.path()), "{nope").unwrap();
        assert!(read(d.path()).is_none());
        std::fs::write(path(d.path()), r#"{"version":9,"chats":[]}"#).unwrap();
        assert!(read(d.path()).is_none(), "a newer file is left alone");
        std::fs::write(path(d.path()), r#"{"version":1,"chats":[]}"#).unwrap();
        assert!(read(d.path()).is_none());
    }
}
