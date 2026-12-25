use core::cell::RefCell;
use std::rc::Rc;

use toolbox_appmenu::{Entry, Item, Menu, Modifier, Toggle};

use super::{MenuBar, MenuState, Shown, menu};
use crate::command::UiCommand;
use crate::command::shortcuts::Dialog;
use crate::page::PageId;
use crate::pages::QueueShown;
use crate::zoom::Zoom;

/// A desktop's menu bar that keeps every menu it was given.
#[derive(Clone, Default)]
struct Bar(Rc<RefCell<Vec<Menu<UiCommand>>>>);

impl MenuBar for Bar {
    fn show(&mut self, menu: Menu<UiCommand>) {
        self.0.borrow_mut().push(menu);
    }
}

fn on_bar() -> (Shown, Bar) {
    let bar = Bar::default();
    let shown = Shown {
        bar: Box::new(bar.clone()),
        state: None,
    };

    (shown, bar)
}

fn state() -> MenuState {
    MenuState {
        language: crate::i18n::FALLBACK,
        page: PageId::Home,
        listed: vec![
            PageId::Home,
            PageId::Setup,
            PageId::Packages,
            PageId::Settings,
        ],
        sidebar_expanded: true,
        console_open: false,
        queued: false,
        queue_shown: QueueShown::Always,
        zoom: Zoom::default(),
        dialog: None,
    }
}

fn built(state: &MenuState) -> Menu<UiCommand> {
    menu(state, ToOwned::to_owned)
}

fn items(menu: &Menu<UiCommand>, title: &str) -> Vec<Item<UiCommand>> {
    menu.menus
        .iter()
        .find(|submenu| submenu.label == title)
        .unwrap()
        .entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Item(item) => Some(item.clone()),
            Entry::Separator => None,
        })
        .collect()
}

fn item(menu: &Menu<UiCommand>, title: &str, action: UiCommand) -> Item<UiCommand> {
    items(menu, title)
        .into_iter()
        .find(|item| item.action == action)
        .unwrap()
}

#[test]
fn the_bar_holds_file_view_go_settings_and_help() {
    let titles: Vec<String> = built(&state())
        .menus
        .into_iter()
        .map(|submenu| submenu.label)
        .collect();

    assert_eq!(
        titles,
        [
            "appmenu-file",
            "appmenu-view",
            "appmenu-go",
            "appmenu-settings",
            "appmenu-help"
        ]
    );
}

#[test]
fn help_and_settings_hold_what_a_kde_app_offers() {
    let menu = built(&state());
    let labels = |title: &str| -> Vec<String> {
        items(&menu, title)
            .into_iter()
            .map(|item| item.label)
            .collect()
    };

    assert_eq!(
        labels("appmenu-help"),
        [
            "command-help",
            "appmenu-handbook",
            "command-report-bug",
            "appmenu-about"
        ]
    );
    assert_eq!(labels("appmenu-settings"), ["appmenu-configure"]);

    let configure = item(
        &menu,
        "appmenu-settings",
        UiCommand::Navigate(PageId::Settings),
    );

    let keys = configure.shortcut.unwrap();
    assert_eq!(keys.modifiers, [Modifier::Control, Modifier::Shift]);
    assert_eq!(keys.key, "comma");
}

#[test]
fn over_a_dialog_only_quit_and_the_zoom_work() {
    let menu = built(&MenuState {
        queued: true,
        dialog: Some(Dialog::Other),
        ..state()
    });

    let working: Vec<UiCommand> = menu
        .menus
        .into_iter()
        .flat_map(|submenu| submenu.entries)
        .filter_map(|entry| match entry {
            Entry::Item(item) => item.enabled.then_some(item.action),
            Entry::Separator => None,
        })
        .collect();

    assert_eq!(
        working,
        [
            UiCommand::Quit,
            UiCommand::ZoomIn,
            UiCommand::ZoomOut,
            UiCommand::ZoomReset,
        ]
    );
}

#[test]
fn nothing_applies_the_queue_and_review_waits_for_a_change() {
    let empty = built(&state());
    let queued = built(&MenuState {
        queued: true,
        ..state()
    });

    let every = |menu: &Menu<UiCommand>| -> Vec<UiCommand> {
        ["appmenu-file", "appmenu-view", "appmenu-go", "appmenu-help"]
            .into_iter()
            .flat_map(|title| items(menu, title))
            .map(|item| item.action)
            .collect()
    };

    assert!(!every(&queued).contains(&UiCommand::Apply));
    assert!(!item(&empty, "appmenu-file", UiCommand::ReviewChanges).enabled);
    assert!(!item(&empty, "appmenu-file", UiCommand::ClearChanges).enabled);
    let review = item(&queued, "appmenu-file", UiCommand::ReviewChanges);
    assert!(review.enabled);
    assert_eq!(review.label, "appmenu-review-and-apply");
}

