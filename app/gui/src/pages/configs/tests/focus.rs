//! The status line comes and goes without taking the focus of a control
//! below it.

use egui::accesskit::Role;
use egui_kittest::Node;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::configs::session::{Phase, Problem, ProblemCode, Session};
use toolbox_core::features::configs::viewing::Viewing;

use super::{Shown, edited, listed, page, reviewing, shows};

fn reading() -> Session {
    let mut session = Session::default();
    session.start(edited("/etc/default/grub")).unwrap();
    session
}

/// Its line has the system's own words under it.
fn failed() -> Session {
    let mut session = reading();
    session.fetched(Err(Problem::new(ProblemCode::HelperEnded, "no key")));
    session
}

/// Past the review, as its dialog would hold the focus.
fn saved() -> Session {
    let mut session = reviewing();
    session.apply();
    session.plan_started();
    session.plan_finished(PlanEnd::Succeeded);
    session
}

/// The button of the empty search, under the search field's own.
fn clear(harness: &Shown) -> Node<'_> {
    harness
        .get_all_by_role_and_label(Role::Button, "Clear Search")
        .max_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
        .unwrap()
}

/// The rows below keep their focus by ids of their own, so the button of
/// the empty search stands for what has an automatic one.
#[test]
fn the_status_line_keeps_the_focus_below_as_it_comes_changes_and_goes() {
    let mut harness = page(listed());
    harness.get_by_label("Search configuration files").click();
    harness.run();
    harness
        .get_by_label("Search configuration files")
        .type_text("klingon");
    harness.run();

    clear(&harness).focus();
    harness.run();

    let states = [
        (reading(), Phase::Reading),
        (failed(), Phase::Failed),
        (saved(), Phase::Saved),
        (Session::default(), Phase::Idle),
    ];

    for (session, phase) in states {
        assert_eq!(session.phase(), phase);

        let services = &mut harness.state_mut().fixture.services;
        services.configs = listed().with(session, Viewing::default());
        harness.run();

        let finished = matches!(phase, Phase::Saved | Phase::Failed);
        assert_eq!(shows(&harness, "Dismiss"), finished, "{phase:?}");
        assert!(clear(&harness).is_focused(), "{phase:?}");
    }
}
