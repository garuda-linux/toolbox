//! The Boot Options page's commands, the Kernels page's default kernel
//! and its DKMS builds. Every boot change goes through the page's own
//! [`edit`], so a bad value names the rule the page names.

mod listing;
pub mod sdboot;
mod show;
#[cfg(test)]
mod tests;

use core::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde::Serialize;
use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::{
    BootCommand, BootKey, BootSet, DkmsBuild, DkmsCommand, KernelArgs, ParamCommand,
};
use toolbox_core::features::boot::edit::{Edit, EditProblem, edit};
use toolbox_core::features::boot::{Flag, shown};
use toolbox_core::features::kernels::view::{BootMenus, Listing};
use toolbox_core::features::kernels::{DkmsEntry, DkmsState, set_builds};
use toolbox_core::{ChangeSet, Snapshot, Toggle};
use toolbox_plan::sdboot::SdBootMenu;
use toolbox_plan::{
    DefaultEntry, DkmsBuild as Build, DkmsModuleName, DkmsVersion, GrubMenu, GrubPicture,
    GrubThemeFile, KernelRelease, PackageName, Plan,
};
use toolbox_services::dkms::{DkmsFailure, dkms_answer};
use toolbox_state::boot::BootLoader;
use toolbox_system::{BootMenuSource as _, Dkms, MenuRead, SystemBootMenu};
use toolbox_text::OutsideText;

pub use self::listing::{entry_listing, module_listing};
use super::act::run;
use super::change::{Refused, fresh, page_edit, why};
use super::filter::print_all;
use super::names::kernel_names;
use super::out::failure;
use super::{system, unavailable};
use crate::out::{Out, Settings};

/// The longest timeout in seconds the page takes, for GRUB and systemd-boot
/// alike.
pub const MAX_TIMEOUT: u32 = 300;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct BootView {
    #[serde(serialize_with = "toolbox_text::serialize_text")]
    pub default: Result<DefaultEntry, OutsideText>,
    pub remember: bool,
    pub timeout: Option<i64>,
    pub parameters: Option<Vec<String>>,
    pub submenus: bool,
    pub os_prober: bool,
    #[serde(serialize_with = "toolbox_text::serialize_optional_text")]
    pub background: Option<Result<GrubPicture, OutsideText>>,
    #[serde(serialize_with = "toolbox_text::serialize_optional_text")]
    pub theme: Option<Result<GrubThemeFile, OutsideText>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ModuleRow {
    #[serde(rename = "id")]
    pub module: DkmsModuleName,
    pub version: DkmsVersion,
    /// An empty string in JSON for a module built for no kernel.
    #[serde(serialize_with = "empty_without")]
    pub kernel: Option<KernelRelease>,
    pub state: DkmsState,
}

/// The menu the default kernel comes from, as one read of the boot menu:
/// systemd-boot's on systemd-boot, else GRUB's. Both stay `None` when the
/// read failed, and then no kernel is the default.
#[derive(Debug, Default)]
pub struct DefaultMenus {
    grub: Option<GrubMenu>,
    sdboot: Option<SdBootMenu>,
}

impl DefaultMenus {
    pub const fn view(&self) -> BootMenus<'_> {
        BootMenus {
            grub: self.grub.as_ref(),
            sdboot: self.sdboot.as_ref(),
        }
    }
}

pub fn command(command: BootCommand, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let snapshot = system();
    let sdboot = snapshot.part::<BootLoader>() == Some(&BootLoader::SystemdBoot);

    match command {
        BootCommand::Show(read) if sdboot => sdboot::show(read, &snapshot, out),
        BootCommand::Entries(read) if sdboot => sdboot::entries(read, out),
        BootCommand::Show(read) => show::show(read, &snapshot, out),
        BootCommand::Entries(read) => show::entries(read, out),
        BootCommand::Set(args) if sdboot => sdboot::set(&args, &snapshot, runtime, out),
        BootCommand::Set(args) => {
            let planned = set(&args, &snapshot);
            run(planned, args.confirm, None, runtime, out)
        }
        BootCommand::Param(ParamCommand::Add(args)) => {
            let planned = boot_edit(
                Edit::AddParameter {
                    text: args.parameter.to_string(),
                    confirmed: args.force,
                },
                &snapshot,
            );

            run(planned, args.confirm, None, runtime, out)
        }
        BootCommand::Param(ParamCommand::Remove(args)) => {
            let planned = boot_edit(Edit::RemoveParameter(args.parameter.to_string()), &snapshot);
            run(planned, args.confirm, None, runtime, out)
        }
    }
}

