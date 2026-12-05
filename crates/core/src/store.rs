//! Writing `models.yml` safely: backup, atomic replace, post-write validation,
//! restore on failure (ADR-0001, ticket #2).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum CommitError {
    Io(std::io::Error),
    /// The file was written but `omp` rejected it; the previous bytes are back.
    Rejected(String),
}

impl std::fmt::Display for CommitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CommitError::Io(e) => write!(f, "{e}"),
            CommitError::Rejected(m) => write!(f, "{m}"),
        }
    }
}

impl From<std::io::Error> for CommitError {
    fn from(e: std::io::Error) -> Self {
        CommitError::Io(e)
    }
}

pub fn backup_path(path: &Path) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{name}.bak-{stamp}"))
}

pub fn backup(path: &Path) -> std::io::Result<Option<PathBuf>> {
    if !path.exists() {
        return Ok(None);
    }
    let target = backup_path(path);
    fs::copy(path, &target)?;
    Ok(Some(target))
}

/// Write a sibling temp file, fsync it, then rename over the target so a crash
/// leaves either the old file or the new one, never a half-written one.
pub fn atomic_write(path: &Path, contents: &str) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp = dir.join(format!(
        ".{}.tmp-{}",
        path.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(contents.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Backs up, writes, validates, and restores the backup when validation fails.
pub fn commit(
    path: &Path,
    yaml: &str,
    validate: impl FnOnce() -> Result<(), String>,
) -> Result<(), CommitError> {
    let previous = fs::read(path).ok();
    let backup = backup(path)?;
    atomic_write(path, yaml)?;
    match validate() {
        Ok(()) => Ok(()),
        Err(reason) => {
            match (&backup, &previous) {
                (Some(b), _) => {
                    let _ = fs::copy(b, path);
                }
                (None, Some(bytes)) => {
                    let _ = fs::write(path, bytes);
                }
                (None, None) => {
                    let _ = fs::remove_file(path);
                }
            }
            Err(CommitError::Rejected(reason))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static N: AtomicUsize = AtomicUsize::new(0);

    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "omp-manager-store-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn commit_replaces_file_and_leaves_backup() {
        let dir = scratch();
        let path = dir.join("models.yml");
        fs::write(&path, "old: true\n").unwrap();

        commit(&path, "new: true\n", || Ok(())).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new: true\n");
        let backups: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".bak-"))
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read_to_string(backups[0].path()).unwrap(), "old: true\n");
    }

    #[test]
    fn rejected_write_restores_previous_bytes() {
        let dir = scratch();
        let path = dir.join("models.yml");
        fs::write(&path, "old: true\n").unwrap();

        let err = commit(&path, "broken: [\n", || Err("omp 拒绝了文件".into())).unwrap_err();
        assert!(matches!(err, CommitError::Rejected(_)));
        assert_eq!(fs::read_to_string(&path).unwrap(), "old: true\n");
    }

    #[test]
    fn first_write_failing_leaves_no_file() {
        let dir = scratch();
        let path = dir.join("models.yml");
        let err = commit(&path, "broken: [\n", || Err("bad".into())).unwrap_err();
        assert!(matches!(err, CommitError::Rejected(_)));
        assert!(!path.exists());
    }

    #[test]
    fn no_temp_files_left_behind() {
        let dir = scratch();
        let path = dir.join("models.yml");
        commit(&path, "a: 1\n", || Ok(())).unwrap();
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty());
    }
}
