use std::os::unix::fs::symlink;
use std::sync::Arc;

use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, UnitArgs};
use toolbox_cli::output::Mark;
use toolbox_core::features::maintenance::{Operation, RunTask};
use toolbox_plan::UnitName;
use toolbox_state::services::{ActiveState, FileState, Reload, UnitInfo, UnitMask};

use super::{TaskRow, about, links_below, task_listing, unit_lookup};
use crate::change::{FoundUnit, Refused, UnitLookup};
use crate::out::{Out, OutputSettings};
use crate::testing::run_json;

#[test]
fn tasks_are_marked_by_whether_they_can_run_here() {
    let rows = [
        TaskRow::new(RunTask::Operation(Operation::RefreshKeyring)),
        TaskRow::new(RunTask::Operation(Operation::CleanPackageCache)),
        TaskRow {
            available: false,
            ..TaskRow::new(RunTask::Chroot)
        },
    ];

    let listing = task_listing(&rows.iter().collect::<Vec<_>>());

    assert_eq!(listing.title, "Maintenance tasks");
    assert_eq!(listing.summary.as_deref(), Some("3, 2 available"));
    let no_head: &[&str] = &[];
    assert_eq!(listing.head, no_head);
    assert_eq!(
        listing.hint.as_deref(),
        Some("garuda-toolbox maintenance run <task>")
    );

    let marks: Vec<Mark> = listing.rows.iter().map(|row| row.mark).collect();
    assert_eq!(marks, [Mark::On, Mark::On, Mark::Off]);
    assert_eq!(
        listing.rows[1].cells[..2],
        ["clean-package-cache", "asks first"]
    );
    assert_eq!(listing.rows[2].cells[..2], ["chroot", "not available"]);
}

/// A refusal before anything runs is the error object of a usage error,
/// on standard error, never an `error` event.
#[test]
fn a_refusal_under_json_is_one_error_object_on_standard_error() {
    let refused = Refused::Unknown("no unit sshd\ndid you mean `sshd.service`?".to_owned());

    let (exit, stdout, stderr) = run_json(Err(refused));

    assert_eq!(exit, Exit::Unavailable);
    assert_eq!(stdout, "");
    assert_eq!(
        stderr,
        concat!(
            r#"{"schema":1,"error":{"message":"no unit sshd","#,
            r#""hint":"did you mean `sshd.service`?","code":5,"reason":"unavailable"}}"#,
            "\n"
        )
    );
}

/// A change that would do nothing is an empty plan that ended well, as a
/// switch already as asked is, never an error.
#[test]
fn nothing_to_do_under_json_is_an_empty_plan_and_ends_with_0() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let nothing = Refused::NothingToDo("Nothing to do: sshd.service runs already.".to_owned());
    let confirm = Confirm {
        yes: true,
        json: true,
        ..Confirm::default()
    };

    let mut out = Vec::new();
    let exit = super::run(
        Err(nothing),
        confirm,
        None,
        &runtime,
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        concat!(
            r#"{"schema":1,"event":"plan","steps":[]}"#,
            "\n",
            r#"{"schema":1,"event":"done","ok":true}"#,
            "\n"
        )
    );
}

#[test]
fn every_task_says_what_it_does_in_the_words_of_the_page() {
    for task in RunTask::all() {
        let text = about(task);
        assert!(
            !text.is_empty() && !text.contains(task.detail_id()),
            "{task:?}: {text}"
        );
    }

    assert_eq!(
        about(RunTask::Operation(Operation::RemoveDatabaseLock)),
        "Delete a lock left behind by an interrupted update. Nothing happens while pacman runs."
    );
}

/// Standard output keeps the plan and the steps, the error goes to
/// standard error as a read's does.
#[test]
fn a_refusal_in_text_leaves_standard_output_empty() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let refused = Refused::Unknown("no app is called `nosuch`".to_owned());

    let mut out = Vec::new();
    let exit = super::run(
        Err(refused),
        Confirm::default(),
        None,
        &runtime,
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    assert_eq!(exit, Exit::Unavailable);
    assert_eq!(String::from_utf8(out).unwrap(), "");
}

