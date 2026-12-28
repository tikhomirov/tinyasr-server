use anyhow::{Context, Result};
use std::path::Path;
use tracing::info;

pub struct SttEngine {
    models: tinyasr::Models,
    lang: String,
}

impl SttEngine {
    /// Load the tinyasr model. Accepts `.tzf` / `.tzf.gz` and `.onnx` / `.onnx.gz` —
    /// gzipped files are decompressed into `cache_dir` on first use.
    pub fn load(
        asr_path: &Path,
        vad_path: &Path,
        lang: &str,
        threads: usize,
        cache_dir: &Path,
    ) -> Result<Self> {
        let asr_bytes = read_model_bytes(asr_path, cache_dir)?;
        let vad_bytes = read_model_bytes(vad_path, cache_dir)?;

        info!(
            "loading tinyasr model ({} / {} bytes)",
            asr_bytes.len(),
            vad_bytes.len()
        );
        let mut models = tinyasr::Models::load(tinyasr::Files {
            asr: &asr_bytes,
            vad: &vad_bytes,
        })
        .map_err(|e| anyhow::anyhow!("model load: {e}"))?;
        models.set_threads(threads);
        info!(
            "tinyasr ready: langs={:?} threads={}",
            models.langs(),
            threads
        );
        Ok(Self {
            models,
            lang: lang.to_string(),
        })
    }

    /// Transcribe 16 kHz mono f32 PCM samples and return the full text.
    /// `language` optionally overrides the loaded language (must be one of
    /// the model's langs; otherwise the default is used).
    pub fn transcribe(&self, pcm: &[f32], language: Option<&str>) -> Result<String> {
        if pcm.is_empty() {
            return Ok(String::new());
        }
        let available = self.models.langs();
        let lang_refs: Vec<&str> = match language {
            Some(l) if available.contains(&l) => vec![l],
            _ => vec![self.lang.as_str()],
        };
        let tr = tinyasr::Transcription::new(&self.models, pcm, &lang_refs, tinyasr::DEFAULT_BEAM);

        let mut text = String::new();
        for piece in tr {
            for w in &piece {
                if !text.is_empty() && !w.join {
                    text.push(' ');
                }
                text.push_str(&w.text);
            }
        }
        Ok(text)
    }

    pub fn lang(&self) -> &str {
        &self.lang
    }
}

/// Read model file bytes, decompressing `.gz` into `cache_dir` on first use.
fn read_model_bytes(path: &Path, cache_dir: &Path) -> Result<Vec<u8>> {
    let name = path
        .file_name()
        .context("model path has no file name")?
        .to_string_lossy()
        .to_string();

    if !name.ends_with(".gz") {
        return std::fs::read(path).with_context(|| format!("read {}", path.display()));
    }

    // Decompressed target: same name minus .gz, inside cache_dir.
    let target_name = name.trim_end_matches(".gz");
    let target = cache_dir.join(target_name);
    if target.exists() {
        return std::fs::read(&target).with_context(|| format!("read {}", target.display()));
    }

    std::fs::create_dir_all(cache_dir)?;
    let input = std::fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut gz = flate2::read::GzDecoder::new(input);
    let mut out =
        std::fs::File::create(&target).with_context(|| format!("create {}", target.display()))?;
    std::io::copy(&mut gz, &mut out)?;
    info!("decompressed {} -> {}", path.display(), target.display());
    std::fs::read(&target).with_context(|| format!("read {}", target.display()))
}
