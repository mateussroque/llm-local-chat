use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;

#[derive(Debug)]
pub enum AppError {
    BadRequest(&'static str),
    NotFound,
    Unavailable(&'static str),
}

#[derive(Serialize)]
struct ErrorBody {
    code: &'static str,
    message: &'static str,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::BadRequest(message) => (StatusCode::BAD_REQUEST, "invalid_request", message),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "Conversa não encontrada.",
            ),
            Self::Unavailable(message) => (StatusCode::SERVICE_UNAVAILABLE, "unavailable", message),
        };
        (status, Json(ErrorBody { code, message })).into_response()
    }
}

pub fn db_error(error: sqlx::Error) -> AppError {
    tracing::error!(error = %error, "database operation failed");
    AppError::Unavailable("O banco de dados está indisponível. Verifique o PostgreSQL.")
}
