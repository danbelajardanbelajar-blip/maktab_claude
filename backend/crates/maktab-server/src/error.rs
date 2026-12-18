//! Error API yang konsisten: `{ "error": { "code": "...", "message": "..." } }`.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{0}")]
    BadRequest(String),
    #[error("Query tidak valid: {message}")]
    Query { message: String, position: usize },
    #[error("Silakan login terlebih dahulu")]
    Unauthorized,
    #[error("Anda tidak memiliki akses")]
    Forbidden,
    #[error("Data tidak ditemukan")]
    NotFound,
    #[error("{0}")]
    Conflict(String),
    #[error("Terlalu banyak permintaan, coba lagi sebentar")]
    TooManyRequests,
    #[error("Server sedang sibuk, coba lagi")]
    Busy,
    #[error("Waktu pemrosesan habis")]
    Timeout,
    #[error("Berkas terlalu besar")]
    PayloadTooLarge,
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub type ApiResult<T> = Result<T, ApiError>;

impl From<maktab_search::engine::EngineError> for ApiError {
    fn from(e: maktab_search::engine::EngineError) -> Self {
        match e {
            maktab_search::engine::EngineError::Build(b) => ApiError::BadRequest(b.to_string()),
            other => ApiError::Other(anyhow::anyhow!(other.to_string())),
        }
    }
}

impl From<maktab_search::query::ParseError> for ApiError {
    fn from(e: maktab_search::query::ParseError) -> Self {
        ApiError::Query { message: e.message, position: e.position }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            ApiError::BadRequest(_) => (StatusCode::BAD_REQUEST, "bad_request"),
            ApiError::Query { .. } => (StatusCode::BAD_REQUEST, "invalid_query"),
            ApiError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            ApiError::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            ApiError::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            ApiError::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
            ApiError::TooManyRequests => (StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
            ApiError::Busy => (StatusCode::SERVICE_UNAVAILABLE, "busy"),
            ApiError::Timeout => (StatusCode::GATEWAY_TIMEOUT, "timeout"),
            ApiError::PayloadTooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large"),
            ApiError::Db(sqlx::Error::RowNotFound) => (StatusCode::NOT_FOUND, "not_found"),
            ApiError::Db(sqlx::Error::Database(e)) if e.is_unique_violation() => (StatusCode::CONFLICT, "conflict"),
            ApiError::Db(_) | ApiError::Other(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        };
        let message = match &self {
            ApiError::Db(sqlx::Error::RowNotFound) => "Data tidak ditemukan".to_owned(),
            ApiError::Db(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                "Data dengan nilai unik yang sama sudah ada".to_owned()
            }
            ApiError::Db(_) | ApiError::Other(_) => {
                tracing::error!(error = %self, "internal error");
                "Terjadi kesalahan internal".to_owned()
            }
            other => other.to_string(),
        };
        let mut body = json!({ "error": { "code": code, "message": message } });
        if let ApiError::Query { position, .. } = &self {
            body["error"]["position"] = json!(position);
        }
        (status, Json(body)).into_response()
    }
}
