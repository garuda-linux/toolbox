use std::path::PathBuf;

use super::super::reset;
use super::super::tests::{Roots, entry, now, specs, write};
use super::{Pending, pending, reset as reset_all};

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
            new: false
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
                new: false
            },
            Pending {
                file: PathBuf::from(".config/autostart/bashrc-setup.desktop"),
                new: true
            },
        ]
    );
    assert_eq!((outcome.copied, outcome.created), (2, 1));
}