pub fn kernel_default(args: &KernelArgs, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let snapshot = system();
    if snapshot.part::<BootLoader>() == Some(&BootLoader::SystemdBoot) {
        return sdboot::kernel_default(args, &snapshot, runtime, out);
    }

    let Some(menu) = read_menu(out.settings()) else {
        return unavailable("the boot menu could not be read", out);
    };

    let planned = default_kernel(&args.kernel, &menu, &snapshot);
    run(planned, args.confirm, None, runtime, out)
}

pub fn dkms(command: DkmsCommand, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let quiet = !matches!(&command, DkmsCommand::List(read) if !read.json);
    let answer = super::spinner::while_reading(quiet || out.quiet(), || Dkms::system().status());
    let entries = match dkms_answer(answer) {
        Ok(answer) => answer.entries().to_vec(),
        Err(DkmsFailure(reason)) => {
            failure(out, "dkms could not list its modules", &reason);
            return Exit::Unavailable;
        }
    };

    match command {
        DkmsCommand::List(list) => print_all(&list, &module_rows(&entries), out, module_listing),
        DkmsCommand::Build(args) => {
            let snapshot = system();
            let planned = build(&args, &entries, &snapshot);
            run(planned, args.confirm, None, runtime, out)
        }
    }
}

/// One setting of the page, as the user would pick it there.
///
/// # Errors
///
/// [`Refused`] for a value the setting does not take, or what the page
/// refuses.
pub fn set(args: &BootSet, snapshot: &Snapshot) -> Result<Plan, Refused> {
    boot_edit(setting(args, snapshot)?, snapshot)
}

/// The page's edit behind `args`.
///
/// # Errors
///
/// [`Refused::Rule`] for a value the setting does not take.
pub fn setting(args: &BootSet, snapshot: &Snapshot) -> Result<Edit, Refused> {
    let value = args.value.as_str();
    let change = match args.key {
        BootKey::Default => Edit::Default(value.to_owned()),
        BootKey::Timeout => Edit::Timeout(value.parse().map_err(|_nan| {
            Refused::Rule(format!(
                "`{value}` is no number of seconds, 0 to {MAX_TIMEOUT}, or -1 to wait for a key"
            ))
        })?),
        BootKey::Remember => Edit::Remember {
            on: toggle(value)?,
            fallback: shown(snapshot, &ChangeSet::default())
                .map(|now| toolbox_text::checked_text(&now.default).to_owned())
                .unwrap_or_default(),
        },
        BootKey::Submenus => Edit::Submenus(on_off(value)?),
        BootKey::OsProber => Edit::OsProber(on_off(value)?),
        BootKey::Quiet => Edit::Flag(Flag::Quiet, toggle(value)?),
        BootKey::Splash => Edit::Flag(Flag::Splash, toggle(value)?),
        BootKey::MitigationsOff => Edit::Flag(Flag::MitigationsOff, toggle(value)?),
        BootKey::Sysrq => Edit::Flag(Flag::SysRq, toggle(value)?),
        BootKey::Background => Edit::Background(path_or_none(value)),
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

/// The default entry set to `kernel`'s entry in `menu`.
///
/// # Errors
///
/// [`Refused`] for a kernel the menu has no entry of.
pub fn default_kernel(
    kernel: &PackageName,
    menu: &GrubMenu,
    snapshot: &Snapshot,
) -> Result<Plan, Refused> {
    let Some(entry) = menu.kernel_entry(kernel) else {
        let text = format!("the boot menu has no entry of `{kernel}`, see `boot entries`");
        return Err(unknown_kernel(text, kernel, snapshot));
    };

    boot_edit(Edit::Default(entry.id.as_str().to_owned()), snapshot)
}

pub fn unknown_kernel(text: String, kernel: &PackageName, snapshot: &Snapshot) -> Refused {
    let known = kernel_names(snapshot);
    Refused::Unknown(text).hinted(kernel.as_str(), known.iter().map(String::as_str))
}

/// The builds every installed kernel with headers lacks, or only those of
/// `args.kernel`.
///
/// # Errors
///
/// [`Refused::NothingToDo`] when nothing lacks a build, [`Refused`] for
/// a kernel that is not installed.
pub fn build(
    args: &DkmsBuild,
    entries: &[DkmsEntry],
    snapshot: &Snapshot,
) -> Result<Plan, Refused> {
    fresh(|changes| build_onto(args, entries, snapshot, changes))
}

/// [`build`] onto `changes`.
///
/// # Errors
///
/// As [`build`].
pub fn build_onto(
    args: &DkmsBuild,
    entries: &[DkmsEntry],
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let listing =
        Listing::of(snapshot, BootMenus::default()).ok_or_else(Refused::databases_unread)?;

    let kernels = listing.kernels();

    if let Some(wanted) = &args.kernel
        && !kernels.iter().any(|kernel| kernel.name == *wanted)
    {
        let known = kernels.iter().map(|kernel| kernel.name.as_str());
        let text = format!("`{wanted}` is no kernel, see `kernels list`");
        return Err(Refused::Unknown(text).hinted(wanted.as_str(), known));
    }

    let missing: Vec<Build> = kernels
        .iter()
        .filter(|kernel| {
            args.kernel
                .as_ref()
                .is_none_or(|wanted| kernel.name == *wanted)
        })
        .flat_map(|kernel| listing.builds(kernel, entries))
        .collect();

    if missing.is_empty() {
        return Err(Refused::NothingToDo(
            "Nothing to do: every module is built for its kernels.".to_owned(),
        ));
    }

    set_builds(&missing, Toggle::On, changes, snapshot);
    Ok(())
}

fn module_rows(entries: &[DkmsEntry]) -> Vec<ModuleRow> {
    entries
        .iter()
        .map(|entry| ModuleRow {
            module: entry.module.clone(),
            version: entry.version.clone(),
            kernel: entry.kernel.clone(),
            state: entry.state,
        })
        .collect()
}

#[expect(
    clippy::ref_option,
    reason = "serde's `serialize_with` passes the field by reference"
)]
fn empty_without<S>(kernel: &Option<KernelRelease>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_str(kernel.as_ref().map_or("", KernelRelease::as_str))
}

