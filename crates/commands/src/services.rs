//! `services list` and `services show`: the system's units, or the user's.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::{ServicesList, UnitShow};
use toolbox_cli::output::Paint;
use toolbox_core::features::services::daemon_reload;
use toolbox_plan::{UnitName, UnitScope};
use toolbox_state::services::UnitMask;
use toolbox_system::systemd::{Systemd, UnitLister as _};

use super::change::{Refused, started};
use super::lists::{self, ServiceRow, listing};
use super::out::{Out, print_one, unavailable, warn};
use super::{filter, spinner};

pub fn list(list: &ServicesList, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let scope = UnitScope::from_user(list.user);
    let Some(rows) = read(scope, runtime, out) else {
        return unavailable("the services could not be read", out);
    };

    filter::print(&list.read, &rows, &filter::services(list), out, |rows| {
        listing::services(rows, scope)
    })
}

pub fn show(show: &UnitShow, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let scope = UnitScope::from_user(show.user);
    let Some(rows) = read(scope, runtime, out) else {
        return unavailable("the services could not be read", out);
    };

    let names = rows.iter().map(|row| &row.name);
    let found = listing::typed_unit(&show.unit, names.clone()).and_then(|unit| {
        rows.iter().find(|row| row.name == *unit).ok_or_else(|| {
            let known = listing::shown_units(names);

            Refused::Unknown(format!("there is no unit {unit}, see `services list`"))
                .hinted(unit.as_str(), known.iter().map(String::as_str))
        })
    });

    let row = match found {
        Ok(row) => row,
        Err(refused) => return refused.say(out),
    };

    if runtime.block_on(Systemd.changed_on_disk(scope, row.name.clone())) {
        warn(out.settings(), &older_file(&row.name, scope));
    }

    print_one(show.read, row, out, |paint, row| text(paint, row, scope));
    Exit::Success
}

/// systemd says the same after a restart, which is a restart too late.
fn older_file(unit: &UnitName, scope: UnitScope) -> String {
    format!(
        "the unit file of {unit} changed on disk, and systemd still uses the older one\nread it with: {}",
        daemon_reload(scope)
    )
}

fn read(scope: UnitScope, runtime: &Runtime, out: &Out<'_>) -> Option<Vec<ServiceRow>> {
    let listed = spinner::while_reading(out.spin(), || runtime.block_on(Systemd.list(scope)));

    match listed {
        Ok(units) => Some(lists::services(Arc::unwrap_or_clone(units))),
        Err(error) => {
            tracing::warn!("the units could not be listed: {error}");
            None
        }
    }
}

fn text(paint: Paint, row: &ServiceRow, scope: UnitScope) -> String {
    let state = format!("{} ({})", row.active.into_str(), row.state);
    let scope_word = match scope {
        UnitScope::User => "user",
        UnitScope::System => "system",
    };

    let at_boot = match row.file_state.mask() {
        UnitMask::Lasting => "masked",
        UnitMask::Runtime => "masked at runtime",
        UnitMask::Off if row.at_boot => "yes",
        UnitMask::Off => "no",
    };

    let described = row
        .description
        .as_ref()
        .map(|description| ("description", description.as_str()));

    let facts: Vec<(&str, &str)> = described
        .into_iter()
        .chain([
            ("state", state.as_str()),
            (started(scope), at_boot),
            ("scope", scope_word),
        ])
        .collect();

    paint.facts(&listing::unescaped(row.name.as_str()), &facts)
}
