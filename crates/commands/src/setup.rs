//! The Setup Assistant's commands: its choices are switches of its own
//! catalog, and the summary turns several on in one plan.

#[cfg(test)]
mod tests;

use tokio::runtime::Runtime;
use toolbox_catalog::ToggleCatalog;
use toolbox_cli::Exit;
use toolbox_cli::args::{SetupCommand, ToggleList, TogglePage};
use toolbox_core::ChangeSet;
use toolbox_core::features::toggles;
use toolbox_plan::{EntryId, Toggle};
use toolbox_state::Snapshot;

use super::act::run;
use super::change::{Refused, offered, toggle_refused};
use super::notes::{Notes, Queued, fresh};
use super::queue::LiveReads;
use super::{catalogs, snapshot, switches};
use crate::out::Out;

pub fn command(command: SetupCommand, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    match command {
        SetupCommand::List(read) => switches::list(
            &ToggleList {
                page: Some(TogglePage::Setup),
                on: false,
                off: false,
                read,
            },
            out,
        ),
        SetupCommand::Apply(args) => {
            let catalogs = catalogs();
            let planned = match catalogs.setup.catalog.as_ref() {
                Ok(catalog) => {
                    let snapshot = snapshot(&catalogs);
                    let notes = Notes {
                        pages: &[catalog],
                        snapshot: &snapshot,
                        system: &LiveReads::of(runtime, out),
                    };

                    let queued = apply(catalog, &args.ids, &snapshot);
                    notes.planned_choices(&args.ids, queued, out.settings())
                }
                Err(error) => Err(Refused::Rule(format!(
                    "the Setup Assistant's catalog is unusable: {}",
                    error.detail()
                ))),
            };

            run(planned, args.confirm, runtime, out)
        }
    }
}

/// # Errors
///
/// [`Refused`] for an id the assistant does not offer, a choice no
/// repository offers, or one the page refuses.
pub fn apply(
    catalog: &ToggleCatalog,
    ids: &[EntryId],
    snapshot: &Snapshot,
) -> Result<Queued, Refused> {
    fresh(
        || "every choice is on already".to_owned(),
        |changes| apply_onto(catalog, ids, snapshot, changes),
    )
}

fn apply_onto(
    catalog: &ToggleCatalog,
    ids: &[EntryId],
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    for id in ids {
        let Some(entry) = catalog.entry(id) else {
            return Err(Refused::Unknown(format!(
                "the Setup Assistant offers no `{id}`, see `setup list`"
            ))
            .hinted(
                id.as_str(),
                catalog.entries().map(|entry| entry.id().as_str()),
            ));
        };

        offered(entry, snapshot, changes)?;
        toggles::toggle(catalog, id, Toggle::On, snapshot, changes).map_err(|refusal| {
            let refused = toggle_refused(&refusal, || {
                toggles::unmet(catalog, entry, snapshot, changes)
            });

            Refused::Rule(format!("`{id}`: {}", refused.message()))
        })?;
    }

    Ok(())
}
