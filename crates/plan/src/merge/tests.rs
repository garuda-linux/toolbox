use super::{
    CopyKind, InvalidMergeCopyError, MergeChoice, MergeCopy, MergeResolve, Resolution,
    backup_files, installed_package, lists_backup,
};
use crate::procedure::Program;
use crate::testing::merge::{PACMAN_FILES, SUDO_FILES};
use crate::{ConfigFilePath, ConfigText, Fingerprint};

fn copy(path: &str) -> MergeCopy {
    MergeCopy::new(path).unwrap()
}

fn choice(resolution: Resolution) -> MergeChoice {
    MergeChoice {
        resolution,
        copy: Fingerprint::of(b"new"),
    }
}

fn old(current: bool) -> Option<Fingerprint> {
    current.then(|| Fingerprint::of(b"old"))
}

fn keep(current: bool) -> Resolution {
    Resolution::KeepCurrent {
        current: old(current),
    }
}

fn take(current: bool) -> Resolution {
    Resolution::TakeCopy {
        current: old(current),
    }
}

fn merged() -> Resolution {
    Resolution::Merged {
        text: ConfigText::new("merged\n").unwrap(),
        current: Fingerprint::of(b"old"),
    }
}

#[test]
fn each_copy_names_its_kind_and_the_file_it_belongs_to() {
    let cases = [
        ("/etc/pacman.conf.pacnew", CopyKind::New),
        ("/etc/pacman.conf.pacsave", CopyKind::Saved),
        ("/etc/pacman.conf.pacsave.2", CopyKind::OlderSave),
        ("/etc/pacman.conf.pacorig", CopyKind::Orig),
    ];

    for (path, kind) in cases {
        let found = copy(path);
        assert_eq!(found.kind(), kind, "{path}");
        assert_eq!(found.original().as_str(), "/etc/pacman.conf", "{path}");
    }
}

#[test]
fn a_path_that_is_no_copy_is_refused() {
    for path in [
        "/etc/pacman.conf",
        "/etc/pacman.conf.pacsave.",
        "/etc/pacman.conf.pacsave.x",
        "/etc/pacman.conf.bak",
    ] {
        assert!(
            matches!(MergeCopy::new(path), Err(InvalidMergeCopyError::NoCopy(_))),
            "{path}"
        );
    }
}

#[test]
fn a_copy_of_a_withheld_file_or_outside_the_config_folders_is_refused() {
    for path in [
        "/etc/shadow.pacnew",
        "/etc/gshadow.pacsave",
        "/usr/lib/os-release.pacnew",
        "/etc/.pacnew",
    ] {
        assert!(
            matches!(MergeCopy::new(path), Err(InvalidMergeCopyError::Path(_))),
            "{path}"
        );
    }
}

