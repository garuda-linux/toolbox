#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use toolbox_fs::{absent_as_none, read_whole};
use toolbox_plan::VariantArray as _;
use toolbox_plan::lines::lossy;
use toolbox_plan::sdboot::{
    ENTRIES_FOLDER, EspPlace, HEADER_BYTES, LOADER_CONF, LoaderEntry, LoaderSettings, MAX_ENTRIES,
    SdBootMenu, UKI_FOLDER, esp_place, sections,
};

const MOUNTINFO: &str = "proc/self/mountinfo";

const MAX_TEXT_BYTES: usize = 64 << 10;

/// Containers and snap mounts make tables far past 64 KiB, and a cut one
/// can hide the ESP line.
const MAX_MOUNTINFO_BYTES: usize = 1 << 20;

const MAX_OS_RELEASE_BYTES: u32 = 64 << 10;

/// `.uname` holds one kernel release.
const MAX_UNAME_BYTES: u32 = 256;

struct Listing {
    found: Vec<(String, PathBuf)>,
    skipped: usize,
    cut: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum SdBootError {
    #[error("no ESP is mounted")]
    NoEsp,
    #[error("the file is no text")]
    NotText,
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl SdBootError {
    /// The kind a caller asks for the helper or reports by.
    pub fn kind(&self) -> io::ErrorKind {
        match self {
            Self::NoEsp => io::ErrorKind::NotFound,
            Self::NotText => io::ErrorKind::InvalidData,
            Self::Io(error) => error.kind(),
        }
    }
}

/// # Errors
///
/// When no ESP is mounted, or the mount table or `loader.conf` cannot be
/// read. A file that is no entry is left out instead.
pub fn sdboot_menu(root: &Path) -> Result<SdBootMenu, SdBootError> {
    let esp = root.join(esp(root)?.inside());
    let settings = match text(&esp.join(LOADER_CONF)) {
        Ok(conf) => LoaderSettings::parse(&conf),
        Err(SdBootError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
            LoaderSettings::default()
        }
        Err(error) => return Err(error),
    };

    let ukis = files(&esp.join(UKI_FOLDER), ".efi")?;
    let type_one = files(&esp.join(ENTRIES_FOLDER), ".conf")?;
    let listed = ukis.found.len() + type_one.found.len();

    let entries: Vec<LoaderEntry> = ukis
        .found
        .iter()
        .map(|(name, path)| {
            let entry = File::open(path).and_then(|file| uki(name, file));
            (path, entry.map_err(SdBootError::from))
        })
        .chain(type_one.found.iter().map(|(name, path)| {
            let entry = text(path).map(|text| LoaderEntry::type_one(name, &text));
            (path, entry)
        }))
        .filter_map(|(path, entry)| {
            entry
                .inspect_err(|error| tracing::warn!("{} is left out: {error}", path.display()))
                .ok()?
        })
        .collect();

    let mut menu = SdBootMenu {
        default: None,
        settings,
        skipped: ukis.skipped + type_one.skipped + (listed - entries.len()),
        cut: ukis.cut + type_one.cut,
        entries,
    };

    menu.cut_to_limit();
    Ok(menu)
}

pub fn esp(root: &Path) -> Result<EspPlace, SdBootError> {
    let place = || {
        read_whole(&root.join(MOUNTINFO), MAX_MOUNTINFO_BYTES)
            .map(|mountinfo| esp_place(&lossy(mountinfo)))
    };

    if let Some(place) = place()? {
        return Ok(place);
    }

    // An automount shows the ESP only once something opens it. The lookup
    // alone mounts it, whatever it answers.
    for candidate in EspPlace::VARIANTS {
        drop(fs::metadata(root.join(candidate.inside()).join("EFI")));
    }

    place()?.ok_or(SdBootError::NoEsp)
}

/// The ESP is FAT, which has no links, so a plain listing is all there is.
fn files(folder: &Path, suffix: &str) -> io::Result<Listing> {
    let mut listing = Listing {
        found: Vec::new(),
        skipped: 0,
        cut: 0,
    };

    let Some(entries) = absent_as_none(fs::read_dir(folder))? else {
        return Ok(listing);
    };

    for entry in entries {
        let Ok(entry) = entry else {
            listing.skipped += 1;
            continue;
        };

        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }

        let Ok(name) = entry.file_name().into_string() else {
            listing.skipped += 1;
            continue;
        };

        if !name.to_ascii_lowercase().ends_with(suffix) {
            continue;
        }

        if listing.found.len() == MAX_ENTRIES {
            listing.cut += 1;
        } else {
            listing.found.push((name, entry.path()));
        }
    }

    listing.found.sort();
    Ok(listing)
}

/// A UKI the header reader cannot make out still boots, so it keeps its
/// place with its name as title. So does one with a damaged section.
fn uki(name: &str, mut file: impl Read + Seek) -> io::Result<Option<LoaderEntry>> {
    let mut header = Vec::new();

    (&mut file)
        .take(u64::try_from(HEADER_BYTES).unwrap_or(u64::MAX))
        .read_to_end(&mut header)?;

    let found = sections(&header);
    let mut section = |wanted: &str, max: u32| {
        let section = found.iter().find(|section| section.name == wanted)?;
        let mut content = Vec::new();

        file.seek(SeekFrom::Start(section.offset.into()))
            .and_then(|_| {
                (&mut file)
                    .take(section.size.min(max).into())
                    .read_to_end(&mut content)
            })
            .inspect_err(|error| tracing::warn!("{wanted} of {name} counts as missing: {error}"))
            .ok()?;

        Some(String::from_utf8_lossy(&content).into_owned())
    };

    let os_release = section(".osrel", MAX_OS_RELEASE_BYTES);
    let uname = section(".uname", MAX_UNAME_BYTES);

    Ok(LoaderEntry::uki(
        name,
        os_release.as_deref().unwrap_or(""),
        uname.as_deref(),
    ))
}

fn text(path: &Path) -> Result<String, SdBootError> {
    String::from_utf8(read_whole(path, MAX_TEXT_BYTES)?).map_err(|_not_text| SdBootError::NotText)
}
