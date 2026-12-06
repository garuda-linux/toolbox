//! `services list` and `services show`: the system's units, or the user's.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::{ServicesList, UnitShow};
use toolbox_cli::output::Paint;
use toolbox_plan::UnitScope;
use toolbox_system::systemd::{Systemd, UnitLister as _};

use super::change::Refused;
use super::lists::{self, ServiceRow, listing};
use super::out::{Out, print_one, say_error, unavailable};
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

    let found = listing::typed_unit(&show.unit, rows.iter().map(|row| &row.name));
    let found = found.and_then(|unit| {
        rows.iter().find(|row| row.name == *unit).ok_or_else(|| {
            Refused::Unknown(format!("there is no unit {unit}, see `services list`"))
                .hinted(unit.as_str(), rows.iter().map(|row| row.name.as_str()))
        })
    });

    let row = match found {
        Ok(row) => row,
        Err(refused) => {
            say_error(out, refused.message());
            return refused.exit();
        }
    };

    print_one(show.read, row, out, |paint, row| text(paint, row, scope));
    Exit::Success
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
    let whose = match scope {
        UnitScope::User => "yours",
        UnitScope::System => "the system's",
    };

    let described = row
        .description
        .as_ref()
        .map(|description| ("description", description.as_str()));

    let facts: Vec<(&str, &str)> = described
        .into_iter()
        .chain([
            ("state", state.as_str()),
            ("at boot", if row.at_boot { "yes" } else { "no" }),
            ("service of", whose),
        ])
        .collect();

    paint.facts(&listing::unescaped(row.name.as_str()), &facts)
}
