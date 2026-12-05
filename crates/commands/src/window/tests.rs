use std::ffi::OsString;

use toolbox_cli::Exit;
use toolbox_cli::args::Window;
use toolbox_services::instance::PageAction;
use toolbox_services::page::PageId;
use toolbox_state::diagnostics::{Collector, Selection};

use super::{NoDisplay, Opening, display, exit_of, opening};

fn window(page: Option<&str>, action: Option<&str>) -> Window {
    Window {
        page: page.map(|page| page.parse().unwrap()),
        action: action.map(|action| action.parse().unwrap()),
        ..Window::default()
    }
}

#[test]
fn no_option_opens_home_as_always() {
    assert_eq!(opening(&Window::default()), Ok(Opening::default()));
}

#[test]
fn a_page_opens_by_its_id() {
    let opened = opening(&window(Some("maintenance"), None)).unwrap();

    assert_eq!(opened.open.map(|open| open.page), Some(PageId::Maintenance));
    assert_eq!(
        opened.activation().open.unwrap().page.as_str(),
        "maintenance"
    );
}

#[test]
fn the_setup_assistant_flag_is_the_setup_page() {
    let opened = opening(&Window {
        setup_assistant: true,
        ..Window::default()
    })
    .unwrap();

    assert_eq!(opened.open.map(|open| open.page), Some(PageId::Setup));
}

#[test]
fn a_report_runs_on_the_diagnostics_page() {
    let opened = opening(&window(Some("diagnostics"), Some("inxi"))).unwrap();

    assert_eq!(
        opened.open.and_then(|open| open.action),
        Some(PageAction::Collect(Selection::One(Collector::Inxi)))
    );
    assert_eq!(
        opened
            .activation()
            .open
            .and_then(|open| open.action)
            .unwrap()
            .as_str(),
        "inxi"
    );
}

#[test]
fn an_unknown_page_or_action_is_refused_before_the_window_opens() {
    let page = opening(&window(Some("nowhere"), None))
        .unwrap_err()
        .to_string();

    assert!(page.contains("nowhere"), "{page}");

    let action = opening(&window(Some("maintenance"), Some("inxi")))
        .unwrap_err()
        .to_string();

    assert!(action.contains("inxi"), "{action}");
}

#[test]
fn an_action_needs_a_page_and_a_selection_of_diagnostics() {
    let no_page = opening(&window(None, Some("inxi")))
        .unwrap_err()
        .to_string();

    let unknown = opening(&window(Some("diagnostics"), Some("nothing-here")))
        .unwrap_err()
        .to_string();

    assert!(no_page.contains("inxi"), "{no_page}");
    assert!(unknown.contains("nothing-here"), "{unknown}");
}

/// The second line is the hint, as `error_text` prints it.
#[test]
fn an_unknown_page_hints_at_the_list_on_a_line_of_its_own() {
    let page = opening(&window(Some("nowhere"), None))
        .unwrap_err()
        .to_string();

    assert_eq!(
        page,
        "`nowhere` is no page\n`garuda-toolbox pages` lists the page ids"
    );
}

fn only(set: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
    move |key| {
        set.iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| OsString::from(value))
    }
}

#[test]
fn a_wayland_or_an_x11_display_opens_the_window() {
    assert_eq!(display(only(&[("WAYLAND_DISPLAY", "wayland-0")])), Ok(()));
    assert_eq!(display(only(&[("DISPLAY", ":0")])), Ok(()));
}

#[test]
fn without_a_display_the_window_is_unavailable_with_one_plain_error() {
    for lookup in [only(&[]), only(&[("WAYLAND_DISPLAY", ""), ("DISPLAY", "")])] {
        assert_eq!(display(lookup), Err(NoDisplay));
    }

    assert_eq!(exit_of(&NoDisplay), Exit::Unavailable);
    assert_eq!(exit_of(&std::io::Error::other("winit")), Exit::Failure);
    assert_eq!(
        NoDisplay.to_string(),
        "no display to open the window on, WAYLAND_DISPLAY and DISPLAY are not set\n\
         run it in a desktop session, or use a command such as `garuda-toolbox status`"
    );
}
