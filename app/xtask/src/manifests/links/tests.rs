use std::collections::BTreeSet;
use std::path::PathBuf;

use super::{ROWS, check, members};
use crate::manifests::read_all;

/// The problems of crates given as their names and the lines below them.
fn problems(crates: &[(&str, &str)]) -> Vec<String> {
    let shared = "[workspace.dependencies]\nfonts = { package = \"epaint\" }\n";
    let mut manifests = vec![(PathBuf::from("Cargo.toml"), shared.to_owned())];

    manifests.extend(crates.iter().map(|(name, tables)| {
        (
            PathBuf::from(*name),
            format!("[package]\nname = \"{name}\"\n{tables}"),
        )
    }));

    check(&members(&manifests).unwrap())
}

fn links(names: &[&str]) -> String {
    let names = names.join(".workspace = true\n");
    format!("[dependencies]\n{names}.workspace = true\n")
}

#[test]
fn a_link_outside_the_row_of_a_crate_is_reported() {
    for (name, link) in [
        ("toolbox-helper", "toolbox-fs"),
        ("toolbox-fs", "toolbox-text"),
        ("toolbox-fs", "libc"),
        ("toolbox-text", "regex"),
        ("toolbox-cache", "toolbox-plan"),
        ("toolbox-exec", "strum"),
        ("toolbox-news", "ureq"),
        ("toolbox-services", "toolbox-helper"),
    ] {
        let found = problems(&[(name, &links(&[link]))]);

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with(&format!("{name}:4: `{link}` ")),
            "{found:?}"
        );
    }
}

#[test]
fn the_links_a_row_lists_pass() {
    for (name, listed) in [
        ("toolbox-helper", ["toolbox-plan", "toolbox-exec"]),
        ("toolbox-text", ["serde", "strum"]),
        ("toolbox-exec", ["thiserror", "toolbox-plan"]),
        ("toolbox-https", ["ureq", "rustls"]),
        ("toolbox-gui", ["egui", "toolbox-gui-kit"]),
    ] {
        assert_eq!(problems(&[(name, &links(&listed))]), [""; 0], "{name}");
    }
}

#[test]
fn egui_reaches_no_crate_but_the_window_and_its_kit() {
    for link in [
        "egui",
        "eframe",
        "ecolor",
        "emath",
        "fonts",
        "toolbox-gui-kit",
    ] {
        let found = problems(&[("toolbox-commands", &links(&[link]))]);

        assert_eq!(found.len(), 1, "{found:?}");
    }
}

#[test]
fn a_forbidden_crate_is_found_behind_others() {
    let found = problems(&[
        ("toolbox-system", &links(&["toolbox-config"])),
        ("toolbox-config", &links(&["toolbox-cache"])),
        ("toolbox-cache", &links(&["toolbox-https"])),
        ("toolbox-https", ""),
    ]);

    assert_eq!(
        found,
        [
            "toolbox-system:4: `toolbox-config` brings `toolbox-https`, which `toolbox-system` may not link"
        ]
    );
}

#[test]
fn build_and_target_dependencies_count_and_dev_dependencies_do_not() {
    for table in ["build-dependencies", "target.'cfg(unix)'.dependencies"] {
        let tables = format!("[{table}]\nlibc.workspace = true\n");
        assert_eq!(problems(&[("toolbox-fs", &tables)]).len(), 1, "{table}");
    }

    let dev = "[dev-dependencies]\negui.workspace = true\ntoolbox-system.workspace = true\n";
    assert_eq!(problems(&[("toolbox-fs", dev)]), [""; 0]);
}

#[test]
fn a_crate_without_a_row_is_reported() {
    let found = problems(&[("toolbox-new", "")]);

    assert_eq!(found.len(), 1);
    assert!(found[0].starts_with("toolbox-new:1: `toolbox-new` has no link rule"));
}

/// A misspelt name in a row would refuse nothing.
#[test]
fn the_rows_name_the_crates_of_the_workspace() {
    let members = members(&read_all().unwrap()).unwrap();
    let crates: BTreeSet<&str> = members.iter().map(|member| member.name.as_str()).collect();
    let rows: Vec<&str> = ROWS.iter().map(|row| row.name).collect();

    assert_eq!(rows, crates.iter().copied().collect::<Vec<_>>());

    for name in ROWS
        .iter()
        .flat_map(|row| row.never.iter().chain(row.own.unwrap_or_default()))
    {
        assert!(crates.contains(name), "{name}");
    }
}
