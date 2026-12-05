//! A `boot set` value as the page's [`Edit`], refused where the page would
//! never offer it.

use std::path::Path;

use toolbox_cli::args::{BootKey, BootSet};
use toolbox_core::features::boot::edit::{BootEditError, Edit};
use toolbox_core::features::boot::view::entries;
use toolbox_core::features::boot::{FIRST_ENTRY, Flag};
use toolbox_plan::{GrubMenu, GrubPicture, Toggle};

use crate::change::{Refused, why};

/// The page's edit behind `args`. `menu` is read only for the default
/// entry.
///
/// # Errors
///
/// [`Refused::Rule`] for a value the setting does not take,
/// [`Refused::Unknown`] for an entry the boot menu does not list and
/// [`Refused::Unavailable`] when the menu could not be read.
pub fn setting(args: &BootSet, menu: impl FnOnce() -> Option<GrubMenu>) -> Result<Edit, Refused> {
    let value = args.value.as_str();
    let change = match args.key {
        BootKey::Default => Edit::Default(listed_entry(value, menu)?),
        BootKey::Timeout => Edit::Timeout(
            value
                .parse()
                .map_err(|_nan| Refused::Rule(why::boot_edit(BootEditError::OutOfRange, value)))?,
        ),
        BootKey::Remember => Edit::Remember {
            on: toggle(value)?,
            fallback: FIRST_ENTRY.to_owned(),
        },
        BootKey::Submenus => Edit::Submenus(on_off(value)?),
        BootKey::OsProber => Edit::OsProber(on_off(value)?),
        BootKey::Quiet => Edit::Flag(Flag::Quiet, toggle(value)?),
        BootKey::Splash => Edit::Flag(Flag::Splash, toggle(value)?),
        BootKey::MitigationsOff => Edit::Flag(Flag::MitigationsOff, toggle(value)?),
        BootKey::Sysrq => Edit::Flag(Flag::SysRq, toggle(value)?),
        BootKey::Background => Edit::Background(existing_picture(value)?),
        BootKey::Theme => Edit::Theme(path_or_none(value)),
        BootKey::Plymouth => Edit::PlymouthTheme(value.to_owned()),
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

/// The page takes a picture from a file dialog, so it always exists. A path
/// the picture's rule refuses is left to that rule, which names it.
fn existing_picture(value: &str) -> Result<Option<String>, Refused> {
    let picture = path_or_none(value);
    let missing = picture.as_deref().is_some_and(|path| {
        GrubPicture::new(path).is_ok() && matches!(Path::new(path).try_exists(), Ok(false))
    });

    if missing {
        return Err(Refused::Unknown(format!("there is no file `{value}`")));
    }

    Ok(picture)
}

fn on_off(value: &str) -> Result<bool, Refused> {
    crate::settings::on_off(value).map_err(|error| Refused::Rule(error.to_string()))
}

fn toggle(value: &str) -> Result<Toggle, Refused> {
    on_off(value).map(Toggle::from_on)
}

fn path_or_none(value: &str) -> Option<String> {
    (value != "none").then(|| value.to_owned())
}
