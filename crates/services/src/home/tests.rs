use std::collections::BTreeSet;
use std::path::PathBuf;

use jiff::{SignedDuration, Timestamp};
use toolbox_plan::{PackageName, UnitName};
use toolbox_system::{
    DiskSpace, Facts, HealthIssue, HealthLevel, PackageCount, PendingUpdate, ProbeError, Status,
};

use super::{Check, Overview, Pending, Reboot, Row, Source, StatusRead, Updates};

pub(super) const DAY: SignedDuration = SignedDuration::from_hours(24);
pub(super) const GB: u64 = 1_000_000_000;

pub(super) fn now() -> Timestamp {
    Timestamp::UNIX_EPOCH + DAY * 20_000
}

pub(super) fn quiet() -> Status {
    Status {
        updates: Ok(Vec::new()),
        aur_updates: Err(ProbeError::Unavailable),
        merges: Ok(Vec::new()),
        last_update: Ok(Some(now() - DAY * 2)),
        health: Ok(Vec::new()),
    }
}

fn update(name: &str, from: &str, to: &str) -> PendingUpdate {
    PendingUpdate {
        name: PackageName::new(name).unwrap(),
        from: toolbox_text::plain(from),
        to: toolbox_text::plain(to),
    }
}

fn issue(level: HealthLevel, message: &str, fix_available: bool) -> HealthIssue {
    HealthIssue {
        level,
        message: toolbox_text::plain(message),
        fix_available,
    }
}

#[test]
fn a_quiet_system_needs_no_attention() {
    let status = quiet();
    let overview = Overview::of(&status, now());

    assert_eq!(overview.days, Some(2));
    assert!(!overview.stale);
    assert_eq!(overview.rows(Reboot::NotPending), Vec::new());
    assert_eq!(overview.rows(Reboot::Pending), [Row::Restart]);
}

#[test]
fn updates_are_listed_per_source_repositories_first() {
    let mut status = quiet();
    status.updates = Ok(vec![update("linux", "6.1-1", "6.2-1")]);
    status.aur_updates = Ok(vec![
        update("paru-bin", "2.0-1", "2.1-1"),
        update("yay-bin", "12.0-1", "12.1-1"),
    ]);

    let overview = Overview::of(&status, now());

    assert_eq!((overview.updates, overview.aur_updates), (1, 2));
    assert_eq!(overview.rows(Reboot::NotPending), [Row::Updates, Row::Aur]);
    assert_eq!(
        overview.pending.first(),
        Some(&Pending {
            name: &PackageName::new("linux").unwrap(),
            from: "6.1-1",
            to: "6.2-1",
            source: Source::Repo,
        })
    );
    assert_eq!(
        overview
            .pending
            .iter()
            .filter(|row| row.source == Source::Aur)
            .count(),
        2
    );
}

#[test]
fn only_a_failed_check_is_listed_with_its_reason() {
    let mut status = quiet();
    status.updates = Err(ProbeError::fake("no database"));
    status.health = Err(ProbeError::fake("no garuda-health"));

    let overview = Overview::of(&status, now());

    assert_eq!(overview.updates, 0);
    assert_eq!(
        overview.failed,
        [
            (Check::Updates, "no database: fake source".into()),
            (Check::Health, "no garuda-health: fake source".into()),
        ]
    );
    assert_eq!(Overview::of(&quiet(), now()).failed, []);
}

#[test]
fn merges_are_listed_as_paths() {
    let mut status = quiet();
    status.merges = Ok(vec![PathBuf::from("/etc/pacman.conf.pacnew")]);

    let overview = Overview::of(&status, now());

    assert_eq!(overview.merges, [PathBuf::from("/etc/pacman.conf.pacnew")]);
    assert_eq!(overview.rows(Reboot::NotPending), [Row::Merges]);
}

#[test]
fn the_system_is_stale_after_two_weeks() {
    let mut status = quiet();
    status.last_update = Ok(Some(now() - DAY * 15_i32));

    let overview = Overview::of(&status, now());

    assert_eq!((overview.days, overview.stale), (Some(15), true));
    assert_eq!(overview.rows(Reboot::NotPending), [Row::Stale]);

    status.last_update = Ok(None);
    let never = Overview::of(&status, now());
    assert_eq!((never.days, never.stale), (None, false));
}

