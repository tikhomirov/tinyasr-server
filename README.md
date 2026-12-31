![tinyasr-server](assets/cover.webp)

# tinyasr-server

Local HTTP speech recognition server built on [TinyASR](https://github.com/dkaraush/tinyasr)
with an OpenAI-compatible API and an optional Yandex SpeechKit TTS proxy.

- `POST /v1/audio/transcriptions` — speech recognition (OpenAI Transcriptions API).
- `POST /v1/audio/speech` — speech synthesis via Yandex SpeechKit v1 (when credentials are set).
- `GET /v1/models` — list of available models.
- `GET /health` — `{"status":"ok"}`.
- `GET /ready` — `{"status":"ready","asr_model":"tinyasr-<lang>"}`.

## Quick start (prebuilt binary)

Prebuilt binaries are published to [Releases](https://github.com/tikhomirov/tinyasr-server/releases)
by GitHub Actions on every `v*` tag (no dependency on the system OpenSSL):

| OS | File |
| --- | --- |
| Linux x86_64 | `tinyasr-server-linux-x86_64` |
| macOS Apple Silicon | `tinyasr-server-macos-arm64` |
| macOS Intel | `tinyasr-server-macos-x86_64` |
| Windows x86_64 | `tinyasr-server-windows-x86_64.exe` |

Linux/macOS example:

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

Windows example (PowerShell) — put `models` next to the `.exe`:

```powershell
Invoke-WebRequest -Uri "https://github.com/tikhomirov/tinyasr-server/releases/latest/download/tinyasr-server-windows-x86_64.exe" -OutFile tinyasr-server.exe

New-Item -ItemType Directory -Force -Path .\models | Out-Null
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/en-ru-uk.tzf.gz" -OutFile .\models\en-ru-uk.tzf.gz
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/silero_vad.onnx.gz" -OutFile .\models\silero_vad.onnx.gz

# On Windows .\models next to the .exe is the default; set it explicitly if needed:
# $env:TINYASR_MODEL_DIR = (Resolve-Path .\models).Path
$env:PORT = "8092"
.\tinyasr-server.exe
```

Check that it works:

```bash
curl -s http://127.0.0.1:8092/ready
curl -s -X POST http://127.0.0.1:8092/v1/audio/transcriptions \
  -F "file=@voice.wav" -F "model=tinyasr" -F "language=ru"
```

The model files (`en-ru-uk.tzf.gz`, `silero_vad.onnx.gz`) are required for every
installation method and are downloaded once into the model directory: `TINYASR_MODEL_DIR`
if set, otherwise `/opt/tinyasr/models` on Linux/macOS, or `models` next to the
executable on Windows.

## API

### `POST /v1/audio/transcriptions`

`multipart/form-data`:

- `file` (or `audio`) — audio file: WAV, MP3, FLAC, OGG/Vorbis (16 kHz mono is produced automatically);
- `language` — language (`ru`, `en`, `uk` for the `en-ru-uk` model), optional;
- `response_format` — `json` (default) or `text`.

Response: `{"text":"..."}`, or plain text when `response_format=text`.

> OGG/Opus (e.g. Telegram voice messages) is not decoded by this server — convert it
> to WAV with `ffmpeg` before sending.

### `POST /v1/audio/speech`

JSON in the OpenAI TTS format: `{"model":"yandex-speechkit","input":"text","voice":"marina","response_format":"mp3"}`.
Supported `response_format` values: `mp3`, `wav`, `ogg`/`opus`.

### `GET /v1/models`, `GET /health`, `GET /ready`

- `/v1/models` returns the list of models available on the server.
- `/health` returns `{"status":"ok"}` once the HTTP server is up.
- `/ready` returns `{"status":"ready","asr_model":"tinyasr-<lang>"}` once the ASR model is loaded.

## Environment variables

| Variable | Default | Description |
| --- | --- | --- |
| `TINYASR_MODEL_DIR` | Linux/macOS: `/opt/tinyasr/models`; Windows: `models` next to the `.exe` | Model directory (used as-is when set) |
| `TINYASR_ASR_FILE` | `en-ru-uk.tzf.gz` | ASR model file (`.gz` is decompressed into `cache/`) |
| `TINYASR_VAD_FILE` | `silero_vad.onnx.gz` | Silero VAD file |
| `TINYASR_LANG` | `ru` | Default language |
| `TINYASR_THREADS` | `2` | Number of threads |
| `PORT` | `8092` | HTTP port |
| `RUST_LOG` | `info` | Log level |
| `YANDEX_TTS_API_KEY` | — | Yandex SpeechKit API key (enables TTS) |
| `YANDEX_TTS_FOLDER_ID` | — | Yandex Cloud folder ID |
| `TTS_VOICE` | `marina` | Default TTS voice |
| `TTS_SPEED` | `1.0` | Default TTS speed (primary) |
| `YANDEX_TTS_SPEED` | — | Legacy alias for `TTS_SPEED`; used only when `TTS_SPEED` is unset or invalid |

## Building from source

Rust (Cargo) is required. Download the models the same way as in the Quick start section:

```bash
cargo build --release
TINYASR_MODEL_DIR=./models PORT=8092 ./target/release/tinyasr-server
```

Prebuilt binaries for all OSes are built by the `.github/workflows/release.yml` workflow.

## Connecting clients

### BB (voice input)

The [bb-plugin-tinyasr](https://github.com/tikhomirov/bb-plugin-tinyasr) plugin
connects the server as an STT provider; in local mode it downloads the prebuilt
binary from Releases and the models itself.

### Hex (Custom API remote)

- `labs.remote_dictation` = `true`
- `remote_transcription.backend` = `custom`
- `remote_transcription.custom.protocol` = `openai-transcriptions`
- `remote_transcription.custom.base_url` = `http://<host>:8092/v1`
- `remote_transcription.custom.model_id` = `tinyasr`

### Hermes Agent (`stt.provider: command`)

A wrapper script converts the input file with `ffmpeg` to 16 kHz mono WAV and sends
a multipart request to `/v1/audio/transcriptions`.

## systemd

Example unit — `deploy/tinyasr-server.service` (user service, no sudo):

```bash
mkdir -p ~/.config/systemd/user
cp deploy/tinyasr-server.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now tinyasr-server
```

Adjust paths and port in the unit to match your installation if needed.
`deploy/deploy.sh` builds and uploads the binary over SSH (variables `DEPLOY_HOST`,
`DEPLOY_DIR`).

## License

This project is distributed under [GPL-3.0-or-later](LICENSE), as is the TinyASR library
and its models. Silero VAD is MIT-licensed.
