# tinyasr-server

Локальный HTTP-сервер распознавания речи на [TinyASR](https://github.com/dkaraush/tinyasr)
с OpenAI-совместимым API и опциональным прокси TTS на Yandex SpeechKit.

- `POST /v1/audio/transcriptions` — распознавание речи (OpenAI Transcriptions API).
- `POST /v1/audio/speech` — синтез речи через Yandex SpeechKit v1 (если заданы креды).
- `GET /v1/models` — список доступных моделей.
- `GET /health` — `{"status":"ok"}`.
- `GET /ready` — `{"status":"ready","asr_model":"tinyasr-<lang>"}`.

## Быстрый старт (готовый бинарник)

Готовые сборки публикуются в [Releases](https://github.com/tikhomirov/tinyasr-server/releases)
через GitHub Actions при каждом теге `v*` (без зависимости от системного OpenSSL):

| ОС | Файл |
| --- | --- |
| Linux x86_64 | `tinyasr-server-linux-x86_64` |
| macOS Apple Silicon | `tinyasr-server-macos-arm64` |
| macOS Intel | `tinyasr-server-macos-x86_64` |
| Windows x86_64 | `tinyasr-server-windows-x86_64.exe` |

Пример для Linux:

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

Пример для Windows (PowerShell) — положите `models` рядом с `.exe`:

```powershell
Invoke-WebRequest -Uri "https://github.com/tikhomirov/tinyasr-server/releases/latest/download/tinyasr-server-windows-x86_64.exe" -OutFile tinyasr-server.exe

New-Item -ItemType Directory -Force -Path .\models | Out-Null
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/en-ru-uk.tzf.gz" -OutFile .\models\en-ru-uk.tzf.gz
Invoke-WebRequest -Uri "https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/silero_vad.onnx.gz" -OutFile .\models\silero_vad.onnx.gz

# по умолчанию на Windows ищется .\models рядом с exe; можно задать явно:
# $env:TINYASR_MODEL_DIR = (Resolve-Path .\models).Path
$env:PORT = "8092"
.\tinyasr-server.exe
```

Проверка:

```bash
curl -s http://127.0.0.1:8092/ready
curl -s -X POST http://127.0.0.1:8092/v1/audio/transcriptions \
  -F "file=@voice.wav" -F "model=tinyasr" -F "language=ru"
```

Модели (`en-ru-uk.tzf.gz`, `silero_vad.onnx.gz`) нужны при любом способе установки
и скачиваются один раз в каталог `TINYASR_MODEL_DIR`.

## API

### `POST /v1/audio/transcriptions`

`multipart/form-data`:

- `file` (или `audio`) — аудиофайл: WAV, MP3, FLAC, OGG/Vorbis (16 кГц mono формируется автоматически);
- `language` — язык (`ru`, `en`, `uk` для модели `en-ru-uk`), опционально;
- `response_format` — `json` (по умолчанию) или `text`.

Ответ: `{"text":"..."}` или чистый текст при `response_format=text`.

> OGG/Opus (например, голосовые из Telegram) этим сервером не декодируется — конвертируйте
> через `ffmpeg` в WAV перед отправкой.

### `POST /v1/audio/speech`

JSON в формате OpenAI TTS: `{"model":"yandex-speechkit","input":"текст","voice":"marina","response_format":"mp3"}`.
Поддерживаются `response_format`: `mp3`, `wav`, `ogg`/`opus`.

## Переменные окружения

| Переменная | По умолчанию | Описание |
| --- | --- | --- |
| `TINYASR_MODEL_DIR` | Linux/macOS: `/opt/tinyasr/models`; Windows: `models` рядом с `.exe` | Каталог с моделями (если задан — используется как есть) |
| `TINYASR_ASR_FILE` | `en-ru-uk.tzf.gz` | Файл ASR-модели (`.gz` распаковывается в `cache/`) |
| `TINYASR_VAD_FILE` | `silero_vad.onnx.gz` | Файл Silero VAD |
| `TINYASR_LANG` | `ru` | Язык по умолчанию |
| `TINYASR_THREADS` | `2` | Число потоков |
| `PORT` | `8092` | HTTP-порт |
| `RUST_LOG` | `info` | Уровень логирования |
| `YANDEX_TTS_API_KEY` | — | API-ключ Yandex SpeechKit (включает TTS) |
| `YANDEX_TTS_FOLDER_ID` | — | Folder ID Yandex Cloud |
| `TTS_VOICE` | `marina` | Голос TTS по умолчанию |
| `TTS_SPEED` | `1.0` | Скорость TTS по умолчанию |

## Сборка из исходников

Требуется Rust (Cargo). Модели скачиваются так же, как в разделе «Быстрый старт»:

```bash
cargo build --release
TINYASR_MODEL_DIR=./models PORT=8092 ./target/release/tinyasr-server
```

Готовые сборки для всех ОС собираются workflow `.github/workflows/release.yml`.

## Подключение клиентов

### BB (голосовой ввод)

Плагин [bb-plugin-tinyasr](https://github.com/tikhomirov/bb-plugin-tinyasr)
подключает сервер как STT-провайдер; при локальном режиме сам скачивает готовый
бинарник из Releases и модели.

### Hex (Custom API remote)

- `labs.remote_dictation` = `true`
- `remote_transcription.backend` = `custom`
- `remote_transcription.custom.protocol` = `openai-transcriptions`
- `remote_transcription.custom.base_url` = `http://<host>:8092/v1`
- `remote_transcription.custom.model_id` = `tinyasr`

### Hermes Agent (`stt.provider: command`)

Скрипт-обёртка конвертирует входной файл через `ffmpeg` в WAV 16 кГц mono и отправляет
multipart-запрос в `/v1/audio/transcriptions`.

## systemd

Пример unit — `deploy/tinyasr-server.service` (user-сервис, без sudo):

```bash
mkdir -p ~/.config/systemd/user
cp deploy/tinyasr-server.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now tinyasr-server
```

Пути и порт в unit при необходимости поправьте под свою инсталляцию.
`deploy/deploy.sh` собирает и заливает бинарник по SSH (переменные `DEPLOY_HOST`,
`DEPLOY_DIR`).

## Лицензия

Проект распространяется под [GPL-3.0-or-later](LICENSE), как и библиотека TinyASR
с моделями. Silero VAD — MIT.
