//! The window's start options as this app's pages and page actions.
//! Checked before the window or the bus are touched, so a typo ends with
//! a message instead of a window on Home.

#[cfg(test)]
mod tests;

use toolbox_cli::args::Window;
use toolbox_instance::activation::{Activation, Open};
use toolbox_plan::{ActionName, PageName};
use toolbox_services::instance::PageAction;
use toolbox_services::page::PageId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenPage {
    pub page: PageId,
    pub action: Option<PageAction>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opening {
    pub open: Option<OpenPage>,
}

impl Opening {
    /// The wish as a running window takes it over the session bus.
    pub fn activation(&self) -> Activation {
        let open = self.open.and_then(|open| {
            Some(Open {
                page: PageName::new(open.page.slug()).ok()?,
                action: open.action.and_then(|PageAction::Collect(selection)| {
                    ActionName::new(selection.as_str()).ok()
                }),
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
    #[error("`{0}` is no page\n`garuda-toolbox pages` lists the page ids")]
    NoPage(PageName),
    #[error("`{0}` is no action of that page")]
    NoAction(PageName),
}

/// # Errors
///
/// [`OpeningError`] for a page or an action this app does not have.
pub fn opening(window: &Window) -> Result<Opening, OpeningError> {
    let page = if window.setup_assistant {
        Some(PageId::Setup)
    } else {
        window
            .page
            .as_ref()
            .map(|id| {
                id.as_ref()
                    .parse::<PageId>()
                    .map_err(|_unknown| OpeningError::NoPage(id.clone()))
            })
            .transpose()?
    };

    let Some(page) = page else {
        return window.action.as_ref().map_or_else(
            || Ok(Opening::default()),
            |id| Err(OpeningError::NoAction(id.clone())),
        );
    };

    let action = window
        .action
        .as_ref()
        .map(|id| match page {
            PageId::Diagnostics => id
                .as_ref()
                .parse()
                .map(PageAction::Collect)
                .map_err(|_unknown| OpeningError::NoAction(id.clone())),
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
            | PageId::About => Err(OpeningError::NoAction(id.clone())),
        })
        .transpose()?;

    Ok(Opening {
        open: Some(OpenPage { page, action }),
    })
}
