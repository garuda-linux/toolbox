use super::{HistoryAction, HistoryEntry, LogTime, history};
use crate::test_support::package;

/// The Lima session: `htop` installed, reinstalled, downgraded from the
/// archive and removed, with the hooks and scriptlet output between.
const LIMA_LOG: &str = toolbox_state::testing::status::pacman_log::PACMAN_LOG;
/// The last lines of the log of a Garuda install in QEMU, with `kwin`
/// upgraded three times and `linux-zen` installed and removed.
const INSTALLED_LOG: &str = toolbox_state::testing::status::pacman_log::INSTALLED_PACMAN_LOG;

/// One whole line of [`LIMA_LOG`], for the edits that break it.
fn htop_installed() -> &'static str {
    LIMA_LOG
        .lines()
        .find(|line| line.ends_with("] [ALPM] installed htop (3.5.3-1)"))
        .unwrap()
}

fn entry(when: &str, action: HistoryAction, versions: &str) -> HistoryEntry {
    HistoryEntry {
        when: LogTime::Instant(when.parse().unwrap()),
        action,
        versions: versions.to_owned(),
    }
}

#[test]
fn the_history_lists_the_package_s_own_changes_newest_first() {
    assert_eq!(
        history(LIMA_LOG, &package("htop")),
        [
            entry(
                "2026-11-08T17:35:30+0100",
                HistoryAction::Removed,
                "3.5.2-1"
            ),
            entry(
                "2026-11-08T17:35:20+0100",
                HistoryAction::Downgraded,
                "3.5.3-1 -> 3.5.2-1"
            ),
            entry(
                "2026-11-08T17:35:18+0100",
                HistoryAction::Reinstalled,
                "3.5.3-1"
            ),
            entry(
                "2026-11-08T17:35:15+0100",
                HistoryAction::Installed,
                "3.5.3-1"
            ),
        ]
    );
}

#[test]
fn upgrades_are_listed_with_both_versions() {
    assert_eq!(
        history(INSTALLED_LOG, &package("kwin")),
        [
            entry(
                "2026-11-07T13:44:43+0100",
                HistoryAction::Upgraded,
                "6.8.2-1 -> 6.8.2-2"
            ),
            entry(
                "2026-11-02T21:36:01+0100",
                HistoryAction::Upgraded,
                "6.8.1-2 -> 6.8.2-1"
            ),
            entry(
                "2026-10-25T08:24:54+0100",
                HistoryAction::Upgraded,
                "6.8.0-1 -> 6.8.1-2"
            ),
        ]
    );
}

#[test]
fn a_package_whose_name_starts_another_is_not_mixed_in() {
    let zen = history(INSTALLED_LOG, &package("linux-zen"));
    let actions: Vec<_> = zen.iter().map(|line| line.action).collect();

    assert_eq!(
        actions,
        [HistoryAction::Removed, HistoryAction::Installed],
        "{zen:?}"
    );
    assert_eq!(
        history(INSTALLED_LOG, &package("linux-zen-headers")),
        [entry(
            "2026-11-07T13:46:26+0100",
            HistoryAction::Installed,
            "7.2.14.zen1-1"
        )]
    );
}

#[test]
fn a_cut_or_strange_line_is_left_out() {
    let line = htop_installed();

    assert_eq!(history(line, &package("htop")).len(), 1);

    let cut_front = line.get(40..).unwrap();
    let no_versions = line.replace(" (3.5.3-1)", "");
    let no_time = line.replace("[2026-11-08T17:35:15+0100] ", "");
    let no_stamp = line.replace("2026-11-08T17:35:15+0100", "yesterday");
    let cut_back = line.trim_end_matches(')');

    for broken in [cut_front, &no_versions, &no_time, &no_stamp, cut_back] {
        assert_eq!(history(broken, &package("htop")).len(), 0, "{broken:?}");
    }
}

/// The line with the stamp of a log from before pacman 6, which names no
/// zone.
#[test]
fn an_old_stamp_without_a_zone_is_a_local_time() {
    let line = htop_installed().replace("2026-11-08T17:35:15+0100", "2019-10-23 15:43");

    assert_eq!(
        history(&line, &package("htop"))
            .first()
            .map(|change| change.when),
        Some(LogTime::Local(
            jiff::civil::date(2019, 10, 23).at(15, 43, 0, 0)
        ))
    );
}

#[test]
fn pacman_writes_the_same_moment_with_its_offset() {
    let at = |stamp: &str| {
        let line = htop_installed().replace("2026-11-08T17:35:15+0100", stamp);
        history(&line, &package("htop"))
            .first()
            .map(|change| change.when)
    };

    assert!(at("2026-11-14T12:00:00+0000").is_some());
    assert_eq!(
        at("2026-11-14T14:00:00+0200"),
        at("2026-11-14T12:00:00+0000")
    );
}
