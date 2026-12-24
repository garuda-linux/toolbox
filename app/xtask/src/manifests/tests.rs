use std::collections::BTreeSet;
use std::fs;
use std::process::Command;

use super::{check, folders, root};

/// The lines of the problems in `text`.
fn lines(text: &str) -> Vec<String> {
    check(text)
        .unwrap()
        .iter()
        .map(|problem| problem.split(':').next().unwrap().to_owned())
        .collect()
}

#[test]
fn a_workspace_entry_with_its_default_features_is_reported() {
    for entry in [
        "log = \"0.4\"",
        "log = { version = \"0.4\", features = [\"std\"] }",
        "log = { version = \"0.4\", default-features = true }",
        "log.version = \"0.4\"",
    ] {
        let text = format!("[workspace.dependencies]\n{entry}\n");
        assert_eq!(lines(&text), ["2"], "{entry}");
    }
}

#[test]
fn a_workspace_entry_without_them_and_a_crate_of_the_workspace_pass() {
    let text = "[workspace.dependencies]\n\
        log = { version = \"0.4\", default-features = false }\n\
        toolbox-log = { path = \"crates/log\" }\n";

    assert_eq!(lines(text), [""; 0]);
}

#[test]
fn a_reason_for_the_default_features_stands_right_above_the_entry() {
    let reason = "# `default-features`: the window draws with its own fonts.\n";
    let entry = "egui = \"0.38\"\n";

    for (comment, reported) in [
        (reason.to_owned(), false),
        (format!("{reason}# The version eframe links.\n"), false),
        (format!("{reason}\n"), true),
        (format!("{reason}log = {{ path = \"log\" }}\n"), true),
        ("# The version eframe links.\n".to_owned(), true),
        ("# `default-features`:\n".to_owned(), true),
    ] {
        let text = format!("[workspace.dependencies]\n{comment}{entry}");
        assert_eq!(!lines(&text).is_empty(), reported, "{comment}");
    }
}

#[test]
fn a_member_takes_every_dependency_from_the_workspace() {
    let text = "[dependencies]\n\
        log.workspace = true\n\
        serde = \"1\"\n\
        [dev-dependencies]\n\
        tokio = { workspace = true, features = [\"macros\"] }\n\
        tempfile = { version = \"3\", default-features = false }\n\
        [target.'cfg(unix)'.dependencies]\n\
        libc = { path = \"../libc\" }\n\
        [build-dependencies.cc]\n\
        version = \"1\"\n";

    assert_eq!(lines(text), ["3", "6", "8", "9"]);
}

#[test]
fn a_crate_the_standard_library_replaced_is_reported_under_any_name() {
    let shared = "[workspace.dependencies]\n\
        once_cell = { version = \"1\", default-features = false }\n\
        lazy = { package = \"lazy_static\", version = \"1\", default-features = false }\n\
        async-lock = { version = \"3\", default-features = false }\n";

    assert_eq!(lines(shared), ["2", "3"]);
    assert_eq!(
        lines("[dependencies]\nasync-trait.workspace = true\n"),
        ["2"]
    );
}

#[test]
fn a_manifest_that_does_not_parse_is_an_error() {
    check("[dependencies\n").unwrap_err();
}

#[test]
fn the_root_and_every_member_have_a_manifest_to_check() {
    let folders = folders().unwrap();

    for folder in ["", "app/xtask", "crates/plan"] {
        assert!(folders.iter().any(|found| found.as_os_str() == folder));
    }
}

#[test]
fn renovate_leaves_every_crate_of_the_root_helper_to_a_person() {
    let renovate = fs::read_to_string(root().join("renovate.json")).unwrap();
    let renovate: serde_json::Value = serde_json::from_str(&renovate).unwrap();
    let held: BTreeSet<&str> = renovate["packageRules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|rule| rule["matchDatasources"][0] == "crate" && rule["automerge"] == false)
        .flat_map(|rule| rule["matchPackageNames"].as_array().unwrap())
        .map(|name| name.as_str().unwrap())
        .collect();

    // The packages build these members in one run, where Cargo joins the
    // features they ask for, so the helper links more than it does alone.
    let output = Command::new(env!("CARGO"))
        .args(["tree", "--offline", "--locked", "--workspace"])
        .args(["--exclude=toolbox-lint", "--exclude=toolbox-xtask"])
        .args(["--edges=normal,build", "--prefix=none", "--no-dedupe"])
        .current_dir(root())
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let tree = String::from_utf8(output.stdout).unwrap();
    let helper = tree
        .split("\n\n")
        .find(|member| member.starts_with("toolbox-helper "))
        .unwrap();

    let linked: BTreeSet<&str> = helper
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| !name.starts_with("toolbox-"))
        .collect();

    assert_eq!(held, linked);
}
