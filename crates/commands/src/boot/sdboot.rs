#[cfg(test)]
mod tests;

use core::sync::atomic::AtomicBool;
use std::sync::Arc;

use clap::ValueEnum as _;
use serde::Serialize;
use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::{BootKey, BootSet, KernelArgs, Read};
use toolbox_cli::output::Paint;
use toolbox_core::ChangeSet;
use toolbox_core::features::boot::view::{BootEntryId, EntryRow};
use toolbox_core::features::boot::{self as boot, kernel, set_loader};
use toolbox_plan::sdboot::{LoaderSetting, LoaderTimeout, SdBootMenu};
use toolbox_plan::{LoaderDefault, PackageName, Plan, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::boot::{CurrentLoader, SdBootKernel};
use toolbox_system::{BootMenuSource as _, MenuRead, SystemBootMenu};

use super::{entry_listing, unknown_kernel};
use crate::act::run;
use crate::boot::MAX_TIMEOUT;
use crate::change::{Refused, fresh};
use crate::out::{Out, OutputSettings, print_one};
use crate::settings::on_off_text;
use crate::{print, unavailable};

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SdBootView {
    pub loader: &'static str,
    /// As `loader.conf` spells it, a number of seconds or a word.
    #[serde(serialize_with = "serialize_timeout")]
    pub timeout: Option<LoaderTimeout>,
    pub default: Option<LoaderDefault>,
    #[serde(with = "toolbox_plan::option_as_bool")]
    pub editor: Option<Toggle>,
    #[serde(with = "toolbox_plan::option_as_bool")]
    pub auto_entries: Option<Toggle>,
    #[serde(with = "toolbox_plan::option_as_bool")]
    pub auto_firmware: Option<Toggle>,
    pub parameters: Option<Vec<String>>,
    pub plymouth: Option<String>,
}

#[expect(
    clippy::ref_option,
    clippy::trivially_copy_pass_by_ref,
    reason = "serde hands a field over by reference, so the option cannot be taken by value"
)]
fn serialize_timeout<S>(timeout: &Option<LoaderTimeout>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    match timeout {
        Some(timeout) => serializer.collect_str(timeout),
        None => serializer.serialize_none(),
    }
}

pub fn view(menu: &SdBootMenu, kernel: Option<&SdBootKernel>) -> SdBootView {
    let settings = &menu.settings;

    SdBootView {
        loader: "systemd-boot",
        timeout: settings.timeout,
        default: settings.default.clone(),
        editor: settings.editor,
        auto_entries: settings.auto_entries,
        auto_firmware: settings.auto_firmware,
        parameters: kernel.map(|kernel| {
            kernel
                .cmdline
                .line
                .split_whitespace()
                .map(str::to_owned)
                .collect()
        }),
        plymouth: kernel
            .and_then(|kernel| kernel.theme.as_ref())
            .map(ToString::to_string),
    }
}

/// The rows `boot set default` may name: a snapshot entry goes when
/// snapper deletes it.
pub fn rows(menu: &SdBootMenu) -> Vec<EntryRow> {
    menu.choosable()
        .map(|entry| EntryRow {
            entry: BootEntryId::SdBoot(entry.id.clone()),
            title: entry.title.clone(),
            parent: None,
        })
        .collect()
}

pub fn show(read: Read, snapshot: &Snapshot, out: &mut Out<'_>) -> Exit {
    let Some(menu) = read_menu(out.settings()) else {
        return unavailable("the systemd-boot menu could not be read", out);
    };

    print_one(read, &view(&menu, kernel(snapshot)), out, text);
    Exit::Success
}

