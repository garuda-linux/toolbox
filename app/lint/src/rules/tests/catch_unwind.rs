use super::{count_at, lines};

const RULE: &str = "catch-unwind";

#[test]
fn a_caught_panic_is_reported() {
    for text in [
        "use std::panic::{self, catch_unwind};\nfn f() { let ran = catch_unwind(work); }\n",
        "use std::panic::{self, AssertUnwindSafe};\nfn f() { let ran = panic::catch_unwind(AssertUnwindSafe(work)); }\n",
        "\nfn f() { let ran = std::panic::catch_unwind(work); }\n",
    ] {
        assert_eq!(lines(RULE, text), [2], "{text}");
    }
}

#[test]
fn a_resumed_panic_an_allowed_line_and_test_code_pass() {
    let resumed = "use std::panic;\nfn f() { panic::resume_unwind(payload); }\n";
    assert_eq!(lines(RULE, resumed), [0; 0]);

    let allowed = "fn f() {\n// toolbox-lint: allow(catch-unwind) a broken picture must not end the window\nlet ran = std::panic::catch_unwind(work);\n}\n";
    assert_eq!(lines(RULE, allowed), [0; 0]);

    let caught = "fn f() { let ran = std::panic::catch_unwind(work); }\n";
    assert_eq!(
        count_at(RULE, "crates/cli/src/complete/tests.rs", caught),
        0
    );
}
