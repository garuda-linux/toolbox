//! System Tweaks: the system-wide choices, then the settings catalog,
//! under one search and one row of chips.

mod rows;
pub use rows::text_ids;
#[cfg(test)]
mod tests;

use egui::{Context, Ui};
use toolbox_core::features::search::Needle;
use toolbox_core::features::tweaks::view::{Choices, garuda_update_tally};
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_state::Snapshot;
use toolbox_system::Host;

use super::toggles::{Lead, LeadChip, TogglePage};
use super::{PageContext, PageView};
use crate::catalogs::CatalogId;
use crate::i18n;

const SHELL_NETWORK: &str = "shell-network";
const GARUDA_UPDATE: &str = "garuda-update";

#[derive(Debug)]
pub struct TweaksPage {
    pub(super) toggles: TogglePage,
    /// What the choices show, kept until the system or the queue changes.
    choices: RowCache<(Same<Snapshot>, u64), Choices>,
}

impl Default for TweaksPage {
    fn default() -> Self {
        Self {
            toggles: TogglePage::new(
                CatalogId::Settings,
                "page-system-settings",
                "page-system-settings-subtitle",
            )
            .waiting_for_plans(),
            choices: RowCache::new(),
        }
    }
}

impl PageView for TweaksPage {
    fn header(&mut self, ui: &mut Ui, context: &PageContext<'_>) -> bool {
        self.toggles.header(ui, context);
        true
    }

    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let _ui = tracing::trace_span!("tweaks ui").entered();
        let rest = (Same::of(context.snapshot), context.revision);
        let choices = self.choices.get(&[], rest, || {
            let _build = tracing::trace_span!("build choices").entered();
            choices(context)
        });

        let lead = Lead {
            chips: &|ctx, query| chips(ctx, &choices, query),
            unread: rows::unread(&choices),
            show: &|section, id, query| match id {
                SHELL_NETWORK => rows::shell_network(section, context, &choices, query),
                GARUDA_UPDATE => rows::garuda_update(section, context, &choices, query),
                _ => false,
            },
        };

        self.toggles.ui(ui, context, Some(&lead));
    }
}

/// The login shell shown is the one of the account the app runs for.
fn choices(context: &PageContext<'_>) -> Choices {
    let user = context
        .snapshot
        .part::<Host>()
        .and_then(|host| host.user.as_ref());

    Choices::of(context.snapshot, context.changes, user)
}

fn chips(ctx: &Context, choices: &Choices, query: &Needle) -> Vec<LeadChip> {
    let (shell_tally, shell_read) = choices.shell_network_tally(|id| rows::matches(ctx, id, query));
    let shell_network = LeadChip::uncounted(
        SHELL_NETWORK,
        i18n::text(ctx, "tweaks-shell-network"),
        shell_tally,
        shell_read,
    );

    let garuda_update = choices.flags.as_ref().map(|flags| {
        let (tally, read) = garuda_update_tally(flags, |id| rows::matches(ctx, id, query));
        LeadChip::new(
            ctx,
            GARUDA_UPDATE,
            i18n::text(ctx, "tweaks-garuda-update"),
            tally,
            read,
        )
    });

    [Some(shell_network), garuda_update]
        .into_iter()
        .flatten()
        .collect()
}
