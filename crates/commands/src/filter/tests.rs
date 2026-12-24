use std::borrow::Cow;

use toolbox_catalog::SectionId;
use toolbox_cli::args::{ReadList, Search, ServicesList, ToggleList};
use toolbox_cli::output::{Mark, Row};
use toolbox_plan::{EntryId, LocaleName, Toggle, UnitName};
use toolbox_state::services::{ActiveState, FileState};

use super::{Filter, Named, kept, narrow, print, print_whole, services, summary, toggles};
use crate::lists::{LocaleRow, ServiceRow, ToggleRow};
use crate::out::{Listing, Out, OutputSettings};

const FAKES: [Fake; 3] = [
    Fake {
        id: "docker",
        name: "Docker",
        on: true,
    },
    Fake {
        id: "podman",
        name: "Podman containers",
        on: false,
    },
    Fake {
        id: "steam",
        name: "Steam",
        on: true,
    },
];

#[derive(Clone, serde::Serialize)]
struct Fake {
    id: &'static str,
    name: &'static str,
    on: bool,
}

impl Named for Fake {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.id, self.name].into_iter()
    }
}

fn ids(rows: &[&Fake]) -> Vec<&'static str> {
    rows.iter().map(|row| row.id).collect()
}

fn fake_listing<'a>(rows: &[&'a Fake]) -> Listing<'a> {
    Listing {
        title: "Fakes",
        summary: Some(format!(
            "{}, {} on",
            rows.len(),
            rows.iter().filter(|row| row.on).count()
        )),
        head: &[],
        rows: rows
            .iter()
            .map(|row| Row::new(Mark::On, [row.id]))
            .collect(),
        hint: Some(Cow::Owned(format!("{} left", rows.len()))),
    }
}

#[test]
fn without_a_filter_nothing_is_narrowed() {
    assert!(kept(&FAKES, None, &Filter::all()).is_none());
    assert!(
        kept(
            &FAKES,
            None,
            &Filter::all().only(false, |row: &Fake| row.on)
        )
        .is_none()
    );
}

#[test]
fn a_search_matches_the_id_and_the_shown_name() {
    let search = Search::new("CONTAINER");
    let found = kept(&FAKES, Some(&search), &Filter::all()).unwrap();

    assert_eq!(ids(&found), ["podman"]);
}

#[test]
fn filters_and_the_search_all_apply() {
    let search = Search::new("e");
    let filter = Filter::all().only(true, |row: &Fake| row.on);
    let found = kept(&FAKES, Some(&search), &filter).unwrap();

    assert_eq!(ids(&found), ["docker", "steam"]);

    let narrower = kept(&FAKES, Some(&Search::new("st")), &filter).unwrap();
    assert_eq!(ids(&narrower), ["steam"]);
}

#[test]
fn the_summary_counts_the_whole_list_and_the_shown_rows() {
    assert_eq!(
        summary(Some("266, 40 running".to_owned()), 12),
        "266, 40 running, 12 shown"
    );
    assert_eq!(summary(None, 0), "0 shown");
}

#[test]
fn a_narrowed_listing_keeps_the_whole_summary_and_the_shown_rows() {
    let shown = [&FAKES[2]];
    let listing = narrow(
        fake_listing(&FAKES.iter().collect::<Vec<_>>()),
        fake_listing(&shown),
        shown.len(),
    );

    assert_eq!(listing.title, "Fakes");
    assert_eq!(listing.summary.as_deref(), Some("3, 2 on, 1 shown"));
    assert_eq!(listing.rows.len(), 1);
    assert_eq!(listing.hint.as_deref(), Some("1 left"));
}

#[test]
fn json_holds_only_the_kept_rows() {
    let list = ReadList {
        json: true,
        search: Some(Search::new("steam")),
    };

    let mut out = Vec::new();
    print(
        &list,
        &FAKES,
        &Filter::all(),
        &mut Out::new(&mut out, OutputSettings::default()),
        fake_listing,
    );

    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("steam") && !text.contains("docker"), "{text}");
}