fn boot_edit(change: Edit, snapshot: &Snapshot) -> Result<Plan, Refused> {
    fresh(|changes| edit_onto(change, snapshot, changes))
}

/// One edit of the page onto `changes`.
///
/// # Errors
///
/// [`Refused::Rule`] with the English line of the page's refusal.
pub fn edit_onto(
    change: Edit,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let value = change.value();

    page_edit(
        changes,
        snapshot,
        |problem: EditProblem| why::boot_edit(problem, &value),
        |changes, snapshot| edit(change, changes, snapshot),
    )
}

fn on_off(value: &str) -> Result<bool, Refused> {
    super::settings::on_off(value).map_err(|error| Refused::Rule(error.to_string()))
}

fn toggle(value: &str) -> Result<Toggle, Refused> {
    on_off(value).map(Toggle::from_on)
}

fn path_or_none(value: &str) -> String {
    if value == "none" {
        String::new()
    } else {
        value.to_owned()
    }
}

pub fn default_menus(settings: Settings) -> DefaultMenus {
    let source = SystemBootMenu::system(Arc::new(super::root::helper(settings)));
    match source.menu(&Arc::new(AtomicBool::new(false))) {
        MenuRead::Known(grub) => DefaultMenus {
            grub: Some(grub),
            sdboot: None,
        },
        MenuRead::SdBoot(sdboot) => DefaultMenus {
            grub: None,
            sdboot: Some(sdboot),
        },
        other @ (MenuRead::Missing
        | MenuRead::Refused(_)
        | MenuRead::Unknown(_)
        | MenuRead::Unreadable(_)
        | MenuRead::Cancelled) => {
            tracing::warn!("the boot menu was not read: {other:?}");
            DefaultMenus::default()
        }
    }
}

pub fn read_menu(settings: Settings) -> Option<GrubMenu> {
    let source = SystemBootMenu::system(Arc::new(super::root::helper(settings)));
    match source.menu(&Arc::new(AtomicBool::new(false))) {
        MenuRead::Known(menu) => Some(menu),
        other @ (MenuRead::SdBoot(_)
        | MenuRead::Missing
        | MenuRead::Refused(_)
        | MenuRead::Unknown(_)
        | MenuRead::Unreadable(_)
        | MenuRead::Cancelled) => {
            tracing::warn!("the boot menu was not read: {other:?}");
            None
        }
    }
}
