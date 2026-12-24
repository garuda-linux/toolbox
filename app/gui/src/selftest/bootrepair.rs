//! The Boot Repair page in test mode (`--boot-repair`) on the sample
//! machine of a dry run, a bare-metal laptop as the live ISO sees it: it never
//! reads or shows the disks it runs on. A dry run's repair only checks the
//! plan. A locked system is repaired only with its passphrase.

use egui::Key;

use super::step::Step;

#[must_use = "the steps do nothing until a suite runs them"]
pub fn steps() -> Vec<Step> {
    vec![
        Step::WaitGone("Reading the system…"),
        Step::tab("Boot Repair"),
        Step::wait("UEFI"),
        Step::WaitContaining("Test mode"),
        Step::Shot("bootrepair"),
        Step::combo("Root partition"),
        Step::click("/dev/nvme1n1p2 · ROOT · 500.0 GiB · btrfs"),
        Step::button("Build the Boot Files Again…"),
        Step::WaitContaining("Nothing else on the disk"),
        Step::button("Build the Boot Files Again"),
        // The Console says it too, only the page can be dismissed.
        Step::wait("Dismiss"),
        Step::WaitContaining("Test mode: nothing was changed"),
        Step::Shot("bootrepair-done"),
        Step::combo("Root partition"),
        Step::click("/dev/nvme0n1p1 · 1000.0 GiB"),
        Step::wait("Encrypted (LUKS), locked"),
        Step::button("Reinstall the Boot Loader…"),
        Step::disabled_button("Reinstall the Boot Loader"),
        Step::Shot("bootrepair-locked"),
        Step::press(Key::Escape),
    ]
}
