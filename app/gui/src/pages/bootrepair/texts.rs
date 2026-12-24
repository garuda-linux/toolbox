//! The words of the Boot Repair page that the page and its dialog share.

use std::borrow::Cow;

use egui::Context;
use toolbox_core::features::bootrepair::page::{Progress, TargetChoice};
use toolbox_plan::{Name, RootLayout};
use toolbox_state::bootrepair::{Encryption, Firmware, System};

use crate::i18n;

/// "/dev/sda2 · Garuda · 200.0 GiB · btrfs", with the parts that are known.
pub(super) fn system_line(ctx: &Context, system: &System) -> String {
    line([
        Some(system.device().to_owned()),
        Some(system.label.to_string()),
        system
            .size
            .filter(|&size| size > 0)
            .map(|size| i18n::size(ctx, size)),
        system.file_system.map(|kind| <&str>::from(kind).to_owned()),
    ])
}

/// The same for a place the boot loader can go.
pub(super) fn target_line(ctx: &Context, choice: &TargetChoice) -> String {
    let device = choice.target.device();

    line([
        Some(device.to_owned()),
        Some(choice.label.to_string()),
        choice
            .size
            .filter(|&size| size > 0)
            .map(|size| i18n::size(ctx, size)),
    ])
}

fn line(parts: impl IntoIterator<Item = Option<String>>) -> String {
    parts
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// "/dev/sda, /dev/sdb": the disks the system lies on.
pub fn disks(system: &System) -> String {
    let disks: Vec<&str> = system.disks.iter().map(Name::as_str).collect();
    disks.join(", ")
}

pub(super) fn firmware(
    ctx: &Context,
    firmware: Firmware,
) -> (Cow<'static, str>, Cow<'static, str>) {
    let (name, detail) = match firmware {
        Firmware::Uefi => ("repair-uefi", "repair-uefi-detail"),
        Firmware::Bios => ("repair-bios", "repair-bios-detail"),
    };

    (i18n::text(ctx, name), i18n::text(ctx, detail))
}

pub(super) fn encryption(ctx: &Context, encryption: Encryption) -> Cow<'static, str> {
    let id = match encryption {
        Encryption::None => "repair-encryption-none",
        Encryption::Locked => "repair-encryption-locked",
        Encryption::Unlocked => "repair-encryption-unlocked",
    };

    i18n::text(ctx, id)
}

pub fn layout(ctx: &Context, layout: RootLayout) -> Cow<'static, str> {
    let id = match layout {
        RootLayout::Plain => "repair-layout-plain",
        RootLayout::Subvolume => "repair-layout-subvolume",
    };

    i18n::text(ctx, id)
}

/// How the repair this page started went, `None` without one.
pub fn progress(ctx: &Context, progress: Progress, tested: bool) -> Option<Cow<'static, str>> {
    let id = match progress {
        Progress::None => return None,
        Progress::Waiting | Progress::Running => "repair-running",
        Progress::Succeeded if tested => "console-status-tested",
        Progress::Succeeded => "repair-succeeded",
        Progress::Failed => "repair-failed-run",
        Progress::Busy => "repair-busy",
    };

    Some(i18n::text(ctx, id))
}

/// The layout as the choice on the page names it.
pub(super) fn layout_short(ctx: &Context, layout: RootLayout) -> Cow<'static, str> {
    let id = match layout {
        RootLayout::Plain => "repair-layout-plain-short",
        RootLayout::Subvolume => "repair-layout-subvolume-short",
    };

    i18n::text(ctx, id)
}
