//! The radios card: a switch for each radio the machine has, and a plain
//! row for one it lacks, as a switch that can never move only misleads.

use std::borrow::Cow;

use egui::Ui;
use toolbox_core::features::network::{flight_mode, radio_summary};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{Place, Tone, banner, card};
use toolbox_state::network::{RadioAccess, RadioKind, RadioSummary, RadioTarget};

use crate::command::NetworkCommand;
use crate::i18n;
use crate::network::Network;
use crate::pages::setting_row::{Switch, Words, row, switch_row};
use crate::pages::{PageContext, heading};

/// The radios with a row of their own, in the card's order.
const RADIOS: [(Place, RadioKind, RadioTarget, &str); 2] = [
    (
        Place::First,
        RadioKind::Wifi,
        RadioTarget::Wifi,
        "network-wifi",
    ),
    (
        Place::Rest,
        RadioKind::Bluetooth,
        RadioTarget::Bluetooth,
        "network-bluetooth",
    ),
];

/// One radio row: its title id, the note under it, and its switch, `None`
/// for a radio the machine lacks.
struct Radio<'a> {
    place: Place,
    id: &'a str,
    detail: &'a str,
    switch: Option<Switch>,
}

pub fn show(ui: &mut Ui, context: &PageContext<'_>) {
    let ctx = ui.ctx().clone();
    heading(ui, "network-radios");
    let status = context.service::<Network>().status();
    let radios = status
        .and_then(|status| status.radios.known())
        .map_or(&[][..], Vec::as_slice);

    let access = status.map_or(RadioAccess::Allowed, |status| status.access);
    let any = radios.iter().any(|radio| radio.kind.is_some());

    notes(ui, access, any, context.service::<Network>().radio_failed());
    let allowed = access == RadioAccess::Allowed;
    card(ui, |ui| {
        for (place, kind, target, id) in RADIOS {
            let summary = radio_summary(radios, kind);

            // Without the radio device the switch states cannot be read, so
            // a switch never claims on.
            let unknown = access == RadioAccess::Missing && summary.is_some();
            let detail = radio_detail(&ctx, id, summary, unknown);

            let switch = summary.map(|summary| Switch {
                on: !summary.blocked && !unknown,
                enabled: allowed && !summary.hard,
            });

            let radio = Radio {
                place,
                id,
                detail: &detail,
                switch,
            };

            show_radio(ui, context, &radio, |on| NetworkCommand::SetRadio {
                target,
                blocked: !on,
            });
        }

        let detail = if any {
            Cow::default()
        } else {
            i18n::text(&ctx, "network-flight-missing")
        };

        let flight = Radio {
            place: Place::Rest,
            id: "network-flight",
            detail: &detail,
            switch: any.then_some(Switch {
                on: flight_mode(radios),
                enabled: allowed,
            }),
        };

        show_radio(ui, context, &flight, |on| NetworkCommand::SetRadio {
            target: RadioTarget::All,
            blocked: on,
        });
    });
}

fn radio_detail(
    ctx: &egui::Context,
    id: &str,
    summary: Option<RadioSummary>,
    unknown: bool,
) -> Cow<'static, str> {
    match summary {
        None => i18n::text(ctx, &format!("{id}-missing")),
        Some(_) if unknown => i18n::text(ctx, "network-radio-unknown"),
        Some(summary) if summary.hard => i18n::text(ctx, "network-radio-hard"),
        Some(_) => Cow::default(),
    }
}

fn show_radio(
    ui: &mut Ui,
    context: &PageContext<'_>,
    radio: &Radio<'_>,
    command: impl FnOnce(bool) -> NetworkCommand,
) {
    let title = i18n::text(ui.ctx(), radio.id);
    let words = Words {
        current: None,
        title: &title,
        description: radio.detail,
        note: None,
        queued: None,
    };

    let Some(state) = radio.switch else {
        row(ui, radio.place, &words, 0.0, |_| {});
        return;
    };

    if switch_row(ui, radio.place, &words, state) {
        context.commands.send(command(!state.on));
    }
}

/// Why the switches cannot be used, and whether the last switch failed.
fn notes(ui: &mut Ui, access: RadioAccess, any: bool, failed: bool) {
    let note = match access {
        RadioAccess::Denied if any => Some("network-radio-denied"),
        RadioAccess::Missing if any => Some("network-radio-missing"),
        RadioAccess::Allowed | RadioAccess::Denied | RadioAccess::Missing => None,
    };

    let banners = note
        .map(|id| (Tone::Warning, id))
        .into_iter()
        .chain(failed.then_some((Tone::Error, "network-radio-failed")));

    for (tone, id) in banners {
        banner(ui, tone, &i18n::text(ui.ctx(), id), &[]);
        ui.add_space(ui.tokens().sizes.card_gap);
    }
}
