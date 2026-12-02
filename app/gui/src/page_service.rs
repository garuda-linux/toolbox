//! The services behind the pages, which App feeds each frame.
//!
//! App also tells them each end of a plan and does what they answer. A new
//! service is a field here, its line in [`Services::all_mut`] and its
//! [`Provides`] impl. Each service implements [`PageService`] in its own
//! module.

mod diagnostics;
mod waiting;

use toolbox_core::features::boot::edit::Edit;
use toolbox_core::{ChangeSet, Snapshot};
use toolbox_plan::Plan;

pub use self::waiting::{Owner, Waiting};
use crate::artwork::Artwork;
use crate::boot::Boot;
use crate::bootrepair::BootRepair;
use crate::command::AppCommand;
use crate::configs::Configs;
use crate::diagnostics::Diagnostics;
use crate::home::Home;
use crate::kernels::Kernels;
use crate::locales::Locales;
use crate::maintenance::Maintenance;
use crate::network::Network;
use crate::packages::Packages;
use crate::page::PageId;
use crate::toggle_pages::TogglePages;
use crate::units::Units;
use crate::users::Users;

/// What a service asks of App once its work came in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The install of a ranked mirrorlist, which runs at once in the
    /// Console. While another plan runs it waits for that plan's end.
    InstallMirrorlist(Plan),
    /// A part of the system came in: the snapshot is joined again and the
    /// queue meets it.
    Recombine,
    EditBoot(Edit),
    /// The Config Files page's next step, see [`crate::configs::Act`].
    Configs(crate::configs::Act),
    /// The edit needs the user on the page, which the Console would cover.
    CloseConsole,
    /// Copied to the clipboard when the settings ask for it, with the toast
    /// of this text id.
    Copy {
        text: String,
        toast: &'static str,
    },
    /// Whether the sidebar lists Boot Repair.
    OfferBootRepair(bool),
    /// A page asks for another one, as Boot options for a kernel the
    /// Kernels page proposes.
    ShowPage(PageId),
}

/// How the last plan ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanEnd {
    Succeeded,
    Failed,
}

/// What a service made of a command.
#[derive(Debug)]
pub enum Handled {
    /// The service does not run the command, so another one or App does.
    Passed,
    /// The service ran the command, so App does nothing more with it, also
    /// for a click that was refused. App takes the queue edit of a click
    /// in the same frame, then does what the answers ask.
    Taken {
        edit: Option<ChangeSet>,
        answers: Vec<AppCommand>,
    },
}

impl PlanEnd {
    pub const fn of(succeeded: bool) -> Self {
        if succeeded {
            Self::Succeeded
        } else {
            Self::Failed
        }
    }

    pub const fn succeeded(self) -> bool {
        matches!(self, Self::Succeeded)
    }
}

impl Handled {
    pub const fn taken() -> Self {
        Self::Taken {
            edit: None,
            answers: Vec::new(),
        }
    }

    pub const fn edit(edit: ChangeSet) -> Self {
        Self::Taken {
            edit: Some(edit),
            answers: Vec::new(),
        }
    }

    pub const fn answers(answers: Vec<AppCommand>) -> Self {
        Self::Taken {
            edit: None,
            answers,
        }
    }
}

#[cfg(test)]
impl Handled {
    pub const fn is_taken(&self) -> bool {
        matches!(
            self,
            Self::Taken {
                edit: _,
                answers: _
            }
        )
    }

    pub const fn queued(&self) -> Option<&ChangeSet> {
        match self {
            Self::Taken { edit, answers: _ } => edit.as_ref(),
            Self::Passed => None,
        }
    }

    pub fn asked(&self) -> &[AppCommand] {
        match self {
            Self::Taken { edit: _, answers } => answers,
            Self::Passed => &[],
        }
    }
}

/// A page's work off the frame. Each hook answers with what App should
/// do next, so a service needs nothing of App.
pub trait PageService {
    /// A command of the page. `changes` is the queue the click saw, which
    /// the service never changes itself: it answers with the edit.
    fn handle(
        &mut self,
        _command: &AppCommand,
        _changes: &ChangeSet,
        _snapshot: &Snapshot,
    ) -> Handled {
        Handled::Passed
    }

    /// Drops the last refused click of `page`. Returns whether this
    /// service keeps that page's refusals.
    fn dismiss_refusal(&mut self, _page: PageId) -> bool {
        false
    }

    /// What App hands every command to. Each page dismisses its refusal
    /// the same way, so only [`PageService::handle`] differs.
    fn receive(
        &mut self,
        command: &AppCommand,
        changes: &ChangeSet,
        snapshot: &Snapshot,
    ) -> Handled {
        if let AppCommand::DismissRefusal(page) = command {
            return if self.dismiss_refusal(*page) {
                Handled::taken()
            } else {
                Handled::Passed
            };
        }

        self.handle(command, changes, snapshot)
    }