fn text(paint: Paint, view: &SdBootView) -> String {
    let unset = |value: Option<Toggle>| value.map_or("", |on| on_off_text(on.is_on()));
    let parameters = view
        .parameters
        .as_ref()
        .map_or_else(String::new, |list| list.join(" "));

    let timeout = view
        .timeout
        .map_or_else(String::new, |timeout| timeout.to_string());

    let facts = paint.facts(
        "Boot menu (systemd-boot)",
        &[
            (
                "default",
                view.default.as_ref().map_or("", LoaderDefault::as_str),
            ),
            ("timeout", &timeout),
            ("editor", unset(view.editor)),
            ("auto-entries", unset(view.auto_entries)),
            ("auto-firmware", unset(view.auto_firmware)),
            ("parameters", &parameters),
            ("plymouth", view.plymouth.as_deref().unwrap_or("")),
        ],
    );

    format!("{facts}\n")
}

pub fn entries(read: Read, out: &mut Out<'_>) -> Exit {
    match read_menu(out.settings()) {
        Some(menu) => print(read, &rows(&menu), out, entry_listing),
        None => unavailable("the systemd-boot menu could not be read", out),
    }
}

pub fn read_menu(settings: OutputSettings) -> Option<SdBootMenu> {
    let source = SystemBootMenu::system(Arc::new(crate::root::helper(settings)));

    match source.menu(&Arc::new(AtomicBool::new(false))) {
        MenuRead::SdBoot(menu) => Some(menu),
        other @ (MenuRead::Known(_)
        | MenuRead::Missing
        | MenuRead::Refused(_)
        | MenuRead::Unknown(_)
        | MenuRead::Unreadable(_)
        | MenuRead::Cancelled) => {
            tracing::warn!("the systemd-boot menu was not read: {other:?}");
            None
        }
    }
}

pub fn set(args: &BootSet, snapshot: &Snapshot, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    // The page's own edits know where systemd-boot keeps them.
    if is_kernel_key(args.key) {
        return run(
            super::set(args, snapshot, || None),
            args.confirm,
            None,
            runtime,
            out,
        );
    }

    let Some(menu) = read_menu(out.settings()) else {
        return unavailable("the systemd-boot menu could not be read", out);
    };

    let planned = loader_setting(args.key, &args.value, &menu)
        .and_then(|setting| queue(setting, &menu, snapshot));

    run(planned, args.confirm, None, runtime, out)
}

pub fn kernel_default(
    args: &KernelArgs,
    snapshot: &Snapshot,
    runtime: &Runtime,
    out: &mut Out<'_>,
) -> Exit {
    let Some(menu) = read_menu(out.settings()) else {
        return unavailable("the systemd-boot menu could not be read", out);
    };

    let planned = default_kernel(&args.kernel, &menu, snapshot)
        .and_then(|setting| queue(setting, &menu, snapshot));

    run(planned, args.confirm, None, runtime, out)
}

/// # Errors
///
/// [`Refused`] for a kernel that is not installed or has no image yet.
pub fn default_kernel(
    kernel: &PackageName,
    menu: &SdBootMenu,
    snapshot: &Snapshot,
) -> Result<LoaderSetting, Refused> {
    let Some(default) = boot::kernel_default(menu, kernel, snapshot) else {
        let text = format!("systemd-boot has no image of `{kernel}`, see `boot entries`");
        return Err(unknown_kernel(text, kernel, snapshot));
    };

    Ok(LoaderSetting::Default(Some(default)))
}

/// [`set`]'s change onto `changes`, for `queue add`. Only a setting of
/// the loader itself reads `menu`.
///
/// # Errors
///
/// As [`set`] refuses, or [`Refused::Unavailable`] when the menu could
/// not be read.
pub fn set_onto(
    args: &BootSet,
    menu: impl FnOnce() -> Option<SdBootMenu>,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    if is_kernel_key(args.key) {
        return super::edit_onto(super::setting(args, || None)?, snapshot, changes);
    }

    let menu = menu().ok_or_else(|| {
        Refused::Unavailable("not available: the systemd-boot menu could not be read".to_owned())
    })?;

    want_onto(
        loader_setting(args.key, &args.value, &menu)?,
        &menu,
        snapshot,
        changes,
    );
    Ok(())
}

