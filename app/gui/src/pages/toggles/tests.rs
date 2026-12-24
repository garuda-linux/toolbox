mod artwork;
mod elsewhere;
mod first_read;
mod grammar;
mod leads;
mod lefts;
mod narrow;
mod pictures;
mod refused;
mod tops;

use std::collections::BTreeSet;
use std::path::Path;

use egui::accesskit::Role;
use egui::{Key, Modifiers, Ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_plan::{GroupName, Toggle, UserName};
use toolbox_state::Snapshot;
use toolbox_state::accounts::{Accounts, CurrentUser, Group};
use toolbox_state::parts::{EnabledUnits, InstalledPackages};

use super::{NoLead, TogglePage};
use crate::catalogs::{CatalogId, Catalogs};
use crate::command::{AppCommand, Command};
use crate::pages::{PageContext, PageView};
use crate::testing::{PageFixture, PageState, rect_of};

/// A toggles page without lead sections, as the shell would draw one.
struct Plain(TogglePage);

impl PageView for Plain {
    fn header(&mut self, ui: &mut Ui, context: &PageContext<'_>) -> bool {
        let listed = context.catalogs.get(self.0.catalog).catalog.is_ok();
        self.0.header(ui, listed);
        true
    }

    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        self.0.ui(ui, context, (&NoLead, &()));
    }
}

/// The shipped catalogs on a system that was read: nothing installed or
/// enabled, and a user in no group.
fn shipped() -> PageFixture {
    with_accounts(Accounts::default())
}

fn with_accounts(accounts: Accounts) -> PageFixture {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(BTreeSet::new()));
    snapshot.insert(EnabledUnits(BTreeSet::new()));
    snapshot.insert(accounts);
    snapshot.insert(CurrentUser(UserName::new("ada").expect("a user name")));

    PageFixture {
        catalogs: catalogs(),
        ..PageFixture::with_snapshot(snapshot)
    }
}

/// The shipped catalogs on a system no probe read yet.
fn unread() -> PageFixture {
    PageFixture {
        catalogs: catalogs(),
        ..PageFixture::default()
    }
}

fn catalogs() -> Catalogs {
    Catalogs::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/catalog"))
}

fn page(catalog: CatalogId, search: &str) -> Harness<'static, PageState<Plain>> {
    let mut page = TogglePage::new(catalog, "page-gaming", "page-gaming-subtitle");
    search.clone_into(&mut page.search);
    let mut harness = shipped().harness(Plain(page));
    harness.run();
    harness
}

fn right_click(harness: &mut Harness<'static, PageState<Plain>>, row: &str) {
    let at = harness
        .get_by_role_and_label(Role::ListItem, row)
        .rect()
        .left_top()
        + egui::vec2(8.0, 8.0);

    harness.hover_at(at);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }

    harness.run();
}

#[test]
fn space_on_a_focused_entry_asks_for_its_change() {
    let mut harness = page(CatalogId::Components, "");
    harness
        .get_by_role_and_label(Role::ListItem, "PipeWire")
        .focus();
    harness.run();

    harness.key_press(Key::Space);
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(AppCommand::ToggleEntry {
            catalog: CatalogId::Components,
            entry: toolbox_plan::EntryId::new("pipewire-support").unwrap(),
            wish: Toggle::On,
        })]
    );
}

#[test]
fn a_switch_entry_that_is_on_reads_enabled_beside_its_title() {
    let fixture = with_accounts(Accounts {
        users: Vec::new(),
        groups: vec![Group {
            name: GroupName::new("realtime").expect("a group name"),
            gid: 977,
            members: BTreeSet::from([UserName::new("ada").expect("a user name")]),
        }],
    });

    let page = TogglePage::new(CatalogId::Components, "page-gaming", "page-gaming-subtitle");
    let mut harness = fixture.harness(Plain(page));
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::ListItem, "Realtime group, Enabled")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::ListItem, "PipeWire")
            .is_some(),
        "an entry that is off reads no state"
    );
}

#[test]
fn a_right_click_offers_the_website_and_the_name() {
    let mut harness = page(CatalogId::Gaming, "0 a.d.");

    right_click(&mut harness, "0 A.D.");

    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Open Website")
            .is_some()
    );
    harness
        .get_by_role_and_label(Role::MenuItem, "Copy Name")
        .click();
    harness.run();
    assert_eq!(harness.state().fixture.sent().len(), 1, "the note");
}