    /// The results that came in since the last frame. `page` is the page
    /// in view, which a service may start reading for.
    fn take(&mut self, _page: PageId, _snapshot: &Snapshot) -> Vec<AppCommand> {
        Vec::new()
    }

    /// The plan this service sent began to run. App calls it only for the
    /// sender of the plan, see [`Waiting`].
    fn plan_started(&mut self) -> Vec<AppCommand> {
        Vec::new()
    }

    /// Another plan was running, so the one this service sent never
    /// started.
    fn plan_refused(&mut self) -> Vec<AppCommand> {
        Vec::new()
    }

    fn plan_finished(&mut self, _end: PlanEnd) -> Vec<AppCommand> {
        Vec::new()
    }
}

#[derive(Debug, Default)]
pub struct Services {
    pub home: Home,
    pub maintenance: Maintenance,
    pub diagnostics: Diagnostics,
    pub boot: Boot,
    pub network: Network,
    pub packages: Packages,
    pub users: Users,
    pub configs: Configs,
    pub boot_repair: BootRepair,
    pub kernels: Kernels,
    pub locales: Locales,
    pub toggle_pages: TogglePages,
    pub units: Units,
    /// The pictures load as rows ask, beside the frame, so App only tells
    /// it of a plan's end.
    pub artwork: Artwork,
    pub waiting: Waiting,
}

impl Services {
    /// Every service, in the order App feeds them.
    pub fn all_mut(&mut self) -> [&mut dyn PageService; 14] {
        [
            &mut self.home,
            &mut self.maintenance,
            &mut self.diagnostics,
            &mut self.boot,
            &mut self.network,
            &mut self.packages,
            &mut self.users,
            &mut self.configs,
            &mut self.boot_repair,
            &mut self.kernels,
            &mut self.locales,
            &mut self.toggle_pages,
            &mut self.units,
            &mut self.artwork,
        ]
    }

    /// The service that sent a plan as `owner`. `None` for the queue,
    /// which is App's, and for the mirrorlist, which App hands to
    /// Maintenance itself.
    pub fn owned_mut(&mut self, owner: Owner) -> Option<&mut dyn PageService> {
        match owner {
            Owner::Queue | Owner::Mirrorlist => None,
            Owner::Maintenance => Some(&mut self.maintenance),
            Owner::Users => Some(&mut self.users),
            Owner::Configs => Some(&mut self.configs),
            Owner::BootRepair => Some(&mut self.boot_repair),
        }
    }

    /// The service of type `T`, as a page asks for its own.
    pub fn service<T>(&self) -> &T
    where
        Self: Provides<T>,
    {
        self.provide()
    }
}

/// Which service types [`Services`] holds, so a lookup of one it lacks
/// does not compile.
pub trait Provides<T> {
    fn provide(&self) -> &T;
}

impl Provides<Maintenance> for Services {
    fn provide(&self) -> &Maintenance {
        &self.maintenance
    }
}

impl Provides<Diagnostics> for Services {
    fn provide(&self) -> &Diagnostics {
        &self.diagnostics
    }
}

impl Provides<Boot> for Services {
    fn provide(&self) -> &Boot {
        &self.boot
    }
}

impl Provides<Network> for Services {
    fn provide(&self) -> &Network {
        &self.network
    }
}

impl Provides<Packages> for Services {
    fn provide(&self) -> &Packages {
        &self.packages
    }
}

impl Provides<Users> for Services {
    fn provide(&self) -> &Users {
        &self.users
    }
}

impl Provides<Configs> for Services {
    fn provide(&self) -> &Configs {
        &self.configs
    }
}

impl Provides<BootRepair> for Services {
    fn provide(&self) -> &BootRepair {
        &self.boot_repair
    }
}

impl Provides<Kernels> for Services {
    fn provide(&self) -> &Kernels {
        &self.kernels
    }
}

impl Provides<Locales> for Services {
    fn provide(&self) -> &Locales {
        &self.locales
    }
}

impl Provides<TogglePages> for Services {
    fn provide(&self) -> &TogglePages {
        &self.toggle_pages
    }
}

impl Provides<Units> for Services {
    fn provide(&self) -> &Units {
        &self.units
    }
}

impl Provides<Artwork> for Services {
    fn provide(&self) -> &Artwork {
        &self.artwork
    }
}

impl Provides<Home> for Services {
    fn provide(&self) -> &Home {
        &self.home
    }
}

/// The answers a hook gives App, as the commands App runs.
pub fn answers(answers: impl IntoIterator<Item = Answer>) -> Vec<AppCommand> {
    answers.into_iter().map(AppCommand::Answer).collect()
}

/// Whether `page` is `own`, whose refusal `clear` drops then.
pub fn dismissed(page: PageId, own: PageId, clear: impl FnOnce()) -> bool {
    let own = page == own;
    if own {
        clear();
    }

    own
}
