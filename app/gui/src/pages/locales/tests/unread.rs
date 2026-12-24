use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_state::Snapshot;
use toolbox_state::locales::{EnabledLocales, SupportedLocales};
use toolbox_state::parts::{InstalledPackages, SyncPackages};
use toolbox_state::probes::{FailedProbes, Probe};

use super::super::{LocalesPage, Tab};
use crate::command::{Command, LocaleCommand};
use crate::snapshot::SnapshotRead;
use crate::testing::{PageFixture, failure_read_again_sends};

fn on(tab: Tab) -> LocalesPage {
    LocalesPage {
        tab,
        ..LocalesPage::default()
    }
}

#[test]
fn before_the_first_read_placeholder_rows_wait_on_both_tabs() {
    for (tab, name) in [
        (Tab::Locales, "Reading the locales…"),
        (Tab::Packs, "Reading the language packs…"),
    ] {
        let fixture = PageFixture {
            probed: false,
            ..PageFixture::default()
        };

        let mut harness = fixture.harness(on(tab));

        // Read again spins while the system is read, so the frames never settle.
        harness.run_steps(3);

        assert!(
            harness
                .query_by_role_and_label(Role::ProgressIndicator, name)
                .is_some(),
            "{tab:?}"
        );
    }
}

/// The system is read again on every refresh, not only before the first
/// reading, so Read again spins while that read runs.
#[test]
fn read_again_spins_while_the_system_is_read_again() {
    let reading = PageFixture {
        snapshot_read: SnapshotRead::Running,
        ..PageFixture::with_snapshot(Snapshot::default())
    };

    let mut harness = reading.harness(on(Tab::Locales));
    harness.run_steps(3);

    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Reading")
            .is_some()
    );

    let idle = PageFixture::with_snapshot(Snapshot::default());
    let mut idle_harness = idle.harness(on(Tab::Locales));
    idle_harness.run_steps(3);

    assert!(
        idle_harness
            .query_by_role_and_label(Role::Button, "Reading")
            .is_none()
    );
}

#[test]
fn unread_packs_offer_to_read_again() {
    let fixture = PageFixture::with_snapshot(Snapshot::default());

    assert_eq!(
        failure_read_again_sends(fixture, on(Tab::Packs)),
        [Command::from(LocaleCommand::Refresh)]
    );
}

/// Locales that are not generated from `/etc/locale.gen` are no failure,
/// so reading again would show the same.
#[test]
fn a_system_without_locale_gen_says_so_without_read_again() {
    let mut harness = PageFixture::with_snapshot(Snapshot::default()).harness(on(Tab::Locales));
    harness.run();

    assert!(
        harness
            .query_by_label("Locales are not available on this system")
            .is_some()
    );
    assert_eq!(
        harness
            .query_all_by_role_and_label(Role::Button, "Read Again")
            .count(),
        1,
        "only the header's"
    );
}

/// Unlike a system without the file, reading again may help.
#[test]
fn an_unread_locale_gen_is_named_and_offers_to_read_again() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(SyncPackages::default());
    snapshot.insert(InstalledPackages::default());
    snapshot.insert(FailedProbes::new([Probe::EnabledLocales]));
    let fixture = || PageFixture::with_snapshot(snapshot.clone());

    for tab in [Tab::Locales, Tab::Packs] {
        let mut harness = fixture().harness(on(tab));
        harness.run();

        assert!(
            harness
                .query_by_label("The locales could not be read")
                .is_some(),
            "{tab:?}"
        );
        assert!(
            harness
                .query_by_label_contains("/etc/locale.gen could not be read")
                .is_some(),
            "{tab:?}"
        );
        assert_eq!(
            failure_read_again_sends(fixture(), on(tab)),
            [Command::from(LocaleCommand::Refresh)],
            "{tab:?}"
        );
    }
}

#[test]
fn an_unread_locale_conf_is_not_an_unset_language() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(SupportedLocales::default());
    snapshot.insert(EnabledLocales::default());
    snapshot.insert(FailedProbes::new([Probe::SystemLocale]));
    let mut harness = PageFixture::with_snapshot(snapshot).harness(on(Tab::Locales));
    harness.run();

    assert!(harness.query_by_label("Not set").is_none());
    assert!(harness.query_by_value("Could not be read").is_some());
}
