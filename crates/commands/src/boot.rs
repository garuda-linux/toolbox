//! The Boot Options page's commands, the Kernels page's default kernel
//! and its DKMS builds. Every boot change goes through the page's own
//! [`edit`], so a bad value names the rule the page names.

mod default_kernel;
mod listing;
mod modules;
pub mod sdboot;
mod setting;
mod show;
#[cfg(test)]
mod tests;

use core::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde::Serialize;
use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::{
    BootCommand, BootSet, DkmsBuild, DkmsCommand, KernelArgs, ParamAdd, ParamArgs, ParamCommand,
};
use toolbox_core::ChangeSet;
use toolbox_core::features::boot::Refusal as BootRefusal;
use toolbox_core::features::boot::edit::{BootEditError, Edit, edit};
use toolbox_core::features::kernels::set_builds;
use toolbox_core::features::kernels::view::{BootMenus, Listing};
use toolbox_plan::sdboot::SdBootMenu;
use toolbox_plan::{
    DefaultEntry, DkmsBuild as Build, GrubMenu, GrubPicture, GrubThemeFile, GrubTimeout,
    PackageName, Toggle,
};
use toolbox_services::boot_menu::kept::Keeping;
use toolbox_services::dkms::{DkmsError, dkms_answer};
use toolbox_state::Snapshot;
use toolbox_state::boot::BootLoader;
use toolbox_state::kernels::DkmsEntry;
use toolbox_system::{BootMenuSource as _, Dkms, MenuRead, SystemBootMenu};
use toolbox_text::OutsideText;

pub use self::default_kernel::{default_kernel, default_kernel_onto};
pub use self::listing::entry_listing;
pub use self::modules::{ModuleRow, module_listing, modules};
pub use self::setting::setting;
use super::act::run_change;
use super::change::{Refused, not_installed, why};
use super::filter::print_all;
use super::names::kernel_names;
use super::notes::{Queued, fresh};
use super::out::failure;
use super::queue::Queueable;
use super::{system, unavailable};
use crate::out::{Out, OutputSettings};
use crate::spinner::Spin;

/// The second line is the hint `say_error` prints below the error.
const MENU_UNREAD: &str = "the boot menu could not be read
`sudo ls -l /boot/grub/grub.cfg` shows whether GRUB has a menu file";

const BUILT: &str = "every module is built for its kernels";

/// The longest timeout in seconds the page takes, for GRUB and systemd-boot
/// alike.
pub const MAX_TIMEOUT: u32 = 300;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct BootView {
    #[serde(serialize_with = "toolbox_text::serialize_text")]
    pub default: Result<DefaultEntry, OutsideText>,
    pub remember: bool,
    pub timeout: Option<GrubTimeout>,
    pub parameters: Option<Vec<String>>,
    pub submenus: bool,
    pub os_prober: bool,
    #[serde(serialize_with = "toolbox_text::serialize_optional_text")]
    pub background: Option<Result<GrubPicture, OutsideText>>,
    #[serde(serialize_with = "toolbox_text::serialize_optional_text")]
    pub theme: Option<Result<GrubThemeFile, OutsideText>>,
    /// The theme Plymouth uses, `None` without Plymouth or a theme named.
    pub plymouth: Option<String>,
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
    let sdboot = BootLoader::is_sdboot(&snapshot);

    match command {
        BootCommand::Show(read) if sdboot => sdboot::show(read, &snapshot, out),
        BootCommand::Entries(read) if sdboot => sdboot::entries(read, out),
        BootCommand::Show(read) => show::show(read, &snapshot, out),
        BootCommand::Entries(read) => show::entries(read, out),
        BootCommand::Set(args) if sdboot => sdboot::set(&args, &snapshot, runtime, out),
        BootCommand::Set(args) => {
            let queued = set(&args, &snapshot, || read_menu(out.settings()));
            let change = Queueable::BootSet(&args);
            run_change(&change, queued, (&snapshot, args.confirm), runtime, out)
        }
        BootCommand::Param(ParamCommand::Add(args)) => {
            let queued = boot_edit(added(&args), &snapshot);
            let change = Queueable::AddParameter(&args);
            run_change(
                &change,
                queued,
                (&snapshot, args.param.confirm),
                runtime,
                out,
            )
        }
        BootCommand::Param(ParamCommand::Remove(args)) => {
            let queued = boot_edit(removed(&args), &snapshot);
            let change = Queueable::RemoveParameter(&args);
            run_change(&change, queued, (&snapshot, args.confirm), runtime, out)
        }
    }
}

