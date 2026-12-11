use super::{LlmProvider, PromptMessage, ProviderChunk, ProviderError, ProviderStream, Usage};
use async_trait::async_trait;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub struct OllamaProvider {
    client: reqwest::Client,
    base_url: String,
    model: String,
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: &'a [PromptMessage],
    stream: bool,
    think: bool,
    options: Options,
}

#[derive(Serialize)]
struct Options {
    num_ctx: u32,
}

#[derive(Deserialize)]
struct ChatLine {
    message: Option<ChatMessage>,
    #[serde(default)]
    done: bool,
    error: Option<String>,
    prompt_eval_count: Option<i64>,
    eval_count: Option<i64>,
}

#[derive(Deserialize)]
struct ChatMessage {
    content: String,
}

#[derive(Deserialize)]
struct Tags {
    models: Vec<Tag>,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
}

impl OllamaProvider {
    pub fn new(base_url: String, model: String) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(180))
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self {
            client,
            base_url: base_url.trim_end_matches('/').to_owned(),
            model,
        })
    }

    fn network_error(error: reqwest::Error) -> ProviderError {
        let (kind, message) = if error.is_timeout() {
            ("timeout", "O Ollama demorou demais para responder.")
        } else if error.is_connect() {
            (
                "offline",
                "O Ollama está indisponível. Inicie o serviço local.",
            )
        } else {
            ("provider_error", "Falha na comunicação com o Ollama.")
        };
        ProviderError {
            kind,
            message,
            detail: error.to_string(),
        }
    }

    fn parse_line(line: &[u8]) -> Result<ProviderChunk, ProviderError> {
        let data: ChatLine = serde_json::from_slice(line).map_err(|error| ProviderError {
            kind: "invalid_response",
            message: "O Ollama retornou uma resposta inválida.",
            detail: error.to_string(),
        })?;
        if let Some(error) = data.error {
            return Err(ProviderError {
                kind: "provider_error",
                message: "O Ollama interrompeu a geração.",
                detail: error,
            });
        }
        if data.done {
            Ok(ProviderChunk::Done(Usage {
                prompt_tokens: data.prompt_eval_count,
                completion_tokens: data.eval_count,
            }))
        } else {
            Ok(ProviderChunk::Text(
                data.message
                    .map(|message| message.content)
                    .unwrap_or_default(),
            ))
        }
    }
}

#[async_trait]
impl LlmProvider for OllamaProvider {
    fn name(&self) -> &'static str {
        "ollama"
    }
    fn model(&self) -> &str {
        &self.model
    }

    async fn health(&self) -> Result<bool, ProviderError> {
        let response = self
            .client
            .get(format!("{}/api/tags", self.base_url))
            .send()
            .await
            .map_err(Self::network_error)?
            .error_for_status()
            .map_err(Self::network_error)?;
        let tags: Tags = response.json().await.map_err(Self::network_error)?;
        Ok(tags
            .models
            .iter()
            .any(|tag| tag.name == self.model || tag.name == format!("{}:latest", self.model)))
    }

    async fn stream(&self, messages: Vec<PromptMessage>) -> Result<ProviderStream, ProviderError> {
        let request = ChatRequest {
            model: &self.model,
            messages: &messages,
            stream: true,
            think: false,
            options: Options { num_ctx: 4096 },
        };
        let response = self
            .client
            .post(format!("{}/api/chat", self.base_url))
            .json(&request)
            .send()
            .await
            .map_err(Self::network_error)?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(ProviderError {
                kind: "model_missing",
                message: "Modelo não encontrado. Baixe o modelo configurado com ollama pull.",
                detail: "Ollama returned 404".into(),
            });
        }
        let response = response.error_for_status().map_err(Self::network_error)?;
        let bytes = Box::pin(response.bytes_stream());
        let stream = futures_util::stream::unfold(
            (bytes, Vec::<u8>::new(), false),
            |(mut bytes, mut pending, mut done)| async move {
                if done {
                    return None;
                }
                loop {
                    if let Some(pos) = pending.iter().position(|byte| *byte == b'\n') {
                        let line: Vec<u8> = pending.drain(..=pos).collect();
                        let line = line.strip_suffix(b"\n").unwrap_or(&line);
                        let line = line.strip_suffix(b"\r").unwrap_or(line);
                        if line.is_empty() {
                            continue;
                        }
                        let result = Self::parse_line(line);
                        if matches!(&result, Ok(ProviderChunk::Done(_)) | Err(_)) {
                            done = true;
                        }
                        return Some((result, (bytes, pending, done)));
                    }
                    match bytes.next().await {
                        Some(Ok(chunk)) => {
                            pending.extend_from_slice(&chunk);
                            if pending.len() > 1_000_000 {
                                let error = ProviderError {
                                    kind: "invalid_response",
                                    message: "O Ollama retornou uma resposta inválida.",
                                    detail: "line too large".into(),
                                };
                                return Some((Err(error), (bytes, pending, true)));
                            }
                        }
                        Some(Err(error)) => {
                            return Some((Err(Self::network_error(error)), (bytes, pending, true)))
                        }
                        None => {
                            if !pending.is_empty() {
                                let result = Self::parse_line(&pending);
                                return Some((result, (bytes, Vec::new(), true)));
                            }
                            let error = ProviderError {
                                kind: "interrupted",
                                message: "A geração foi interrompida.",
                                detail: "stream ended before done".into(),
                            };
                            return Some((Err(error), (bytes, pending, true)));
                        }
                    }
                }
            },
        );
        Ok(Box::pin(stream))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_chunks_and_usage() {
        assert!(
            matches!(OllamaProvider::parse_line(br#"{"message":{"content":"Oi"},"done":false}"#), Ok(ProviderChunk::Text(text)) if text == "Oi")
        );
        assert!(matches!(
            OllamaProvider::parse_line(br#"{"done":true,"prompt_eval_count":2,"eval_count":3}"#),
            Ok(ProviderChunk::Done(Usage {
                prompt_tokens: Some(2),
                completion_tokens: Some(3)
            }))
        ));
        assert!(OllamaProvider::parse_line(b"not json").is_err());
    }
}
