//! What the tests of several commands share: a run under a change's
//! `--json`.

use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_plan::Plan;

use crate::change::Refused;
use crate::out::{Json, Out, OutputSettings, Said, kept_errors};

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

/// [`crate::act::run`] of `planned` under `--json --yes`: the exit, standard
/// output and the error objects for standard error.
pub fn run_json(planned: Result<Plan, Refused>) -> (Exit, String, String) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let confirm = Confirm {
        yes: true,
        json: true,
        ..Confirm::default()
    };

    let (exit, stdout, kept) =
        under_json(|out| crate::act::run(planned, confirm, None, &runtime, out));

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
