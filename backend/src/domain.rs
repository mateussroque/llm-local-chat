use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Conversation {
    pub id: Uuid,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Message {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub role: String,
    pub content: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ConversationDetail {
    pub conversation: Conversation,
    pub messages: Vec<Message>,
    pub executions: Vec<Execution>,
}

#[derive(Debug, Serialize, FromRow)]
pub struct Execution {
    pub message_id: Option<Uuid>,
    pub provider: String,
    pub model: String,
    pub latency_ms: i64,
    pub prompt_tokens: Option<i64>,
    pub completion_tokens: Option<i64>,
    pub api_cost_usd: f64,
    pub success: bool,
    pub error_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SendMessage {
    pub content: String,
    #[serde(default = "default_mode")]
    pub mode: ExecutionMode,
}

fn default_mode() -> ExecutionMode {
    ExecutionMode::Local
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExecutionMode {
    Local,
    Cloud,
    Auto,
}

impl ExecutionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "LOCAL",
            Self::Cloud => "CLOUD",
            Self::Auto => "AUTO",
        }
    }
}

pub fn validate_message(content: &str) -> Result<(), &'static str> {
    if content.trim().is_empty() {
        return Err("A mensagem não pode estar vazia.");
    }
    if content.chars().count() > 8000 {
        return Err("A mensagem deve ter no máximo 8.000 caracteres.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_messages() {
        assert!(validate_message("Olá").is_ok());
        assert!(validate_message(" \n").is_err());
        assert!(validate_message(&"x".repeat(8001)).is_err());
    }
    #[test]
    fn modes_deserialize() {
        assert_eq!(
            serde_json::from_str::<ExecutionMode>("\"AUTO\"").ok(),
            Some(ExecutionMode::Auto)
        );
        assert!(serde_json::from_str::<ExecutionMode>("\"INVALID\"").is_err());
    }
}
