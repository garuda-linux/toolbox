use jiff::{SignedDuration, Timestamp};
use toolbox_cli::output::{Paint, Style};
use toolbox_plan::{PackageName, UnitName};
use toolbox_services::home::{Overview, Reboot};
use toolbox_system::testing::status::quiet;
use toolbox_system::{DiskSpace, Facts, PackageCount, ProbeError};

use super::super::{brief, needs_attention, text, view};

const DAY: SignedDuration = SignedDuration::from_hours(24);
const GB: u64 = 1_000_000_000;

fn facts(now: Timestamp) -> Facts {
    Facts {
        packages: Ok(PackageCount {
            installed: 1_462,
            foreign: Some(12),
        }),
        kernel: Ok("6.17.7-zen1-1-zen".to_owned()),
        booted: Ok(now - DAY * 4),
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
fn quiet_facts_are_all_good() {
    let now = Timestamp::UNIX_EPOCH + DAY * 100_i32;
    let shown = view(&quiet(), &Ok(false), now).with_facts(&facts(now), now);

    assert_eq!(brief(&shown), "all good");
    assert!(!needs_attention(&shown));
}

#[test]
fn a_low_disk_a_failed_service_and_orphans_need_attention() {
    let now = Timestamp::UNIX_EPOCH + DAY * 100_i32;
    let mut found = facts(now);
    found.disk = Ok(DiskSpace {
        total: 500 * GB,
        free: 9 * GB,
    });
    found.failed_units = Ok(vec![UnitName::new("smb.service").unwrap()]);
    found.orphans = Ok(vec![PackageName::new("old-lib").unwrap()]);
    let shown = view(&quiet(), &Ok(false), now).with_facts(&found, now);

    assert_eq!(
        brief(&shown),
        "disk space low, 1 failed service, clean-up due"
    );
    assert!(needs_attention(&shown));
}

#[test]
fn the_window_and_the_command_line_agree_on_the_facts() {
    let now = Timestamp::UNIX_EPOCH + DAY * 100_i32;
    let mut low = facts(now);
    low.disk = Ok(DiskSpace {
        total: 500 * GB,
        free: 9 * GB,
    });
    let mut cache = facts(now);
    cache.package_cache = Ok(6 * GB);

    for found in [facts(now), low, cache] {
        let status = quiet();
        let calm = Overview::of(&status, now)
            .with_facts(&found)
            .rows(Reboot::NotPending)
            .is_empty();

        let shown = view(&status, &Ok(false), now).with_facts(&found, now);

        assert_eq!(needs_attention(&shown), !calm, "{}", brief(&shown));
    }
}

#[test]
fn the_text_lists_the_facts_after_the_update_check() {
    let now = Timestamp::UNIX_EPOCH + DAY * 100_i32;
    let shown = view(&quiet(), &Ok(false), now).with_facts(&facts(now), now);
    let printed = text(&shown, Paint::new(Style::Plain), false);

    assert!(printed.contains("1462 (12 foreign)"), "{printed}");
    assert!(printed.contains("6.17.7-zen1-1-zen"), "{printed}");
    assert!(printed.contains("4 days"), "{printed}");
    assert!(printed.contains("186.3 GiB free of 465.7 GiB"), "{printed}");
    assert!(printed.contains("953.7 MiB can be freed"), "{printed}");
}

#[test]
fn the_json_names_each_fact_with_its_state() {
    let now = Timestamp::UNIX_EPOCH + DAY * 100_i32;
    let mut found = facts(now);
    found.orphans = Err(ProbeError::fake("no database"));
    let shown = view(&quiet(), &Ok(false), now).with_facts(&found, now);
    let json = toolbox_cli::output::json(&shown);

    assert!(json.contains("\"kernel\""), "{json}");
    assert!(json.contains("\"uptime_hours\""), "{json}");
    assert!(json.contains("\"failed_services\""), "{json}");
    assert!(json.contains("\"state\": \"failed\""), "{json}");
}

#[test]
fn an_uptime_of_a_clock_behind_the_boot_is_unknown() {
    let now = Timestamp::UNIX_EPOCH + DAY * 100_i32;
    let mut found = facts(now);
    found.booted = Ok(now + DAY);
    let shown = view(&quiet(), &Ok(false), now).with_facts(&found, now);
    let json = serde_json::to_string(&shown).unwrap();
    let printed = text(&shown, Paint::new(Style::Plain), false);

    let unknown = r#""uptime_hours":{"state":"ok","value":null}"#;
    assert!(json.contains(unknown), "{json}");
    assert!(printed.contains("unknown"), "{printed}");
}

#[test]
fn a_view_without_facts_keeps_them_out_of_the_json() {
    let now = Timestamp::UNIX_EPOCH + DAY * 100_i32;
    let json = toolbox_cli::output::json(&view(&quiet(), &Ok(false), now));

    assert!(!json.contains("\"kernel\""), "{json}");
}

#[test]
fn failed_services_and_orphans_are_plain_names_in_json() {
    let now = Timestamp::UNIX_EPOCH + DAY * 100_i32;
    let mut found = facts(now);
    found.failed_units = Ok(vec![UnitName::new("smb.service").unwrap()]);
    found.orphans = Ok(vec![PackageName::new("old-lib").unwrap()]);
    let shown = view(&quiet(), &Ok(false), now).with_facts(&found, now);
    let json = serde_json::to_string(&shown).unwrap();

    assert!(
        json.contains(r#""failed_services":{"state":"ok","value":["smb.service"]}"#),
        "{json}"
    );
    assert!(
        json.contains(r#""orphans":{"state":"ok","value":["old-lib"]}"#),
        "{json}"
    );
}
