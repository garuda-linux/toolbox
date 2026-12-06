use std::path::PathBuf;

use super::super::reset;
use super::super::tests::{Roots, entry, now, specs, write};
use super::{Copying, Pending, pending, replaces_any, reset as reset_all};

/// One file of the folder differs, so the folder is reset whole.
#[test]
fn a_folder_counts_as_equal_only_with_every_file() {
    let roots = Roots::new();
    let specs = specs();

    for root in [roots.skel(), roots.home()] {
        write(&root.join(".config/gtk-3.0/settings.ini"), "[Settings]\n");
        write(&root.join(".config/gtk-4.0/settings.ini"), "[Settings]\n");
    }

    write(&roots.home().join(".config/gtk-4.0/gtk.css"), "mine");

    let gtk = entry(&specs, "gtk");
    let pending = pending(gtk, roots.skel(), roots.home());
    let report = reset(gtk, roots.skel(), roots.home(), &now()).unwrap();

    assert_eq!(
        pending,
        [Pending {
            file: PathBuf::from(".config/gtk-4.0"),
            copying: Copying::Replacing
        }]
    );
    assert_eq!(report.unchanged, [roots.home().join(".config/gtk-3.0")]);
    assert_eq!(report.copied, [roots.home().join(".config/gtk-4.0")]);
}

/// Garuda's first login moves `~/.bashrc_garuda` away and deletes the
/// autostart entry, so a reset often brings files the home lacks.
#[test]
fn a_file_the_home_lacks_is_new_and_counted_so() {
    let roots = Roots::new();
    let specs = specs();
    let bash = entry(&specs, "bash");

    write(&roots.skel().join(".bashrc_garuda"), "garuda");
    write(
        &roots.skel().join(".config/autostart/bashrc-setup.desktop"),
        "[Desktop Entry]",
    );
    write(&roots.home().join(".bashrc_garuda"), "mine");

    let pending = pending(bash, roots.skel(), roots.home());
    let outcome = reset_all(core::slice::from_ref(bash), roots.skel(), roots.home());

    assert_eq!(
        pending,
        [
            Pending {
                file: PathBuf::from(".bashrc_garuda"),
                copying: Copying::Replacing
            },
            Pending {
                file: PathBuf::from(".config/autostart/bashrc-setup.desktop"),
                copying: Copying::New
            },
        ]
    );
    assert_eq!((outcome.copied, outcome.created), (2, 1));
    assert!(replaces_any(&pending));
    assert!(!replaces_any(pending.get(1..).unwrap()));
}

fn chmod(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt as _;

    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// A file or folder with the default's bytes but other permissions is not
/// the default, so a reset puts the permissions back.
#[test]
fn equal_bytes_with_other_permissions_differ() {
    let roots = Roots::new();
    let specs = specs();

    for root in [roots.skel(), roots.home()] {
        write(&root.join(".zshrc"), "default");
        write(&root.join(".config/gtk-3.0/settings.ini"), "[Settings]\n");
    }

    chmod(&roots.home().join(".zshrc"), 0o600);
    chmod(&roots.home().join(".config/gtk-3.0"), 0o700);

    assert_eq!(
        pending(entry(&specs, "zsh"), roots.skel(), roots.home()),
        [Pending {
            file: PathBuf::from(".zshrc"),
            copying: Copying::Replacing
        }]
    );
    assert_eq!(
        pending(entry(&specs, "gtk"), roots.skel(), roots.home()),
        [Pending {
            file: PathBuf::from(".config/gtk-3.0"),
            copying: Copying::Replacing
        }]
    );
}
