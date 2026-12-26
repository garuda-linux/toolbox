mod dialogs;
mod hero;
pub mod logo;
mod news;
mod next;
pub mod restart;
mod stats;
mod status;
mod steps;

#[cfg(test)]
mod tests;

use core::convert::Infallible;
use std::path::PathBuf;

use egui::Ui;
use toolbox_core::RestoreError;
use toolbox_gui_kit::widgets::{Tone, banner, no_banner};
use toolbox_gui_kit::{Loadable, UiExt as _};
use toolbox_news::{News, NewsError};
use toolbox_services::home::{Reboot, StatusRead};
use toolbox_system::{CallError, Facts, Host, Status};

use super::merges::MergeDialog;
use super::{PageContext, PageView};
use crate::command::HomeCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::page::PageId;
use crate::programs::Programs;
use crate::reader::ReadError;

/// What Home reads besides the snapshot.
#[derive(Clone, Copy, Debug)]
pub struct HomeFacts<'app> {
    /// `None` without a status reader, as in tests that need none.
    pub status: Option<&'app Loadable<Status, ReadError<Infallible>>>,
    /// Changes with every status reading, see [`crate::reader::Watched::revision`].
    pub status_revision: u64,
    pub facts: Option<&'app Loadable<Facts, ReadError<Infallible>>>,
    pub news: Option<&'app Loadable<News, ReadError<NewsError>>>,
    /// `None` until the programs were looked for.
    pub programs: Option<&'app Programs>,
    pub programs_failed: bool,
    pub problem: Option<&'app HomeProblem>,
    pub recent: &'app [PageId],
    pub setup_finished: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HomeProblem {
    Restart(CallError),
    /// This many saved changes did not come back at start.
    QueueLost(usize),
    /// The saved changes as a whole could not be read, so how many there
    /// were is not known.
    QueueUnread,
    /// `queue apply` ran in a terminal at start, so the queue stays in
    /// memory.
    QueueHeld,
    /// The settings file, of which not every value could be read at start.
    SettingsBroken(PathBuf),
    /// A run of the page did not start, as another plan runs.
    Busy,
}

#[derive(Debug, Default)]
pub struct HomePage {
    details: bool,
    updates_open: bool,
    asking_to_restart: bool,
    merges: Option<MergeDialog>,
}

impl HomeFacts<'_> {
    /// The status read as the Packages page takes it. A failed read stays
    /// failed while an older status is readable beside it.
    pub fn status_read(&self) -> StatusRead<'_> {
        match self.status {
            None => StatusRead::Unread,
            Some(read) if read.error().is_some() => StatusRead::Failed,
            Some(read) => read.get().map_or(StatusRead::Unread, StatusRead::Read),
        }
    }
}

impl HomePage {
    pub(super) fn undecided_merges(&self) -> impl Iterator<Item = &str> {
        self.merges.iter().flat_map(MergeDialog::undecided)
    }
}

impl PageView for HomePage {
    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let _ui = tracing::trace_span!("home ui").entered();
        let host = context.snapshot.part::<Host>();
        let live = host.is_some_and(|host| host.live_iso);
        let overview = context
            .home
            .status
            .and_then(Loadable::get)
            .map(|status| status::overview(status, context));

        let rows = overview
            .as_ref()
            .map(|overview| overview.rows(Reboot::of(host)))
            .unwrap_or_default();

        hero::show(ui, context, (host, live), overview.as_ref(), &rows);
        ui.add_space(ui.tokens().sizes.block_gap);
        notice(ui, context);

        // The status and the news bring their own gap above them, so a
        // part that draws nothing leaves no second gap.
        if live {
            steps::live(ui, context);
        } else {
            stats::show(ui, context, overview.as_ref());
            status::show(self, ui, context, overview.as_ref(), &rows);
            news::show(ui, context);
        }

        ui.add_space(ui.tokens().sizes.block_gap);
        next::show(ui, context, live);
        dialogs::show(self, ui.ctx(), context, overview.as_ref());
    }
}

impl HomeProblem {
    /// What Home says of a queue that came back with `problems`, `None` when
    /// every change did.
    pub fn of_queue(problems: &[RestoreError]) -> Option<Self> {
        match problems.first()? {
            RestoreError::Version(_) | RestoreError::Unreadable(_) | RestoreError::NotRead(_) => {
                Some(Self::QueueUnread)
            }
            RestoreError::UnknownDomain(_)
            | RestoreError::WishMismatch { domain: _ }
            | RestoreError::Malformed {
                domain: _,
                error: _,
            } => Some(Self::QueueLost(problems.len())),
        }
    }
}

/// Saved changes that did not come back at start, or a run that did not
/// start as another one ran, until the user read it.
fn notice(ui: &mut Ui, context: &PageContext<'_>) {
    let ctx = ui.ctx().clone();
    let text = match context.home.problem {
        Some(HomeProblem::QueueUnread) => i18n::text(&ctx, "home-queue-unread"),
        Some(HomeProblem::QueueLost(count)) => {
            i18n::text_with(&ctx, "home-queue-lost", &[("count", Arg::from(count))])
        }
        Some(HomeProblem::SettingsBroken(path)) => i18n::text_with(
            &ctx,
            "home-settings-broken",
            &[("path", Arg::from(&path.display().to_string()))],
        ),
        Some(HomeProblem::Busy) => i18n::text(&ctx, "common-busy-not-started"),
        Some(HomeProblem::QueueHeld) => i18n::text(&ctx, "home-queue-held"),
        Some(HomeProblem::Restart(_)) | None => {
            no_banner(ui);
            return;
        }
    };

    let dismiss = i18n::text(&ctx, "common-dismiss");

    if banner(ui, Tone::Warning, &text, &[&dismiss]).value == Some(0) {
        context.commands.send(HomeCommand::DismissProblem);
    }

    ui.add_space(ui.tokens().sizes.block_gap);
}
