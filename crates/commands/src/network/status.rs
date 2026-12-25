//! `network show`: the route, the radios, the interface cards, the network
//! services and the reads that failed, as text or JSON.

use std::borrow::Cow;

use toolbox_cli::Exit;
use toolbox_cli::args::Read;
use toolbox_cli::output::{Mark, Paint, Row};
use toolbox_plan::Toggle;
use toolbox_state::services::UnitInfo;
use toolbox_system::{CallError, NetworkSource};

use super::interfaces::{InterfaceView, interface_facts};
use super::services::{service_listing, service_views};
use super::{StatusView, Unread, view};
use crate::json;
use crate::out::{Listing, Out, failure};

pub fn status(
    read: Read,
    source: &dyn NetworkSource,
    interfaces: impl FnOnce() -> Result<Vec<InterfaceView>, CallError>,
    services: impl FnOnce() -> Result<Vec<UnitInfo>, CallError>,
    out: &mut Out<'_>,
) -> Exit {
    let view = crate::spinner::while_reading(out.spin(), || {
        let mut view = view(source);
        match interfaces() {
            Ok(cards) => view.interfaces = cards,
            // Without NetworkManager there is no card, as on the page.
            Err(CallError::Unavailable) => {}
            Err(error) => view.unread.push((Unread::Interfaces, error.to_string())),
        }

        match services() {
            Ok(units) => view.services = service_views(&units),
            Err(error) => view.unread.push((Unread::Services, error.to_string())),
        }

        view
    });

    if read.json {
        write!(out, "{}", json(&view));
    } else {
        let paint = out.paint();
        let absent = if view.unread.iter().any(|(what, _)| *what == Unread::Router) {
            "not read"
        } else {
            "none"
        };

        let gateway = view.gateway.map(|ip| ip.to_string());

        let facts = paint.facts(
            "Network",
            &[
                ("router", gateway.as_deref().unwrap_or(absent)),
                ("interface", view.interface.as_deref().unwrap_or(absent)),
            ],
        );

        let radios = radio_listing(&view);
        writeln!(out, "{facts}");
        for card in &view.interfaces {
            writeln!(out, "{}", interface_facts(paint, card));
        }

        write!(out, "{}", listed(paint, &radios));
        if !view
            .unread
            .iter()
            .any(|(what, _)| *what == Unread::Services)
        {
            write!(out, "\n{}", listed(paint, &service_listing(&view.services)));
        }

        if let Some(hint) = radios.hint {
            writeln!(out, "\n{}", paint.hint(&hint));
        }

        for (what, raw) in &view.unread {
            failure(out, what.failure(), Some(raw));
        }
    }

    if view.unread.is_empty() {
        Exit::Success
    } else {
        Exit::Failure
    }
}

fn listed(paint: Paint, listing: &Listing<'_>) -> String {
    let summary = listing.summary.as_deref();
    paint.list(listing.title, summary, listing.head, &listing.rows)
}

pub fn radio_listing(view: &StatusView) -> Listing<'static> {
    let failed = view.unread.iter().any(|(what, _)| *what == Unread::Radios);
    let read = !failed && !view.radios_unknown;
    let row = |name: &'static str, on: Option<Toggle>| {
        let (mark, state) = match (read, on) {
            (false, _) => (Mark::Unknown, "unknown"),
            (true, Some(Toggle::On)) => (Mark::On, "on"),
            (true, Some(Toggle::Off)) => (Mark::Off, "off"),
            (true, None) => (Mark::Blank, "none"),
        };

        Row::new(mark, [name, state])
    };

    let rows = vec![
        row("wifi", view.wifi),
        row("bluetooth", view.bluetooth),
        row("airplane mode", view.flight_mode),
    ];

    // Airplane mode is on when the radios are off, so it is none of them.
    let on = [view.wifi, view.bluetooth]
        .into_iter()
        .filter(|radio| *radio == Some(Toggle::On))
        .count();

    Listing {
        title: "Radios",
        summary: read.then(|| format!("{on} on")),
        head: &[],
        rows,
        hint: read.then_some(Cow::Borrowed("garuda-toolbox network radio <radio> on|off")),
    }
}
