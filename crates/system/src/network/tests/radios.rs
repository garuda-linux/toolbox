use std::fs;

use super::{LAPTOP_RFKILL, switches, system};
use crate::ProbeError;
use crate::network::NetworkSource as _;

/// The Lima VM's `/sys/class/rfkill` is an empty folder.
#[test]
fn a_machine_without_switches_has_no_radios() {
    let (root, network) = system();

    assert_eq!(network.radios(), Ok(Vec::new()));

    fs::create_dir_all(root.path().join("sys/class/rfkill")).unwrap();
    assert_eq!(network.radios(), Ok(Vec::new()));
}

/// A folder in the place of the file fails to read, for root too.
#[test]
fn a_switch_that_cannot_be_read_is_no_missing_radio() {
    let (root, network) = system();
    switches(root.path(), LAPTOP_RFKILL);

    let soft = root.path().join("sys/class/rfkill/rfkill1/soft");
    fs::remove_file(&soft).unwrap();
    fs::create_dir_all(&soft).unwrap();

    assert!(matches!(network.radios(), Err(ProbeError::Failed(_))));
}
