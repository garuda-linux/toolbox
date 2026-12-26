//! Where the helper and the programs that raise it lie.

use std::path::{Path, PathBuf};

use crate::catalogs::Build;

/// The installed helper. Off `PATH`, and the polkit actions pin it.
const INSTALLED_HELPER: &str = "/usr/lib/garuda-toolbox/garuda-toolbox-helper";
const HELPER_NAME: &str = "garuda-toolbox-helper";

/// A root tool (`pkexec`, `sudo`) at its Arch place `fixed`.
///
/// A development build also looks on `PATH`, as NixOS keeps them in
/// `/run/wrappers/bin`, but only takes a setuid root copy: a dev shell may
/// put the Nix store's plain one first. A release never searches `PATH`
/// for the program it hands root to.
pub fn root_tool(
    name: &str,
    fixed: &str,
    path: Option<&std::ffi::OsStr>,
    build: Build,
    setuid_root: impl Fn(&Path) -> bool,
) -> PathBuf {
    let on_path = path
        .filter(|_| build == Build::Development)
        .into_iter()
        .flat_map(std::env::split_paths)
        .map(|dir| dir.join(name))
        .find(|candidate| setuid_root(candidate));

    on_path.unwrap_or_else(|| PathBuf::from(fixed))
}

/// Only a root-owned setuid program can raise its child to root.
pub fn is_setuid_root(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt as _;

    const SETUID: u32 = 0o4000;
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.uid() == 0 && meta.mode() & SETUID != 0)
}

/// The installed helper, or in a debug build the one built beside the
/// app (polkit then uses pkexec's generic action and asks every time).
pub fn helper_path() -> PathBuf {
    let beside_app = std::env::current_exe()
        .ok()
        .and_then(|app| app.parent().map(|dir| dir.join(HELPER_NAME)))
        .filter(|helper| helper.is_file());

    match beside_app {
        Some(helper) if cfg!(debug_assertions) => helper,
        Some(_) | None => PathBuf::from(INSTALLED_HELPER),
    }
}
