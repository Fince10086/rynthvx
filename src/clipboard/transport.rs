use std::{fs, io::Read, path::PathBuf};

/// The clipboard file shared with Synthesizer V, when its root directory can be located.
fn shared_path() -> Option<PathBuf> {
    #[cfg(windows)]
    let root = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let root =
        std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support"));
    #[cfg(target_os = "linux")]
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")));
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    let root: Option<PathBuf> = None;
    root.filter(|p| p.is_absolute())
        .map(|p| p.join("Dreamtonics/shared/clipboard"))
}

/// A user-owned clipboard file used when the shared directory is not writable, such as a
/// `Dreamtonics` folder created by an installer with root ownership on macOS.
fn fallback_path() -> Option<PathBuf> {
    crate::platform::settings_directory().ok().map(|dir| dir.join("clipboard"))
}

fn paths() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = shared_path().into_iter().collect();
    if let Some(fallback) = fallback_path() && !paths.contains(&fallback) {
        paths.push(fallback);
    }
    paths
}

fn read_paths(paths: &[PathBuf]) -> Vec<Result<Vec<u8>, String>> {
    paths
        .iter()
        .map(|path| {
            let mut bytes = Vec::new();
            let file = fs::File::open(path)
                .map_err(|_| "Clipboard data is unavailable.".to_string())?;
            file.take(super::MAX_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| "Clipboard data is unavailable.".to_string())?;
            if bytes.len() as u64 > super::MAX_BYTES {
                return Err("Clipboard data is too large.".into());
            }
            Ok(bytes)
        })
        .collect()
}

fn write_paths(paths: &[PathBuf], bytes: &[u8]) -> Result<(), String> {
    let mut error = "Clipboard directory is unavailable.".to_string();
    for path in paths {
        let Some(parent) = path.parent() else { continue };
        if fs::create_dir_all(parent).is_err() {
            continue;
        }
        match crate::storage::atomic_write(path, bytes) {
            Ok(()) => return Ok(()),
            Err(cause) => error = cause,
        }
    }
    Err(error)
}

pub(super) fn read_all() -> Vec<Result<Vec<u8>, String>> {
    read_paths(&paths())
}

pub(super) fn write(bytes: &[u8]) -> Result<(), String> {
    write_paths(&paths(), bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "rynthvx-clipboard-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn write_falls_back_when_shared_directory_is_unavailable() {
        let root = temp_root("fallback");
        let blocked = root.join("Dreamtonics");
        fs::write(&blocked, b"not a directory").unwrap();
        let primary = blocked.join("shared/clipboard");
        let fallback = root.join("RynthVX/clipboard");
        write_paths(&[primary.clone(), fallback.clone()], b"payload").unwrap();
        assert!(!primary.exists());
        assert_eq!(fs::read(&fallback).unwrap(), b"payload");
        let results = read_paths(&[primary, fallback]);
        assert!(results[0].is_err());
        assert_eq!(results[1].as_ref().unwrap().as_slice(), b"payload");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn write_prefers_shared_directory_when_writable() {
        let root = temp_root("primary");
        let primary = root.join("Dreamtonics/shared/clipboard");
        let fallback = root.join("RynthVX/clipboard");
        write_paths(&[primary.clone(), fallback.clone()], b"payload").unwrap();
        assert_eq!(fs::read(&primary).unwrap(), b"payload");
        assert!(!fallback.exists());
        let _ = fs::remove_dir_all(root);
    }
}