#[test]
fn health_names_its_worst_level_above_info() {
    let mut status = quiet();
    status.health = Ok(vec![issue(HealthLevel::Info, "fine", false)]);

    let calm = Overview::of(&status, now());
    assert_eq!(calm.health, None);
    assert_eq!(calm.rows(Reboot::NotPending), Vec::new());

    status.health = Ok(vec![
        issue(HealthLevel::Info, "fine", false),
        issue(HealthLevel::Low, "old keyring", false),
        issue(HealthLevel::Critical, "broken boot entry", true),
    ]);

    let warned = Overview::of(&status, now());
    assert_eq!(warned.health, Some(HealthLevel::Critical));
    assert_eq!(warned.health_messages, ["old keyring", "broken boot entry"]);
    assert!(warned.health_fixable);
}

fn facts() -> Facts {
    Facts {
        packages: Ok(PackageCount {
            installed: 1_462,
            foreign: Some(12),
        }),
        kernel: Ok("6.17.7-zen1-1-zen".to_owned()),
        booted: Ok(now() - DAY * 4),
        disk: Ok(DiskSpace {
            total: 500 * GB,
            free: 200 * GB,
        }),
        package_cache: Ok(GB),
        orphans: Ok(Vec::new()),
        database_locked: Ok(false),
        failed_units: Ok(Vec::new()),
    }
}

#[test]
fn quiet_facts_need_no_attention() {
    let status = quiet();
    let facts = facts();
    let overview = Overview::of(&status, now()).with_facts(&facts);

    assert!(!overview.machine.disk_low);
    assert!(!overview.machine.cleanup);
    assert_eq!(overview.machine.failed_units.len(), 0, "no failed unit");
    assert_eq!(overview.rows(Reboot::NotPending), Vec::new());
}

#[test]
fn a_low_disk_a_failed_unit_and_orphans_need_attention() {
    let status = quiet();
    let mut facts = facts();
    facts.disk = Ok(DiskSpace {
        total: 500 * GB,
        free: 9 * GB,
    });
    facts.failed_units = Ok(vec![UnitName::new("smb.service").unwrap()]);
    facts.orphans = Ok(vec![PackageName::new("old-lib").unwrap()]);
    let overview = Overview::of(&status, now()).with_facts(&facts);

    assert!(overview.machine.disk_low);
    assert_eq!(overview.machine.failed_units.len(), 1);
    assert!(overview.machine.cleanup);
    assert_eq!(overview.machine.orphans, 1);
    assert_eq!(
        overview.rows(Reboot::NotPending),
        [Row::Disk, Row::Services, Row::Cleanup]
    );
}

#[test]
fn a_fact_that_failed_is_listed_with_its_reason() {
    let status = quiet();
    let mut facts = facts();
    facts.disk = Err(ProbeError::fake("statvfs: denied"));
    facts.failed_units = Err(ProbeError::Unavailable);
    facts.orphans = Err(ProbeError::fake("no database"));
    let overview = Overview::of(&status, now()).with_facts(&facts);

    assert!(overview.failed_check(Check::Disk));
    assert!(overview.failed_check(Check::Cleanup));
    assert!(
        !overview.failed_check(Check::Services),
        "not available is no failure"
    );
    assert!(!overview.machine.disk_low);
}

#[test]
fn without_facts_only_the_status_checks_ran() {
    let status = quiet();
    let overview = Overview::of(&status, now());

    assert!(!overview.machine.disk_low);
    assert_eq!(overview.ran, [Check::Updates, Check::Merges, Check::Health]);
}

#[test]
fn every_check_that_gave_an_answer_ran() {
    let status = quiet();
    let facts = facts();
    let overview = Overview::of(&status, now()).with_facts(&facts);

    // The AUR check is not available on the quiet system.
    assert_eq!(
        overview.ran,
        [
            Check::Updates,
            Check::Merges,
            Check::Disk,
            Check::Services,
            Check::Cleanup,
            Check::Health,
        ]
    );
}

