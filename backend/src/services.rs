use crate::{
    domain::ExecutionMode,
    providers::{LlmProvider, PromptMessage, ProviderChunk, ProviderError, ProviderStream, Usage},
    repositories::{self, ExecutionRecord},
};
use axum::response::sse::Event;
use futures_util::StreamExt;
use serde_json::json;
use sqlx::PgPool;
use std::{sync::Arc, time::Instant};
use tokio::sync::mpsc;
use uuid::Uuid;

pub struct ChatService {
    pub db: PgPool,
    pub provider: Arc<dyn LlmProvider>,
}

impl ChatService {
    pub async fn generate(
        self: Arc<Self>,
        conversation_id: Uuid,
        mode: ExecutionMode,
        sender: mpsc::Sender<Event>,
    ) {
        let started = Instant::now();
        let provider = self.provider.name();
        let model = self.provider.model().to_owned();
        tracing::info!(%conversation_id, provider, model, "generation started");
        let outcome = self.generate_inner(conversation_id, &sender).await;
        let latency_ms = started.elapsed().as_millis().min(i64::MAX as u128) as i64;
        let (answer, usage, error) = match outcome {
            Ok((answer, usage)) => (Some(answer), usage, None),
            Err(error) => (None, Usage::default(), Some(error)),
        };
        let record = ExecutionRecord {
            conversation_id,
            provider,
            model: &model,
            execution_mode: mode.as_str(),
            latency_ms,
            prompt_tokens: usage.prompt_tokens,
            completion_tokens: usage.completion_tokens,
            success: error.is_none(),
            error_type: error.as_ref().map(|error| error.kind),
        };
        match repositories::finish_execution(&self.db, record, answer.as_deref()).await {
            Ok(()) => {
                if let Some(error) = error {
                    tracing::warn!(%conversation_id, kind = error.kind, detail = %error.detail, "generation failed");
                    send_event(
                        &sender,
                        "error",
                        json!({"code": error.kind, "message": error.message}),
                    )
                    .await;
                } else {
                    tracing::info!(%conversation_id, latency_ms, "generation completed");
                    send_event(&sender, "done", json!({"provider": provider, "model": model, "mode": "LOCAL", "latency_ms": latency_ms, "prompt_tokens": usage.prompt_tokens, "completion_tokens": usage.completion_tokens, "api_cost_usd": 0})).await;
                }
            }
            Err(error) => {
                tracing::error!(%conversation_id, %error, "failed to persist execution");
                send_event(&sender, "error", json!({"code": "database_error", "message": "Falha ao salvar a resposta no banco de dados."})).await;
            }
        }
    }

    async fn generate_inner(
        &self,
        conversation_id: Uuid,
        sender: &mpsc::Sender<Event>,
    ) -> Result<(String, Usage), ProviderError> {
        let history = repositories::prompt_history(&self.db, conversation_id)
            .await
            .map_err(|error| ProviderError {
                kind: "database_error",
                message: "Falha ao carregar a conversa.",
                detail: error.to_string(),
            })?;
        let messages = history
            .into_iter()
            .map(|message| PromptMessage {
                role: message.role,
                content: message.content,
            })
            .collect();
        run_provider(self.provider.as_ref(), messages, sender).await
    }
}

async fn run_provider(
    provider: &dyn LlmProvider,
    messages: Vec<PromptMessage>,
    sender: &mpsc::Sender<Event>,
) -> Result<(String, Usage), ProviderError> {
    let stream = tokio::select! {
        _ = sender.closed() => return Err(ProviderError { kind: "cancelled", message: "Geração cancelada.", detail: "client disconnected before response".into() }),
        result = provider.stream(messages) => result?,
    };
    collect_response(stream, sender).await
}

async fn collect_response(
    mut stream: ProviderStream,
    sender: &mpsc::Sender<Event>,
) -> Result<(String, Usage), ProviderError> {
    let mut answer = String::new();
    loop {
        let next = tokio::select! {
            _ = sender.closed() => return Err(ProviderError { kind: "cancelled", message: "Geração cancelada.", detail: "client disconnected".into() }),
            next = stream.next() => next,
        };
        match next {
            Some(Ok(ProviderChunk::Text(text))) => {
                if answer.len() + text.len() > 49_000 {
                    return Err(ProviderError {
                        kind: "response_too_large",
                        message: "A resposta excedeu o limite permitido.",
                        detail: "output exceeds 49000 bytes".into(),
                    });
                }
                answer.push_str(&text);
                if !text.is_empty() {
                    send_event(sender, "delta", json!({"text": text})).await;
                }
            }
            Some(Ok(ProviderChunk::Done(usage))) => {
                if answer.trim().is_empty() {
                    return Err(ProviderError {
                        kind: "empty_response",
                        message: "O modelo não produziu uma resposta.",
                        detail: "empty assistant response".into(),
                    });
                }
                return Ok((answer, usage));
            }
            Some(Err(error)) => return Err(error),
            None => {
                return Err(ProviderError {
                    kind: "interrupted",
                    message: "A geração foi interrompida.",
                    detail: "stream ended unexpectedly".into(),
                })
            }
        }
    }
}

async fn send_event(sender: &mpsc::Sender<Event>, name: &str, value: serde_json::Value) {
    let _ = sender
        .send(Event::default().event(name).data(value.to_string()))
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockProvider;

    #[async_trait::async_trait]
    impl LlmProvider for MockProvider {
        fn name(&self) -> &'static str {
            "mock"
        }
        fn model(&self) -> &str {
            "mock-model"
        }
        async fn health(&self) -> Result<bool, ProviderError> {
            Ok(true)
        }
        async fn stream(
            &self,
            messages: Vec<PromptMessage>,
        ) -> Result<ProviderStream, ProviderError> {
            assert_eq!(messages[0].content, "pergunta");
            Ok(Box::pin(futures_util::stream::iter(vec![
                Ok(ProviderChunk::Text("Olá".into())),
                Ok(ProviderChunk::Done(Usage {
                    prompt_tokens: Some(4),
                    completion_tokens: Some(2),
                })),
            ])))
        }
    }

    #[tokio::test]
    async fn streams_mock_provider_and_collects_usage() {
        let (sender, mut receiver) = mpsc::channel(4);
        let messages = vec![PromptMessage {
            role: "user".into(),
            content: "pergunta".into(),
        }];
        let (answer, usage) = run_provider(&MockProvider, messages, &sender)
            .await
            .expect("valid response");
        assert_eq!(answer, "Olá");
        assert_eq!(usage.prompt_tokens, Some(4));
        assert_eq!(usage.completion_tokens, Some(2));
        assert!(receiver.recv().await.is_some());
    }

    #[tokio::test]
    async fn rejects_interrupted_generation() {
        let (sender, _receiver) = mpsc::channel(4);
        let error = collect_response(Box::pin(futures_util::stream::empty()), &sender)
            .await
            .err()
            .expect("must fail");
        assert_eq!(error.kind, "interrupted");
    }
}
