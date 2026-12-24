use super::{count_at, lines};

const RULE: &str = "blocking-in-async";

/// The lines reported for `statements` in an async function, the first of
/// them on line 3.
fn in_async(imports: &str, statements: &str) -> Vec<usize> {
    lines(
        RULE,
        &format!("{imports}\nasync fn f() {{\n{statements}\n}}\n"),
    )
}

#[test]
fn blocking_calls_of_std_are_reported() {
    for (imports, call) in [
        ("", "std::fs::read(path);"),
        ("", "::std::thread::sleep(pause);"),
        ("use std::{fs, io};", "fs::read_to_string(path)?;"),
        ("use std::fs as disk;", "disk::remove_file(path)?;"),
        (
            "use std::fs::{self, File};",
            "let file = File::open(path)?;",
        ),
        ("use std::thread::sleep;", "sleep(pause);"),
        (
            "use std::fs::OpenOptions;",
            "OpenOptions::new().append(true).open(path)?;",
        ),
    ] {
        assert_eq!(in_async(imports, call), [3], "{imports} {call}");
    }
}

#[test]
fn a_command_of_std_is_followed_through_locals() {
    let imports = "use std::process::Command;";
    for (statements, line) in [
        ("Command::new(PROGRAM).arg(name).output()?;", 3),
        (
            "let mut command = Command::new(PROGRAM);\ncommand.arg(name);\ncommand.status()?;",
            5,
        ),
        (
            "let mut child = Command::new(PROGRAM).spawn()?;\nchild.wait()?;",
            4,
        ),
        (
            "let command = Command::new(PROGRAM);\nlet command = command.arg(name);\ncommand.output()?;",
            5,
        ),
    ] {
        assert_eq!(in_async(imports, statements), [line], "{statements}");
    }
}

#[test]
fn async_blocks_and_closures_count_as_async() {
    let block = "fn f() {\nruntime.spawn(async move {\nstd::fs::read(path)\n});\n}\n";
    assert_eq!(lines(RULE, block), [3]);

    let closure = "fn f() {\nlet read = async || std::fs::read(path);\n}\n";
    assert_eq!(lines(RULE, closure), [2]);
}

#[test]
fn tokio_and_names_that_only_look_like_std_pass() {
    for (imports, call) in [
        ("use tokio::fs;", "fs::read(path).await;"),
        ("use tokio::fs::File;", "File::open(path).await;"),
        ("use tokio::time::sleep;", "sleep(pause).await;"),
        (
            "use tokio::process::Command;",
            "Command::new(PROGRAM).output().await;",
        ),
        (
            "use tokio::process::Command;",
            "let mut child = Command::new(PROGRAM).spawn()?;\nchild.wait().await;",
        ),
        ("use crate::fs;", "fs::read(path);"),
        ("", "fs::read(path);"),
        ("use std::fs::File;", "let file = File::from(descriptor);"),
        (
            "use std::process::Command;",
            "let command = Command::new(PROGRAM);\nlet command = other();\ncommand.status();",
        ),
        (
            "use std::process::Command;",
            "tokio::process::Command::from(Command::new(PROGRAM)).status().await;",
        ),
    ] {
        assert_eq!(in_async(imports, call), [0; 0], "{imports} {call}");
    }
}

#[test]
fn a_name_bound_to_two_paths_is_left_alone() {
    let text =
        "mod a {\nuse std::fs;\n}\nmod b {\nuse tokio::fs;\nasync fn f() { fs::read(path); }\n}\n";

    assert_eq!(lines(RULE, text), [0; 0]);
}

#[test]
fn blocking_work_on_its_own_thread_and_sync_code_pass() {
    for call in [
        "tokio::task::spawn_blocking(move || std::fs::read(path)).await;",
        "std::thread::Builder::new().spawn(move || std::fs::read(path))?;",
        "fn read() { std::fs::read(path); }",
    ] {
        assert_eq!(in_async("", call), [0; 0], "{call}");
    }

    assert_eq!(lines(RULE, "fn f() { std::fs::read(path); }\n"), [0; 0]);
}

#[test]
fn an_allowed_line_and_test_code_pass() {
    let allowed =
        "// toolbox-lint: allow(blocking-in-async) procfs is in memory\nstd::fs::read(path);";

    assert_eq!(in_async("", allowed), [0; 0]);

    let text = "async fn f() { std::fs::read(path); }\n";
    assert_eq!(count_at(RULE, "crates/x/src/tests.rs", text), 0);
}
