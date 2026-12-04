//! App icons from the `AppStream` icon cache, for packages whose name is no
//! icon of the theme. `archlinux-appstream-data` installs one PNG per app
//! as `<package>_<icon>.png` in `<root>/<repository>/<size>/`.

#[cfg(test)]
mod tests;

use core::ops::Bound;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

const ESCAPED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'/')
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

/// Where the `AppStream` data puts its icons: the current location first,
/// then the one of older releases.
const SYSTEM_ROOTS: [&str; 2] = ["/usr/share/swcatalog/icons", "/usr/share/app-info/icons"];

/// The sizes the cache holds, largest first: a list row scales down well.
const SIZES: [&str; 3] = ["128x128", "64x64", "48x48"];

/// Arch ships its icon cache as JPEG XL, older caches as PNG, some as
/// SVG.
const EXTENSIONS: [&str; 3] = ["jxl", "png", "svg"];

pub trait AppIconSource: Send + Sync {
    fn icon_file(&self, package: &str) -> Option<PathBuf>;
}

/// [`AppIconSource`] over the `AppStream` icon cache, read once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppStreamIcons {
    /// Every icon by file name, the largest size of a name kept.
    files: BTreeMap<String, PathBuf>,
}

impl AppStreamIcons {
    /// Reads the system's icon cache. Blocks on the file system.
    pub fn system() -> Self {
        let roots: Vec<&Path> = SYSTEM_ROOTS.iter().map(Path::new).collect();

        Self::scan(&roots)
    }

    /// Missing folders count as empty.
    pub fn scan(roots: &[&Path]) -> Self {
        let mut files = BTreeMap::new();

        for size in SIZES {
            for repository in roots.iter().flat_map(|root| subfolders(root)) {
                for (name, path) in icons_in(&repository.join(size)) {
                    files.entry(name).or_insert(path);
                }
            }
        }

        Self { files }
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.files.len()
    }

    /// Whether the cache holds no icon (no `AppStream` data installed).
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
}

impl AppIconSource for AppStreamIcons {
    /// `<package>.<extension>` first, else the first `<package>_<icon>`.
    fn icon_file(&self, package: &str) -> Option<PathBuf> {
        if package.is_empty() {
            return None;
        }

        let exact = EXTENSIONS
            .map(|extension| format!("{package}.{extension}"))
            .into_iter()
            .find_map(|name| self.files.get(&name).cloned());

        exact.or_else(|| {
            let prefix = format!("{package}_");

            self.files
                .range::<str, _>((Bound::Included(prefix.as_str()), Bound::Unbounded))
                .next()
                .filter(|(name, _)| name.starts_with(&prefix))
                .map(|(_, path)| path.clone())
        })
    }
}

/// `path` as a `file://` URL for the UI, with every byte outside the
/// unreserved set and `/` percent-encoded.
pub fn file_url(path: &Path) -> String {
    format!(
        "file://{}",
        utf8_percent_encode(&path.to_string_lossy(), ESCAPED)
    )
}

/// The local path of a `file://` URL, as a file chooser hands it back.
/// `None` for another scheme, a host, a broken escape or a path that is
/// no UTF-8.
pub fn file_path(url: &str) -> Option<String> {
    let encoded = url.strip_prefix("file://")?;
    if !encoded.starts_with('/') {
        return None;
    }

    // percent-encoding keeps a broken escape as it is.
    let well_formed = encoded.split('%').skip(1).all(|after| {
        after
            .as_bytes()
            .get(..2)
            .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit))
    });

    well_formed
        .then(|| percent_decode_str(encoded).decode_utf8().ok())
        .flatten()
        .map(Cow::into_owned)
}

fn subfolders(root: &Path) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();

    folders.sort();
    folders
}

fn icons_in(folder: &Path) -> Vec<(String, PathBuf)> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let picture = Path::new(&name)
                .extension()
                .is_some_and(|extension| EXTENSIONS.iter().any(|known| extension == *known));

            picture.then(|| (name, entry.path()))
        })
        .collect()
}
