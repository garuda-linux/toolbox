//! The window's start options as this app's pages and page actions.
//! Checked before the window or the bus are touched, so a typo ends with
//! a message instead of a window on Home.

#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::io::Write as _;

use toolbox_cli::Exit;
use toolbox_cli::args::Window;
use toolbox_cli::suggest::did_you_mean;
use toolbox_instance::activation::{Activation, Open};
use toolbox_plan::{ActionName, PageName, VariantArray as _};
use toolbox_services::page::PageId;
use toolbox_state::diagnostics::{Collector, Selection};
use toolbox_system::{HostSource as _, SystemHost};

const ONLY_DIAGNOSTICS: &str = "only `--page diagnostics` takes an action";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenPage {
    pub page: PageId,
    /// The report the Diagnostics page collects.
    pub collect: Option<Selection>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opening {
    pub open: Option<OpenPage>,
    /// `--boot-repair`, which only a window that starts with it can heed.
    pub boot_repair: bool,
}

impl Opening {
    /// The wish as a running window takes it over the session bus. That
    /// window answers `--boot-repair` as it answers a wish for the page.
    pub fn activation(&self) -> Activation {
        let boot_repair = self.boot_repair.then_some(OpenPage {
            page: PageId::BootRepair,
            collect: None,
        });

        let open = self.open.or(boot_repair).and_then(|open| {
            Some(Open {
                page: PageName::new(open.page.slug()).ok()?,
                action: open
                    .collect
                    .and_then(|selection| ActionName::new(selection.as_str()).ok()),
            })
        });

        Activation {
            open,
            ..Activation::default()
        }
    }
}

/// A page or an action this app does not have. The second line of the
/// page's message is its hint, as `error_text` prints it.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OpeningError {
    #[error("`{0}` is no page\n{1}")]
    NoPage(PageName, String),
    #[error("`{0}` is no action of that page\n{1}")]
    NoAction(PageName, String),
    /// Boot Repair on an installed system, whose window hides the page.
    #[error(
        "Boot Repair runs on the live ISO\n\
         to test it here, start the window with `garuda-toolbox --page boot-repair --boot-repair`"
    )]
    NoLiveSystem,
}

impl OpeningError {
    pub const fn exit(&self) -> Exit {
        match self {
            Self::NoPage(_, _) | Self::NoAction(_, _) => Exit::Usage,
            Self::NoLiveSystem => Exit::Unavailable,
        }
    }
}

/// The window needs Wayland or X11. winit's own error names neither
/// plainly, and comes with a path of its build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "no display to open the window on, WAYLAND_DISPLAY and DISPLAY are not set\n\
     run it in a desktop session, or use a command such as `garuda-toolbox status`"
)]
pub struct NoDisplay;

/// Who runs the app. Root's own files would land in `/root`, and without
/// an absolute `HOME` the settings, the queue and the log would land
/// below `/root` or the current folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WrongUser {
    #[error(
        "do not run it as root\nrun it as yourself, it asks for root rights when a change needs them"
    )]
    Root,
    #[error("HOME is not set to an absolute folder\nset HOME to your home folder")]
    NoHome,
}

/// # Errors
///
/// [`OpeningError`] for a page or an action this app does not have, or a
/// page it does not show on this system.
pub fn opening(window: &Window) -> Result<Opening, OpeningError> {
    // A system that cannot tell opens the window, which finds out itself.
    opening_on(window, || {
        SystemHost::from_process().is_live_iso() != Ok(false)
    })
}

fn opening_on(window: &Window, live: impl FnOnce() -> bool) -> Result<Opening, OpeningError> {
    let Some(page) = page_of(window)? else {
        let no_page = Opening {
            open: None,
            boot_repair: window.boot_repair,
        };

        return window.action.as_ref().map_or(Ok(no_page), |id| {
            Err(OpeningError::NoAction(
                id.clone(),
                ONLY_DIAGNOSTICS.to_owned(),
            ))
        });
    };

    if page == PageId::BootRepair && !window.boot_repair && !live() {
        return Err(OpeningError::NoLiveSystem);
    }

    let collect = window
        .action
        .as_ref()
        .map(|id| match page {
            PageId::Diagnostics => id
                .as_ref()
                .parse()
                .map_err(|_unknown| OpeningError::NoAction(id.clone(), diagnostics_actions())),
            PageId::Home
            | PageId::Setup
            | PageId::Components
            | PageId::Gaming
            | PageId::Discover
            | PageId::Packages
            | PageId::Services
            | PageId::SystemSettings
            | PageId::Kernels
            | PageId::Locales
            | PageId::Users
            | PageId::Configs
            | PageId::Network
            | PageId::Boot
            | PageId::Maintenance
            | PageId::BootRepair
            | PageId::Settings
            | PageId::Guide
            | PageId::About => Err(OpeningError::NoAction(
                id.clone(),
                ONLY_DIAGNOSTICS.to_owned(),
            )),
        })
        .transpose()?;

    Ok(Opening {
        open: Some(OpenPage { page, collect }),
        boot_repair: window.boot_repair,
    })
}

fn page_of(window: &Window) -> Result<Option<PageId>, OpeningError> {
    if window.setup_assistant {
        return Ok(Some(PageId::Setup));
    }

    window
        .page
        .as_ref()
        .map(|id| {
            id.as_ref()
                .parse::<PageId>()
                .map_err(|_unknown| no_page(id))
        })
        .transpose()
}

/// # Errors
///
/// [`NoDisplay`] when neither variable names a display.
pub fn display(lookup: impl Fn(&str) -> Option<OsString>) -> Result<(), NoDisplay> {
    let set = |key| lookup(key).is_some_and(|value| !value.is_empty());

    if set("WAYLAND_DISPLAY") || set("DISPLAY") {
        Ok(())
    } else {
        Err(NoDisplay)
    }
}

/// # Errors
///
/// [`WrongUser`] for root, or a `HOME` that is unset or relative.
pub fn who(root: bool, lookup: impl Fn(&str) -> Option<OsString>) -> Result<(), WrongUser> {
    if root {
        return Err(WrongUser::Root);
    }

    toolbox_config::Paths::from_env(lookup)
        .own_home()
        .map(drop)
        .ok_or(WrongUser::NoHome)
}

/// `message` as the error line of a window that did not open, also in the
/// log file.
pub fn refuse(message: &str, exit: Exit) -> Exit {
    tracing::error!("{message}");
    write!(std::io::stderr(), "{}", crate::error_text(message)).ok();
    exit
}

/// The closest page id as the hint, else where the ids are listed.
fn no_page(id: &PageName) -> OpeningError {
    let slugs = PageId::VARIANTS.iter().map(|page| page.slug());
    let hint = did_you_mean(id.as_ref(), slugs)
        .unwrap_or_else(|| "`garuda-toolbox pages` lists the page ids".to_owned());

    OpeningError::NoPage(id.clone(), hint)
}

/// The reports the Diagnostics page collects, as `--action` names them.
fn diagnostics_actions() -> String {
    let actions: Vec<&str> = Collector::VARIANTS
        .iter()
        .map(|collector| Selection::One(*collector).as_str())
        .chain([Selection::All.as_str()])
        .collect();

    format!("the diagnostics page takes {}", actions.join(", "))
}
