mod aur_row;
mod cleanup;
mod disk_meter;
mod live;
mod lost;
mod merges;
mod merges_edit;
mod merges_many;
mod merges_narrow;
mod narrow;
mod news_links;
mod status_read;
mod steps;
mod tile_focus;

use std::sync::Arc;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use jiff::{SignedDuration, Timestamp};
use toolbox_core::ChangeSet;
use toolbox_core::domains::Packages;
use toolbox_core::testing::Queue as _;
use toolbox_gui_kit::Loadable;
use toolbox_gui_kit::fonts::{self, SMALL, Weight};
use toolbox_news::{News, NewsError, Post, Source};
use toolbox_plan::{PackageName, Toggle, WebUrl};
use toolbox_system::testing::status::quiet;
use toolbox_system::{DiskSpace, Facts, PackageCount, Status};

use super::HomePage;
use crate::command::{Command, MaintenanceCommand, UiCommand};
use crate::page::PageId;
use crate::pages::maintenance::Tab;
use crate::reader::ReadError;
use crate::testing::{PageFixture, PageState};

const GB: u64 = 1_000_000_000;
const SUMMARY: &str = "One thing needs attention · last update 16 days ago";

type Shown = Harness<'static, PageState<HomePage>>;

fn page(fixture: PageFixture) -> Shown {
    let mut harness = fixture.harness(HomePage::default());
    harness.run();
    harness
}

fn link(harness: &Shown, name: &str) -> bool {
    harness.query_by_role_and_label(Role::Link, name).is_some()
}

#[test]
fn the_setup_assistant_is_a_step_until_it_ran() {
    let harness = page(PageFixture::default());
    assert!(link(&harness, "Setup Assistant"));
    assert!(link(&harness, "Maintenance"));
    assert!(link(&harness, "Diagnostics"));

    let finished = page(PageFixture {
        setup_finished: true,
        ..PageFixture::default()
    });

    assert!(!link(&finished, "Setup Assistant"));
    assert!(link(&finished, "Diagnostics"));
}

#[test]
fn queued_changes_come_first_and_push_out_the_last_step() {
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(
        PackageName::new("strawberry").unwrap(),
        Toggle::On,
        &toolbox_state::Snapshot::default(),
    );
    let harness = page(PageFixture {
        changes,
        ..PageFixture::default()
    });

    assert!(link(&harness, "Review Changes"));
    assert!(link(&harness, "Setup Assistant"));
    assert!(!link(&harness, "Diagnostics"), "only three steps fit");
}

#[test]
fn the_pages_used_last_open_from_their_chips() {
    let mut harness = page(PageFixture {
        recent: vec![PageId::Network, PageId::Boot],
        ..PageFixture::default()
    });

    assert!(harness.query_by_label("Recently Used").is_some());
    harness
        .get_by_role_and_label(Role::Button, "Network")
        .click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [Command::from(UiCommand::Navigate(PageId::Network))]
    );
}

#[test]
fn without_pages_used_last_there_is_no_row() {
    let harness = page(PageFixture::default());

    assert!(harness.query_by_label("Recently Used").is_none());
}

fn news(posts: Vec<Post>) -> Loadable<News, ReadError<NewsError>> {
    Loadable::Loaded(Arc::new(News {
        posts,
        downloaded: Timestamp::UNIX_EPOCH,
        stale: false,
    }))
}

fn post(title: &str, link: Option<&str>) -> Post {
    Post {
        title: toolbox_text::plain(title),
        link: link.map(|link| WebUrl::new(link).unwrap()),
        published: Some(Timestamp::constant(1_792_327_265, 0)),
        source: Source::Garuda,
        manual: false,
    }
}