/// The Setup Assistant's steps and Boot Repair show no queue, its Summary
/// only the list.
#[test]
fn the_queue_entries_wait_on_a_page_that_hides_the_queue() {
    let entries = |queue_shown| {
        let menu = built(&MenuState {
            queued: true,
            queue_shown,
            ..state()
        });

        [UiCommand::ReviewChanges, UiCommand::ClearChanges]
            .map(|command| item(&menu, "appmenu-file", command).enabled)
    };

    assert_eq!(entries(QueueShown::Always), [true, true]);
    assert_eq!(entries(QueueShown::Never), [false, false]);
    assert_eq!(entries(QueueShown::WhileReviewing), [true, false]);
}

#[test]
fn go_lists_the_sidebar_pages_by_group_with_the_open_one_marked() {
    let menu = built(&MenuState {
        page: PageId::Packages,
        ..state()
    });

    let pages: Vec<(UiCommand, Toggle)> = items(&menu, "appmenu-go")
        .into_iter()
        .filter(|item| matches!(item.action, UiCommand::Navigate(_)))
        .map(|item| (item.action, item.toggle))
        .collect();

    assert_eq!(
        pages,
        [
            (UiCommand::Navigate(PageId::Home), Toggle::Radio(false)),
            (UiCommand::Navigate(PageId::Setup), Toggle::Radio(false)),
            (UiCommand::Navigate(PageId::Packages), Toggle::Radio(true)),
            (UiCommand::Navigate(PageId::Settings), Toggle::Radio(false)),
        ]
    );

    let go = &menu.menus[2].entries;
    let separators = go
        .iter()
        .filter(|entry| **entry == Entry::Separator)
        .count();

    assert_eq!(separators, 3, "one before each of the three groups");
}

#[test]
fn view_marks_sidebar_and_console_and_stops_zoom_at_its_bounds() {
    let menu = built(&MenuState {
        console_open: true,
        zoom: (0_u8..10).fold(Zoom::default(), |zoom, _| zoom.larger()),
        ..state()
    });

    assert_eq!(
        item(&menu, "appmenu-view", UiCommand::ToggleSidebar).toggle,
        Toggle::Check(true)
    );
    assert_eq!(
        item(&menu, "appmenu-view", UiCommand::ToggleConsole).toggle,
        Toggle::Check(true)
    );
    assert!(!item(&menu, "appmenu-view", UiCommand::ZoomIn).enabled);
    assert!(item(&menu, "appmenu-view", UiCommand::ZoomOut).enabled);
}

#[test]
fn items_show_the_shortcuts_the_window_answers() {
    let menu = built(&state());

    let quit = item(&menu, "appmenu-file", UiCommand::Quit)
        .shortcut
        .unwrap();

    assert_eq!((quit.modifiers, quit.key), (vec![Modifier::Control], "Q"));
    let zoom = item(&menu, "appmenu-view", UiCommand::ZoomIn)
        .shortcut
        .unwrap();

    assert_eq!(zoom.key, "plus");
    let help = item(&menu, "appmenu-help", UiCommand::Help)
        .shortcut
        .unwrap();

    assert_eq!((help.modifiers, help.key), (Vec::new(), "F1"));
    let home = item(&menu, "appmenu-go", UiCommand::Navigate(PageId::Home))
        .shortcut
        .unwrap();

    assert_eq!(home.key, "1");
    assert_eq!(
        item(&menu, "appmenu-file", UiCommand::ReviewChanges).shortcut,
        None
    );
}

#[test]
fn the_bar_shows_the_menu_of_a_new_state_and_nothing_for_the_same_one() {
    let (mut shown, bar) = on_bar();
    let queued = MenuState {
        queued: true,
        page: PageId::Packages,
        ..state()
    };

    shown.follow(state(), ToOwned::to_owned);
    shown.follow(state(), ToOwned::to_owned);
    shown.follow(queued, ToOwned::to_owned);

    let menus = bar.0.borrow();
    assert_eq!(menus.len(), 2, "an unchanged state sends nothing");
    let review = |menu| item(menu, "appmenu-file", UiCommand::ReviewChanges).enabled;
    let packages = |menu| item(menu, "appmenu-go", UiCommand::Navigate(PageId::Packages)).toggle;
    assert!(!review(&menus[0]));
    assert!(review(&menus[1]));
    assert_eq!(packages(&menus[0]), Toggle::Radio(false));
    assert_eq!(packages(&menus[1]), Toggle::Radio(true));
    assert_eq!(menus[1].menus[0].label, "appmenu-file");
}
