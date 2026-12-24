use std::ffi::OsString;

use toolbox_cli::Exit;
use toolbox_cli::args::Window;
use toolbox_services::page::PageId;
use toolbox_state::diagnostics::{Collector, Selection};

use super::{NoDisplay, Opening, OpeningError, WrongUser, display, opening, opening_on, who};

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

/// The window of an installed system hides the page, so the start that
/// asked for it says so instead of ending as if it had opened.
#[test]
fn boot_repair_opens_on_the_live_system_or_when_asked_for_a_test() {
    let asked = window(Some("boot-repair"), None);
    let refused = opening_on(&asked, || false).unwrap_err();

    assert_eq!(refused, OpeningError::NoLiveSystem);
    assert_eq!(refused.exit(), Exit::Unavailable);

    let test = Window {
        boot_repair: true,
        ..window(Some("boot-repair"), None)
    };

    for opened in [opening_on(&asked, || true), opening_on(&test, || false)] {
        assert_eq!(
            opened.unwrap().open.map(|open| open.page),
            Some(PageId::BootRepair)
        );
    }
}

/// Alone it opens no page in a window of its own, but a running window shows
/// Boot Repair, or says why it cannot.
#[test]
fn the_boot_repair_flag_asks_a_running_window_for_the_page() {
    let opened = opening(&Window {
        boot_repair: true,
        ..Window::default()
    })
    .unwrap();

    assert_eq!(opened.open, None);
    assert_eq!(
        opened.activation().open.unwrap().page.as_str(),
        "boot-repair"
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
        opened.open.and_then(|open| open.collect),
        Some(Selection::One(Collector::Inxi))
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

    assert_eq!(
        NoDisplay.to_string(),
        "no display to open the window on, WAYLAND_DISPLAY and DISPLAY are not set\n\
         run it in a desktop session, or use a command such as `garuda-toolbox status`"
    );
}

#[test]
fn a_typo_of_a_page_hints_at_the_close_id() {
    let page = opening(&window(Some("maintenace"), None))
        .unwrap_err()
        .to_string();

    assert_eq!(page, "`maintenace` is no page\ndid you mean `maintenance`?");
}

#[test]
fn a_wrong_action_names_the_ones_there_are() {
    let diagnostics = opening(&window(Some("diagnostics"), Some("nosuch")))
        .unwrap_err()
        .to_string();

    let home = opening(&window(Some("home"), Some("inxi")))
        .unwrap_err()
        .to_string();

    assert!(
        diagnostics
            .starts_with("`nosuch` is no action of that page\nthe diagnostics page takes inxi"),
        "{diagnostics}"
    );
    assert!(diagnostics.ends_with(", all"), "{diagnostics}");
    assert!(
        home.ends_with("\nonly `--page diagnostics` takes an action"),
        "{home}"
    );
}

#[test]
fn an_unset_or_relative_home_is_refused() {
    const HOME: &[(&str, &str)] = &[("HOME", "/home/user")];

    assert_eq!(who(false, only(HOME)), Ok(()));
    assert_eq!(who(true, only(HOME)), Err(WrongUser::Root));
    assert_eq!(who(false, only(&[])), Err(WrongUser::NoHome));
    assert_eq!(
        who(false, only(&[("HOME", "home/user")])),
        Err(WrongUser::NoHome)
    );
}

#[test]
fn the_guide_quotes_the_no_display_error_in_full() {
    let guide = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/src/cli.md"),
    )
    .unwrap();

    let guide = guide.split_whitespace().collect::<Vec<_>>().join(" ");
    let error = NoDisplay.to_string();
    let first = error.lines().next().unwrap();

    assert!(guide.contains(&format!("`error: {first}`")), "{first}");
}