#[test]
fn the_rows_follow_the_order_of_the_status_page() {
    let mut status = quiet();
    status.merges = Ok(vec![PathBuf::from("/etc/pacman.conf.pacnew")]);
    status.health = Ok(vec![issue(HealthLevel::High, "a failing unit", true)]);

    let overview = Overview::of(&status, now());

    assert_eq!(
        overview.rows(Reboot::Pending),
        [Row::Merges, Row::Health(HealthLevel::High), Row::Restart]
    );
}

fn packages(names: &[&str]) -> BTreeSet<PackageName> {
    names
        .iter()
        .copied()
        .map(|name| PackageName::new(name).unwrap())
        .collect()
}

#[test]
fn no_status_read_leaves_the_updates_unread() {
    assert_eq!(Updates::of(StatusRead::Unread), Updates::Unread);
}

#[test]
fn a_failed_status_read_fails_the_updates_whatever_it_kept() {
    assert_eq!(Updates::of(StatusRead::Failed), Updates::Failed);
}

#[test]
fn an_updates_check_that_failed_fails_the_updates_with_or_without_a_reason() {
    for error in [ProbeError::Unavailable, ProbeError::fake("no database")] {
        let mut status = quiet();
        status.updates = Err(error);

        assert_eq!(Updates::of(StatusRead::Read(&status)), Updates::Failed);
    }
}

#[test]
fn an_aur_check_with_a_reason_fails_the_updates() {
    let mut status = quiet();
    status.updates = Ok(vec![update("linux", "6.1-1", "6.2-1")]);
    status.aur_updates = Err(ProbeError::fake("paru stopped"));

    assert_eq!(Updates::of(StatusRead::Read(&status)), Updates::Failed);
}

#[test]
fn an_aur_check_without_paru_is_no_failure() {
    let mut status = quiet();
    status.updates = Ok(vec![update("linux", "6.1-1", "6.2-1")]);

    status.aur_updates.as_ref().unwrap_err();
    assert_eq!(
        Updates::of(StatusRead::Read(&status)),
        Updates::Known(packages(&["linux"]))
    );
}

#[test]
fn both_checks_that_answered_name_their_updates() {
    let mut status = quiet();
    status.updates = Ok(vec![update("linux", "6.1-1", "6.2-1")]);
    status.aur_updates = Ok(vec![update("paru-bin", "2.0-1", "2.1-1")]);

    assert_eq!(
        Updates::of(StatusRead::Read(&status)),
        Updates::Known(packages(&["linux", "paru-bin"]))
    );
}

#[test]
fn a_quiet_system_knows_it_has_no_updates() {
    let known = Updates::of(StatusRead::Read(&quiet()));

    assert_eq!(known, Updates::Known(BTreeSet::new()));
    assert!(known.is_known());
    assert!(!Updates::Failed.is_known());
}

/// garuda-health finds the failed services too, which have their own row.
#[test]
fn failed_services_are_listed_once() {
    let services = "Failed systemd services found: smb.service";
    let mut status = quiet();
    status.health = Ok(vec![issue(HealthLevel::Low, services, false)]);
    let unread = Overview::of(&status, now());
    assert_eq!(
        unread.rows(Reboot::NotPending),
        [Row::Health(HealthLevel::Low)]
    );

    let mut facts = facts();
    facts.failed_units = Ok(vec![UnitName::new("smb.service").unwrap()]);
    let alone = unread.with_facts(&facts);
    assert_eq!(alone.rows(Reboot::NotPending), [Row::Services]);
    assert_eq!(alone.health, Some(HealthLevel::Low), "the figure stays");

    status.health = Ok(vec![
        issue(HealthLevel::Low, services, false),
        issue(HealthLevel::High, "broken boot entry", true),
    ]);

    let both = Overview::of(&status, now()).with_facts(&facts);
    assert_eq!(both.health_messages, ["broken boot entry"]);
    assert_eq!(
        both.rows(Reboot::NotPending),
        [Row::Services, Row::Health(HealthLevel::High)]
    );
}
