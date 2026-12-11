use crate::{
    domain::{validate_message, Conversation, ConversationDetail, ExecutionMode, SendMessage},
    error::{db_error, AppError},
    repositories,
    services::ChatService,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse,
    },
    Json,
};
use futures_util::StreamExt;
use serde::Serialize;
use sqlx::PgPool;
use std::{convert::Infallible, sync::Arc, time::Duration};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub chat: Arc<ChatService>,
}

impl AppState {
    fn db(&self) -> &PgPool {
        &self.chat.db
    }
}

pub async fn health() -> &'static str {
    "ok"
}

#[derive(Serialize)]
pub struct RuntimeStatus {
    database: bool,
    ollama: bool,
    model_available: bool,
    provider: &'static str,
    model: String,
    mode: &'static str,
    cloud_configured: bool,
    auto_available: bool,
}

pub async fn runtime_status(State(state): State<AppState>) -> Json<RuntimeStatus> {
    let database = sqlx::query("SELECT 1").execute(state.db()).await.is_ok();
    let provider = &state.chat.provider;
    let (ollama, model_available) = match tokio::time::timeout(
        Duration::from_secs(5),
        provider.health(),
    )
    .await
    {
        Ok(Ok(model_available)) => (true, model_available),
        Ok(Err(error)) => {
            tracing::warn!(kind = error.kind, detail = %error.detail, "Ollama status check failed");
            (false, false)
        }
        Err(_) => {
            tracing::warn!("Ollama status check timed out");
            (false, false)
        }
    };
    Json(RuntimeStatus {
        database,
        ollama,
        model_available,
        provider: provider.name(),
        model: provider.model().to_owned(),
        mode: "LOCAL",
        cloud_configured: false,
        auto_available: false,
    })
}

pub async fn list_conversations(
    State(state): State<AppState>,
) -> Result<Json<Vec<Conversation>>, AppError> {
    Ok(Json(
        repositories::list_conversations(state.db())
            .await
            .map_err(db_error)?,
    ))
}

pub async fn create_conversation(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<Conversation>), AppError> {
    let conversation = repositories::create_conversation(state.db())
        .await
        .map_err(db_error)?;
    Ok((StatusCode::CREATED, Json(conversation)))
}

pub async fn get_conversation(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ConversationDetail>, AppError> {
    let detail = repositories::get_conversation(state.db(), id)
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)?;
    Ok(Json(detail))
}

pub async fn delete_conversation(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    if repositories::delete_conversation(state.db(), id)
        .await
        .map_err(db_error)?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}

pub async fn metrics(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    Ok(Json(
        repositories::metrics_summary(state.db())
            .await
            .map_err(db_error)?,
    ))
}

pub async fn send_message(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<SendMessage>,
) -> Result<Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>>, AppError> {
    validate_message(&input.content).map_err(AppError::BadRequest)?;
    if input.mode != ExecutionMode::Local {
        return Err(AppError::Unavailable(
            "Somente o modo LOCAL está disponível nesta versão.",
        ));
    }
    if repositories::get_conversation(state.db(), id)
        .await
        .map_err(db_error)?
        .is_none()
    {
        return Err(AppError::NotFound);
    }
    repositories::add_user_message(state.db(), id, input.content.trim())
        .await
        .map_err(db_error)?;
    let (sender, receiver) = mpsc::channel::<Event>(32);
    tokio::spawn(state.chat.generate(id, input.mode, sender));
    let stream = ReceiverStream::new(receiver).map(Ok::<_, Infallible>);
    Ok(Sse::new(stream).keep_alive(KeepAlive::default()))
}