fn searched_text(print: impl FnOnce(&ReadList, &mut Out<'_>)) -> String {
    let list = ReadList {
        json: false,
        search: Some(Search::new("o")),
    };

    let mut out = Vec::new();
    print(&list, &mut Out::new(&mut out, OutputSettings::default()));
    String::from_utf8(out).unwrap()
}

#[test]
fn text_says_how_many_are_shown() {
    let text = searched_text(|list, out| {
        print(list, &FAKES, &Filter::all(), out, fake_listing);
    });

    assert!(text.contains("3, 2 on, 2 shown"), "{text}");
    assert!(text.contains("podman") && !text.contains("steam"), "{text}");
}

#[test]
fn a_summary_that_counts_what_it_leaves_out_gets_no_shown_count() {
    let text = searched_text(|list, out| {
        print_whole(list, &FAKES, out, fake_listing);
    });

    assert!(text.contains("(3, 2 on)"), "{text}");
    assert!(text.contains("podman") && !text.contains("steam"), "{text}");
}

fn service(name: &str, active: &'static str, file_state: &'static str) -> ServiceRow {
    ServiceRow {
        name: UnitName::new(name).unwrap(),
        active: ActiveState::parse(active),
        state: String::new(),
        at_boot: file_state == "enabled",
        file_state: FileState::parse(file_state),
        description: None,
    }
}

fn every_service() -> ServicesList {
    ServicesList {
        user: false,
        running: false,
        failed: false,
        enabled: false,
        disabled: false,
        masked: false,
        dead: false,
        read: ReadList::default(),
    }
}

#[test]
fn services_filter_by_state_and_boot() {
    let rows = [
        service("a.service", "active", "enabled"),
        service("b.service", "active", "disabled"),
        service("c.service", "failed", "enabled"),
        service("d.service", "inactive", "enabled"),
        service("e.service", "activating", "static"),
        service("f.service", "inactive", "masked"),
    ];

    let names = |keep: fn(&mut ServicesList)| -> Vec<String> {
        let mut list = every_service();
        keep(&mut list);

        kept(&rows, None, &services(&list))
            .map(|rows| {
                rows.into_iter()
                    .map(|row| row.name.as_str().to_owned())
                    .collect()
            })
            .unwrap_or_default()
    };

    assert_eq!(
        names(|list| list.running = true),
        ["a.service", "b.service", "e.service"],
        "a unit changing state counts as running, as on the page"
    );
    assert_eq!(names(|list| list.failed = true), ["c.service"]);
    assert_eq!(
        names(|list| {
            list.running = true;
            list.enabled = true;
        }),
        ["a.service"]
    );
    assert_eq!(names(|list| list.enabled = true).len(), 3);

    assert_eq!(
        names(|list| list.disabled = true),
        ["b.service"],
        "a static unit has no boot switch"
    );
    assert_eq!(names(|list| list.masked = true), ["f.service"]);

    assert_eq!(
        names(|list| list.dead = true),
        ["d.service", "f.service"],
        "a failed unit is not dead"
    );
}

fn toggle(id: &str, state: Option<Toggle>) -> ToggleRow {
    ToggleRow {
        page: "gaming",
        section: SectionId::new("tests").unwrap(),
        id: EntryId::new(id).unwrap(),
        name: id.to_uppercase(),
        state,
        available: true,
    }
}

#[test]
fn switches_filter_by_on_and_off_and_unknown_is_neither() {
    let rows = [
        toggle("a", Some(Toggle::On)),
        toggle("b", Some(Toggle::Off)),
        toggle("c", None),
    ];

    let list = |on, off| ToggleList {
        page: None,
        on,
        off,
        read: ReadList::default(),
    };

    let on = kept(&rows, None, &toggles(&list(true, false))).unwrap();
    assert_eq!(on.len(), 1);
    assert_eq!(on[0].id.as_str(), "a");

    let off = kept(&rows, None, &toggles(&list(false, true))).unwrap();
    assert_eq!(off.len(), 1);
    assert_eq!(off[0].id.as_str(), "b");
}

#[test]
fn a_locale_matches_its_language_name() {
    let row = LocaleRow {
        locale: LocaleName::new("de_DE.UTF-8").unwrap(),
        charset: "UTF-8".to_owned(),
        name: Some("German (Germany)".to_owned()),
        enabled: false,
        system: false,
    };

    assert!(Search::new("german").matches(row.names()));
    assert!(Search::new("de_de").matches(row.names()));
}

/// The PATH column is what a search for a file most often types.
#[test]
fn a_config_file_matches_its_path() {
    let row = crate::configs::FileRow {
        key: "pacman".to_owned(),
        path: "/etc/pacman.conf".to_owned(),
        name: "Pacman".to_owned(),
        admin: true,
        read_only: false,
    };

    assert!(Search::new("/etc/pacman.conf").matches(row.names()));
}
