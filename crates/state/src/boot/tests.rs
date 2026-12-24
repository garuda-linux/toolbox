use super::{BootLoader, CmdlineSource, GrubDefaults, KernelCmdline, booted_from_snapshot};

/// Files of the Garuda Lima image: the raw EFI variable from efivarfs,
/// `/etc/kernel/install.conf` and `/etc/kernel/cmdline`.
const LOADER_INFO: &[u8] = crate::testing::boot::LOADERINFO.as_bytes();
/// The same variable on a Garuda install that GRUB 2.16 starts.
const GRUB_LOADER_INFO: &[u8] = crate::testing::boot::LOADERINFO_GRUB.as_bytes();
const INSTALL_CONF: &str = toolbox_plan::testing::boot::INSTALL_CONF;
const KERNEL_CMDLINE: &str = crate::testing::boot::KERNEL_CMDLINE;
/// `/proc/cmdline` of the Garuda live ISO.
const LIVE_CMDLINE: &str = toolbox_plan::testing::host::LIVE_PROC_CMDLINE;

#[test]
fn the_image_is_found_by_its_loader_info() {
    assert_eq!(
        BootLoader::detect(Some(LOADER_INFO), GrubDefaults::Missing, None),
        BootLoader::SystemdBoot
    );
}

/// A GRUB left on a disk does not matter while systemd-boot started the
/// machine.
#[test]
fn the_loader_that_booted_wins_over_files() {
    assert_eq!(
        BootLoader::detect(Some(LOADER_INFO), GrubDefaults::Present, None),
        BootLoader::SystemdBoot
    );
}

#[test]
fn grub_wins_over_an_install_conf_left_behind() {
    assert_eq!(
        BootLoader::detect(
            Some(GRUB_LOADER_INFO),
            GrubDefaults::Present,
            Some(INSTALL_CONF)
        ),
        BootLoader::Grub
    );
}

/// The image's `install.conf` alone, `/etc/default/grub` alone, and neither.
#[test]
fn without_the_variable_the_files_decide() {
    assert_eq!(
        BootLoader::detect(None, GrubDefaults::Missing, Some(INSTALL_CONF)),
        BootLoader::SystemdBoot
    );
    assert_eq!(
        BootLoader::detect(None, GrubDefaults::Present, None),
        BootLoader::Grub
    );
    assert_eq!(
        BootLoader::detect(None, GrubDefaults::Missing, None),
        BootLoader::Unknown
    );
}

/// The image's `install.conf` with the layout systemd uses for Type 1
/// entries, which the page does not handle.
#[test]
fn another_kernel_install_layout_is_no_systemd_boot_of_the_page() {
    let bls = INSTALL_CONF.replace("layout=uki", "layout=bls");

    assert_eq!(
        BootLoader::detect(None, GrubDefaults::Missing, Some(&bls)),
        BootLoader::Unknown
    );
}

/// The image's variable without its attribute bytes, or cut in its text.
#[test]
fn a_broken_variable_falls_back_to_the_files() {
    assert_eq!(
        BootLoader::detect(LOADER_INFO.get(..3), GrubDefaults::Present, None),
        BootLoader::Grub
    );
    assert_eq!(
        BootLoader::detect(
            LOADER_INFO.get(..9),
            GrubDefaults::Missing,
            Some(INSTALL_CONF)
        ),
        BootLoader::SystemdBoot
    );
}

#[test]
fn the_images_command_line_is_read_word_by_word() {
    let cmdline = KernelCmdline::read(KERNEL_CMDLINE, CmdlineSource::KernelFile);
    let parameters = cmdline.parameters.unwrap();

    assert!(parameters.contains("quiet"));
    assert!(parameters.contains("rootflags=subvol=@"));
    assert_eq!(parameters.iter().count(), 7);
    assert_eq!(cmdline.line, KERNEL_CMDLINE.trim_end());
    assert_eq!(cmdline.source, CmdlineSource::KernelFile);
}

/// The backslashes of the `initrd=` paths cannot be written back word for
/// word, so the page leaves such a line alone and only shows it.
#[test]
fn a_line_with_words_the_page_cannot_write_is_kept_as_text_only() {
    let cmdline = KernelCmdline::read(LIVE_CMDLINE, CmdlineSource::Running);

    assert_eq!(cmdline.parameters, None);
    assert!(cmdline.line.starts_with("initrd=\\garuda\\amd-ucode.img "));
}

#[test]
fn the_image_and_the_live_iso_run_from_no_snapshot() {
    assert!(!booted_from_snapshot(
        toolbox_plan::testing::host::PROC_CMDLINE
    ));
    assert!(!booted_from_snapshot(LIVE_CMDLINE));
}

/// The image's line with the root subvolume of snapshot 12, as GRUB's
/// snapshot entries give it.
#[test]
fn a_snapshot_root_subvolume_is_a_snapshot_boot() {
    let cmdline = toolbox_plan::testing::host::PROC_CMDLINE.replace(
        "rootflags=subvol=@ ",
        "rootflags=subvol=@/.snapshots/12/snapshot ",
    );

    assert_ne!(cmdline, toolbox_plan::testing::host::PROC_CMDLINE);
    assert!(booted_from_snapshot(&cmdline));
}
