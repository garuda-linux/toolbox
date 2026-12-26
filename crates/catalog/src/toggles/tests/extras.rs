use std::path::Path;

use toolbox_plan::{PackageName, UnitName, WebUrl};

use super::{SECTION, entry, problem_of};
use crate::{CatalogError, RuleError, ToggleCatalog, entry_url};

fn gamemode(extra: &str) -> String {
    format!(
        "{SECTION}{}{extra}",
        entry("gamemode", "{ package = \"gamemode\" }", "")
    )
}

#[test]
fn also_lists_packages_that_come_with_the_entry() {
    let text = gamemode("also = [{ package = \"lib32-gamemode\" }]\n");
    let catalog = ToggleCatalog::parse(&text, "test.toml").unwrap();

    assert_eq!(
        catalog.entry(&crate::id("gamemode")).unwrap().also(),
        [PackageName::new("lib32-gamemode").unwrap()]
    );
}

#[test]
fn without_also_nothing_comes_along() {
    let catalog = ToggleCatalog::parse(&gamemode(""), "test.toml").unwrap();
    let entry = catalog.entry(&crate::id("gamemode")).unwrap();

    assert_eq!(entry.also(), []);
    assert_eq!(entry.icon(), None);
    assert_eq!(entry.glyph(), None);
}

#[test]
fn also_needs_a_package_check_and_new_valid_packages() {
    let on_a_service = format!(
        "{SECTION}{}also = [{{ package = \"b\" }}]\n",
        entry("a", "{ service = \"a.service\" }", "")
    );

    assert_eq!(problem_of(&on_a_service).2, RuleError::AlsoWithoutPackage);
    assert_eq!(problem_of(&gamemode("also = []\n")).2, RuleError::EmptyAlso);
    assert_eq!(
        problem_of(&gamemode("also = [{ package = \"gamemode\" }]\n")).2,
        RuleError::AlsoRepeats("gamemode".to_owned())
    );
    assert_eq!(
        problem_of(&gamemode(
            "also = [{ package = \"lib32-gamemode\" }, { package = \"lib32-gamemode\" }]\n"
        ))
        .2,
        RuleError::AlsoRepeats("lib32-gamemode".to_owned())
    );
    assert_eq!(
        problem_of(&gamemode("also = [{ package = \"-rf\" }]\n")).2,
        RuleError::BadName(PackageName::new("-rf").unwrap_err())
    );
}

#[test]
fn also_takes_tables_of_a_known_kind_only() {
    for also in [
        "also = [{ group = \"wheel\" }]\n",
        "also = [\"lib32-gamemode\"]\n",
    ] {
        assert!(
            matches!(
                ToggleCatalog::parse(&gamemode(also), "test.toml"),
                Err(CatalogError::Syntax {
                    source_name: _,
                    error: _
                })
            ),
            "{also}"
        );
    }
}

#[test]
fn also_lists_units_of_the_system_and_of_the_user() {
    let text = gamemode(
        "also = [{ package = \"lib32-gamemode\" }, { service = \"podman.socket\" }, { user-service = \"podman.socket\" }]\n",
    );

    let catalog = ToggleCatalog::parse(&text, "test.toml").unwrap();
    let entry = catalog.entry(&crate::id("gamemode")).unwrap();
    let socket = UnitName::new("podman.socket").unwrap();

    assert_eq!(entry.also().len(), 1);
    assert_eq!(entry.also_units(), core::slice::from_ref(&socket));
    assert_eq!(entry.also_user_units(), [socket]);
}

#[test]
fn also_units_are_valid_and_named_once_per_scope() {
    assert_eq!(
        problem_of(&gamemode("also = [{ service = \"libvirtd\" }]\n")).2,
        RuleError::BadName(UnitName::new("libvirtd").unwrap_err())
    );
    assert_eq!(
        problem_of(&gamemode(
            "also = [{ service = \"a.service\" }, { service = \"a.service\" }]\n"
        ))
        .2,
        RuleError::AlsoRepeats("a.service".to_owned())
    );
}

fn office(fresh: &str, still: &str) -> String {
    format!(
        "{SECTION}{}{fresh}{}{still}",
        entry("fresh", "{ package = \"libreoffice-fresh\" }", ""),
        entry("still", "{ package = \"libreoffice-still\" }", "")
    )
}

#[test]
fn conflicts_names_the_entries_turned_off() {
    let text = office("conflicts = [\"still\"]\n", "");
    let catalog = ToggleCatalog::parse(&text, "test.toml").unwrap();

    assert_eq!(
        catalog.entry(&crate::id("fresh")).unwrap().conflicts(),
        [crate::id("still")]
    );
    let none: [toolbox_plan::EntryId; 0] = [];
    assert_eq!(
        catalog.entry(&crate::id("still")).unwrap().conflicts(),
        none
    );
}

