use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use toolbox_plan::protocol::Outcome;

use super::common::TestResult;
use super::configs::write;
use super::{apply, in_test_image};

const FILE: &str = "/etc/systemd/network/toolbox-test-set-id";
const BACKUP: &str = "/var/lib/garuda-toolbox/backups/etc/systemd/network/toolbox-test-set-id";
const OLD: &str = "token = old\n";
const NEW: &str = "token = new\n";

/// What is written back as root never makes a file set-id, even when it
/// was before.
#[test]
fn an_edit_drops_the_set_id_bits() -> TestResult {
    if !in_test_image() {
        return Ok(());
    }

    fs::create_dir_all("/etc/systemd/network")?;
    fs::write(FILE, OLD)?;
    fs::set_permissions(FILE, fs::Permissions::from_mode(0o6754))?;

    assert_eq!(apply(vec![write(FILE, NEW, OLD)?])?, [Outcome::Succeeded]);
    assert_eq!(fs::read_to_string(FILE)?, NEW);
    assert_eq!(fs::metadata(FILE)?.permissions().mode() & 0o7777, 0o754);

    fs::remove_file(FILE)?;
    fs::remove_file(BACKUP)?;
    Ok(())
}
