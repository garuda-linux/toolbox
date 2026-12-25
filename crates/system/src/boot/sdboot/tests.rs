use core::sync::atomic::AtomicBool;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use toolbox_plan::LoaderEntryId;
use toolbox_plan::protocol::{ProgramAnswer, ReadKind, encode};
use toolbox_state::boot::{BootLoader, CmdlineSource, KernelCmdline};

use super::{default_through_helper, loader};
use crate::test_support::{runnable_script, write};
use crate::{
    BootMenuSource as _, BootSource as _, HelperReads, MenuRead, ProbeError, SourceError,
    SystemBoot, SystemBootMenu,
};

/// Files of the Garuda Lima image, and the `/etc/default/grub` of a Garuda
/// GRUB install.
const LOADER_INFO: &[u8] = toolbox_state::testing::boot::LOADERINFO.as_bytes();
const KERNEL_CMDLINE: &str = toolbox_state::testing::boot::KERNEL_CMDLINE;
const PROC_CMDLINE: &str = toolbox_plan::testing::host::PROC_CMDLINE;
const MOUNTINFO: &str = toolbox_plan::testing::sdboot::MOUNTINFO;
const UKI: &[u8] = toolbox_plan::testing::sdboot::GARUDA_7_3_1_1_GARUDA_EFI_HEAD;
const GRUB_DEFAULTS: &str = toolbox_plan::testing::grub::INSTALLED_DEFAULT_GRUB;

const LOADER_INFO_PATH: &str =
    "sys/firmware/efi/efivars/LoaderInfo-4a67b082-0a4c-41cf-b6c7-440b29bb8c4f";

struct NoHelper;

impl HelperReads for NoHelper {
    fn read_command(&self, kind: ReadKind) -> Command {
        panic!("asked the helper for {}", kind.into_str());
    }
}

/// Answers with one line, as the helper answers the bootctl read.
struct Answering(PathBuf);

impl HelperReads for Answering {
    fn read_command(&self, kind: ReadKind) -> Command {
        assert_eq!(kind, ReadKind::SdBootDefault);
        Command::new(&self.0)
    }
}

fn boot(root: &Path) -> SystemBoot {
    SystemBoot::new(root, "/nonexistent/systemd-detect-virt")
}

#[test]
fn the_image_is_a_systemd_boot_system() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("sys/firmware/efi/efivars")).unwrap();
    std::fs::write(dir.path().join(LOADER_INFO_PATH), LOADER_INFO).unwrap();

    assert_eq!(loader(dir.path()), Ok(BootLoader::SystemdBoot));
}

#[test]
fn a_garuda_grub_install_is_a_grub_system() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "etc/default/grub", GRUB_DEFAULTS);

    assert_eq!(loader(dir.path()), Ok(BootLoader::Grub));
}

/// A link that leads to itself fails the lookup for root too.
#[test]
fn a_grub_file_nobody_can_look_up_is_a_failure() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("etc/default")).unwrap();
    symlink("grub", dir.path().join("etc/default/grub")).unwrap();

    let error = loader(dir.path()).unwrap_err();
    assert!(error.is_failure(), "{error}");
    assert!(error.to_string().contains("/etc/default/grub"), "{error}");
}

#[test]
fn the_images_command_line_file_is_read() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "etc/kernel/cmdline", KERNEL_CMDLINE);

    assert_eq!(
        boot(dir.path()).kernel_cmdline().unwrap(),
        KernelCmdline::read(KERNEL_CMDLINE, CmdlineSource::KernelFile)
    );
}

#[test]
fn without_the_file_the_running_command_line_counts() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "proc/cmdline", PROC_CMDLINE);
    write(dir.path(), "usr/bin/kernel-install", "");

    let cmdline = boot(dir.path()).kernel_cmdline().unwrap();

    assert_eq!(cmdline.source, CmdlineSource::Running);
    assert_eq!(cmdline.line, PROC_CMDLINE.trim_end());
}

