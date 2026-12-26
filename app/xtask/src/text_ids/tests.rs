use std::collections::BTreeSet;
use std::path::Path;

use super::{is_test, missing, used};

const NONE: [(usize, &str); 0] = [];

fn problems(source: &str) -> Vec<String> {
    let known = BTreeSet::from(["page-home".to_owned()]);
    missing(Path::new("app/gui/src/pages.rs"), &used(source), &known)
}

#[test]
fn an_id_without_a_text_is_reported_with_its_file_and_line() {
    let source = "use crate::i18n;\n\nlet title = i18n::text(ctx, \"page-hmoe\");\n";

    assert_eq!(
        problems(source),
        ["app/gui/src/pages.rs:3: no English text has the id `page-hmoe`"]
    );
}

#[test]
fn an_id_with_a_text_is_no_problem() {
    let source = "i18n::text(ctx, \"page-home\")";

    assert_eq!(used(source), [(1, "page-home")]);
    assert_eq!(problems(source), Vec::<String>::new());
}

#[test]
fn a_call_over_several_lines_is_reported_at_its_id() {
    let source = "i18n::text_with(\n    ui.ctx(),\n    \"page-hmoe\",\n    &[(\"count\", 1)],\n)";

    assert_eq!(used(source), [(3, "page-hmoe")]);
}

#[test]
fn every_lookup_is_read() {
    for call in [
        "text(ctx, \"a-b\")",
        "text_in(&language, \"a-b\")",
        "text_or(ctx, \"a-b\", \"English\")",
        "text_or_in(&language, \"a-b\", \"English\")",
        "text_with(ctx, \"a-b\", &[])",
        "text_with_in(&language(ctx), \"a-b\", &[])",
    ] {
        assert_eq!(used(&format!("i18n::{call}")), [(1, "a-b")], "{call}");
    }
}

#[test]
fn a_closure_over_the_lookup_is_read() {
    let source = "let text = |id| i18n::text(ctx, id);\ntext(\"page-hmoe\")";

    assert_eq!(used(source), [(2, "page-hmoe")]);
}

#[test]
fn a_reason_is_read_in_a_file_without_a_lookup() {
    assert_eq!(used("Why::text(\"why-gone\", name)"), [(1, "why-gone")]);
}

#[test]
fn another_function_named_text_is_left_out() {
    assert_eq!(used("let folder = text(root, \"etc\")?;"), NONE);
    assert_eq!(
        used("use crate::i18n;\nresponse.on_hover_text(\"etc\")"),
        NONE
    );
}

#[test]
fn every_id_a_function_returns_is_read() {
    let source = "impl Page {
    const fn text_id(self) -> Option<&'static str> {
        match self {
            Self::Home => Some(\"page-home\"),
            Self::Boot => {
                Some(\"page-bot\")
            }
        }
    }

    fn icon(self) -> &'static str {
        \"go-home\"
    }
}
";

    assert_eq!(used(source), [(4, "page-home"), (6, "page-bot")]);
}

#[test]
fn a_function_that_returns_another_kind_of_id_is_left_out() {
    let source = "fn row_id(list: Id, key: &str) -> Id {\n    list.with(\"row\")\n}\n";

    assert_eq!(used(source), NONE);
}

#[test]
fn tests_may_look_up_ids_that_do_not_exist() {
    assert!(!is_test(Path::new("app/gui/src/i18n.rs")));
    assert!(is_test(Path::new("app/gui/src/i18n/tests.rs")));
    assert!(is_test(Path::new("app/gui/tests/integration/menu.rs")));
}

#[test]
fn every_branch_inside_a_lookup_is_read_and_its_condition_is_not() {
    let source = "i18n::text(
    ui.ctx(),
    if name == \"root\" {
        \"page-a\"
    } else if last {
        \"page-b\"
    } else {
        \"page-c\"
    },
)";

    assert_eq!(used(source), [(4, "page-a"), (6, "page-b"), (8, "page-c")]);
    assert_eq!(
        used("i18n::text(ctx, if on { \"page-a\" } else { \"page-b\" })"),
        [(1, "page-a"), (1, "page-b")]
    );
}

#[test]
fn the_default_text_and_the_arguments_of_a_lookup_are_no_ids() {
    let arms = "match scope {\n Scope::A => \"page-a\",\n Scope::B => { \"page-b\" }\n }";

    for call in [
        format!("i18n::text_with(ctx, {arms}, &[(\"unit\", Arg::from(\"b\"))])"),
        format!("i18n::text_or(ctx, {arms}, \"English\")"),
    ] {
        assert_eq!(used(&call), [(2, "page-a"), (3, "page-b")], "{call}");
    }

    assert_eq!(used("i18n::text_or(ctx, &id, \"English\")"), NONE);
    assert_eq!(used("i18n::text_with(ctx, id, &[(\"unit\", unit)])"), NONE);
}

#[test]
fn a_lookup_handed_over_as_a_parameter_is_read() {
    let source = "fn configure(text: Text<'_>) -> Item {\n    Item::new(text(\"page-hmoe\"))\n}\n";

    assert_eq!(used(source), [(2, "page-hmoe")]);
}

#[test]
fn a_function_that_returns_several_ids_is_read() {
    for returned in [
        "(&'static str, &'static str)",
        "[&'static str; 2]",
        "FlagIds",
    ] {
        let source =
            format!("fn flag_ids(flag: Flag) -> {returned} {{\n    (\"a-b\", \"c-d\")\n}}\n");

        assert_eq!(used(&source), [(2, "a-b"), (2, "c-d")], "{returned}");
    }
}

#[test]
fn a_declaration_does_not_reach_into_the_next_function() {
    let source = "trait Page {
    fn text_id(self) -> &'static str;

    fn icon(self) -> &'static str {
        \"go-home\"
    }
}
";

    assert_eq!(used(source), NONE);
}
