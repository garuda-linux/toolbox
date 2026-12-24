use clap::error::ErrorKind;

use super::parse;

/// `queue add users edit` parses its words the same way.
#[test]
fn users_edit_without_a_change_names_the_options() {
    let error = parse(&["users", "edit", "ada"]).unwrap_err();
    let text = error.to_string();

    assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);
    for option in [
        "--full-name",
        "--shell",
        "--add-group",
        "--remove-group",
        "--home",
    ] {
        assert!(text.contains(option), "{option} in {text}");
    }

    parse(&["users", "edit", "ada", "--shell", "/usr/bin/fish"]).unwrap();
}
