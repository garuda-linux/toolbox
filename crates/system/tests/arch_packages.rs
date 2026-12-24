//! libalpm against the real databases of the Arch test image
//! (`ci/arch/Containerfile`), found through the system's own
//! `pacman.conf`. It is ignored elsewhere, so no test depends on the
//! machine it runs on. Run it with
//! `scripts/arch-it.sh -p toolbox-system --test arch_packages`.

use std::path::Path;

use toolbox_system::{Libalpm, PackageSource as _, ProbeError};

/// What a system without databases answers is tested with a made-up one
/// (`crates/system/src/packages/tests.rs`).
#[test]
#[ignore = "needs the Arch container"]
fn the_real_system_answers() {
    assert!(Path::new("/etc/pacman.conf").is_file());
    assert!(Path::new("/var/lib/pacman/local").is_dir());
    assert_ne!(Libalpm::system().installed(), Err(ProbeError::Unavailable));
}
