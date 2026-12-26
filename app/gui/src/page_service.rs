//! The services behind the pages, which App feeds each frame.
//!
//! App also tells them each end of a plan and does what they answer. A new
//! service is a line in `services!` here and its field in `App::new`. Each
//! service implements [`PageService`] in its own module.

mod diagnostics;
mod waiting;

use std::sync::Arc;

use toolbox_core::ChangeSet;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::boot::edit::Edit;
use toolbox_gui_kit::row_cache::Same;
use toolbox_plan::Plan;
use toolbox_state::Snapshot;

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
use crate::refused::AnySlot;
use crate::toggle_pages::TogglePages;
use crate::units::Units;
use crate::users::Users;

/// Writes [`Services`], its [`Services::all_mut`] and its [`Provides`]
/// impls from one list, so App feeds every service it holds. What stands
/// under `beside` is no service.
macro_rules! services {
    (
        fed {
            $($(#[$service_doc:meta])* $field:ident: $service:ident,)+
        }
        beside {
            $($(#[$beside_doc:meta])* $beside:ident: $kept:ty,)+
        }
    ) => {
        #[derive(Debug, Default)]
        pub struct Services {
            $($(#[$service_doc])* pub $field: $service,)+
            $($(#[$beside_doc])* pub $beside: $kept,)+
        }

        impl Services {
            /// Every service, in the order App feeds them.
            pub fn all_mut(&mut self) -> impl Iterator<Item = &mut dyn PageService> {
                let services: [&mut dyn PageService; _] = [$(&mut self.$field),+];
                services.into_iter()
            }
        }

        $(
            impl Provides<$service> for Services {
                fn provide(&self) -> &$service {
                    &self.$field
                }
            }
        )+
    };
}

/// What a service asks of App once its work came in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Runs a plan at once, past the queue.
    Run(Run),
    /// Stops the plan that runs, as the page needs its end.
    CancelRun,
    /// A part of the system came in: the snapshot is joined again and the
    /// queue meets it.
    Recombine,
    EditBoot(Edit),
    ShowConsole,
    /// The edit needs the user on the page, which the Console would cover.
    CloseConsole,
    /// Copied to the clipboard when the settings ask for it, with the toast
    /// of this text id.
    Copy {
        text: Copied,
        toast: &'static str,
    },
    /// Whether the sidebar lists Boot Repair.
    OfferBootRepair(bool),
    /// A page asks for another one, as Boot options for a kernel the
    /// Kernels page proposes.
    ShowPage(PageId),
}

/// Text for the clipboard: a report, or the link of a paste with the key
/// to it. `Debug` shows only its length.
#[derive(Clone, PartialEq, Eq)]
pub struct Copied(pub String);

/// A plan its page starts at once. `owner` hears that it started, or that
/// another plan runs and it never will.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub plan: Plan,
    pub owner: Owner,
    pub output: Output,
}

/// Where the user follows a [`Run`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    /// The Console opens with the start.
    Console,
    /// The Console stays as it is, the page shows how the run went.
    Page,
}

impl core::fmt::Debug for Copied {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Copied({} bytes)", self.0.len())
    }
}

impl Run {
    pub const fn in_console(plan: Plan, owner: Owner) -> Self {
        Self {
            plan,
            owner,
            output: Output::Console,
        }
    }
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

    /// The service ran the command, and App does what `answer` asks.
    pub fn answer(answer: Answer) -> Self {
        Self::answers(vec![AppCommand::Answer(answer)])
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

    /// The page whose last refused click this service keeps, and the click.
    fn refusal_slot(&mut self) -> Option<(PageId, &mut dyn AnySlot)> {
        None
    }

    /// Drops the last refused click of `page`. Returns whether this
    /// service keeps that page's refusals.
    fn dismiss_refusal(&mut self, page: PageId) -> bool {
        let slot = self.refusal_slot().filter(|(own, _)| *own == page);
        slot.map(|(_, slot)| slot.clear()).is_some()
    }

    /// Asks the refused click again, so its reason goes with its cause. The
    /// click itself is over, so its edit is dropped.
    fn recheck(&mut self, changes: &ChangeSet, snapshot: &Snapshot) {
        if let Some(click) = self.refusal_slot().and_then(|(_, slot)| slot.click()) {
            self.handle(&click, changes, snapshot);
        }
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

    fn plan_finished(&mut self, _end: PlanEnd) -> Vec<AppCommand> {
        Vec::new()
    }
}

/// A service that runs a plan at once under an [`Owner`]. App tells only the
/// sender of a plan how its start went, see [`Waiting`].
pub trait PlanOwner: PageService {
    fn plan_started(&mut self) -> Vec<AppCommand>;

    /// Another plan was running, so the one this service sent never
    /// started.
    fn plan_refused(&mut self) -> Vec<AppCommand>;
}

services! {
    fed {
        home: Home,
        maintenance: Maintenance,
        diagnostics: Diagnostics,
        boot: Boot,
        network: Network,
        packages: Packages,
        users: Users,
        configs: Configs,
        boot_repair: BootRepair,
        kernels: Kernels,
        locales: Locales,
        toggle_pages: TogglePages,
        units: Units,
        /// The pictures load as rows ask, beside the frame, so App only tells
        /// it of a plan's end.
        artwork: Artwork,
    }
    beside {
        waiting: Waiting,
        /// The page last in view, see [`Services::view`].
        page: Option<PageId>,
        /// What the last [`Services::recheck`] saw.
        rechecked: Option<(u64, Same<Snapshot>)>,
    }
}

impl Services {
    /// Notes the page in view. The refusals of the page it replaces go, as
    /// what they told of may be long over when the user comes back.
    pub fn view(&mut self, page: PageId) {
        let Some(left) = self.page.replace(page).filter(|left| *left != page) else {
            return;
        };

        for service in self.all_mut() {
            service.dismiss_refusal(left);
        }
    }

    /// Asks every refused click again after the queue or the system changed.
    pub fn recheck(&mut self, (changes, revision): (&ChangeSet, u64), snapshot: &Arc<Snapshot>) {
        let seen = Some((revision, Same::of(snapshot)));
        if self.rechecked == seen {
            return;
        }

        self.rechecked = seen;
        for service in self.all_mut() {
            service.recheck(changes, snapshot);
        }
    }

    /// The service that sent a plan as `owner`. `None` for the queue,
    /// which is App's, and for the mirrorlist, which App hands to
    /// Maintenance itself.
    pub fn owned_mut(&mut self, owner: Owner) -> Option<&mut dyn PlanOwner> {
        match owner {
            Owner::Queue | Owner::Mirrorlist => None,
            Owner::Maintenance => Some(&mut self.maintenance),
            Owner::Users => Some(&mut self.users),
            Owner::Configs => Some(&mut self.configs),
            Owner::BootRepair => Some(&mut self.boot_repair),
            Owner::Units => Some(&mut self.units),
            Owner::Network => Some(&mut self.network),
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

/// The answers a hook gives App, as the commands App runs.
pub fn answers(answers: impl IntoIterator<Item = Answer>) -> Vec<AppCommand> {
    answers.into_iter().map(AppCommand::Answer).collect()
}
