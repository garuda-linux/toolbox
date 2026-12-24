//! The Setup Assistant's commands: its choices are switches of its own
//! catalog, and the summary turns several on in one plan.

#[cfg(test)]
mod tests;

use tokio::runtime::Runtime;
use toolbox_catalog::ToggleCatalog;
use toolbox_cli::Exit;
use toolbox_cli::args::{SetupCommand, ToggleList, TogglePage};
use toolbox_core::features::toggles;
use toolbox_core::{ChangeSet, plan};
use toolbox_plan::{EntryId, Plan, Toggle};
use toolbox_state::Snapshot;

use super::act::run;
use super::change::{Refused, offered, staying, toggle_refused};
use super::{catalogs, snapshot, switches};
use crate::out::{Out, warn};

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
                    let planned = apply(catalog, &args.ids, &snapshot);
                    if planned.is_ok() {
                        let empty = ChangeSet::default();
                        for note in staying(&[catalog], &args.ids, Toggle::On, &snapshot, &empty) {
                            warn(out.settings(), &note);
                        }
                    }

                    planned
                }
                Err(error) => Err(Refused::Rule(format!(
                    "the Setup Assistant's catalog is unusable: {}",
                    error.detail()
                ))),
            };

            run(planned, args.confirm, None, runtime, out)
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
) -> Result<Plan, Refused> {
    let mut changes = ChangeSet::default();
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

        offered(entry, snapshot, &changes)?;
        toggles::toggle(catalog, id, Toggle::On, snapshot, &mut changes).map_err(|refusal| {
            let refused = toggle_refused(&refusal, || {
                toggles::unmet(catalog, entry, snapshot, &changes)
            });

            Refused::Rule(format!("`{id}`: {}", refused.message()))
        })?;
    }

    let plan = plan(&changes);
    if plan.is_empty() {
        return Err(Refused::nothing("every choice is on already"));
    }

    Ok(plan)
}
