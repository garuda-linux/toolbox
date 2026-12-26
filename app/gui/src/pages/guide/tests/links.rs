//! Where the guide's links and its scroll lead: the end of a page marks
//! its last heading, a missing page or heading leaves no trace behind.

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_gui_kit::testing::{click_at, focused, harness, painted_text};
use toolbox_guide::{Guide, Link};

use super::super::markdown::{self, Reader};
use super::{Page, page_on, sent};
use crate::command::{AppCommand, Command};

fn marked(harness: &Page, label: &str) -> bool {
    harness
        .query_all_by_role_and_label(Role::Link, label)
        .any(|link| link.accesskit_node().is_selected() == Some(true))
}

fn wheel_to_the_end(harness: &mut Page) {
    let article = harness
        .query_all_by_role(Role::Heading)
        .next()
        .expect("the page has a title")
        .rect();

    harness.event(egui::Event::PointerMoved(article.center()));
    for _ in 0_u8..40 {
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -400.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        });
        harness.step();
    }

    harness.run();
}

/// "See also" is two lines long, so its heading never reaches the top of
/// the view.
#[test]
fn the_end_of_a_page_marks_its_last_heading() {
    let mut harness = page_on("settings.md");
    harness.set_size(egui::vec2(1440.0, 900.0));
    harness.run();
    assert!(marked(&harness, "Settings"), "the first heading at the top");

    wheel_to_the_end(&mut harness);

    assert!(marked(&harness, "See also"));
    assert!(!marked(&harness, "About"));
}

#[test]
fn a_missing_page_opens_the_first_and_says_so() {
    let mut harness = page_on("gone.md");

    assert_eq!(
        harness.state().page.file,
        toolbox_guide::FIRST_PAGE,
        "the first page opened"
    );
    assert!(sent(&harness).iter().any(|command| matches!(
        command,
        Command::App(AppCommand::Toast { kind: _, text }) if text.contains("gone.md")
    )));

    harness.run();
    let toasts = sent(&harness)
        .iter()
        .filter(|command| {
            matches!(
                command,
                Command::App(AppCommand::Toast { kind: _, text: _ })
            )
        })
        .count();

    assert_eq!(toasts, 0, "the toast came again");
}

#[test]
fn a_missing_heading_is_forgotten_after_one_frame() {
    let mut harness = page_on("kernels.md");

    let page = &mut harness.state_mut().page;
    page.show("kernels.md", Some("no-such-heading"));
    harness.run();

    assert_eq!(harness.state().page.target, None);
}

/// egui makes each line of a wrapped link a widget of its own.
#[test]
fn a_link_on_two_lines_is_one_named_tab_stop() {
    let text = "See [the palette and all of its shortcuts](a.md) or [Kernels](b.md).";
    let guide = Guide::new("- [A](a.md)", &[("a.md", text)]);
    let blocks = guide.pages()[0].blocks.clone();
    let mut harness = harness(160.0, 200.0).build_ui_state(
        move |ui, jump: &mut Option<Link>| {
            let mut reader = Reader::new(None);
            markdown::blocks(ui, &blocks, &mut reader);

            if reader.jump.is_some() {
                *jump = reader.jump;
            }
        },
        None,
    );

    harness.run();

    let mut stops = Vec::new();
    for _ in 0_u8..2 {
        harness.key_press(Key::Tab);
        harness.run();

        stops.push(focused(&harness));
    }

    assert_eq!(
        stops,
        [
            Some("the palette and all of its shortcuts".to_owned()),
            Some("Kernels".to_owned())
        ]
    );

    let painted = painted_text(&harness, "the palette and all of its shortcuts")
        .expect("the link is painted");

    let second = painted.galley.rows[1]
        .rect()
        .translate(painted.pos.to_vec2());

    click_at(&mut harness, second.center());

    assert!(
        matches!(harness.state(), Some(Link::Page { file, anchor: None }) if file == "a.md"),
        "a click on the second line opens {:?}",
        harness.state()
    );
}
