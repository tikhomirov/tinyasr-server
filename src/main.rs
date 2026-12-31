mod api;
mod audio;
mod model_dir;
mod stt;
mod tts;

use anyhow::Result;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    // --- Config from environment ---
    let model_dir: PathBuf = model_dir::resolve_model_dir()?;
    let asr_file = std::env::var("TINYASR_ASR_FILE").unwrap_or_else(|_| "en-ru-uk.tzf.gz".into());
    let vad_file =
        std::env::var("TINYASR_VAD_FILE").unwrap_or_else(|_| "silero_vad.onnx.gz".into());
    let lang = std::env::var("TINYASR_LANG").unwrap_or_else(|_| "ru".into());
    let threads: usize = std::env::var("TINYASR_THREADS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2);
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8092);

    let cache_dir = model_dir.join("cache");
    std::fs::create_dir_all(&cache_dir).ok();

    // --- Load STT model ---
    let asr_path = model_dir.join(&asr_file);
    let vad_path = model_dir.join(&vad_file);
    if !asr_path.exists() {
        anyhow::bail!(
            "ASR model not found: {} — download TelegramMessenger/TinyASR models/en-ru-uk.tzf.gz and models/silero_vad.onnx.gz",
            asr_path.display()
        );
    }
    if !vad_path.exists() {
        anyhow::bail!(
            "VAD model (silero_vad.onnx.gz) not found: {} — download TelegramMessenger/TinyASR models/en-ru-uk.tzf.gz and models/silero_vad.onnx.gz",
            vad_path.display()
        );
    }
    let stt = stt::SttEngine::load(&asr_path, &vad_path, &lang, threads, &cache_dir)?;
    let stt = Arc::new(stt);

    // --- TTS (optional: only if Yandex credentials are present) ---
    let tts = match tts::TtsClient::from_env() {
        Ok(c) => Some(c),
        Err(e) => {
            tracing::warn!("TTS disabled: {e}");
            None
        }
    };

    // --- HTTP server ---
    let state = api::AppState { stt, tts };
    let app = api::router(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    info!("listening on {addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
