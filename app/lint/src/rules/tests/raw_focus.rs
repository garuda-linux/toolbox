use super::count_at;

const RULE: &str = "raw-focus";

#[test]
fn a_focus_that_does_not_say_what_led_to_it_is_reported() {
    for call in [
        "response.request_focus();",
        "ctx.memory_mut(|memory| memory.request_focus(id));",
    ] {
        let text = format!("fn f() {{ {call} }}\n");
        for (path, count) in [
            ("app/gui/src/shell/palette.rs", 1),
            ("app/gui/src/shell/palette/tests.rs", 0),
            ("crates/gui-kit/src/widgets/focus.rs", 0),
        ] {
            assert_eq!(count_at(RULE, path, &text), count, "{path}: {call}");
        }
    }
}

#[test]
fn the_helpers_of_the_kit_pass() {
    for call in [
        "focus_as_keyboard(ctx, response.id);",
        "pass_focus(ctx, response.id);",
        "request_search_focus(ctx);",
        "response.has_focus();",
    ] {
        let text = format!("fn f() {{ {call} }}\n");
        assert_eq!(
            count_at(RULE, "app/gui/src/shell/palette.rs", &text),
            0,
            "{call}"
        );
    }
}
