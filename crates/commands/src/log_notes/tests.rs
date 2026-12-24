use super::{say, tell};
use crate::out::{Json, OutputSettings};
use crate::testing::under_json;

#[test]
fn a_log_problem_is_a_warning_line_of_a_changes_json() {
    let settings = OutputSettings {
        json: Json::Lines,
        ..OutputSettings::default()
    };

    tell(settings, "cannot write the log: disk full");
    let ((), said, _) = under_json(say);

    assert_eq!(
        said,
        "{\"schema\":1,\"event\":\"warning\",\"message\":\"cannot write the log: disk full\"}\n"
    );
    assert_eq!(under_json(say).1, "", "each problem is told once");
}