#[test]
fn conflicts_needs_other_entries_of_the_file_each_once() {
    assert_eq!(
        problem_of(&office("conflicts = []\n", "")),
        (
            "test.toml".to_owned(),
            "fresh".to_owned(),
            RuleError::EmptyConflicts
        )
    );
    assert_eq!(
        problem_of(&office("conflicts = [\"fresh\"]\n", "")).2,
        RuleError::ConflictsItself
    );
    assert_eq!(
        problem_of(&office("", "conflicts = [\"gone\"]\n")).2,
        RuleError::UnknownConflict("gone".to_owned())
    );
    assert_eq!(
        problem_of(&office("conflicts = [\"still\", \"still\"]\n", "")).2,
        RuleError::ConflictRepeats("still".to_owned())
    );
}

#[test]
fn an_icon_is_a_plain_file_name() {
    let catalog =
        ToggleCatalog::parse(&gamemode("icon = \"Game_mode-2.png\"\n"), "test.toml").unwrap();

    assert_eq!(
        catalog.entry(&crate::id("gamemode")).unwrap().icon(),
        Some("Game_mode-2.png")
    );

    for icon in ["", "../steam.png", "icons/steam.png", ".hidden", "a b.png"] {
        assert_eq!(
            problem_of(&gamemode(&format!("icon = \"{icon}\"\n"))).2,
            RuleError::BadIcon(icon.to_owned())
        );
    }
}

#[test]
fn a_glyph_is_a_freedesktop_icon_name() {
    let catalog =
        ToggleCatalog::parse(&gamemode("glyph = \"audio-volume-high\"\n"), "test.toml").unwrap();

    assert_eq!(
        catalog.entry(&crate::id("gamemode")).unwrap().glyph(),
        Some("audio-volume-high")
    );

    for glyph in ["", "steam.png", "Audio", "a b", "-a", "a-", "../a"] {
        assert_eq!(
            problem_of(&gamemode(&format!("glyph = \"{glyph}\"\n"))).2,
            RuleError::BadGlyph(glyph.to_owned())
        );
    }
}

#[test]
fn the_icon_folder_is_named_after_the_catalog_file() {
    assert_eq!(
        ToggleCatalog::icon_dir(Path::new("/usr/share/x/catalog"), "gaming.toml"),
        Path::new("/usr/share/x/catalog/icons/gaming")
    );
}

#[test]
fn a_url_is_a_plain_https_link() {
    for url in [
        "https://github.com/FeralInteractive/gamemode",
        "https://play0ad.com/",
        "https://example.org:8443/a?b=c#d",
        "https://example.org",
    ] {
        let catalog =
            ToggleCatalog::parse(&gamemode(&format!("url = \"{url}\"\n")), "test.toml").unwrap();

        assert_eq!(
            catalog.entry(&crate::id("gamemode")).unwrap().url(),
            WebUrl::new(url).ok().as_ref()
        );
    }

    assert_eq!(
        ToggleCatalog::parse(&gamemode(""), "test.toml")
            .unwrap()
            .entry(&crate::id("gamemode"))
            .unwrap()
            .url(),
        None
    );
}

#[test]
fn a_url_without_https_or_host_or_with_blanks_is_refused() {
    let long = format!("https://example.org/{}", "a".repeat(2048));

    for url in [
        "",
        "http://example.org",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "https://",
        "https:///path",
        "https://user@example.org",
        "https://-example.org",
        "https://example.org:80a",
        "https://example.org/a b",
        "https://example.org/\\u0007",
        "https://example.org https://other.org",
        long.as_str(),
    ] {
        let (source_name, id, problem) = problem_of(&gamemode(&format!("url = \"{url}\"\n")));
        let shown = url.replace("\\u0007", "\u{7}");

        assert_eq!(source_name, "test.toml");
        assert_eq!(id, "gamemode");
        assert_eq!(problem, RuleError::BadUrl(shown), "{url}");
    }
}

#[test]
fn a_host_is_ascii_with_a_port_up_to_65535() {
    assert!(entry_url("https://example.org:65535/").is_some());

    for url in [
        // A Cyrillic а in place of the Latin a.
        "https://\u{430}pple.com/",
        // Fullwidth digits.
        "https://example.org:\u{ff18}\u{ff10}/",
        "https://\u{ff11}\u{ff12}\u{ff17}.0.0.1/",
        "https://example.org:65536/",
        "https://example.org:080808/",
        "https://example..org/",
        "https://example.org./",
    ] {
        assert!(entry_url(url).is_none(), "{url}");
    }
}

#[test]
fn conflicts_names_no_entry_the_entry_needs() {
    let text = office(
        "requires = { all = [\"still\"] }\nconflicts = [\"still\"]\n",
        "",
    );

    assert_eq!(
        problem_of(&text),
        (
            "test.toml".to_owned(),
            "fresh".to_owned(),
            RuleError::ConflictsRequirement("still".to_owned())
        )
    );
}

/// The length cap refuses zero padding past five digits, which `u16` would
/// read as a port that is valid.
#[test]
fn a_port_is_at_most_five_digits_so_padding_is_refused() {
    assert!(entry_url("https://example.org:00080/").is_some());
    assert!(entry_url("https://example.org:000080/").is_none());
}
