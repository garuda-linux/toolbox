use super::count_at;

const RULE: &str = "error-as-text";
const COMMAND: &str = "crates/cli/src/args/tweaks.rs";

#[test]
fn an_error_turned_into_text_is_reported() {
    for call in [
        "read().map_err(|error| error.to_string())",
        "read().map_err(|error| format!(\"{path}: {error}\"))",
        "read().map_err(|_unknown| { format!(\"no value is called {name}\") })",
        "read().map_err(|error| String::from(\"no value\"))",
        "read().map_err(ToString::to_string)",
    ] {
        let text = format!("fn f() {{ {call}?; }}\n");
        assert_eq!(count_at(RULE, COMMAND, &text), 1, "{call}");
    }
}

#[test]
fn text_inside_a_typed_error_passes() {
    for call in [
        "read().map_err(|error| Refused::Unavailable(error.to_string()))",
        "read().map_err(|error| Failed { what: format!(\"{path}\"), error })",
        "read().map_err(ReadError::Io)",
        "read().map_err(|error| unread.push(error.to_string()))",
        "read().map(|value| value.to_string())",
    ] {
        let text = format!("fn f() {{ {call}?; }}\n");
        assert_eq!(count_at(RULE, COMMAND, &text), 0, "{call}");
    }
}
