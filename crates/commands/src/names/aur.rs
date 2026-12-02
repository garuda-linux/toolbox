#[cfg(test)]
mod tests;

use std::path::Path;

use toolbox_aur::Cache;
use toolbox_cli::complete::Names;
use toolbox_config::Paths;

use super::cache;

/// The names of the copy, kept beside the other lists until the copy
/// changes. Reading the copy takes most of a second. Without a copy there
/// are none, as a shell waits on a Tab and a download takes minutes.
pub fn of() -> Vec<String> {
    of_copy(&copy())
}

fn of_copy(aur: &Cache) -> Vec<String> {
    if aur.modified().is_none() {
        return Vec::new();
    }

    let stamp = || u64::try_from(aur.modified()?.as_second()).ok();
    remembered(cache::dir().as_deref(), stamp, || names(aur))
}

/// The copy in the cache folder.
pub fn copy() -> Cache {
    Cache::system(Paths::from_process().aur_dir())
}

/// The list `dir` keeps for the copy's `stamp`, else `read`'s names. They
/// are kept only when the stamp is the same before and after, so a copy
/// that was replaced meanwhile never stands for the names of the old one.
fn remembered(
    dir: Option<&Path>,
    stamp: impl Fn() -> Option<u64>,
    read: impl FnOnce() -> Vec<String>,
) -> Vec<String> {
    let before = stamp();
    if let (Some(dir), Some(before)) = (dir, before)
        && let Some(found) = cache::read_stamped(dir, Names::AurPackages, before)
    {
        return found;
    }

    let found = read();
    if let (Some(dir), Some(after)) = (dir, stamp())
        && before == Some(after)
    {
        cache::write(dir, Names::AurPackages, after, &found);
    }

    found
}

/// Every package of the copy on disk. A Tab never downloads, not even
/// for a copy removed since [`of_copy`] looked: `packages search --aur`
/// and the window do that.
pub fn names(aur: &Cache) -> Vec<String> {
    aur.on_disk()
        .map(|index| {
            index
                .packages
                .iter()
                .map(|package| package.name.as_str().to_owned())
                .collect()
        })
        .unwrap_or_default()
}
