use toolbox_catalog::SectionId;
use toolbox_cli::output::{Mark, Row};
use toolbox_plan::{
    EntryId, GroupName, HomeDirectory, LocaleName, PackageName, ShellPath, Toggle, UnitName,
    UnitScope, UserName,
};
use toolbox_state::services::{ActiveState, FileState};

use super::super::{GroupRow, KernelRow, LocaleRow, ServiceRow, ToggleRow, UserRow};
use super::{
    APPS, SETUP, SWITCHES, groups, kernels, locales, services, toggles, typed_unit, unescaped,
    users,
};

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
fn a_user_service_starts_at_login_and_its_hint_keeps_user() {
    let rows = [service("a.service", "inactive", true)];
    let listing = services(&rows.iter().collect::<Vec<_>>(), UnitScope::User);

    assert_eq!(listing.summary.as_deref(), Some("1, 0 running"));
    assert_eq!(listing.rows[0].cells[2], "at login");
    assert_eq!(
        listing.hint.as_deref(),
        Some("garuda-toolbox services start --user <name>")
    );
}

/// A masked unit does not start, as `services list --masked` shows them.
#[test]
fn a_list_of_masked_units_hints_at_unmask() {
    let masked = ServiceRow {
        file_state: FileState::Masked,
        ..service("cups.service", "inactive", false)
    };

    let listing = services(&[&masked], UnitScope::System);

    assert_eq!(
        listing.hint.as_deref(),
        Some("garuda-toolbox services unmask <name>")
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

    let listing = toggles(&rows.iter().collect::<Vec<_>>(), &SWITCHES);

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

#[test]
fn apps_count_what_is_installed_and_setup_hints_its_apply() {
    let rows = [toggle("a", Some(Toggle::On)), toggle("b", None)];
    let rows: Vec<&ToggleRow> = rows.iter().collect();

    let apps = toggles(&rows, &APPS);
    let setup = toggles(&rows, &SETUP);

    assert_eq!(apps.title, "Apps");
    assert_eq!(apps.summary.as_deref(), Some("2, 1 installed, 1 unknown"));
    assert_eq!(setup.title, "Setup Assistant");
    assert_eq!(
        setup.hint.as_deref(),
        Some("garuda-toolbox setup apply <id>...")
    );
}

fn kernel(name: &str) -> KernelRow {
    KernelRow {
        name: PackageName::new(name).unwrap(),
        version: "6.1".to_owned(),
        installed: false,
        running: false,
        default: Some(false),
        headers: false,
    }
}

#[test]
fn kernels_say_which_runs_and_which_are_installed() {
    let rows = [
        KernelRow {
            installed: true,
            running: true,
            ..kernel("linux")
        },
        KernelRow {
            installed: true,
            ..kernel("linux-lts")
        },
        kernel("linux-zen"),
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
    let lts = KernelRow {
        installed: true,
        default: Some(true),
        ..kernel("linux-lts")
    };

    let rows = [
        KernelRow {
            installed: true,
            running: true,
            ..kernel("linux")
        },
        lts,
    ];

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
    assert_eq!(
        every.hint.as_deref(),
        Some("garuda-toolbox users edit <user>")
    );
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
    assert_eq!(unescaped(r"a\x2db\x2.service"), r"a-b\x2.service");
    assert_eq!(unescaped(r"a\xzz.service"), r"a\xzz.service");
}

#[test]
fn a_name_the_commands_would_refuse_unescaped_stays_as_written() {
    assert_eq!(
        unescaped(r"gx2-esc\x20space\x2ddash.service"),
        r"gx2-esc\x20space\x2ddash.service"
    );
}

/// systemd names a mount unit after a label, which may hold any byte.
#[test]
fn a_name_that_unescapes_to_a_hidden_character_stays_as_written() {
    assert_eq!(unescaped(r"a\x1b[2J.mount"), r"a\x1b[2J.mount");
    assert_eq!(
        unescaped(r"a\xe2\x80\xae\x2db.mount"),
        r"a\xe2\x80\xae\x2db.mount"
    );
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

#[test]
fn groups_hint_at_adding_one() {
    let row = GroupRow {
        name: GroupName::new("media").unwrap(),
        gid: 1001,
        members: Vec::new(),
        system: false,
    };

    assert_eq!(
        groups(&[&row]).hint.as_deref(),
        Some("garuda-toolbox groups add <group>")
    );
}
