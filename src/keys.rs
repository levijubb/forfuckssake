use serde_json::{Map, Value};
use std::env;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub type Keys = Map<String, Value>;

/// Kept out of ~/.config because people often publish that folder with their dotfiles.
pub fn path() -> Result<PathBuf, String> {
    let data = match env::var_os("XDG_DATA_HOME").map(PathBuf::from) {
        Some(dir) if dir.is_absolute() => dir,
        _ => PathBuf::from(env::var_os("HOME").ok_or("HOME is not set")?).join(".local/share"),
    };
    Ok(data.join("forfuckssake/keys.json"))
}

pub fn load(path: &Path) -> Result<Keys, String> {
    let fail = |e: String| format!("can't read {}: {e}", path.display());
    match fs::read(path) {
        Ok(data) => serde_json::from_slice(&data).map_err(|e| fail(e.to_string())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Keys::new()),
        Err(e) => Err(fail(e.to_string())),
    }
}

/// Replaces the file in one step, readable only by its owner from the moment it exists.
pub fn save(path: &Path, keys: &Keys) -> Result<(), String> {
    let write = || -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
        }
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)?;
        let result = file
            .write_all(format!("{:#}\n", Value::Object(keys.clone())).as_bytes())
            .and_then(|()| fs::rename(&temp, path));
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result
    };
    write().map_err(|e| format!("can't write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn saved_keys_are_private_and_load_again() {
        let dir = env::temp_dir().join(format!("ffs-keys-{}", std::process::id()));
        let path = dir.join("a/keys.json");
        assert!(load(&path).unwrap().is_empty());
        let mut keys = Keys::new();
        for value in ["one", "two"] {
            keys.insert("openai".into(), value.into());
            save(&path, &keys).unwrap();
            assert_eq!(load(&path).unwrap(), keys);
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert_eq!(fs::read_dir(dir.join("a")).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
