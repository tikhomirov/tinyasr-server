use axum::{
    extract::{DefaultBodyLimit, Multipart, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde_json::json;
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use tracing::{info, warn};

use crate::audio;
use crate::stt::SttEngine;
use crate::tts::{TtsClient, TtsRequest};

pub struct AppState {
    pub stt: Arc<SttEngine>,
    pub tts: Option<TtsClient>,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/v1/audio/transcriptions", post(transcribe))
        .route("/v1/audio/speech", post(speech))
        .route("/v1/models", get(models))
        .route("/health", get(health))
        .route("/ready", get(ready))
        .layer(DefaultBodyLimit::max(50 * 1024 * 1024))
        .layer(CorsLayer::permissive())
        .with_state(Arc::new(state))
}

// ---------- STT ----------

async fn transcribe(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<impl IntoResponse, AppError> {
    let mut audio_bytes: Option<Vec<u8>> = None;
    let mut language: Option<String> = None;
    let mut response_format: Option<String> = None;

    loop {
        let field = match multipart.next_field().await {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(e) => return Err(AppError(format!("multipart: {e}"))),
        };
        let name = field.name().unwrap_or("").to_string();
        if name == "file" || name == "audio" {
            match field.bytes().await {
                Ok(b) => audio_bytes = Some(b.to_vec()),
                Err(e) => return Err(AppError(format!("read file field: {e}"))),
            }
        } else if name == "language" {
            match field.text().await {
                Ok(t) => language = Some(t),
                Err(e) => return Err(AppError(format!("read language field: {e}"))),
            }
        } else if name == "response_format" {
            match field.text().await {
                Ok(t) => response_format = Some(t),
                Err(e) => return Err(AppError(format!("read response_format field: {e}"))),
            }
        } else {
            // consume and ignore other fields (model, …)
            let _ = field.bytes().await;
        }
    }

    let data = audio_bytes.ok_or_else(|| AppError("missing 'file' field".into()))?;

    let pcm = tokio::task::spawn_blocking(move || audio::decode_to_pcm16k(&data))
        .await
        .map_err(|e| AppError(format!("decode task: {e}")))?
        .map_err(|e| AppError(format!("audio decode: {e}")))?;

    if pcm.is_empty() {
        return Err(AppError("empty audio".into()));
    }
    let peak = pcm.iter().fold(0f32, |m, s| m.max(s.abs()));
    info!(pcm_len = pcm.len(), peak, "pcm decoded");

    let stt = state.stt.clone();
    let lang = language.clone();
    let text = tokio::task::spawn_blocking(move || stt.transcribe(&pcm, lang.as_deref()))
        .await
        .map_err(|e| AppError(format!("stt task: {e}")))?
        .map_err(|e| AppError(format!("transcription: {e}")))?;

    info!(len = text.len(), "transcribed");
    match response_format.as_deref() {
        Some("text") | Some("plain") => Ok((
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            text,
        )
            .into_response()),
        _ => Ok(Json(json!({ "text": text })).into_response()),
    }
}

// ---------- TTS ----------

async fn speech(
    State(state): State<Arc<AppState>>,
    Json(req): Json<TtsRequest>,
) -> Result<Response, AppError> {
    let tts = state
        .tts
        .as_ref()
        .ok_or_else(|| AppError("TTS not configured".into()))?;
    let bytes = tts
        .synthesize(&req)
        .await
        .map_err(|e| AppError(format!("tts: {e}")))?;

    let content_type = match req.response_format.as_str() {
        "wav" => "audio/wav",
        "ogg" | "opus" => "audio/ogg",
        _ => "audio/mpeg",
    };
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, content_type)],
        bytes,
    )
        .into_response())
}

// ---------- Meta ----------

async fn models(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let mut data = vec![json!({
        "id": "tinyasr",
        "object": "model",
        "owned_by": "local",
    })];
    if state.tts.is_some() {
        data.push(json!({
            "id": "yandex-speechkit",
            "object": "model",
            "owned_by": "yandex",
        }));
    }
    Json(json!({ "object": "list", "data": data }))
}

async fn health() -> impl IntoResponse {
    Json(json!({ "status": "ok" }))
}

async fn ready(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(json!({
        "status": "ready",
        "asr_model": format!("tinyasr-{}", state.stt.lang()),
    }))
}

// ---------- Error ----------

struct AppError(String);

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        warn!("error: {}", self.0);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": { "message": self.0 } })),
        )
            .into_response()
    }
}
