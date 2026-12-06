use toolbox_catalog::SectionId;
use toolbox_cli::output::{Mark, Row};
use toolbox_plan::{
    EntryId, HomeDirectory, LocaleName, PackageName, ShellPath, Toggle, UnitName, UnitScope,
    UserName,
};
use toolbox_state::services::{ActiveState, FileState};

use super::super::{KernelRow, LocaleRow, ServiceRow, ToggleRow, UserRow};
use super::{kernels, locales, services, toggles, typed_unit, unescaped, users};

/// The autostart unit of `services list --user` in the Garuda VM, as
/// systemd names it.
const ESCAPED: &str = r"app-garuda\x2dsystem\x2dmaintenance@autostart.service";

fn service(name: &str, active: &'static str, at_boot: bool) -> ServiceRow {
    ServiceRow {
        name: UnitName::new(name).unwrap(),
        active: ActiveState::parse(active),
        state: "running".to_owned(),
        at_boot,
        file_state: if at_boot {
            FileState::Enabled
        } else {
            FileState::Disabled
        },
        description: None,
    }
}

#[test]
fn services_are_marked_by_their_state_and_counted() {
    let rows = [
        service("a.service", "active", true),
        service("b.service", "inactive", true),
        service("c.service", "failed", false),
        service("d.service", "activating", false),
    ];

    let listing = services(&rows.iter().collect::<Vec<_>>(), UnitScope::System);

    assert_eq!(listing.title, "Services");
    assert_eq!(listing.head, [""; 0]);
    assert_eq!(listing.summary.as_deref(), Some("4, 1 running, 1 failed"));
    assert_eq!(
        listing.rows,
        [
            Row::new(Mark::On, ["a.service", "running", "at boot"]),
            Row::new(Mark::Off, ["b.service", "stopped", "at boot"]),
            Row::new(Mark::Problem, ["c.service", "failed", ""]),
            Row::new(Mark::Blank, ["d.service", "activating", ""]),
        ]
    );
    assert_eq!(
        listing.hint.as_deref(),
        Some("garuda-toolbox services start <name>")
    );
}

#[test]
fn a_user_service_hint_keeps_user() {
    let rows = [service("a.service", "inactive", false)];
    let listing = services(&rows.iter().collect::<Vec<_>>(), UnitScope::User);

    assert_eq!(listing.summary.as_deref(), Some("1, 0 running"));
    assert_eq!(
        listing.hint.as_deref(),
        Some("garuda-toolbox services start --user <name>")
    );
}

fn toggle(id: &str, state: Option<Toggle>) -> ToggleRow {
    ToggleRow {
        page: "components",
        section: SectionId::new("containers").unwrap(),
        id: EntryId::new(id).unwrap(),
        name: id.to_uppercase(),
        state,
        available: true,
    }
}

#[test]
fn toggles_are_marked_and_say_on_off_or_unknown() {
    let rows = [
        toggle("a", Some(Toggle::On)),
        toggle("b", Some(Toggle::Off)),
        toggle("c", None),
    ];

    let listing = toggles(
        &rows.iter().collect::<Vec<_>>(),
        "Switches",
        "garuda-toolbox toggle on <id>",
    );

    assert_eq!(listing.summary.as_deref(), Some("3, 1 on, 1 unknown"));
    assert_eq!(
        listing.rows,
        [
            Row::new(Mark::On, ["a", "on", "A"]),
            Row::new(Mark::Off, ["b", "off", "B"]),
            Row::new(Mark::Unknown, ["c", "unknown", "C"]),
        ]
    );
    assert_eq!(
        listing.hint.as_deref(),
        Some("garuda-toolbox toggle on <id>")
    );
}

fn kernel(name: &str, installed: bool, running: bool) -> KernelRow {
    KernelRow {
        name: PackageName::new(name).unwrap(),
        version: "6.1".to_owned(),
        installed,
        running,
        default: Some(false),
        headers: false,
    }
}

#[test]
fn kernels_say_which_runs_and_which_are_installed() {
    let rows = [
        kernel("linux", true, true),
        kernel("linux-lts", true, false),
        kernel("linux-zen", false, false),
    ];

    let listing = kernels(&rows.iter().collect::<Vec<_>>());

    assert_eq!(
        listing.summary.as_deref(),
        Some("3, 2 installed, 1 running")
    );
    assert_eq!(
        listing.rows,
        [
            Row::new(Mark::On, ["linux", "6.1", "running", ""]),
            Row::new(Mark::On, ["linux-lts", "6.1", "installed", ""]),
            Row::new(Mark::Off, ["linux-zen", "6.1", "", ""]),
        ]
    );
}

