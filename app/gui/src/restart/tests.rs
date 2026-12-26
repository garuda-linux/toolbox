use std::path::PathBuf;

use super::installed;

#[test]
fn a_replaced_program_starts_from_its_installed_path() {
    for running in [
        "/usr/bin/garuda-toolbox (deleted)",
        "/usr/bin/garuda-toolbox",
    ] {
        assert_eq!(
            installed(PathBuf::from(running)),
            PathBuf::from("/usr/bin/garuda-toolbox")
        );
    }
}
