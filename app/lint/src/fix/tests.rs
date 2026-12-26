use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};

use super::{obstacle, with_blank_lines};
use crate::rules::lint_text;
use crate::{Mode, lint};

fn fixed(text: &str) -> Option<String> {
    with_blank_lines(text, &lint_text(text))
}

#[test]
fn a_multiline_let_and_a_block_get_a_line_below() {
    let text = "fn f() {\n    if ready {\n        go();\n    }\n    let map = data\n        .as_object();\n    stop();\n    end();\n}\n";
    let wanted = "fn f() {\n    if ready {\n        go();\n    }\n\n    let map = data\n        .as_object();\n\n    stop();\n    end();\n}\n";

    assert_eq!(fixed(text).as_deref(), Some(wanted));
    assert_eq!(fixed(wanted), None);
}

#[test]
fn guards_in_a_row_stay_packed_up_to_a_comment_or_another_step() {
    let text = "fn f() {\n    if a {\n        return;\n    }\n    if b {\n        return;\n    }\n    // The last case.\n    if c {\n        return;\n    }\n    end();\n}\n";
    let wanted = "fn f() {\n    if a {\n        return;\n    }\n    if b {\n        return;\n    }\n\n    // The last case.\n    if c {\n        return;\n    }\n\n    end();\n}\n";

    assert_eq!(fixed(text).as_deref(), Some(wanted));
    assert_eq!(fixed(wanted), None);
}

#[test]
fn a_comment_between_items_and_statements_gets_a_line_above() {
    let text = "const A: u8 = 1;\n// The second follows the first.\nconst B: u8 = A;\n\nfn f() {\n    go();\n    // One reason\n    // across two lines.\n    stop();\n}\n";
    let wanted = "const A: u8 = 1;\n\n// The second follows the first.\nconst B: u8 = A;\n\nfn f() {\n    go();\n\n    // One reason\n    // across two lines.\n    stop();\n}\n";

    assert_eq!(fixed(text).as_deref(), Some(wanted));
    assert_eq!(fixed(wanted), None);
}

#[test]
fn an_allowed_finding_and_other_rules_change_nothing() {
    let touching = "fn f() {\n    go();\n    // The run ends here.\n    stop();\n}\n";
    assert!(fixed(touching).is_some());

    let allowed = touching.replace(
        "go();",
        "go(); // toolbox-lint: allow(blank-before-comment) The two belong together.",
    );

    assert_eq!(fixed(&allowed), None);

    let other = "// a; b\nfn f() {}\n";
    assert_eq!(lint_text(other).len(), 1);
    assert_eq!(fixed(other), None);
}

#[test]
fn line_endings_and_a_missing_final_newline_stay() {
    let text = "fn f() {\r\n    if ready {\r\n        go();\r\n    }\r\n    one();\r\n    two();\r\n    stop();\r\n    // The run ends here.\r\n}";
    let wanted = "fn f() {\r\n    if ready {\r\n        go();\r\n    }\r\n\r\n    one();\r\n    two();\r\n    stop();\r\n\r\n    // The run ends here.\r\n}";

    assert_eq!(fixed(text).as_deref(), Some(wanted));
}

#[test]
fn only_a_fix_run_writes_and_it_reports_what_is_left_where_it_now_is() {
    let folder = std::env::temp_dir().join(format!("lint-fix-{}", std::process::id()));
    let file = folder.join("lib.rs");
    let link = folder.join("link.rs");
    let text = "fn f() {\n    go();\n    // a; b\n    stop();\n}\n";
    fs::create_dir_all(&folder).expect("a folder");
    fs::write(&file, text).expect("a file");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o750)).expect("a mode");
    symlink("lib.rs", &link).expect("a link");

    assert_eq!(
        lint(&link, &folder, Mode::Report).expect("a report").len(),
        2
    );
    assert_eq!(fs::read_to_string(&file).expect("the file"), text);

    let left = lint(&link, &folder, Mode::Fix).expect("a fix");
    let left: Vec<_> = left
        .iter()
        .map(|found| (found.rule, found.at.row))
        .collect();

    assert_eq!(left, [("no-comment-semicolon", 3)]);
    assert_eq!(
        fs::read_to_string(&file).expect("the file"),
        "fn f() {\n    go();\n\n    // a; b\n    stop();\n}\n"
    );

    let mode = fs::metadata(&file).expect("the file").permissions().mode();
    assert_eq!(mode & 0o7777, 0o750);
    assert!(link.is_symlink());
    fs::remove_dir_all(&folder).expect("the temp folder goes");
}

#[test]
fn a_file_that_does_not_parse_or_changed_meanwhile_is_left_alone() {
    let folder = std::env::temp_dir().join(format!("lint-broken-{}", std::process::id()));
    let file = folder.join("lib.rs");
    let text = "fn f() {\n    let a = \"x;\n    let b = \"\nfn g() {\n    if ready {\n        go();\n    }\n    one();\n    two();\n    three();\n}\n\";\n}\n";
    fs::create_dir_all(&folder).expect("a folder");
    fs::write(&file, text).expect("a file");

    let left = lint(&file, &folder, Mode::Fix).expect("a report");

    assert_eq!(fs::read_to_string(&file).expect("the file"), text);
    assert_eq!(left, lint_text(text));
    assert!(left.iter().any(|finding| finding.blank_above));

    fs::write(&file, "fn f() {}\n").expect("a file");
    let changed = obstacle(&file, "fn g() {}\n").expect("the file is read");
    assert_eq!(changed, Some("it changed meanwhile"));
    let same = obstacle(&file, "fn f() {}\n").expect("the file is read");
    assert_eq!(same, None);
    fs::remove_dir_all(&folder).expect("the temp folder goes");
}