#[test]
fn the_news_lists_the_newest_posts_with_their_day() {
    let posts = (1_u8..=5)
        .map(|number| {
            post(
                &format!("Post {number}"),
                Some("https://forum.garudalinux.org/t/1"),
            )
        })
        .collect();

    let harness = page(PageFixture {
        news: Some(news(posts)),
        ..PageFixture::default()
    });

    assert!(harness.query_by_label("News").is_some());
    assert!(link(&harness, "Open Post 1"));
    assert!(link(&harness, "Open Post 4"));
    assert!(!link(&harness, "Open Post 5"), "four posts only");
    let day = crate::dates::day(&harness.ctx, Timestamp::constant(1_792_327_265, 0));
    assert!(harness.query_all_by_label(&day).next().is_some());
}

#[test]
fn a_post_without_a_forum_link_is_plain_text() {
    let harness = page(PageFixture {
        news: Some(news(vec![post("Elsewhere", Some("https://example.org/x"))])),
        ..PageFixture::default()
    });

    assert!(harness.query_by_label("Elsewhere").is_some());
    assert!(!link(&harness, "Open Elsewhere"));
}

#[test]
fn without_posts_there_is_no_news_section() {
    let harness = page(PageFixture {
        news: Some(news(Vec::new())),
        ..PageFixture::default()
    });

    assert!(harness.query_by_label("News").is_none());
}

#[test]
fn an_arch_post_names_its_source_and_its_manual_step() {
    let arch = Post {
        title: toolbox_text::plain("glibc needs a manual intervention"),
        link: Some(WebUrl::from_static("https://archlinux.org/news/glibc/")),
        published: Some(Timestamp::constant(1_792_327_265, 0)),
        source: Source::Arch,
        manual: true,
    };

    let harness = page(PageFixture {
        news: Some(news(vec![arch, post("Garuda post", None)])),
        ..PageFixture::default()
    });

    assert!(link(&harness, "Open glibc needs a manual intervention"));
    assert!(harness.query_by_label("Arch").is_some());
    assert!(harness.query_by_label("Garuda").is_some());
    assert!(harness.query_by_label("Manual step").is_some());
    assert!(link(&harness, "Arch news"));
    assert!(link(&harness, "Garuda forum"));
}

#[test]
fn a_long_title_wraps_and_leaves_its_row_the_room_of_the_manual_step() {
    let title = "A title that goes on ".repeat(12);
    let long = Post {
        manual: true,
        ..post(title.trim(), Some("https://forum.garudalinux.org/t/1"))
    };

    let harness = page(PageFixture {
        news: Some(news(vec![long])),
        ..PageFixture::default()
    });

    let step = harness.get_by_label("Manual step").rect();
    let edge = harness
        .get_by_role_and_label(Role::Link, "Arch news")
        .rect()
        .right();

    assert!(step.right() < edge, "{step:?} runs past {edge}");
}

#[test]
fn an_arch_post_cannot_link_to_the_forum() {
    let wrong = Post {
        title: toolbox_text::plain("Odd"),
        link: Some(WebUrl::from_static("https://forum.garudalinux.org/t/1")),
        published: None,
        source: Source::Arch,
        manual: false,
    };

    let harness = page(PageFixture {
        news: Some(news(vec![wrong])),
        ..PageFixture::default()
    });

    assert!(!link(&harness, "Open Odd"));
    assert!(harness.query_by_label("Odd").is_some());
}

fn facts() -> Facts {
    Facts {
        packages: Ok(PackageCount {
            installed: 1_462,
            foreign: Some(12),
        }),
        kernel: Ok("6.17.7-zen1-1-zen".to_owned()),
        booted: Ok(Timestamp::now() - SignedDuration::from_hours(100)),
        disk: Ok(DiskSpace {
            total: 500 * GB,
            free: 200 * GB,
        }),
        package_cache: Ok(0),
        orphans: Ok(Vec::new()),
        database_locked: Ok(false),
        failed_units: Ok(Vec::new()),
    }
}

