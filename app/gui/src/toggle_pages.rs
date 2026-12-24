//! The toggle pages' and Discover's clicks, the choices of System Tweaks
//! and the last refused click of each page.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use toolbox_catalog::{ToggleCatalog, ToggleEntry};
use toolbox_core::ChangeSet;
use toolbox_core::features::toggles::{self, Refusal, StaysOn, Subject};
use toolbox_core::features::tweaks::{self, Tweak};
use toolbox_gui_kit::toasts;
use toolbox_plan::{EntryId, Toggle};
use toolbox_state::Snapshot;
use toolbox_system::Host;

use crate::catalogs::{CatalogId, Catalogs};
use crate::command::{AppCommand, DiscoverCommand, TweakCommand};
use crate::i18n::{self, Arg};
use crate::page::PageId;
use crate::page_service::{Handled, PageService};
use crate::pages::toggles::catalog_text;
use crate::queue::clicked::on_copy;
use crate::refused::{AnySlot, Refused, Shown as _, Slot, queue_or_keep};

pub type ToggleRefusal = Refused<Refusal, Subject>;

/// A refused click with its answer, so it can be asked again.
#[derive(Debug)]
struct RefusedClick {
    entry: EntryId,
    wish: Toggle,
    refused: ToggleRefusal,
}

#[derive(Debug, Default)]
pub struct TogglePages {
    /// Shared with App, which loads them once at the start.
    catalogs: Arc<Catalogs>,
    /// The last click of each page that was refused.
    refusals: HashMap<CatalogId, RefusedClick>,
    /// Discover's, whose categories are one page.
    apps: Slot<ToggleRefusal>,
    /// The window whose language the notes are in.
    ctx: egui::Context,
}

impl TogglePages {
    pub fn new(catalogs: Arc<Catalogs>, ctx: egui::Context) -> Self {
        Self {
            catalogs,
            ctx,
            ..Self::default()
        }
    }

    /// Why the last click of the page was refused, when it was on `entry`.
    pub fn refusal(&self, catalog: CatalogId, entry: &EntryId) -> Option<&ToggleRefusal> {
        self.refusals
            .get(&catalog)
            .filter(|click| click.entry == *entry)
            .map(|click| &click.refused)
    }

    pub const fn app_refusal(&self) -> Option<&ToggleRefusal> {
        self.apps.get()
    }

    fn recheck_rows(&mut self, changes: &ChangeSet, snapshot: &Snapshot) {
        let catalogs = &self.catalogs;
        self.refusals.retain(|catalog, click| {
            let Ok(catalog) = &catalogs.get(*catalog).catalog else {
                return false;
            };

            let (_, asked) = on_copy(changes, |changes| {
                toggles::toggle(catalog, &click.entry, click.wish, snapshot, changes)
            });

            asked.map_err(|refused| click.refused = refused).is_err()
        });
    }

    fn discover(
        &mut self,
        command: &DiscoverCommand,
        changes: &ChangeSet,
        snapshot: &Snapshot,
    ) -> Handled {
        match command {
            DiscoverCommand::Toggle { app, wish } => {
                let apps = &self.catalogs.apps.apps;
                let command = AppCommand::Discover(command.clone());
                queue_or_keep(&mut self.apps, command, changes, |changes| {
                    apps.toggle(app, *wish, snapshot, changes)
                })
            }
            DiscoverCommand::Reveal(_) => Handled::Passed,
        }
    }
}

impl PageService for TogglePages {
    /// The toggle pages show a refusal in the row, which has no Dismiss.
    fn refusal_slot(&mut self) -> Option<(PageId, &mut dyn AnySlot)> {
        Some((PageId::Discover, &mut self.apps))
    }

    fn recheck(&mut self, changes: &ChangeSet, snapshot: &Snapshot) {
        self.recheck_rows(changes, snapshot);
        if let Some(click) = self.apps.click() {
            self.handle(&click, changes, snapshot);
        }
    }

    fn handle(
        &mut self,
        command: &AppCommand,
        changes: &ChangeSet,
        snapshot: &Snapshot,
    ) -> Handled {
        if let AppCommand::Discover(command) = command {
            return self.discover(command, changes, snapshot);
        }

        if let AppCommand::Tweak(command) = command {
            return tweak(&self.ctx, command, changes, snapshot);
        }

        let AppCommand::ToggleEntry {
            catalog,
            entry,
            wish,
        } = command
        else {
            return Handled::Passed;
        };

        let Ok(toggle_catalog) = &self.catalogs.get(*catalog).catalog else {
            return Handled::taken();
        };

        let (edit, asked) = on_copy(changes, |changes| {
            toggles::toggle(toggle_catalog, entry, *wish, snapshot, changes)
        });

        self.refusals.remove(catalog);
        match asked {
            Ok(rivals) => Handled::Taken {
                edit: Some(edit),
                answers: rivals
                    .iter()
                    .map(|rival| stays_on(&self.ctx, (*catalog, toggle_catalog), entry, rival))
                    .collect(),
            },
            Err(refused) => {
                let click = RefusedClick {
                    entry: entry.clone(),
                    wish: *wish,
                    refused,
                };

                self.refusals.insert(*catalog, click);
                Handled::taken()
            }
        }
    }
}

/// The note about a rival of `clicked` that refused to go off.
fn stays_on(
    ctx: &egui::Context,
    (id, catalog): (CatalogId, &ToggleCatalog),
    clicked: &EntryId,
    stays: &StaysOn,
) -> AppCommand {
    let title = |entry: &EntryId| {
        let english = catalog.entry(entry).map_or("", ToggleEntry::title);
        catalog_text(ctx, id, entry.as_str(), english)
    };

    let (rival, clicked, why) = (title(&stays.rival), title(clicked), stays.why.text(ctx));
    let args = [
        ("name", Arg::from(&rival)),
        ("entry", Arg::from(&clicked)),
        ("why", Arg::from(&why)),
    ];

    note(i18n::text_with(ctx, "toggles-rival-stays-on", &args))
}

fn note(text: Cow<'static, str>) -> AppCommand {
    AppCommand::Toast {
        kind: toasts::Kind::Error,
        text: text.into_owned(),
    }
}

/// A wish the system already fulfils is not queued, as on every page.
fn tweak(
    ctx: &egui::Context,
    command: &TweakCommand,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Handled {
    let user = snapshot.part::<Host>().and_then(|host| host.user.clone());
    let tweak = match command {
        // The probe names the account. `USER` names the wrong one after
        // `sudo -u`, so it is no stand-in before that.
        TweakCommand::Shell(shell) => {
            let Some(user) = user.clone() else {
                return Handled::answers(vec![note(i18n::text(ctx, "tweaks-shell-no-account"))]);
            };

            Tweak::Shell(user, shell.clone())
        }
        TweakCommand::Dns(provider) => Tweak::Dns(*provider),
        TweakCommand::Wifi(backend) => Tweak::Wifi(*backend),
        TweakCommand::Hblock(wish) => Tweak::Hblock(*wish),
        TweakCommand::Flag(flag, wish) => Tweak::Flag(*flag, *wish),
    };

    // The page has no refusal banner, so a note says why.
    match on_copy(changes, |changes| tweaks::queue(changes, tweak, snapshot)) {
        (edit, Ok(())) => Handled::edit(edit),
        (_, Err(refusal)) => {
            let name = user.map(|user| user.to_string()).unwrap_or_default();
            let why = Refused::new(refusal, name).text(ctx);
            Handled::answers(vec![note(why)])
        }
    }
}