#[test]
fn the_default_kernel_has_a_column_of_its_own() {
    let mut lts = kernel("linux-lts", true, false);
    lts.default = Some(true);

    let rows = [kernel("linux", true, true), lts];
    let listing = kernels(&rows.iter().collect::<Vec<_>>());

    assert_eq!(
        listing.rows.last(),
        Some(&Row::new(
            Mark::On,
            ["linux-lts", "6.1", "installed", "default"]
        ))
    );
}

#[test]
fn locales_mark_the_enabled_ones_and_name_the_system_one() {
    let row = |locale: &str, enabled, system| LocaleRow {
        locale: LocaleName::new(locale).unwrap(),
        charset: "UTF-8".to_owned(),
        name: None,
        enabled,
        system,
    };

    let rows = [
        row("en_US.UTF-8", true, true),
        row("de_DE.UTF-8", true, false),
        row("fr_FR.UTF-8", false, false),
    ];

    let listing = locales(&rows.iter().collect::<Vec<_>>());

    assert_eq!(listing.summary.as_deref(), Some("3, 2 enabled"));
    assert_eq!(
        listing.rows,
        [
            Row::new(Mark::On, ["en_US.UTF-8", "UTF-8", "system"]),
            Row::new(Mark::On, ["de_DE.UTF-8", "UTF-8", "enabled"]),
            Row::new(Mark::Off, ["fr_FR.UTF-8", "UTF-8", ""]),
        ]
    );
}

#[test]
fn hidden_accounts_are_counted_and_all_is_hinted() {
    let ada = UserRow {
        name: UserName::new("ada").unwrap(),
        uid: 1000,
        full_name: Some(toolbox_text::plain("Ada")),
        home: Ok(HomeDirectory::new("/home/ada").unwrap()),
        shell: Ok(ShellPath::new("/bin/fish").unwrap()),
    };

    let listing = users(&[&ada], 31);

    assert_eq!(listing.head, ["USER", "NAME", "SHELL"]);
    assert_eq!(
        listing.summary.as_deref(),
        Some("1, 31 system accounts hidden")
    );
    assert_eq!(
        listing.rows,
        [Row::new(Mark::Blank, ["ada", "Ada", "/bin/fish"])]
    );
    assert!(listing.hint.unwrap().contains("--all"));

    let every = users(&[&ada], 0);
    assert_eq!(every.summary.as_deref(), Some("1"));
    assert!(every.hint.is_none());
}

#[test]
fn a_service_name_reads_unescaped_in_text() {
    let rows = [service(ESCAPED, "inactive", false)];

    let listing = services(&rows.iter().collect::<Vec<_>>(), UnitScope::User);

    assert_eq!(
        listing.rows[0].cells[0],
        "app-garuda-system-maintenance@autostart.service"
    );
}

#[test]
fn only_a_whole_hex_escape_is_unescaped() {
    assert_eq!(unescaped("plain.service"), "plain.service");
    assert_eq!(unescaped(r"a\x20b\x2"), r"a b\x2");
    assert_eq!(unescaped(r"a\xzz.service"), r"a\xzz.service");
}

/// Scripts pass the name back, so JSON keeps systemd's.
#[test]
fn json_keeps_the_escaped_name() {
    let row = service(ESCAPED, "inactive", false);

    assert_eq!(serde_json::to_value(&row).unwrap()["id"], ESCAPED);
}

#[test]
fn the_name_the_text_shows_finds_its_unit() {
    let escaped = UnitName::new(ESCAPED).unwrap();
    let other = UnitName::new("app-garuda-system-maintenance@other.service").unwrap();
    let shown = UnitName::new("app-garuda-system-maintenance@autostart.service").unwrap();

    assert_eq!(typed_unit(&shown, [&other, &escaped]), Ok(&escaped));
    assert_eq!(typed_unit(&escaped, [&escaped]), Ok(&escaped));
    assert_eq!(
        typed_unit(&other, [&escaped]),
        Ok(&other),
        "an unknown name stays"
    );
}

/// Two units read the same once unescaped, so the name typed picks none
/// and the refusal names both as systemd writes them.
#[test]
fn a_name_two_units_show_alike_is_refused_with_both() {
    let escaped = UnitName::new(ESCAPED).unwrap();
    let half = UnitName::new(r"app-garuda\x2dsystem-maintenance@autostart.service").unwrap();
    let shown = UnitName::new("app-garuda-system-maintenance@autostart.service").unwrap();

    let refused = typed_unit(&shown, [&escaped, &half]).unwrap_err();

    assert_eq!(refused.exit(), toolbox_cli::Exit::Unavailable);
    assert_eq!(
        refused.message(),
        concat!(
            "`app-garuda-system-maintenance@autostart.service` names 2 units: ",
            r"`app-garuda\x2dsystem\x2dmaintenance@autostart.service`, ",
            r"`app-garuda\x2dsystem-maintenance@autostart.service`",
            "\ntype one of them as it is written here"
        )
    );
}
