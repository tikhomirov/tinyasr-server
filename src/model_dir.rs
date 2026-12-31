use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// Каталог моделей по умолчанию для Linux/macOS.
#[cfg(not(windows))]
pub const DEFAULT_MODEL_DIR: &str = "/opt/tinyasr/models";

/// Каталог моделей по умолчанию на Windows: `models` рядом с исполняемым файлом.
#[cfg(windows)]
fn default_model_dir() -> Result<PathBuf> {
    let exe = std::env::current_exe()
        .context("failed to determine path to the executable (current_exe)")?;
    windows_model_dir_for_exe(&exe)
}

/// Каталог моделей по умолчанию для Unix-систем.
#[cfg(not(windows))]
fn default_model_dir() -> Result<PathBuf> {
    Ok(PathBuf::from(DEFAULT_MODEL_DIR))
}

/// Чистая функция выбора каталога моделей:
/// заданный через env путь имеет приоритет и используется как есть,
/// иначе берётся результат `default_dir`.
pub fn resolve_model_dir_with<F>(env_value: Option<&str>, default_dir: F) -> Result<PathBuf>
where
    F: FnOnce() -> Result<PathBuf>,
{
    match env_value {
        Some(value) => Ok(PathBuf::from(value)),
        None => default_dir(),
    }
}

/// Каталог моделей с учётом `TINYASR_MODEL_DIR` и платформенного значения по умолчанию.
pub fn resolve_model_dir() -> Result<PathBuf> {
    let env_value = std::env::var("TINYASR_MODEL_DIR").ok();
    resolve_model_dir_with(env_value.as_deref(), default_model_dir)
}

/// Чистый вариант для Windows: `models` рядом с переданным путём к exe.
#[cfg(any(windows, test))]
pub fn windows_model_dir_for_exe(exe: &Path) -> Result<PathBuf> {
    let dir = exe
        .parent()
        .context("failed to determine the directory of the executable")?;
    Ok(dir.join("models"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_takes_priority_over_default() {
        let dir = resolve_model_dir_with(Some("/custom/models"), || {
            panic!("default must not be called when env is set")
        })
        .unwrap();
        assert_eq!(dir, PathBuf::from("/custom/models"));
    }

    #[test]
    fn env_value_is_used_as_is() {
        let dir = resolve_model_dir_with(Some("./models"), || Ok(PathBuf::from("/default"))).unwrap();
        assert_eq!(dir, PathBuf::from("./models"));
    }

    #[test]
    fn default_used_when_env_missing() {
        let dir =
            resolve_model_dir_with(None, || Ok(PathBuf::from("/some/default"))).unwrap();
        assert_eq!(dir, PathBuf::from("/some/default"));
    }

    #[test]
    fn default_error_is_propagated() {
        let err = resolve_model_dir_with(None, || {
            Err(anyhow::anyhow!("cannot resolve exe dir"))
        })
        .unwrap_err();
        assert!(err.to_string().contains("cannot resolve exe dir"));
    }

    #[test]
    fn default_on_current_os() {
        let dir = resolve_model_dir_with(None, default_model_dir).unwrap();
        #[cfg(windows)]
        {
            let exe = std::env::current_exe().unwrap();
            assert_eq!(dir, exe.parent().unwrap().join("models"));
        }
        #[cfg(not(windows))]
        {
            assert_eq!(dir, PathBuf::from("/opt/tinyasr/models"));
        }
    }

    #[test]
    fn windows_exe_dir_join_models() {
        let dir = windows_model_dir_for_exe(Path::new("/app/bin/tinyasr-server.exe")).unwrap();
        assert_eq!(dir, PathBuf::from("/app/bin/models"));
    }

    #[test]
    fn windows_exe_without_parent_is_error() {
        assert!(windows_model_dir_for_exe(Path::new("/")).is_err());
    }
}