fn queue(setting: LoaderSetting, menu: &SdBootMenu, snapshot: &Snapshot) -> Result<Plan, Refused> {
    fresh(|changes| {
        want_onto(setting, menu, snapshot, changes);
        Ok(())
    })
}

fn want_onto(
    setting: LoaderSetting,
    menu: &SdBootMenu,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) {
    let mut state = snapshot.clone();

    state.insert(CurrentLoader(menu.settings.clone()));
    set_loader(setting, changes, &state);
}

/// # Errors
///
/// [`Refused::Rule`] for a value the setting does not take, an entry the
/// menu lacks, or a setting systemd-boot does not have.
pub fn loader_setting(
    key: BootKey,
    value: &str,
    menu: &SdBootMenu,
) -> Result<LoaderSetting, Refused> {
    let switch = |word: &str| match word {
        "none" => Ok(None),
        other => crate::settings::on_off(other)
            .map(|on| Some(Toggle::from_on(on)))
            .map_err(|error| Refused::Rule(error.to_string())),
    };

    match key {
        BootKey::Default => default(value, menu).map(LoaderSetting::Default),
        BootKey::Timeout => timeout(value).map(LoaderSetting::Timeout),
        BootKey::Remember => crate::settings::on_off(value)
            .map_err(|error| Refused::Rule(error.to_string()))
            .map(|on| LoaderSetting::Default(on.then(LoaderDefault::saved))),
        BootKey::Editor => switch(value).map(LoaderSetting::Editor),
        BootKey::AutoEntries => switch(value).map(LoaderSetting::AutoEntries),
        BootKey::AutoFirmware => switch(value).map(LoaderSetting::AutoFirmware),
        BootKey::Submenus | BootKey::OsProber | BootKey::Background | BootKey::Theme => {
            Err(Refused::Rule(format!(
                "`{}` is a GRUB setting, this system starts with systemd-boot",
                key_name(key)
            )))
        }
        BootKey::Quiet
        | BootKey::Splash
        | BootKey::MitigationsOff
        | BootKey::Sysrq
        | BootKey::Plymouth => Err(Refused::Rule(format!(
            "`{}` is no setting of loader.conf",
            key_name(key)
        ))),
    }
}

/// Built into the UKIs, not read from loader.conf.
pub const fn is_kernel_key(key: BootKey) -> bool {
    matches!(
        key,
        BootKey::Quiet
            | BootKey::Splash
            | BootKey::MitigationsOff
            | BootKey::Sysrq
            | BootKey::Plymouth
    )
}

fn default(value: &str, menu: &SdBootMenu) -> Result<Option<LoaderDefault>, Refused> {
    match value {
        "none" => Ok(None),
        "saved" => Ok(Some(LoaderDefault::saved())),
        id => menu
            .choosable()
            .find(|entry| entry.id.as_str() == id)
            .map(|entry| Some(entry.default_pattern()))
            .ok_or_else(|| {
                Refused::Rule(format!("the menu has no entry `{id}`, see `boot entries`"))
            }),
    }
}

fn timeout(value: &str) -> Result<Option<LoaderTimeout>, Refused> {
    match value {
        "none" => Ok(None),
        "menu-force" => Ok(Some(LoaderTimeout::MenuForce)),
        "menu-hidden" => Ok(Some(LoaderTimeout::MenuHidden)),
        seconds => seconds
            .parse()
            .ok()
            .filter(|seconds| *seconds <= MAX_TIMEOUT)
            .map(|seconds| Some(LoaderTimeout::Seconds(seconds)))
            .ok_or_else(|| {
                Refused::Rule(format!(
                    "`{value}` is no number of seconds 0 to {MAX_TIMEOUT}, menu-force, menu-hidden or none"
                ))
            }),
    }
}

fn key_name(key: BootKey) -> String {
    key.to_possible_value()
        .map_or_else(String::new, |value| value.get_name().to_owned())
}
