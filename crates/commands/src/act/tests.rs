use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_cli::output::Mark;
use toolbox_plan::Plan;

use super::{TaskRow, task_listing};
use crate::change::Refused;
use crate::out::{Json, Out, OutputSettings, Said, kept_errors};

fn row(id: &str, available: bool, asks_first: bool) -> TaskRow {
    TaskRow {
        id: id.to_owned(),
        available,
        asks_first,
    }
}

#[test]
fn tasks_are_marked_by_whether_they_can_run_here() {
    let rows = [
        row("refresh-keyring", true, false),
        row("clean-package-cache", true, true),
        row("grub-fix", false, false),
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
    assert_eq!(listing.rows[2].cells[..2], ["grub-fix", "not available"]);
}

/// What `say` leaves under a change's `--json`: what it returned,
/// standard output and the errors kept for standard error.
pub fn under_json<T>(say: impl FnOnce(&mut Out<'_>) -> T) -> (T, String, Vec<Said>) {
    let settings = OutputSettings {
        json: Json::Lines,
        ..OutputSettings::default()
    };

    let mut stdout = Vec::new();
    let mut out = Out::new(&mut stdout, settings);
    let said = say(&mut out);
    let kept = out.finish().kept;

    (said, String::from_utf8(stdout).unwrap(), kept)
}

/// [`super::run`] of `planned` under `--json --yes`: the exit, standard
/// output and the error objects for standard error.
pub fn run_json(planned: Result<Plan, Refused>) -> (Exit, String, String) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let confirm = Confirm {
        yes: true,
        json: true,
        ..Confirm::default()
    };

    let (exit, stdout, kept) = under_json(|out| super::run(planned, confirm, None, &runtime, out));

    (exit, stdout, kept_errors(&kept, exit))
}

/// `planned` under `--json` ends with `exit` and one error object on
/// standard error, nothing on standard output.
pub fn assert_refused_under_json(planned: Result<Plan, Refused>, exit: Exit) {
    let (ended, stdout, stderr) = run_json(planned);

    assert_eq!(ended, exit);
    assert_eq!(stdout, "");
    assert!(
        stderr.starts_with(r#"{"schema":1,"error":{"message":"#),
        "{stderr}"
    );
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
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
    use toolbox_core::features::maintenance::page::{AUR_UPGRADE, operation_keys, repairs};

    use super::{RANK_MIRRORS, about};

    let repairs = repairs(|_| true);
    let ids = operation_keys()
        .chain([AUR_UPGRADE, RANK_MIRRORS])
        .chain(repairs.iter().map(|row| row.repair.key()));

    for id in ids {
        let text = about(id);
        assert!(
            !text.is_empty() && !text.contains("maintenance-"),
            "{id}: {text}"
        );
    }

    assert_eq!(
        about("remove-database-lock"),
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
