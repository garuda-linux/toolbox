//! `boot show` and `boot entries`: the GRUB settings and the menu.

use toolbox_cli::Exit;
use toolbox_cli::args::Read;
use toolbox_cli::output::Paint;
use toolbox_core::ChangeSet;
use toolbox_core::features::boot::shown;
use toolbox_state::Snapshot;
use toolbox_state::boot::PlymouthState;
use toolbox_state::probes::{FailedProbes, Probe};

use super::listing::entry_listing;
use super::{BootView, read_menu};
use crate::out::{Out, print_one};
use crate::settings::on_off_text;
use crate::{print, unavailable};

pub(super) fn show(read: Read, snapshot: &Snapshot, out: &mut Out<'_>) -> Exit {
    let Some(view) = view(snapshot) else {
        return unavailable(without_settings(snapshot), out);
    };

    print_one(read, &view, out, text);
    Exit::Success
}

/// A file that is there and is not understood is no other boot loader.
pub(super) fn without_settings(snapshot: &Snapshot) -> &'static str {
    let failed = snapshot
        .part::<FailedProbes>()
        .is_some_and(|failed| failed.contains(Probe::Grub));

    if failed {
        "the GRUB settings in /etc/default/grub could not be read"
    } else {
        "GRUB is not the boot loader here"
    }
}

/// `None` when GRUB is not the boot loader.
pub(super) fn view(snapshot: &Snapshot) -> Option<BootView> {
    let now = shown(snapshot, &ChangeSet::default())?;

    Some(BootView {
        default: now.default,
        remember: now.remember,
        timeout: now.timeout,
        parameters: now
            .parameters
            .map(|parameters| parameters.iter().map(ToString::to_string).collect()),
        submenus: now.submenus.is_on(),
        os_prober: now.os_prober.is_on(),
        background: now.background,
        theme: now.theme,
        plymouth: snapshot
            .part::<PlymouthState>()
            .and_then(|plymouth| plymouth.current.as_ref())
            .map(ToString::to_string),
    })
}

pub(super) fn text(paint: Paint, view: &BootView) -> String {
    let timeout = view
        .timeout
        .map_or_else(String::new, |seconds| seconds.to_string());

    let parameters = view
        .parameters
        .as_ref()
        .map_or_else(String::new, |list| list.join(" "));

    let facts = paint.facts(
        "Boot menu",
        &[
            ("default", toolbox_text::checked_text(&view.default)),
            ("remember", on_off_text(view.remember)),
            ("timeout", &timeout),
            ("parameters", &parameters),
            ("submenus", on_off_text(view.submenus)),
            ("os-prober", on_off_text(view.os_prober)),
            (
                "background",
                view.background
                    .as_ref()
                    .map_or("none", toolbox_text::checked_text),
            ),
            (
                "theme",
                view.theme
                    .as_ref()
                    .map_or("none", toolbox_text::checked_text),
            ),
            ("plymouth", view.plymouth.as_deref().unwrap_or("none")),
        ],
    );

    format!(
        "{facts}\n{}\n",
        paint.hint("garuda-toolbox boot set <setting> <value>")
    )
}

pub(super) fn entries(read: Read, out: &mut Out<'_>) -> Exit {
    match read_menu(out.settings()) {
        Some(menu) => print(
            read,
            &toolbox_core::features::boot::view::entries(Some(&menu)),
            out,
            entry_listing,
        ),
        None => unavailable("the boot menu could not be read", out),
    }
}
