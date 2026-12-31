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
    // Decompress to a unique temp file in the same directory, then rename it
    // into place atomically. On Windows `rename` fails if the target exists,
    // which can happen when two processes race; in that case the other
    // process already produced the target, so just drop our temp file.
    let tmp = cache_dir.join(format!(
        ".{}.{}.{}.tmp",
        target_name,
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let decompress = || -> Result<()> {
        let input = std::fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
        let mut gz = flate2::read::GzDecoder::new(input);
        let mut out = std::fs::File::create(&tmp)
            .with_context(|| format!("create {}", tmp.display()))?;
        std::io::copy(&mut gz, &mut out).with_context(|| format!("decompress {}", path.display()))?;
        out.sync_all().ok();
        Ok(())
    };
    if let Err(e) = decompress() {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp, &target) {
        let _ = std::fs::remove_file(&tmp);
        if !target.exists() {
            return Err(e).with_context(|| format!("rename {} -> {}", tmp.display(), target.display()));
        }
    } else {
        info!("decompressed {} -> {}", path.display(), target.display());
    }
    std::fs::read(&target).with_context(|| format!("read {}", target.display()))
}

static TEMP_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn unique_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tinyasr-test-{}-{}-{}",
            tag,
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_gz(path: &Path, data: &[u8]) {
        let file = std::fs::File::create(path).unwrap();
        let mut enc = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        enc.write_all(data).unwrap();
        enc.finish().unwrap();
    }

    #[test]
    fn gz_is_decompressed_into_cache_and_reused() {
        let root = unique_dir("gz");
        let src = root.join("model.bin.gz");
        let cache = root.join("cache");
        let payload = b"hello tinyasr model bytes".repeat(100);
        write_gz(&src, &payload);

        let first = read_model_bytes(&src, &cache).unwrap();
        assert_eq!(first, payload);

        let target = cache.join("model.bin");
        assert!(target.exists());
        assert_eq!(std::fs::read(&target).unwrap(), payload);
        // no leftover temp files
        let leftovers: Vec<_> = std::fs::read_dir(&cache)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());

        // Second call reads from cache even if the source is gone.
        std::fs::remove_file(&src).unwrap();
        let second = read_model_bytes(&src, &cache).unwrap();
        assert_eq!(second, payload);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn bad_gz_leaves_no_temp_file() {
        let root = unique_dir("bad");
        let src = root.join("broken.bin.gz");
        let cache = root.join("cache");
        std::fs::write(&src, b"not gzip data").unwrap();

        assert!(read_model_bytes(&src, &cache).is_err());
        assert!(!cache.join("broken.bin").exists());
        let leftovers: Vec<_> = std::fs::read_dir(&cache)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
                    .collect()
            })
            .unwrap_or_default();
        assert!(leftovers.is_empty());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn non_gz_is_read_directly() {
        let root = unique_dir("raw");
        let src = root.join("model.tzf");
        std::fs::write(&src, b"raw-bytes").unwrap();
        let cache = root.join("cache");
        assert_eq!(read_model_bytes(&src, &cache).unwrap(), b"raw-bytes");
        let _ = std::fs::remove_dir_all(&root);
    }
}
