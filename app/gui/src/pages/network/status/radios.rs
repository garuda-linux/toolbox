//! The radios card: a switch for each radio the machine has, and a plain
//! row for one it lacks, as a switch that can never move only misleads.

use std::borrow::Cow;

use egui::Ui;
use toolbox_core::features::network::{flight_mode, radio_summary};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{Place, Tone, banner, card, no_banner};
use toolbox_state::network::{self, RadioAccess, RadioKind, RadioSummary, RadioTarget};

use crate::command::NetworkCommand;
use crate::i18n;
use crate::network::Network;
use crate::pages::rows::read_again_banner;
use crate::pages::setting_row::{Switch, Words, row, switch_row};
use crate::pages::{PageContext, heading};
use crate::read::Read;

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
/// for a radio the machine lacks or that is not read.
struct Radio<'a> {
    place: Place,
    id: &'a str,
    detail: Option<&'a str>,
    switch: Option<Switch>,
}

pub fn show(ui: &mut Ui, context: &PageContext<'_>) {
    let ctx = ui.ctx().clone();
    heading(ui, "network-radios");
    let status = context.service::<Network>().status();
    let read = status.map(|status| &status.radios);
    let unread = match read {
        None | Some(Read::NotAsked | Read::Loading) => Some("network-reading"),
        Some(Read::Unavailable | Read::Failed) => Some("network-not-known"),
        Some(Read::Known(_)) => None,
    };

    let radios = read.and_then(Read::known).map_or(&[][..], Vec::as_slice);
    let access = status.map_or(RadioAccess::Allowed, |status| status.access);
    let any = radios.iter().any(|radio| radio.kind.is_some());

    let failed = context.service::<Network>().radio_failed();
    notes(ui, any.then_some(access), failed);
    read_again(ui, context, read);
    let allowed = access == RadioAccess::Allowed;
    card(ui, |ui| {
        for (place, kind, target, id) in RADIOS {
            let summary = radio_summary(radios, kind);

            // Without the radio device the switch states cannot be read, so
            // a switch never claims on.
            let unknown = access == RadioAccess::Missing && summary.is_some();
            let detail = unread.map_or_else(
                || radio_detail(&ctx, id, summary, unknown),
                |unread| Some(i18n::text(&ctx, unread)),
            );

            let switch = summary.map(|summary| Switch {
                on: !summary.blocked && !unknown,
                enabled: allowed && !summary.hard,
            });

            let radio = Radio {
                place,
                id,
                detail: detail.as_deref(),
                switch,
            };

            show_radio(ui, context, &radio, |on| NetworkCommand::SetRadio {
                target,
                blocked: !on,
            });
        }

        let switch = any.then_some(Switch {
            on: flight_mode(radios) && access != RadioAccess::Missing,
            enabled: allowed,
        });

        let missing = unread.unwrap_or("network-flight-missing");
        let detail = match switch {
            None => Some(missing),
            Some(_) if access == RadioAccess::Missing => Some("network-radio-unknown"),
            Some(_) => None,
        };

        flight(ui, context, switch, detail);
    });
}

/// Airplane mode, whose switch is on while every radio is off.
fn flight(
    ui: &mut Ui,
    context: &PageContext<'_>,
    switch: Option<Switch>,
    detail: Option<&'static str>,
) {
    let detail = detail.map(|id| i18n::text(ui.ctx(), id));
    let radio = Radio {
        place: Place::Rest,
        id: "network-flight",
        detail: detail.as_deref(),
        switch,
    };

    show_radio(ui, context, &radio, |on| NetworkCommand::SetRadio {
        target: RadioTarget::All,
        blocked: on,
    });
}

fn radio_detail(
    ctx: &egui::Context,
    id: &str,
    summary: Option<RadioSummary>,
    unknown: bool,
) -> Option<Cow<'static, str>> {
    match summary {
        None => Some(i18n::text(ctx, &format!("{id}-missing"))),
        Some(_) if unknown => Some(i18n::text(ctx, "network-radio-unknown")),
        Some(summary) if summary.hard => Some(i18n::text(ctx, "network-radio-hard")),
        Some(_) => None,
    }
}

fn show_radio(
    ui: &mut Ui,
    context: &PageContext<'_>,
    radio: &Radio<'_>,
    command: impl FnOnce(bool) -> NetworkCommand,
) {
    let title = i18n::text(ui.ctx(), radio.id);
    let mut words = Words::new(&title);
    if let Some(detail) = radio.detail {
        words = words.description(detail);
    }

    let Some(state) = radio.switch else {
        row(ui, radio.place, &words, 0.0, |_| {});
        return;
    };

    if switch_row(ui, radio.place, &words, state) {
        context.commands.send(command(!state.on));
    }
}

/// Why the switches cannot be used, and whether the last switch failed.
/// `access` is `None` on a machine without a radio, which has no switch.
fn notes(ui: &mut Ui, access: Option<RadioAccess>, failed: bool) {
    let note = match access {
        Some(RadioAccess::Denied) => Some("network-radio-denied"),
        Some(RadioAccess::Missing) => Some("network-radio-missing"),
        Some(RadioAccess::Allowed) | None => None,
    };

    let banners = [
        note.map(|id| (Tone::Warning, id)),
        failed.then_some((Tone::Error, "network-radio-failed")),
    ];

    for shown in banners {
        let Some((tone, id)) = shown else {
            no_banner(ui);
            continue;
        };

        banner(ui, tone, &i18n::text(ui.ctx(), id), &[]);
        ui.add_space(ui.tokens().sizes.card_gap);
    }
}

fn read_again(ui: &mut Ui, context: &PageContext<'_>, radios: Option<&Read<Vec<network::Radio>>>) {
    if !matches!(radios, Some(Read::Unavailable | Read::Failed)) {
        no_banner(ui);
        return;
    }

    let unread = i18n::text(ui.ctx(), "network-radios-unread");
    if read_again_banner(ui, Tone::Warning, &unread, true) {
        context.commands.send(NetworkCommand::Refresh);
    }

    ui.add_space(ui.tokens().sizes.card_gap);
}
