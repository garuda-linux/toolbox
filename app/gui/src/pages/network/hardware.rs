//! The Hardware tab: the network devices as lspci and lsusb list them,
//! each line to copy for a forum post.

use egui::{Frame, Label, Margin, Ui};
use toolbox_core::features::network::{PCIUTILS_PACKAGE, PackageState, package_state};
use toolbox_gui_kit::fonts::{SMALL, Weight};
use toolbox_gui_kit::widgets::{
    ButtonKind, PillButton, Place, Tone, banner, card, empty_state, empty_state_action, no_banner,
    pill_width, rich, split_row,
};
use toolbox_gui_kit::{UiExt as _, icons};
use toolbox_plan::Toggle;
use toolbox_state::network::hardware::{Device, DeviceKind, copy_text};

use crate::command::NetworkCommand;
use crate::i18n;
use crate::network::{Hardware, Network};
use crate::pages::PageContext;
use crate::pages::rows::{action_name, reading_lines};
use crate::pages::setting_row::{Words, row};
use crate::read::Read;
use crate::share::view::copy;

const COPY_WIDTH: f32 = 150.0;
const SKELETON_ROWS: usize = 4;

pub fn show(ui: &mut Ui, context: &PageContext<'_>) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    let Some(hardware) = context.service::<Network>().hardware() else {
        reading_lines(ui, SKELETON_ROWS, "network-hardware-reading");
        return;
    };

    let devices = devices(hardware);
    let reasons = notes(hardware).map(|note| note.map(text));

    if devices.is_empty() {
        let title = if hardware.pci.known().is_none() && hardware.usb.known().is_none() {
            "network-hardware-unreadable"
        } else {
            "network-hardware-none"
        };

        let body = reasons.into_iter().flatten().collect::<Vec<_>>().join("\n");
        match pciutils_action(hardware, context) {
            Some((action, wish)) => {
                if empty_state_action(ui, icons::NETWORK_WIRED, &text(title), &body, &text(action))
                    .clicked()
                {
                    queue_pciutils(context, wish);
                }
            }
            None => {
                empty_state(ui, icons::NETWORK_WIRED, &text(title), &body);
            }
        }

        return;
    }

    let action = pciutils_action(hardware, context);
    for (index, note) in reasons.iter().enumerate() {
        let Some(note) = note else {
            no_banner(ui);
            continue;
        };

        // The PCI note comes first, the only one a package helps.
        let offered = action.filter(|_| index == 0);
        let word = offered.map(|(id, _)| text(id));
        let offer = word.as_deref();
        if banner(ui, Tone::Warning, note, offer.as_slice()).value == Some(0)
            && let Some((_, wish)) = offered
        {
            queue_pciutils(context, wish);
        }

        ui.add_space(ui.tokens().sizes.card_gap);
    }

    card(ui, |ui| {
        intro(ui, context, &devices);
        ui.add_space(ui.tokens().sizes.tight_gap);
        for (index, device) in devices.iter().enumerate() {
            line(ui, context, Place::at(index), device);
        }
    });
}

/// The card's header: the intro wraps at the left, Copy all sits at the right
/// edge as each line's button does.
fn intro(ui: &mut Ui, context: &PageContext<'_>, devices: &[&Device]) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    let all = text("network-hardware-copy-all");

    let padding = ui.tokens().sizes.card_padding;
    let inset = Margin {
        top: padding.top,
        left: padding.left,
        right: padding.right,
        ..Margin::ZERO
    };

    Frame::new().inner_margin(inset).show(ui, |ui| {
        split_row(
            ui,
            pill_width(ui, &all),
            |ui| {
                let secondary = ui.tokens().secondary;
                let intro = text("network-hardware-intro");
                ui.add(Label::new(rich(ui, &intro, Weight::Plain, SMALL, secondary)).wrap());
            },
            |ui| {
                if PillButton::new(&all, ButtonKind::Soft).show(ui).clicked() {
                    let lines = copy_text(devices.iter().copied());
                    copy(&ctx, context.commands, &lines, "common-copied");
                }
            },
        );
    });
}

/// The button that queues pciutils, or takes it back, while lspci is
/// missing. `None` once it is installed or nothing is known.
fn pciutils_action(
    hardware: &Hardware,
    context: &PageContext<'_>,
) -> Option<(&'static str, Toggle)> {
    if hardware.pci != Read::Unavailable {
        return None;
    }

    match package_state(&PCIUTILS_PACKAGE, context.snapshot, context.changes) {
        PackageState::Missing => Some(("network-hardware-queue-pciutils", Toggle::On)),
        PackageState::Queued => Some(("network-hardware-unqueue-pciutils", Toggle::Off)),
        PackageState::Installed | PackageState::Unknown => None,
    }
}

fn queue_pciutils(context: &PageContext<'_>, wish: Toggle) {
    context
        .commands
        .send(NetworkCommand::TogglePciutils { wish });
}

fn devices(hardware: &Hardware) -> Vec<&Device> {
    [&hardware.pci, &hardware.usb]
        .into_iter()
        .filter_map(Read::known)
        .flatten()
        .collect()
}

/// Why the PCI and the USB list are missing. A list still being read says
/// nothing.
const fn notes(hardware: &Hardware) -> [Option<&'static str>; 2] {
    let pci = match hardware.pci {
        Read::Unavailable => Some("network-hardware-pci-missing"),
        Read::Failed => Some("network-hardware-pci-failed"),
        Read::NotAsked | Read::Loading | Read::Known(_) => None,
    };

    let usb = match hardware.usb {
        Read::Unavailable => Some("network-hardware-usb-missing"),
        Read::Failed => Some("network-hardware-usb-failed"),
        Read::NotAsked | Read::Loading | Read::Known(_) => None,
    };

    [pci, usb]
}

fn line(ui: &mut Ui, context: &PageContext<'_>, place: Place, device: &Device) {
    let ctx = ui.ctx().clone();
    let kind = i18n::text(&ctx, kind_id(device.kind));
    let words = Words::new(&device.description).description(&kind);

    row(ui, place, &words, COPY_WIDTH, |ui| {
        let text = i18n::text(&ctx, "network-hardware-copy-line");
        let name = action_name(&ctx, &text, &device.description);
        if PillButton::new(&text, ButtonKind::Soft)
            .named(&name)
            .show(ui)
            .clicked()
        {
            copy(&ctx, context.commands, &device.raw, "common-copied");
        }
    });
}

const fn kind_id(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Ethernet => "network-kind-ethernet",
        DeviceKind::Wireless => "network-kind-wireless",
        DeviceKind::Bluetooth => "network-kind-bluetooth",
    }
}
