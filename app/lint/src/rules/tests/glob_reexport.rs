use super::{count_at, lines};

const RULE: &str = "glob-reexport";

#[test]
fn a_glob_with_a_visibility_is_reported() {
    for text in [
        "pub use self::table::*;\n",
        "pub(crate) use table::*;\n",
        "pub use crate::{table::*, theme::Ink};\n",
    ] {
        assert_eq!(lines(RULE, text), [1], "{text}");
    }
}

#[test]
fn a_named_reexport_a_private_glob_and_an_allowed_line_pass() {
    for text in [
        "pub use self::table::{OPEN, SAVE};\n",
        "use egui::*;\n",
        "fn f() {\nuse Kind::*;\n}\n",
        "// toolbox-lint: allow(glob-reexport) the table is generated\npub use self::table::*;\n",
    ] {
        assert_eq!(lines(RULE, text), [0; 0], "{text}");
    }

    let text = "pub use fakes::*;\n";
    assert_eq!(count_at(RULE, "crates/x/src/testing.rs", text), 0);
}