#[test]
fn without_kernel_install_the_running_command_line_is_no_file_to_change() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "proc/cmdline", PROC_CMDLINE);

    assert!(matches!(
        boot(dir.path()).kernel_cmdline(),
        Err(ProbeError::Unavailable)
    ));
}

/// A container shows the command line of its host's kernel.
#[test]
fn in_a_container_the_running_command_line_is_the_hosts() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "proc/cmdline", PROC_CMDLINE);
    write(dir.path(), "usr/bin/kernel-install", "");
    write(dir.path(), "run/systemd/container", "systemd-nspawn\n");

    assert!(matches!(
        boot(dir.path()).kernel_cmdline(),
        Err(ProbeError::Unavailable)
    ));
}

#[test]
fn without_either_the_command_line_is_unavailable() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "usr/bin/kernel-install", "");

    assert!(matches!(
        boot(dir.path()).kernel_cmdline(),
        Err(ProbeError::Unavailable)
    ));
}

/// Where the user may read the ESP, the app reads it itself.
#[test]
fn a_readable_esp_is_read_without_the_helper() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("sys/firmware/efi/efivars")).unwrap();
    std::fs::write(dir.path().join(LOADER_INFO_PATH), LOADER_INFO).unwrap();
    write(dir.path(), "proc/self/mountinfo", MOUNTINFO);
    std::fs::create_dir_all(dir.path().join("efi/EFI/Linux")).unwrap();
    std::fs::write(
        dir.path().join("efi/EFI/Linux/garuda-7.3.1-1-garuda.efi"),
        UKI,
    )
    .unwrap();

    let source = SystemBootMenu::new(dir.path(), Arc::new(NoHelper));
    let read = source.menu(&Arc::new(AtomicBool::new(false)));

    let MenuRead::SdBoot(menu) = read else {
        panic!("{read:?}");
    };

    assert_eq!(menu.entries[0].title, "Garuda Linux");
}

/// `/etc/kernel/install.conf` is a folder, so it cannot be read
/// and the loader stays unknown instead of falling back to GRUB.
#[test]
fn an_unreadable_install_conf_fails_the_loader_read() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "etc/default/grub", GRUB_DEFAULTS);
    std::fs::create_dir_all(dir.path().join("etc/kernel/install.conf")).unwrap();

    assert!(matches!(
        loader(dir.path()),
        Err(ProbeError::Failed(SourceError::Io { what, error: _ })) if what.to_string().contains("install.conf")
    ));
}

fn answering(dir: &Path, answer: &ProgramAnswer) -> Answering {
    write(dir, "answer", encode(answer).unwrap());

    let script = dir.join("helper");
    runnable_script(&script, &format!("cat '{}'", dir.join("answer").display()));

    Answering(script)
}

fn bootctl_ran(output: &str, code: i32) -> ProgramAnswer {
    ProgramAnswer::Ran {
        output: output.to_owned(),
        errors: String::new(),
        code: Some(code),
        truncated: false,
    }
}

#[test]
fn the_default_comes_through_the_helper_when_the_esp_is_roots() {
    let dir = tempfile::tempdir().unwrap();
    let helper = answering(
        dir.path(),
        &bootctl_ran(toolbox_plan::testing::sdboot::IMAGE_BOOTCTL_LIST, 0),
    );

    assert_eq!(
        default_through_helper(&helper, &Arc::new(AtomicBool::new(false))),
        Some(LoaderEntryId::new("garuda-7.3.1-1-garuda.efi").unwrap())
    );
}

/// A missing bootctl, one that fails and one whose output is no list all
/// leave the default unknown and the menu as it is.
#[test]
fn a_failing_or_missing_bootctl_leaves_the_default_unknown() {
    let failed = bootctl_ran(toolbox_plan::testing::sdboot::IMAGE_BOOTCTL_LIST, 1);

    for answer in [ProgramAnswer::Missing, failed, bootctl_ran("no list", 0)] {
        let dir = tempfile::tempdir().unwrap();
        let helper = answering(dir.path(), &answer);

        assert_eq!(
            default_through_helper(&helper, &Arc::new(AtomicBool::new(false))),
            None,
            "{answer:?}"
        );
    }
}
