mod ollama;
pub use ollama::OllamaProvider;

use async_trait::async_trait;
use futures_util::Stream;
use serde::Serialize;
use std::pin::Pin;

#[derive(Clone, Serialize)]
pub struct PromptMessage {
    pub role: String,
    pub content: String,
}

#[derive(Default, Clone)]
pub struct Usage {
    pub prompt_tokens: Option<i64>,
    pub completion_tokens: Option<i64>,
}

pub enum ProviderChunk {
    Text(String),
    Done(Usage),
}

#[derive(Debug, Clone)]
pub struct ProviderError {
    pub kind: &'static str,
    pub message: &'static str,
    pub detail: String,
}

pub type ProviderStream = Pin<Box<dyn Stream<Item = Result<ProviderChunk, ProviderError>> + Send>>;

#[async_trait]
pub trait LlmProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn model(&self) -> &str;
    async fn health(&self) -> Result<bool, ProviderError>;
    async fn stream(&self, messages: Vec<PromptMessage>) -> Result<ProviderStream, ProviderError>;
}
