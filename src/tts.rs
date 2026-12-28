use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Clone)]
pub struct TtsClient {
    client: reqwest::Client,
    api_key: String,
    folder_id: String,
    default_voice: String,
    default_speed: f64,
}

#[derive(Deserialize)]
pub struct TtsRequest {
    #[serde(default)]
    pub model: Option<String>,
    pub input: String,
    #[serde(default)]
    pub voice: Option<String>,
    #[serde(default = "default_format")]
    pub response_format: String,
    #[serde(default)]
    pub speed: Option<f64>,
}

fn default_format() -> String {
    "mp3".into()
}

impl TtsClient {
    pub fn from_env() -> Result<Self> {
        let api_key = std::env::var("YANDEX_TTS_API_KEY").context("YANDEX_TTS_API_KEY not set")?;
        let folder_id =
            std::env::var("YANDEX_TTS_FOLDER_ID").context("YANDEX_TTS_FOLDER_ID not set")?;
        let default_voice = std::env::var("TTS_VOICE").unwrap_or_else(|_| "marina".into());
        let default_speed: f64 = std::env::var("YANDEX_TTS_SPEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1.0);

        Ok(Self {
            client: reqwest::Client::new(),
            api_key,
            folder_id,
            default_voice,
            default_speed,
        })
    }

    /// Synthesize speech via Yandex SpeechKit and return raw audio bytes.
    pub async fn synthesize(&self, req: &TtsRequest) -> Result<Vec<u8>> {
        let voice = req.voice.as_deref().unwrap_or(&self.default_voice);
        let speed = req.speed.unwrap_or(self.default_speed);

        // Map OpenAI response_format to Yandex format
        let yandex_format = match req.response_format.as_str() {
            "wav" => "wav",
            "ogg" | "opus" => "oggopus",
            _ => "mp3",
        };

        let params = [
            ("text", req.input.as_str()),
            ("lang", "ru-RU"),
            ("voice", voice),
            ("format", yandex_format),
            ("folderId", self.folder_id.as_str()),
            ("speed", &speed.to_string()),
        ];

        let resp = self
            .client
            .post("https://tts.api.cloud.yandex.net/speech/v1/tts:synthesize")
            .header("Authorization", format!("Api-Key {}", self.api_key))
            .form(&params)
            .send()
            .await
            .context("yandex tts request failed")?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("yandex tts error {status}: {body}");
        }

        let bytes = resp.bytes().await.context("read tts response")?;
        Ok(bytes.to_vec())
    }
}