#[test]
fn an_entry_without_a_website_offers_only_its_name() {
    let mut harness = page(CatalogId::Components, "");

    right_click(&mut harness, "PipeWire");

    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Copy Name")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Open Website")
            .is_none()
    );
}

#[test]
fn a_frame_with_the_same_inputs_builds_no_rows() {
    let mut harness = page(CatalogId::Components, "");
    let built = harness.state().page.0.listed.builds();

    harness.step();
    harness.step();
    assert_eq!(harness.state().page.0.listed.builds(), built);

    "pipe".clone_into(&mut harness.state_mut().page.0.search);
    harness.run();
    assert_eq!(harness.state().page.0.listed.builds(), built + 1);
}

#[test]
fn the_search_sits_in_the_header_toolbar_at_the_right() {
    let harness = page(CatalogId::Gaming, "");
    let search = rect_of(&harness, Role::TextInput, "Search this page");
    let title = harness
        .get_by_role_and_label(Role::Heading, "Gaming")
        .rect();

    // KDE apps put the search field beside the title, on its row.
    assert!(
        (search.center().y - title.center().y).abs() < 4.0,
        "the search {search:?} is not on the title's row {title:?}"
    );
    assert!(
        search.left() > title.right(),
        "the search {search:?} overlaps the title {title:?}"
    );
}

/// Each chip's name and its "on/total" count, the All chip first.
fn chip_counts(harness: &Harness<'static, PageState<Plain>>) -> Vec<(String, usize, usize)> {
    harness
        .query_all_by_role(Role::Button)
        .filter_map(|button| {
            let label = button.accesskit_node().label()?;
            let (name, count) = label.rsplit_once(' ')?;
            let (on, total) = count.split_once('/')?;
            Some((name.to_owned(), on.parse().ok()?, total.parse().ok()?))
        })
        .collect()
}

#[test]
fn the_all_chip_counts_every_section_and_follows_the_search() {
    for search in ["", "pipe"] {
        let harness = page(CatalogId::Components, search);
        let chips = chip_counts(&harness);
        let (all, sections) = chips.split_first().expect("chips");

        assert_eq!(all.0, "All", "{search:?}: {chips:?}");
        let on = sections.iter().map(|chip| chip.1).sum::<usize>();
        let total = sections.iter().map(|chip| chip.2).sum::<usize>();
        assert_eq!((all.1, all.2), (on, total), "{search:?}: {chips:?}");
    }
}

#[test]
fn a_section_heading_counts_as_its_chip_does() {
    let harness = page(CatalogId::Components, "");
    let chips = chip_counts(&harness);
    let (_, on, total) = chips
        .iter()
        .find(|chip| chip.0 == "Audio")
        .expect("the Audio chip");

    assert_eq!(
        heading_count(&harness, "Audio"),
        Some(format!("{on}/{total}"))
    );
}

#[test]
fn during_a_search_a_section_heading_counts_its_matches_as_its_chip_does() {
    let harness = page(CatalogId::Components, "pipe");
    let chips = chip_counts(&harness);
    let (_, on, total) = chips
        .iter()
        .find(|chip| chip.0 == "Audio")
        .expect("the Audio chip");

    assert!(*total < 8, "the search keeps every entry: {chips:?}");
    assert_eq!(
        heading_count(&harness, "Audio"),
        Some(format!("{on}/{total}"))
    );
}

/// The count painted beside the heading `title`, below its chip.
fn heading_count(harness: &Harness<'static, PageState<Plain>>, title: &str) -> Option<String> {
    let painted: Vec<(String, egui::Rect)> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| {
            let egui::Shape::Text(text) = &clipped.shape else {
                return None;
            };

            let rect = text.galley.rect.translate(text.pos.to_vec2());
            Some((text.galley.text().to_owned(), rect))
        })
        .collect();

    // The chip reads the title too, the heading is the one below it.
    let heading = painted
        .iter()
        .filter(|(text, _)| text == title)
        .map(|(_, rect)| *rect)
        .max_by(|one, other| one.top().total_cmp(&other.top()))?;

    painted
        .iter()
        .find(|(_, rect)| {
            rect.left() > heading.right() && (rect.center().y - heading.center().y).abs() < 6.0
        })
        .map(|(text, _)| text.clone())
}
