//! A `boot set` value as the page's [`Edit`], refused where the page would
//! never offer it.

use std::path::Path;

use toolbox_cli::args::{BootKey, BootSet};
use toolbox_core::features::boot::edit::{BootEditError, Edit};
use toolbox_core::features::boot::view::entries;
use toolbox_core::features::boot::{FIRST_ENTRY, Flag};
use toolbox_plan::{GrubMenu, GrubPicture, GrubThemeFile, GrubTimeout, PlymouthTheme, Toggle};

use crate::change::{Refused, why};

/// The page's edit behind `args`. `menu` is read only for the default
/// entry.
///
/// # Errors
///
/// [`Refused::Usage`] for a value the setting does not take,
/// [`Refused::Unknown`] for an entry the boot menu does not list and
/// [`Refused::Unavailable`] when the menu could not be read.
pub fn setting(args: &BootSet, menu: impl FnOnce() -> Option<GrubMenu>) -> Result<Edit, Refused> {
    let value = args.value.as_str();
    let change = match args.key {
        BootKey::Default => Edit::Default(listed_entry(value, menu)?),
        BootKey::Timeout => Edit::Timeout(seconds(value)?),
        BootKey::Remember => Edit::Remember {
            on: toggle(value)?,
            fallback: FIRST_ENTRY.to_owned(),
        },
        BootKey::Submenus => Edit::Submenus(toggle(value)?),
        BootKey::OsProber => Edit::OsProber(toggle(value)?),
        BootKey::Quiet => Edit::Flag(Flag::Quiet, toggle(value)?),
        BootKey::Splash => Edit::Flag(Flag::Splash, toggle(value)?),
        BootKey::MitigationsOff => Edit::Flag(Flag::MitigationsOff, toggle(value)?),
        BootKey::Sysrq => Edit::Flag(Flag::SysRq, toggle(value)?),
        BootKey::Background => {
            Edit::Background(existing_file(value, |path| GrubPicture::new(path).is_ok())?)
        }
        BootKey::Theme => Edit::Theme(existing_file(value, |path| {
            GrubThemeFile::new(path).is_ok()
        })?),
        BootKey::Plymouth => Edit::PlymouthTheme(plymouth_theme(value)?),
        BootKey::Editor | BootKey::AutoEntries | BootKey::AutoFirmware => {
            return Err(Refused::Rule(
                "this is a systemd-boot setting, this system starts with GRUB".to_owned(),
            ));
        }
    };

    Ok(change)
}

/// The page lists the menu's entries as [`entries`] gives them, and only
/// those, so `saved` or a position is no default either.
fn listed_entry(value: &str, menu: impl FnOnce() -> Option<GrubMenu>) -> Result<String, Refused> {
    let menu = menu().ok_or_else(|| {
        Refused::Unavailable("not available: the boot menu could not be read".to_owned())
    })?;

    let rows = entries(Some(&menu));
    let ids: Vec<String> = rows
        .iter()
        .map(|row| row.entry.as_str().to_owned())
        .collect();

    if ids.iter().any(|id| id == value) {
        return Ok(value.to_owned());
    }

    let text = format!("the boot menu has no entry `{value}`, see `boot entries`");
    Err(Refused::Unknown(text).hinted(value, ids.iter().map(String::as_str)))
}

/// The page takes a picture or a theme from a file dialog, so it always
/// exists. A path the file's own rule refuses is left to that rule, which
/// names it, and a path that may exist is let through.
fn existing_file(value: &str, valid: impl FnOnce(&str) -> bool) -> Result<Option<String>, Refused> {
    let file = path_or_none(value);
    let missing = file
        .as_deref()
        .is_some_and(|path| valid(path) && matches!(Path::new(path).try_exists(), Ok(false)));

    if missing {
        return Err(Refused::Unknown(format!("there is no file `{value}`")));
    }

    Ok(file)
}

pub(super) fn toggle(value: &str) -> Result<Toggle, Refused> {
    crate::settings::on_off(value)
        .map(Toggle::from_on)
        .map_err(|error| Refused::Usage(error.to_string()))
}

fn path_or_none(value: &str) -> Option<String> {
    (value != "none").then(|| value.to_owned())
}

/// A timeout the menu takes, else a usage error as `settings set` gives.
fn seconds(value: &str) -> Result<i64, Refused> {
    value
        .parse()
        .ok()
        .filter(|seconds| GrubTimeout::new(*seconds).is_ok())
        .ok_or_else(|| Refused::Usage(why::boot_edit(&BootEditError::OutOfRange, value)))
}

/// Why `edit` has nothing to do: the boot menu has it already.
pub fn unchanged(edit: &Edit) -> String {
    let on = |on: bool| if on { "on" } else { "off" };

    match edit {
        Edit::Default(entry) => format!("`{entry}` is the default entry already"),
        Edit::Timeout(-1) => "the menu waits for a key already".to_owned(),
        Edit::Timeout(seconds) => format!("the menu waits {seconds} seconds already"),
        Edit::Remember {
            on: wish,
            fallback: _,
        } => {
            format!("remembering the last entry is {} already", on(wish.is_on()))
        }
        Edit::Submenus(wish) => format!("submenus are {} already", on(wish.is_on())),
        Edit::OsProber(wish) => format!("os-prober is {} already", on(wish.is_on())),
        Edit::AddParameter { text, confirmed: _ } => format!("`{text}` is set already"),
        Edit::RemoveParameter(text) => format!("`{text}` is not set"),
        Edit::Flag(flag, wish) => {
            format!("`{}` is {} already", flag.parameter(), on(wish.is_on()))
        }
        Edit::Background(Some(path)) => format!("{path} is the background already"),
        Edit::Background(None) => "the menu has no background".to_owned(),
        Edit::Theme(Some(path)) => format!("{path} is the theme already"),
        Edit::Theme(None) => "the menu has no theme".to_owned(),
        Edit::PlymouthTheme(theme) => format!("{theme} is the Plymouth theme already"),
    }
}

/// A theme name the rule refuses is a usage error, in the words `edit`
/// would give it.
fn plymouth_theme(value: &str) -> Result<PlymouthTheme, Refused> {
    PlymouthTheme::new(value)
        .map_err(|invalid| Refused::Usage(why::boot_edit(&BootEditError::Invalid(invalid), value)))
}
