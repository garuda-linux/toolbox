//! What a key resolves to: only a file the page shows, never a path a
//! key's text could climb to.

use toolbox_plan::ConfigFilePath;

use super::super::{Target, target};
use super::{catalog, listing};

#[test]
fn a_key_resolves_only_to_what_the_page_shows() {
    let catalog = catalog();
    let listing = listing();
    let resolve = |text: &str| target(&catalog, &listing, &text.parse().ok()?);

    assert_eq!(
        resolve("grub"),
        Some(Target::Root(
            ConfigFilePath::new("/etc/default/grub").unwrap()
        ))
    );
    assert_eq!(resolve("bash").unwrap().shown(), "~/.bashrc");
    assert_eq!(
        resolve("modprobe/nvidia.conf").unwrap().shown(),
        "/etc/modprobe.d/nvidia.conf"
    );
    assert_eq!(
        resolve("units/sync.service").unwrap().shown(),
        "~/.config/systemd/user/sync.service"
    );
    assert_eq!(
        resolve("units/sync.service").unwrap().file_name(),
        "sync.service"
    );
    assert_eq!(resolve("grub").unwrap().file_name(), "grub");

    for key in [
        "",
        "nothing",
        "grub-cfg",
        "modprobe",
        "modprobe/",
        "modprobe/other.conf",
        "modprobe/../shadow",
        "modprobe/nvidia.conf/x",
        "grub/grub",
        "bash/.bashrc",
        "/etc/shadow",
        "units/../../.ssh/id_ed25519",
    ] {
        assert_eq!(resolve(key), None, "{key}");
    }
}