/// A dry run stops after the plan, so a change that would do nothing shows
/// only its empty plan, as a dry run that would do something does.
#[test]
fn nothing_to_do_in_a_dry_run_under_json_is_the_empty_plan_alone() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let nothing = Refused::nothing("sshd.service runs already");
    let confirm = Confirm {
        dry_run: true,
        json: true,
        ..Confirm::default()
    };

    let mut out = Vec::new();
    let exit = super::run(
        Err(nothing),
        confirm,
        None,
        &runtime,
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    assert_eq!(exit, Exit::Success);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"schema\":1,\"event\":\"plan\",\"steps\":[]}\n"
    );
}

#[test]
fn a_task_in_json_carries_the_description_the_text_shows() {
    let listing_row = TaskRow::new(RunTask::Operation(Operation::RefreshKeyring));

    let said = serde_json::to_value(&listing_row).unwrap();

    assert_eq!(
        said["description"],
        task_listing(&[&listing_row]).rows[0].cells[2].as_ref()
    );
    assert_ne!(said["description"], "");
}

/// A typo is hinted at with the name as people read it, which bash takes
/// without quotes.
#[test]
fn a_unit_typo_is_hinted_at_with_the_readable_name() {
    let unit = UnitInfo {
        name: UnitName::new(r"app-garuda\x2dupdate@autostart.service").unwrap(),
        description: toolbox_text::plain("Update"),
        active: ActiveState::Inactive,
        sub_state: "dead".to_owned(),
        file_state: FileState::Static,
        reload: Reload::Unknown,
        file: None,
    };

    let args = UnitArgs {
        unit: UnitName::new("app-garuda-updat@autostart.service").unwrap(),
        user: true,
        confirm: Confirm::default(),
    };

    let listed = Ok(Arc::new(vec![unit]));
    let (_, _, known) = unit_lookup(&args, &listed).unwrap();

    assert_eq!(known, ["app-garuda-update@autostart.service"]);
}

#[test]
fn an_aur_upgrade_without_updates_says_why_there_is_nothing_to_do() {
    let refused = super::aur_planned(Vec::new()).unwrap_err();

    assert_eq!(refused.exit(), Exit::Success);
    assert_eq!(
        refused.message(),
        "Nothing to do: no AUR package has an update."
    );
}

/// The unit and its state for `gtbt@one.service`, with `template` alone
/// installed.
fn instance_beside(template: &str) -> (UnitName, UnitLookup) {
    let unit = UnitInfo {
        name: UnitName::new(template).unwrap(),
        description: toolbox_text::plain("Test"),
        active: ActiveState::Inactive,
        sub_state: "dead".to_owned(),
        file_state: FileState::Disabled,
        reload: Reload::Unknown,
        file: None,
    };

    let args = UnitArgs {
        unit: UnitName::new("gtbt@one.service").unwrap(),
        user: false,
        confirm: Confirm::default(),
    };

    let listed = Ok(Arc::new(vec![unit]));
    let (found, lookup, _) = unit_lookup(&args, &listed).unwrap();
    (found.clone(), lookup)
}

/// systemd loads an instance only once it runs, but `systemctl start
/// gtbt@one` works as long as the template `gtbt@.service` exists.
#[test]
fn an_instance_of_a_listed_template_is_found_stopped() {
    let (unit, lookup) = instance_beside("gtbt@.service");

    assert_eq!(unit.as_str(), "gtbt@one.service");
    assert_eq!(
        lookup,
        UnitLookup::Found(FoundUnit {
            active: ActiveState::Inactive,
            mask: UnitMask::Off,
            own_file: false,
            reload: Reload::Unknown,
            no_boot_switch: None,
        })
    );
}

#[test]
fn an_instance_without_its_template_is_no_unit() {
    let (_, lookup) = instance_beside("other@.service");

    assert_eq!(lookup, UnitLookup::Missing);
}

#[test]
fn the_link_of_a_deleted_unit_is_found_by_the_name_the_lists_show() {
    let root = tempfile::tempdir().unwrap();
    let wants = root.path().join("default.target.wants");
    std::fs::create_dir_all(&wants).unwrap();
    let link = wants.join(r"app-garuda\x2dupdate@autostart.service");
    symlink(root.path().join("gone.service"), &link).unwrap();

    for typed in [
        "app-garuda-update@autostart.service",
        r"app-garuda\x2dupdate@autostart.service",
    ] {
        assert_eq!(
            links_below(&[root.path().to_owned()], &UnitName::new(typed).unwrap()),
            core::slice::from_ref(&link),
            "{typed}"
        );
    }
}
