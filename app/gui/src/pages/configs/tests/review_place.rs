use core::fmt::Write as _;

use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::configs::Diff;
use toolbox_core::features::configs::session::{Changes, Session};
use toolbox_core::features::configs::viewing::Viewing;
use toolbox_gui_kit::testing::wheel_at;

use super::{edited, listed, page, reviewing_with, text};

fn long_review_of(path: &str) -> Session {
    let lines = |mark: &str| {
        (0_u16..200).fold(String::new(), |mut text, number| {
            writeln!(text, "{mark} {number}").unwrap();
            text
        })
    };

    let (original, changed) = (lines("old"), lines("new"));
    reviewing_with(
        edited(path),
        Changes {
            rows: Diff::new(&original, &changed).rows(),
            original: text(&original),
            edited: text(&changed),
            added: 200,
            removed: 200,
        },
    )
}

#[test]
fn the_review_of_another_file_starts_at_its_first_line() {
    let mut harness = page(listed().with(long_review_of("/etc/default/grub"), Viewing::default()));
    assert!(harness.query_by_label("-old 0").is_some());

    let diff = harness.get_by_label("-old 0").rect().center();
    wheel_at(&mut harness, diff, -2000.0);
    assert!(harness.query_by_label("-old 0").is_none(), "scrolled down");

    harness.state_mut().fixture.services.configs =
        listed().with(long_review_of("/etc/resolv.conf"), Viewing::default());
    harness.run();

    assert!(harness.query_by_label("-old 0").is_some());
}
