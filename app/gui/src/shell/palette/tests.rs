mod sources;

use std::rc::Rc;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_gui_kit::testing::{harness, painted_text};

use super::found::{Look, Pick, Row, Section, cached};
use super::row;
use crate::page::PageId;
use crate::page_ui::PageLook as _;
use crate::testing::PageFixture;

#[test]
fn the_same_text_on_the_same_queue_keeps_the_found_rows() {
    let ctx = egui::Context::default();
    let fixture = PageFixture::default();
    let mut found = None;

    let first = cached(&mut found, &ctx, &fixture.context(), "ser", &[]);
    let again = cached(&mut found, &ctx, &fixture.context(), "ser", &[]);

    assert!(Rc::ptr_eq(&first, &again));
}

#[test]
fn a_new_text_queue_or_language_finds_the_rows_again() {
    let ctx = egui::Context::default();
    let mut fixture = PageFixture::default();
    let mut found = None;
    let first = cached(&mut found, &ctx, &fixture.context(), "ser", &[]);

    let typed = cached(&mut found, &ctx, &fixture.context(), "use", &[]);
    assert!(!Rc::ptr_eq(&first, &typed), "a new text kept the rows");

    fixture.revision += 1;
    let queued = cached(&mut found, &ctx, &fixture.context(), "use", &[]);
    assert!(!Rc::ptr_eq(&typed, &queued), "a new queue kept the rows");

    crate::i18n::set_language(&ctx, &"de-DE".parse().expect("a language"));
    let german = cached(&mut found, &ctx, &fixture.context(), "use", &[]);
    assert!(
        !Rc::ptr_eq(&queued, &german),
        "a new language kept the rows"
    );
}

fn maintenance(rows: &[Row]) -> Vec<&Row> {
    rows.iter()
        .filter(|row| row.section == Section::Maintenance)
        .collect()
}

#[test]
fn a_section_without_a_page_shows_five_rows_and_expands_in_place() {
    let ctx = egui::Context::default();
    let fixture = PageFixture::default();
    let capped = cached(&mut None, &ctx, &fixture.context(), "e", &[]);
    let shown = maintenance(&capped);
    let (last, best) = shown.split_last().expect("Maintenance rows");

    assert_eq!(best.len(), 5);
    assert_eq!(last.pick, Pick::Expand(Section::Maintenance));

    let expanded = cached(
        &mut None,
        &ctx,
        &fixture.context(),
        "e",
        &[Section::Maintenance],
    );

    let all = maintenance(&expanded);

    assert!(all.len() > 6, "{}", all.len());
    assert!(
        all.iter()
            .all(|row| row.pick != Pick::Expand(Section::Maintenance))
    );
}

#[test]
fn a_german_palette_names_the_keys_as_a_german_keyboard_does() {
    let ctx = egui::Context::default();
    crate::i18n::set_language(&ctx, &"de-DE".parse().expect("a language"));

    let rows = cached(&mut None, &ctx, &PageFixture::default().context(), "", &[]);
    let shortcuts: Vec<&str> = rows
        .iter()
        .filter_map(|row| row.shortcut.as_deref())
        .collect();

    assert!(shortcuts.contains(&"Strg+1"), "{shortcuts:?}");
    assert!(shortcuts.contains(&"Strg+Eingabe"), "{shortcuts:?}");
    assert!(shortcuts.contains(&"F1"), "{shortcuts:?}");
}

/// A service's description is often wider than the palette.
#[test]
fn a_long_detail_gives_way_before_the_name() {
    let name = "sshd-unix-export.socket";
    let entry = Row {
        name: name.to_owned(),
        detail: "OpenSSH Server Socket of the systemd-ssh-generator, for AF_UNIX Export".to_owned(),
        shortcut: None,
        section: Section::Services,
        look: Look::Glyph(PageId::Services.icon()),
        pick: Pick::Expand(Section::Services),
    };

    let mut harness = harness(500.0, 200.0).build_ui(move |ui| {
        let width = ui.available_width();
        row::show(ui, None, &entry, false, width);
    });

    harness.run();

    let button = harness.get_by_role(Role::ListBoxOption).rect();
    assert!(button.right() <= 500.0, "{button:?}");
    assert!(button.height() < 40.0, "{button:?}");
    let shown = painted_text(&harness, name).expect("the name");
    assert!(!shown.galley.elided, "the name is cut");
}
