use super::count_at;

const RULE: &str = "io-in-pure-crate";
const PURE: &str = "crates/core/src/features/boot.rs";

#[test]
fn a_module_that_does_io_is_reported_by_path_and_by_import() {
    for text in [
        "fn f() { std::fs::read(path); }\n",
        "fn f(file: &std::fs::File) {}\n",
        "fn f() { let read: Vec<std::fs::File> = ::std::iter::empty().collect(); }\n",
        "use std::fs;\n",
        "use std::fs::*;\n",
        "use std::{collections::BTreeMap, thread};\n",
        "use std::process::{self};\n",
        "use std::process::Command as Program;\n",
        "use std as system;\nfn f() { system::env::var(\"HOME\"); }\n",
        "use std::net::TcpStream;\n",
    ] {
        assert_eq!(count_at(RULE, PURE, text), 1, "{text}");
    }
}

#[test]
fn a_clock_is_reported_where_it_is_read() {
    for text in [
        "use std::time::Instant;\nfn f() { Instant::now(); }\n",
        "use std::time;\nfn f() { time::SystemTime::now(); }\n",
        "fn f() { at.unwrap_or_else(std::time::SystemTime::now); }\n",
    ] {
        assert_eq!(count_at(RULE, PURE, text), 1, "{text}");
    }
}

#[test]
fn values_of_the_same_names_pass() {
    for text in [
        "use toolbox_plan::Command;\nfn f() { Command::new(program); }\n",
        "use std::time::{Duration, SystemTime};\nfn f(at: SystemTime) {}\n",
        "use core::net::IpAddr;\n",
        "use std::path::Path;\n",
        "use crate::process;\nfn f() { process::run(); }\n",
        "use std::fsync::Pool;\n",
        "fn f() { env::name(); }\nmod env {}\n",
        "const DIR: &str = env!(\"CARGO_MANIFEST_DIR\");\n",
    ] {
        assert_eq!(count_at(RULE, PURE, text), 0, "{text}");
    }
}

#[test]
fn every_pure_crate_counts_and_its_tests_do_not() {
    let text = "use std::fs;\n";

    for (path, count) in [
        ("crates/plan/src/lib.rs", 1),
        ("crates/text/src/lib.rs", 1),
        ("crates/state/src/parts.rs", 1),
        ("crates/system/src/files.rs", 0),
        ("crates/core/benches/plan.rs", 0),
        ("crates/core/src/tests.rs", 0),
        ("crates/plan/src/testing.rs", 0),
    ] {
        assert_eq!(count_at(RULE, path, text), count, "{path}");
    }

    let test_only = "#[cfg(test)]\nuse std::fs;\n#[cfg(feature = \"testing\")]\nfn f() { std::fs::read(path); }\n";
    assert_eq!(count_at(RULE, PURE, test_only), 0);
}