/// Updated 16 days ago, so the summary has a second part.
fn status() -> Status {
    Status {
        last_update: Ok(Some(
            Timestamp::now() - SignedDuration::from_hours(16 * 24 + 1),
        )),
        ..quiet()
    }
}

fn greeted() -> Shown {
    page(PageFixture {
        status: Some(Loadable::Loaded(Arc::new(status()))),
        facts: Some(Loadable::Loaded(Arc::new(facts()))),
        ..PageFixture::default()
    })
}

#[test]
fn four_stat_tiles_share_one_line_and_open_the_maintenance_tab_that_acts() {
    let mut harness = greeted();
    let names = [
        "Updates: Up to date",
        "Health: No problems",
        "Last update: 16 days ago",
    ];

    let tops: Vec<f32> = names
        .iter()
        .map(|name| harness.get_by_role_and_label(Role::Link, name).rect().top())
        .chain(core::iter::once(
            harness.get_by_label_contains("Disk: ").rect().top(),
        ))
        .collect();

    assert!(
        tops.iter().all(|top| (top - tops[0]).abs() < 0.5),
        "{tops:?}"
    );
    assert!(
        harness.query_by_label_contains("packages").is_none(),
        "no fact pills"
    );

    harness
        .get_by_role_and_label(Role::Link, "Health: No problems")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Link, "Updates: Up to date")
        .click();
    harness.run();

    assert_eq!(
        harness.state().fixture.sent(),
        [
            Command::from(MaintenanceCommand::Reveal(Tab::Repairs)),
            Command::from(MaintenanceCommand::Reveal(Tab::Common)),
        ]
    );
}

#[test]
fn unread_figures_say_so() {
    let harness = page(PageFixture::default());

    assert!(link(&harness, "Updates: Not known"));
    assert!(link(&harness, "Disk: Not known"));
}

#[test]
fn a_part_that_draws_nothing_leaves_a_single_gap() {
    let harness = page(PageFixture::default());
    let tile = harness
        .get_by_role_and_label(Role::Link, "Updates: Not known")
        .rect();

    let next = harness.get_by_label("Next Steps").rect();

    let gap = toolbox_gui_kit::tokens::current(&harness.ctx)
        .sizes
        .block_gap;

    // Item spacing comes on top of the gap, a second gap would double it.
    let between = next.top() - tile.bottom();
    assert!(
        between >= gap && between < gap * 1.5,
        "{between} between the tiles and Next steps, one gap is {gap}"
    );
}

#[test]
fn three_steps_share_one_line() {
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(
        PackageName::new("strawberry").unwrap(),
        Toggle::On,
        &toolbox_state::Snapshot::default(),
    );
    let harness = page(PageFixture {
        changes,
        ..PageFixture::default()
    });

    let tops: Vec<f32> = ["Review Changes", "Setup Assistant", "Maintenance"]
        .iter()
        .map(|name| harness.get_by_role_and_label(Role::Link, name).rect().top())
        .collect();

    assert!(
        tops.iter().all(|top| (top - tops[0]).abs() < 0.5),
        "{tops:?}"
    );
}

/// One text, so the status and the last update share a baseline and the
/// dot sits between two spaces.
#[test]
fn the_summary_is_one_line_of_the_small_size() {
    let harness = greeted();
    let shape = toolbox_gui_kit::testing::painted_text(&harness, SUMMARY).unwrap();
    let small = fonts::font(&harness.ctx.global_style(), Weight::Regular, SMALL).size;
    let sizes: Vec<f32> = shape
        .galley
        .job
        .sections
        .iter()
        .map(|part| part.format.font_id.size)
        .collect();

    assert!(!sizes.is_empty(), "the summary has no sections");
    assert!(
        sizes.iter().all(|size| (*size - small).abs() < 0.01),
        "{sizes:?}"
    );
    assert_eq!(shape.galley.rows.len(), 1);
    assert!(harness.query_by_label(SUMMARY).is_some());
}
