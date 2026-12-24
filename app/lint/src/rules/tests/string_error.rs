use super::{count_at, lines};

const RULE: &str = "string-error";

#[test]
fn a_string_error_is_reported_wherever_the_type_stands() {
    for text in [
        "fn f() -> Result<(), String> {}\n",
        "fn f() -> core::result::Result<u8, std::string::String> {}\n",
        "fn f() -> Option<Result<Vec<u8>, String>> {}\n",
        "fn f<F: Fn(&str) -> Result<(), String>>(work: F) {}\n",
        "struct Job {\nwork: Box<dyn Fn() -> Result<(), String>>,\n}\n",
        "fn f() {\nlet all = items.collect::<Result<Vec<_>, String>>();\n}\n",
    ] {
        assert_eq!(lines(RULE, text).len(), 1, "{text}");
    }
}

#[test]
fn a_string_that_is_no_error_passes() {
    for text in [
        "fn f() -> Result<String, Refused> {}\n",
        "fn f() -> io::Result<String> {}\n",
        "fn f() -> Result<(), Box<String>> {}\n",
        "fn f() -> BTreeMap<String, String> {}\n",
        "fn f() -> Result<Result<String, Refused>, Failed> {}\n",
    ] {
        assert_eq!(lines(RULE, text), [0; 0], "{text}");
    }
}

#[test]
fn code_of_tests_and_an_allowed_line_pass() {
    let text = "pub fn f() -> Result<(), String> {}\n";
    for path in [
        "crates/x/src/tests.rs",
        "crates/x/src/testing.rs",
        "crates/x/src/testing/fake.rs",
        "crates/x/src/test_support.rs",
    ] {
        assert_eq!(count_at(RULE, path, text), 0, "{path}");
    }

    let allowed = format!("// toolbox-lint: allow(string-error) clap takes text\n{text}");
    assert_eq!(lines(RULE, &allowed), [0; 0]);
}

#[test]
fn an_item_only_a_test_build_compiles_passes() {
    for cfg in [
        "test",
        "feature = \"testing\"",
        "any(test, feature = \"testing\")",
        "any(feature = \"selftest\", feature = \"testing\")",
    ] {
        let text = format!(
            "#[cfg({cfg})]\n#[derive(Debug)]\n/// A fake.\nstruct A {{\nlast: Result<(), String>,\n}}\n"
        );

        assert_eq!(lines(RULE, &text), [0; 0], "{cfg}");
    }

    for cfg in ["not(test)", "any(test, unix)", "feature = \"client\""] {
        let text = format!("#[cfg({cfg})]\nfn f() -> Result<(), String> {{}}\n");
        assert_eq!(lines(RULE, &text), [2], "{cfg}");
    }
}