pub fn kernel_default(args: &KernelArgs, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let snapshot = system();
    if BootLoader::is_sdboot(&snapshot) {
        return sdboot::kernel_default(args, &snapshot, runtime, out);
    }

    let Some(menu) = read_menu(out.settings()) else {
        return unavailable(MENU_UNREAD, out);
    };

    let queued = default_kernel(&args.kernel, &menu, &snapshot);
    let change = Queueable::DefaultKernel(args);
    run_change(&change, queued, (&snapshot, args.confirm), runtime, out)
}

pub fn dkms(command: DkmsCommand, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let spin = if matches!(&command, DkmsCommand::List(_)) {
        out.spin()
    } else {
        Spin::Hidden
    };

    let answer = super::spinner::while_reading(spin, || Dkms::system().status());
    let entries = match dkms_answer(answer) {
        Ok(answer) => answer.entries().to_vec(),
        Err(DkmsError(reason)) => {
            failure(
                out,
                "dkms could not list its modules",
                Some(&reason.to_string()),
            );
            return Exit::Unavailable;
        }
    };

    match command {
        DkmsCommand::List(list) => {
            let rows = modules(&entries, &system());
            print_all(&list, &rows, out, module_listing)
        }
        DkmsCommand::Build(args) => {
            let snapshot = system();
            let queued = build(&args, &entries, &snapshot);
            let change = Queueable::Dkms(&args);
            run_change(&change, queued, (&snapshot, args.confirm), runtime, out)
        }
    }
}

/// One setting of the page, as the user would pick it there.
///
/// # Errors
///
/// [`Refused`] for a value the setting does not take, or what the page
/// refuses.
pub fn set(
    args: &BootSet,
    snapshot: &Snapshot,
    menu: impl FnOnce() -> Option<GrubMenu>,
) -> Result<Queued, Refused> {
    boot_edit(setting(args, menu)?, snapshot)
}

/// [`set`] onto `changes`, as `queue add` queues it.
///
/// # Errors
///
/// As [`set`] refuses.
pub fn set_onto(
    args: &BootSet,
    menu: impl FnOnce() -> Option<GrubMenu>,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    edit_onto(setting(args, menu)?, snapshot, changes)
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
) -> Result<Queued, Refused> {
    fresh(
        || BUILT.to_owned(),
        |changes| build_onto(args, entries, snapshot, changes),
    )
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

    if let Some(wanted) = &args.kernel {
        match kernels.iter().find(|kernel| kernel.name == *wanted) {
            None => {
                let known = kernels.iter().map(|kernel| kernel.name.as_str());
                let text = format!("`{wanted}` is no kernel, see `kernels list`");
                return Err(Refused::Unknown(text).hinted(wanted.as_str(), known));
            }
            Some(kernel) if !kernel.is_installed() => return Err(not_installed(wanted)),
            Some(_) => {}
        }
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
        return Err(Refused::nothing(BUILT));
    }

    set_builds(&missing, Toggle::On, changes, snapshot);
    Ok(())
}

/// The edit of `boot param add`.
pub fn added(args: &ParamAdd) -> Edit {
    Edit::AddParameter {
        text: args.param.parameter.to_string(),
        confirmed: args.force,
    }
}

/// The edit of `boot param remove`.
pub fn removed(args: &ParamArgs) -> Edit {
    Edit::RemoveParameter(args.parameter.to_string())
}

fn boot_edit(change: Edit, snapshot: &Snapshot) -> Result<Queued, Refused> {
    let unchanged = setting::unchanged(&change);
    fresh(
        move || unchanged,
        |changes| edit_onto(change, snapshot, changes),
    )
}

/// One edit of the page onto `changes`.
///
/// # Errors
///
/// [`Refused::Rule`] with the English line of the page's refusal,
/// [`Refused::Usage`] for a malformed value and [`Refused::Unknown`] for a
/// Plymouth theme that is not installed.
pub fn edit_onto(
    change: Edit,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let value = change.value();

    edit(change, changes, snapshot).map_err(|problem| {
        let text = why::boot_edit(&problem, &value);

        match problem {
            BootEditError::Refused(BootRefusal::UnknownTheme) => Refused::Unknown(text),
            BootEditError::Invalid(_) => Refused::Usage(text),
            BootEditError::Refused(_) | BootEditError::OutOfRange | BootEditError::NeedsConfirm => {
                Refused::Rule(text)
            }
        }
    })
}

pub fn default_menus(settings: OutputSettings) -> DefaultMenus {
    let source = Keeping::new(SystemBootMenu::system(Arc::new(super::root::helper(
        settings,
    ))));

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

pub fn read_menu(settings: OutputSettings) -> Option<GrubMenu> {
    default_menus(settings).grub
}