#[test]
fn a_copy_travels_as_its_path() {
    let found = copy("/etc/mkinitcpio.conf.pacnew");
    let json = serde_json::to_string(&found).unwrap();

    assert_eq!(json, r#""/etc/mkinitcpio.conf.pacnew""#);
    assert_eq!(serde_json::from_str::<MergeCopy>(&json).unwrap(), found);
    serde_json::from_str::<MergeCopy>(r#""/etc/mkinitcpio.conf""#).unwrap_err();
}

#[test]
fn an_older_save_can_only_be_removed() {
    let older = copy("/etc/locale.gen.pacsave.1");

    assert!(choice(keep(true)).fits(&older));
    assert!(!choice(take(true)).fits(&older));
    assert!(!choice(merged()).fits(&older));
}

#[test]
fn a_merge_needs_the_file_in_use() {
    let new = copy("/etc/locale.gen.pacnew");

    assert!(choice(merged()).fits(&new));
    assert!(choice(take(false)).fits(&new));
}

#[test]
fn decoding_refuses_a_choice_the_copy_does_not_allow() {
    let resolve = MergeResolve {
        copy: copy("/etc/locale.gen.pacsave.1"),
        choice: choice(take(true)),
    };

    let json = serde_json::to_string(&resolve).unwrap();

    serde_json::from_str::<MergeResolve>(&json).unwrap_err();
}

#[test]
fn a_resolve_survives_the_wire() {
    let resolve = MergeResolve {
        copy: copy("/etc/pacman.conf.pacnew"),
        choice: choice(merged()),
    };

    let json = serde_json::to_string(&resolve).unwrap();

    assert_eq!(
        serde_json::from_str::<MergeResolve>(&json).unwrap(),
        resolve
    );
}

#[test]
fn the_console_says_what_happens_to_both_files() {
    let shown = |resolution| {
        MergeResolve {
            copy: copy("/etc/pacman.conf.pacnew"),
            choice: choice(resolution),
        }
        .command()
    };

    assert_eq!(shown(keep(true)), "rm /etc/pacman.conf.pacnew");
    assert_eq!(
        shown(take(false)),
        "mv /etc/pacman.conf.pacnew /etc/pacman.conf"
    );
    assert_eq!(
        shown(take(true)),
        "replace /etc/pacman.conf with /etc/pacman.conf.pacnew, the old one kept as /var/lib/garuda-toolbox/backups/etc/pacman.conf"
    );
    assert_eq!(
        shown(merged()),
        "write /etc/pacman.conf (7 bytes, merged with /etc/pacman.conf.pacnew), the old one kept as /var/lib/garuda-toolbox/backups/etc/pacman.conf, then rm /etc/pacman.conf.pacnew"
    );
}

fn resolve(path: &str, resolution: Resolution) -> MergeResolve {
    MergeResolve {
        copy: copy(path),
        choice: choice(resolution),
    }
}

#[test]
fn only_text_put_in_place_of_a_sudoers_file_is_checked() {
    let cases = [
        ("/etc/sudoers.pacnew", take(true), true),
        ("/etc/sudoers.pacnew", take(false), true),
        ("/etc/sudoers.pacnew", merged(), true),
        ("/etc/sudoers.pacsave", take(true), true),
        ("/etc/sudoers.d/10-x.pacnew", take(true), true),
        ("/etc/sudoers.d/10-x.pacnew", merged(), true),
        ("/etc/sudoers.d/a/b.pacnew", take(true), false),
        ("/etc/sudoers.pacnew", keep(true), false),
        ("/etc/sudoers.d/10-x.pacnew", keep(true), false),
        ("/etc/pacman.conf.pacnew", take(true), false),
        ("/etc/pacman.conf.pacnew", merged(), false),
        ("/etc/sudoers.conf.pacnew", take(true), false),
    ];

    for (path, resolution, checked) in cases {
        let found = resolve(path, resolution.clone()).syntax_check();

        assert_eq!(found.is_some(), checked, "{path} {resolution:?}");
    }
}

#[test]
fn visudo_checks_the_text_on_its_standard_input() {
    let check = resolve("/etc/sudoers.pacnew", take(true))
        .syntax_check()
        .unwrap();

    assert_eq!(check.program(), Program::Visudo);
    assert_eq!(Program::Visudo.path(), "/usr/bin/visudo");
    assert_eq!(check.arguments(), ["-c", "-f", "-"]);
}

#[test]
fn the_console_says_a_sudoers_file_is_checked_first() {
    let shown = |path, resolution| resolve(path, resolution).command();

    assert_eq!(
        shown("/etc/sudoers.pacnew", take(false)),
        "mv /etc/sudoers.pacnew /etc/sudoers, if visudo -c accepts the new text"
    );
    assert_eq!(
        shown("/etc/sudoers.d/10-x.pacnew", take(true)),
        "replace /etc/sudoers.d/10-x with /etc/sudoers.d/10-x.pacnew, the old one kept as /var/lib/garuda-toolbox/backups/etc/sudoers.d/10-x, if visudo -c accepts the new text"
    );
    assert_eq!(
        shown("/etc/sudoers.pacnew", merged()),
        "write /etc/sudoers (7 bytes, merged with /etc/sudoers.pacnew), the old one kept as /var/lib/garuda-toolbox/backups/etc/sudoers, then rm /etc/sudoers.pacnew, if visudo -c accepts the new text"
    );
    assert_eq!(
        shown("/etc/sudoers.pacnew", keep(true)),
        "rm /etc/sudoers.pacnew"
    );
}

#[test]
fn the_backup_files_of_a_package_come_from_its_backup_part() {
    let found: Vec<&str> = backup_files(PACMAN_FILES).collect();

    assert_eq!(
        found,
        [
            "etc/pacman.conf",
            "etc/makepkg.conf",
            "etc/makepkg.conf.d/fortran.conf",
            "etc/makepkg.conf.d/rust.conf",
        ]
    );
}

#[test]
fn a_database_folder_names_the_package_before_its_version() {
    assert_eq!(installed_package("mpv-1:0.41.0-7"), Some("mpv"));
    assert_eq!(
        installed_package("bluetooth-autoconnect-1.3-3"),
        Some("bluetooth-autoconnect")
    );
    assert_eq!(installed_package("ALPM_DB_VERSION"), None);
}

#[test]
fn a_file_of_the_package_is_no_backup_file() {
    let listed = |path| lists_backup(PACMAN_FILES, &ConfigFilePath::new(path).unwrap());

    assert!(listed("/etc/pacman.conf"));
    assert!(!listed("/etc/pacman.d/mirrorlist"));
    assert!(!lists_backup(
        SUDO_FILES,
        &ConfigFilePath::new("/etc/pacman.conf").unwrap()
    ));
}

#[test]
fn a_list_without_a_backup_part_names_none() {
    let without = PACMAN_FILES.split("%BACKUP%").next().unwrap();

    assert_eq!(backup_files(without).count(), 0);
}

#[test]
fn a_copy_parses_from_str_by_the_same_rules() {
    assert_eq!(
        "/etc/pacman.conf.pacnew".parse::<MergeCopy>(),
        MergeCopy::new("/etc/pacman.conf.pacnew")
    );
    assert!(matches!(
        "/etc/pacman.conf".parse::<MergeCopy>(),
        Err(InvalidMergeCopyError::NoCopy(_))
    ));
}
