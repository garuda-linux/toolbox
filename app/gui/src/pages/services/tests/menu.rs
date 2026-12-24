//! Every entry of a unit's menu shows an icon, so the texts line up and
//! no entry looks unfinished beside one that has one.

use std::collections::BTreeSet;
use std::sync::Arc;

use egui::text::LayoutJob;
use toolbox_gui_kit::widgets::Tone;
use toolbox_plan::{UnitName, UnitScope};
use toolbox_state::services::{ActiveState, FileState, Reload};

use super::super::unit_row::{UnitRow, UnitRows};
use crate::pages::rows::actions::RowKind as _;

fn row(masked: bool) -> UnitRow {
    UnitRow {
        before_disable: None,
        unit: UnitName::new("bluetooth.service").expect("a valid unit name"),
        scope: UnitScope::System,
        name: "bluetooth.service".to_owned(),
        title: Arc::new(LayoutJob::default()),
        description: Arc::new(LayoutJob::default()),
        state: ("running".into(), Tone::Success),
        file: None,
        queued: Vec::new(),
        enabled: true,
        masked,
        file_state: if masked {
            FileState::Masked
        } else {
            FileState::Enabled
        },
        mask_refusal: None,
        active: ActiveState::Active,
        reload: Reload::Unknown,
        switchable: !masked,
        menu: "Actions".to_owned(),
    }
}

fn icons(item: &UnitRow) -> Vec<(&'static str, Option<&'static str>)> {
    UnitRows::SECTIONS
        .iter()
        .flat_map(|section| section.actions)
        .filter(|action| action.offered(item))
        .map(|action| {
            let icon = action.icon(item).map(|icon| icon.name());
            (action.label(item), icon)
        })
        .collect()
}

#[test]
fn every_entry_of_a_unit_menu_has_an_icon() {
    for masked in [false, true] {
        let item = row(masked);
        let entries = icons(&item);
        let bare: Vec<_> = entries.iter().filter(|(_, icon)| icon.is_none()).collect();
        assert!(bare.is_empty(), "entries without an icon: {bare:?}");

        let distinct: BTreeSet<_> = entries.iter().map(|(_, icon)| icon).collect();
        assert_eq!(distinct.len(), entries.len(), "two entries share a glyph");
    }
}

fn mask_icon(masked: bool) -> Option<&'static str> {
    let (_, icon) = icons(&row(masked))
        .into_iter()
        .find(|(label, _)| label.ends_with("mask"))?;

    icon
}

#[test]
fn mask_and_unmask_show_a_closed_and_an_open_lock() {
    assert_eq!(mask_icon(false), Some("object-locked"));
    assert_eq!(mask_icon(true), Some("object-unlocked"));
}

fn reload_possible(item: &UnitRow) -> Result<(), &'static str> {
    UnitRows::SECTIONS
        .iter()
        .flat_map(|section| section.actions)
        .find(|action| action.label(item) == "services-reload")
        .expect("the menu offers a reload")
        .possible(item)
}

/// systemd's `CanReload` is no, so a reload would fail after it started.
#[test]
fn a_unit_that_cannot_reload_greys_out_reload() {
    let cannot = UnitRow {
        reload: Reload::Unsupported,
        ..row(false)
    };

    let can = UnitRow {
        reload: Reload::Supported,
        ..row(false)
    };

    assert_eq!(reload_possible(&cannot), Err("services-why-no-reload"));
    assert_eq!(reload_possible(&can), Ok(()));
    assert_eq!(reload_possible(&row(false)), Ok(()));
}
