# tinyasr-server

A local speech recognition HTTP server powered by [TinyASR](https://github.com/dkaraush/tinyasr). It exposes an OpenAI-compatible transcription API and an optional text-to-speech proxy for Yandex SpeechKit.

## Features

- `POST /v1/audio/transcriptions` — transcribe audio using the OpenAI Transcriptions API format.
- `POST /v1/audio/speech` — synthesize speech through Yandex SpeechKit v1 (requires credentials).
- `GET /v1/models` — list the available models.
- `GET /health` — liveness check (`{"status":"ok"}`).
- `GET /ready` — readiness check with the loaded ASR model name.

## Quick start: prebuilt binary

Download a release from [GitHub Releases](https://github.com/tikhomirov/tinyasr-server/releases). GitHub Actions builds these assets for every `v*` tag:

| Platform | Asset |
| --- | --- |
| Linux x86_64 | `tinyasr-server-linux-x86_64` |
| macOS Apple Silicon | `tinyasr-server-macos-arm64` |
| macOS Intel | `tinyasr-server-macos-x86_64` |
| Windows x86_64 | `tinyasr-server-windows-x86_64.exe` |

Example for Linux:

```bash
curl -L -o tinyasr-server \
  https://github.com/tikhomirov/tinyasr-server/releases/latest/download/tinyasr-server-linux-x86_64
chmod +x tinyasr-server

mkdir -p ./models
curl -L -o ./models/en-ru-uk.tzf.gz \
  https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/en-ru-uk.tzf.gz
curl -L -o ./models/silero_vad.onnx.gz \
  https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/silero_vad.onnx.gz

TINYASR_MODEL_DIR=./models PORT=8092 ./tinyasr-server
```

Check that the server is ready and send a transcription request:

```bash
curl -s http://127.0.0.1:8092/ready
curl -s -X POST http://127.0.0.1:8092/v1/audio/transcriptions \
  -F "file=@voice.wav" -F "model=tinyasr" -F "language=ru"
```

The `en-ru-uk.tzf.gz` ASR model and `silero_vad.onnx.gz` VAD model are required for every installation method. Download them once into `TINYASR_MODEL_DIR`.

## API

### `POST /v1/audio/transcriptions`

Send a `multipart/form-data` request with these fields:

- `file` (or `audio`) — audio file. WAV, MP3, FLAC, and OGG/Vorbis are supported; audio is converted to 16 kHz mono automatically.
- `language` — optional language code (`ru`, `en`, or `uk` for the `en-ru-uk` model).
- `response_format` — `json` (default) or `text`.

The default response is `{"text":"recognized words"}`. With `response_format=text`, the server returns plain text.

> OGG/Opus files, including Telegram voice messages, are not decoded by this server. Convert them to WAV with `ffmpeg` before sending.

### `POST /v1/audio/speech`

Send JSON in the OpenAI TTS request format:

```json
{
  "model": "yandex-speechkit",
  "input": "Text to synthesize",
  "voice": "marina",
  "response_format": "mp3"
}
```

Supported `response_format` values: `mp3`, `wav`, `ogg`, and `opus`. This endpoint is available only when both `YANDEX_TTS_API_KEY` and `YANDEX_TTS_FOLDER_ID` are set.

## Configuration

| Variable | Default | Description |
| --- | --- | --- |
| `TINYASR_MODEL_DIR` | `/opt/tinyasr/models` | Directory containing model files. |
| `TINYASR_ASR_FILE` | `en-ru-uk.tzf.gz` | ASR model filename; `.gz` files are extracted into `cache/`. |
| `TINYASR_VAD_FILE` | `silero_vad.onnx.gz` | Silero VAD model filename. |
| `TINYASR_LANG` | `ru` | Default transcription language. |
| `TINYASR_THREADS` | `2` | Number of inference threads. |
| `PORT` | `8092` | HTTP port. The server listens on all interfaces. |
| `RUST_LOG` | `info` | Log filter. |
| `YANDEX_TTS_API_KEY` | — | Yandex SpeechKit API key; enables TTS when used with a folder ID. |
| `YANDEX_TTS_FOLDER_ID` | — | Yandex Cloud folder ID; enables TTS when used with an API key. |
| `TTS_VOICE` | `marina` | Default TTS voice. |
| `YANDEX_TTS_SPEED` | `1.0` | Default TTS speed. |

## Build from source

Install Rust and Cargo. Download the two model files as shown in the quick start, then build and run:

```bash
cargo build --release
TINYASR_MODEL_DIR=./models PORT=8092 ./target/release/tinyasr-server
```

The workflow at `.github/workflows/release.yml` builds binaries for Linux, macOS, and Windows.

## Client integrations

### BB voice input

[bb-plugin-tinyasr](https://github.com/tikhomirov/bb-plugin-tinyasr) connects to this server as an STT provider. In local mode, the plugin downloads a release binary and the required models.

### Hex: Custom API remote

Configure the remote transcription backend with:

```yaml
labs.remote_dictation: true
remote_transcription.backend: custom
remote_transcription.custom.protocol: openai-transcriptions
remote_transcription.custom.base_url: http://<host>:8092/v1
remote_transcription.custom.model_id: tinyasr
```

### Hermes Agent: command-based STT

Use a wrapper script to convert the input audio with `ffmpeg` to 16 kHz mono WAV, then send a multipart request to `/v1/audio/transcriptions`.

## systemd user service

An example user unit is available at `deploy/tinyasr-server.service`:

```bash
mkdir -p ~/.config/systemd/user
cp deploy/tinyasr-server.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now tinyasr-server
```

Adjust the paths and port in the unit for your installation. `deploy/deploy.sh` builds and uploads the binary over SSH using the `DEPLOY_HOST` and `DEPLOY_DIR` environment variables.

## License

This project is distributed under [GPL-3.0-or-later](LICENSE), as is the TinyASR library and its models. Silero VAD is MIT-licensed.
