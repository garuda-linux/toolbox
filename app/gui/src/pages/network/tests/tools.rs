use std::collections::BTreeSet;

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::console::ending::Ending;
use toolbox_core::features::network::TRACEROUTE_PACKAGE;
use toolbox_gui_kit::testing::focused;
use toolbox_plan::{HostName, PingCount, PingTimeout};
use toolbox_state::parts::InstalledPackages;

use super::{Shown, page, sent, tab};
use crate::command::{Command, NetworkCommand, UiCommand};
use crate::pages::LastPlan;

const FINISHED: &str = "Ping finished. Its output is in the Console.";

fn pinged(end: PlanEnd, console_open: bool) -> Shown {
    let mut harness = page();
    tab(&mut harness, "Tools");
    harness.state_mut().fixture.console_open = console_open;
    harness
        .get_by_role_and_label(Role::Button, "Run Ping")
        .click();
    harness.run();

    assert!(
        harness.query_by_label(FINISHED).is_none(),
        "nothing ended yet"
    );

    let plans = &mut harness.state_mut().fixture.plans;
    plans.finished += 1;
    plans.last = Some(LastPlan {
        end,
        ending: Ending::Applied,
    });
    harness.run();
    harness
}

#[test]
fn an_ended_ping_says_so_and_offers_the_console() {
    let mut harness = pinged(PlanEnd::Succeeded, false);

    assert!(harness.query_by_label_contains(FINISHED).is_some());
    harness
        .get_by_role_and_label(Role::Button, "Show Console")
        .click();
    harness.run();

    let ping = NetworkCommand::Ping {
        host: HostName::new("garudalinux.org").unwrap(),
        count: PingCount::new(4).unwrap(),
        timeout: PingTimeout::new(5).unwrap(),
    };

    assert_eq!(
        sent(&harness),
        [Command::from(ping), Command::from(UiCommand::ToggleConsole)]
    );
}

#[test]
fn a_stopped_ping_is_no_error() {
    let harness = pinged(PlanEnd::Stopped, true);

    assert!(
        harness
            .query_by_label_contains("Ping was stopped. Its output so far is in the Console.")
            .is_some()
    );
    assert!(
        harness
            .query_by_label_contains("ended with an error")
            .is_none()
    );
}

#[test]
fn a_failed_ping_says_so_and_an_open_console_is_not_offered() {
    let harness = pinged(PlanEnd::Failed, true);

    assert!(
        harness
            .query_by_label_contains("Ping ended with an error. The Console shows why.")
            .is_some()
    );
    assert!(harness.query_by_label("Show Console").is_none());
}

#[test]
fn a_host_that_cannot_be_used_is_told_as_a_problem() {
    let mut harness = page();
    tab(&mut harness, "Tools");

    let field = harness.get_by_role_and_label(Role::TextInput, "Host");
    field.click();
    harness.run();
    for _ in 0..20_u8 {
        harness.key_press(Key::Backspace);
    }

    harness
        .get_by_role_and_label(Role::TextInput, "Host")
        .type_text("not a host");
    harness.run();

    let problem = "Enter a host name or an IP address, for example garudalinux.org.";
    let warning = toolbox_gui_kit::tokens::current(&harness.ctx).warning;
    assert_eq!(
        toolbox_gui_kit::testing::text_colour(&harness, problem),
        Some(warning)
    );
}

#[test]
fn the_number_fields_are_equally_wide() {
    let mut harness = page();
    tab(&mut harness, "Tools");

    let widths: Vec<f32> = [
        "Number of pings",
        "Timeout in seconds",
        "Maximum hops (for traceroute)",
    ]
    .map(|name| {
        harness
            .get_by_role_and_label(Role::SpinButton, name)
            .rect()
            .width()
    })
    .to_vec();

    assert!(
        widths
            .windows(2)
            .all(|pair| matches!(pair, [first, second] if (first - second).abs() < 0.5)),
        "{widths:?}"
    );
}

#[test]
fn the_timeout_names_its_unit_in_the_field_and_not_in_its_title() {
    let mut harness = page();
    tab(&mut harness, "Tools");

    let field = harness
        .get_by_role_and_label(Role::SpinButton, "Timeout in seconds")
        .rect();

    let unit = toolbox_gui_kit::testing::painted_text_within(&harness, "s", field);

    assert!(unit.is_some(), "no unit inside {field:?}");
    assert!(toolbox_gui_kit::testing::painted_text(&harness, "Timeout").is_some());
    assert!(toolbox_gui_kit::testing::painted_text(&harness, "Timeout in seconds").is_none());
}

#[test]
fn a_number_ends_at_the_right_of_its_field() {
    let mut harness = page();
    tab(&mut harness, "Tools");

    let field = harness
        .get_by_role_and_label(Role::SpinButton, "Number of pings")
        .rect();

    let digits = toolbox_gui_kit::testing::painted_text(&harness, "4").expect("painted");
    let end = digits.pos.x + digits.galley.rect.right();

    // A field's text keeps Breeze's TextField padding of 6 px to its end.
    let padding = 6.0;

    assert!(
        (field.right() - padding - end).abs() < 1.5,
        "the number ends at {end}, its field at {}",
        field.right()
    );
}

#[test]
fn the_host_sits_in_the_middle_of_its_field() {
    let mut harness = page();
    tab(&mut harness, "Tools");

    let field = harness
        .get_by_role_and_label(Role::TextInput, "Host")
        .rect();

    let host = toolbox_gui_kit::testing::painted_text(&harness, "garudalinux.org")
        .expect("the host is painted");

    let middle = host.pos.y + host.galley.rect.center().y;

    assert!(
        (field.center().y - middle).abs() < 1.5,
        "the host's middle is at {middle}, its field's at {}",
        field.center().y
    );
}

#[test]
fn the_hotspot_button_keeps_the_focus_as_the_notes_above_it_come_and_go() {
    const HOTSPOT: &str = "Queue Hotspot Tool";

    let mut harness = pinged(PlanEnd::Succeeded, false);
    harness.get_by_role_and_label(Role::Button, HOTSPOT).focus();
    harness.run();

    // The next test starts, so the note about the last one goes.
    harness.state_mut().fixture.plans.finished = 0;
    harness.run();
    assert_eq!(
        focused(&harness).as_deref(),
        Some(HOTSPOT),
        "the outcome went"
    );

    let snapshot = &mut harness.state_mut().fixture.snapshot;
    std::sync::Arc::make_mut(snapshot).insert(InstalledPackages(BTreeSet::from([
        TRACEROUTE_PACKAGE.clone(),
    ])));
    harness.run();
    assert_eq!(
        focused(&harness).as_deref(),
        Some(HOTSPOT),
        "the note about traceroute went"
    );
}
