//! The details' heading, as the Packages page has it: the name with its
//! button and Close at the right, the version and the state under it.

use std::collections::BTreeSet;
use std::sync::Arc;

use egui::accesskit::Role;
use egui::{Rect, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_core::domains::Packages as Wanted;
use toolbox_core::testing::Queue as _;
use toolbox_gui_kit::testing::painted_text_within;
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;
use toolbox_state::parts::InstalledPackages;

use super::super::super::DiscoverPage;
use super::super::{DESCRIPTION, offered, searching_firefox};
use super::{BACK, Harnessed, click, columns, firefox_in_extra, open_id};
use crate::command::{Command, DiscoverCommand};
use crate::packages::Packages;
use crate::read::Read;
use crate::testing::{PageFixture, rect_of};

const CLOSE: &str = "Close the Details";
const STATES: [(State, &str, Option<&str>); 3] = [
    (State::Offered, "Install Firefox", None),
    (State::Installed, "Remove Firefox", Some("Installed")),
    (State::Queued, "Unqueue Firefox", Some("Queued: install")),
];

#[derive(Clone, Copy, Debug)]
enum State {
    Offered,
    Installed,
    Queued,
}

fn fixture(state: State) -> PageFixture {
    let mut fixture = offered();
    fixture.services.packages = Packages::showing(Read::Known(firefox_in_extra()), None);
    let firefox = "firefox".parse().unwrap();
    match state {
        State::Offered => {}
        State::Installed => {
            let mut snapshot = Snapshot::clone(&fixture.snapshot);
            snapshot.insert(InstalledPackages(BTreeSet::from([firefox])));
            fixture.snapshot = Arc::new(snapshot);
        }
        State::Queued => {
            let snapshot = Arc::clone(&fixture.snapshot);
            fixture
                .changes
                .want::<Wanted>(firefox, Toggle::On, &snapshot);
        }
    }

    fixture
}

fn open(state: State) -> Harnessed {
    open_in(fixture(state))
}

fn open_in(fixture: PageFixture) -> Harnessed {
    let page = DiscoverPage {
        open: Some("firefox".parse().unwrap()),
        ..searching_firefox()
    };

    let mut harness = fixture.harness(page);
    harness.run();
    harness
}

fn painted(harness: &Harnessed, text: &str, within: Rect) -> Rect {
    let shape = painted_text_within(harness, text, within)
        .unwrap_or_else(|| panic!("{text} is not painted in {within:?}"));

    shape.galley.rect.translate(shape.pos.to_vec2())
}

#[test]
fn the_button_stands_at_the_right_of_the_name_in_every_state() {
    for (state, button, _) in STATES {
        let harness = open(state);
        let (_, details) = columns(&harness);

        let title = rect_of(&harness, Role::Heading, "Firefox");
        let button = rect_of(&harness, Role::Button, button);
        let close = rect_of(&harness, Role::Button, CLOSE);
        let description = painted(&harness, DESCRIPTION, details);

        assert!(button.left() > title.right(), "{state:?}: {button:?}");
        assert!(close.left() > button.right(), "{state:?}: {close:?}");
        assert!(
            (button.center().y - title.center().y).abs() < 1.5,
            "{state:?}: {button:?} is not level with {title:?}"
        );
        assert!(
            button.bottom() < description.top(),
            "{state:?}: {button:?} is not above {description:?}"
        );
    }
}

#[test]
fn the_version_and_the_state_stand_under_the_name() {
    for (state, _, word) in STATES {
        let harness = open(state);
        let (_, details) = columns(&harness);

        let title = rect_of(&harness, Role::Heading, "Firefox");
        let version = painted(&harness, "1.0-1 · extra", details);
        let description = painted(&harness, DESCRIPTION, details);
        assert!(version.top() > title.bottom() - 1.5, "{state:?}");
        assert!(version.bottom() < description.top(), "{state:?}");

        if let Some(word) = word {
            let word = painted(&harness, word, details);
            assert!(word.left() > version.right(), "{state:?}: {word:?}");
            assert!((word.center().y - version.center().y).abs() < 1.5);
        }
    }
}

/// The index of the packages can fail to be read while the system is known.
#[test]
fn an_unread_index_leaves_the_state_alone_under_the_name() {
    let mut fixture = fixture(State::Installed);
    fixture.services.packages = Packages::default();

    let harness = open_in(fixture);
    let (_, details) = columns(&harness);

    painted(&harness, "Installed", details);
    assert!(painted_text_within(&harness, "1.0-1 · extra", details).is_none());
}

#[test]
fn close_leaves_the_details_beside_the_list() {
    let mut harness = open(State::Offered);

    click(&mut harness, Role::Button, CLOSE);
    harness.run();

    assert_eq!(open_id(&harness), None);
    assert!(
        harness
            .get_by_role_and_label(Role::ListItem, "Firefox")
            .is_focused(),
        "the keyboard goes on from the app's row"
    );
}

#[test]
fn a_narrow_page_has_back_and_the_button_on_one_row_and_no_close() {
    let mut harness = open(State::Offered);
    harness.set_size(vec2(480.0, 480.0));
    harness.run();

    let back = rect_of(&harness, Role::Button, BACK);
    let title = rect_of(&harness, Role::Heading, "Firefox");
    let install = rect_of(&harness, Role::Button, "Install Firefox");
    assert!(back.right() < title.left(), "{back:?} {title:?}");
    assert!(title.right() < install.left(), "{title:?} {install:?}");
    assert!((back.center().y - install.center().y).abs() < 1.5);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, CLOSE)
            .is_none()
    );
}

#[test]
fn the_button_asks_for_the_change_and_rests_while_a_plan_runs() {
    let mut harness = open(State::Installed);
    click(&mut harness, Role::Button, "Remove Firefox");
    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(DiscoverCommand::Toggle {
            app: "firefox".parse().unwrap(),
            wish: Toggle::Off,
        })]
    );

    harness.state_mut().fixture.busy = true;
    harness.run();
    let remove = harness.get_by_role_and_label(Role::Button, "Remove Firefox");
    assert!(remove.accesskit_node().is_disabled());
}
