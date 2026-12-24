use super::{count_at, lines};

const RULE: &str = "unbounded-channel";

#[test]
fn a_channel_without_a_bound_is_reported() {
    for text in [
        "use tokio::sync::mpsc::unbounded_channel;\nfn f() { let pair = unbounded_channel(); }\n",
        "use tokio::sync::{mpsc, watch};\nfn f() { let pair = mpsc::unbounded_channel::<u8>(); }\n",
        "\nfn f() { let pair = tokio::sync::mpsc::unbounded_channel(); }\n",
        "\nfn f() { let pair = crossbeam_channel::unbounded(); }\n",
        "use crossbeam_channel::{self as channel};\nfn f() { let pair = channel::unbounded(); }\n",
        "use std::sync::mpsc::{self, Receiver};\nfn f() { let pair = mpsc::channel(); }\n",
        "use std::sync::mpsc::{Sender, channel};\nfn f() { let pair = channel::<u8>(); }\n",
    ] {
        assert_eq!(lines(RULE, text), [2], "{text}");
    }
}

#[test]
fn a_bounded_channel_and_another_function_of_the_name_pass() {
    for text in [
        "use tokio::sync::mpsc;\nfn f() { let pair = mpsc::channel(8); }\n",
        "fn f() { let pair = crossbeam_channel::bounded(1); }\n",
        "use std::sync::mpsc;\nfn f() { let pair = mpsc::sync_channel(1); }\n",
        "use crate::ranges::unbounded;\nfn f() { let range = unbounded(); }\n",
        "fn f() { let range = unbounded(); }\n",
    ] {
        assert_eq!(lines(RULE, text), [0; 0], "{text}");
    }
}

#[test]
fn an_allowed_line_and_test_code_pass() {
    let allowed = "fn f() {\n// toolbox-lint: allow(unbounded-channel) one answer per click\nlet pair = crossbeam_channel::unbounded();\n}\n";
    assert_eq!(lines(RULE, allowed), [0; 0]);

    let text = "fn f() { let pair = crossbeam_channel::unbounded(); }\n";
    assert_eq!(
        count_at(RULE, "app/gui/tests/integration/toasts.rs", text),
        0
    );
}
