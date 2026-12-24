//! Where the log file goes: the state folder, or without a home a private
//! folder of the user below the system temporary folder.

#[cfg(test)]
mod tests;

use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _};
use std::path::{Path, PathBuf};

use toolbox_config::Paths;

#[derive(Debug, thiserror::Error)]
enum NotPrivateError {
    #[error("{0}")]
    Unreadable(std::io::Error),
    #[error("not a folder")]
    NoFolder,
    #[error("owned by uid {0}")]
    Owner(u32),
    #[error("mode {0:o}")]
    Writable(u32),
}

/// The folder for the log file. `None` when the temporary fallback is not
/// safe to use, the log then goes to stderr alone.
pub fn log_dir(paths: &Paths) -> Option<PathBuf> {
    paths.own_state_dir().or_else(|| {
        temporary(&fallback(
            &std::env::temp_dir(),
            rustix::process::getuid().as_raw(),
        ))
    })
}

/// One folder per user, as the first to make a shared name would own it.
fn fallback(temp: &Path, uid: u32) -> PathBuf {
    temp.join(format!("garuda-toolbox-{uid}"))
}

fn temporary(dir: &Path) -> Option<PathBuf> {
    match private_folder(dir) {
        Ok(()) => Some(dir.to_owned()),
        Err(reason) => {
            tracing::warn!(
                "{} is not a private folder ({reason}), logging to stderr only",
                dir.display()
            );
            None
        }
    }
}

/// Creates `dir` as 0700 when it is missing, then checks what is there.
/// The temporary folder is shared, so another user may have made `dir`
/// first as a link or as a writable folder. Only a real folder of ours that
/// nobody else can write counts, and the check never follows a link.
fn private_folder(dir: &Path) -> Result<(), NotPrivateError> {
    if let Err(error) = std::fs::DirBuilder::new().mode(0o700).create(dir)
        && error.kind() != std::io::ErrorKind::AlreadyExists
    {
        return Err(NotPrivateError::Unreadable(error));
    }

    let meta = std::fs::symlink_metadata(dir).map_err(NotPrivateError::Unreadable)?;

    if !meta.file_type().is_dir() {
        return Err(NotPrivateError::NoFolder);
    }

    if meta.uid() != rustix::process::getuid().as_raw() {
        return Err(NotPrivateError::Owner(meta.uid()));
    }

    if meta.mode() & 0o022 != 0 {
        return Err(NotPrivateError::Writable(meta.mode() & 0o7777));
    }

    Ok(())
}
