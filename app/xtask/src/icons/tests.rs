use std::collections::BTreeSet;
use std::fs;

use toolbox_catalog::{ConfigFileCatalog, ToggleCatalog};

use super::{check, config_names, theme_names, toggle_names};

#[test]
fn section_icons_and_entry_glyphs_are_theme_names_in_any_toml_form() {
    let text = "[[section]]\nid = \"common\"\ntitle = \"Common\"\nicon = 'configure'\n\n\
        [[section.entry]]\nid = \"a\"\ntitle = \"A\"\ndescription = \"An entry.\"\n\
        check = { package = \"a\" }\nicon = \"itch.svg\"\n\n\
        [[section.entry]]\nid = \"b\"\ntitle = \"B\"\ndescription = \"An entry.\"\n\
        check = { package = \"b\" }\n  glyph = \"printer\"\n";

    let catalog = ToggleCatalog::parse(text, "settings.toml").expect("valid catalog");

    assert_eq!(toggle_names(&catalog), ["configure", "printer"]);
}

#[test]
fn a_config_file_section_icon_is_a_theme_name() {
    let text = "[[section]]\nid = \"audio\"\ntitle = \"Audio\"\nicon = \"audio-volume-high\"\n\n\
        [[section.entry]]\nid = \"a\"\nname = \"A\"\npath = \"~/.config/a.conf\"\n\
        description = \"A file.\"\n";

    let catalog = ConfigFileCatalog::parse(text, "config-files.toml").expect("valid catalog");

    assert_eq!(config_names(&catalog), ["audio-volume-high"]);
}

#[test]
fn the_theme_lists_every_icon_file_and_link_by_name() {
    let dir = tempfile::tempdir().expect("temporary folder");
    let actions = dir.path().join("actions/22");

    fs::create_dir_all(&actions).expect("icon folder");
    fs::write(actions.join("go-home.svg"), "").expect("icon");
    fs::write(actions.join("index.theme"), "").expect("other file");
    std::os::unix::fs::symlink("go-home.svg", actions.join("user-home.svg")).expect("link");

    assert_eq!(
        theme_names(dir.path()).expect("readable theme"),
        BTreeSet::from(["go-home".to_owned(), "user-home".to_owned()])
    );
}

#[test]
fn a_name_the_theme_lacks_is_reported_with_its_place() {
    let theme = BTreeSet::from(["go-home".to_owned()]);
    let used = vec![
        ("components.toml".to_owned(), "go-home".to_owned()),
        (
            "gaming.toml".to_owned(),
            "view-app-grid-symbolic".to_owned(),
        ),
    ];

    assert_eq!(
        check(&used, &theme),
        ["gaming.toml: `view-app-grid-symbolic` is not in the Breeze icon theme"]
    );
}

#[test]
fn a_folder_that_cannot_be_read_is_an_error_not_an_empty_list() {
    let dir = tempfile::tempdir().expect("temporary folder");

    theme_names(&dir.path().join("missing")).unwrap_err();
}
