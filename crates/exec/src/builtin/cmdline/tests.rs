use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use toolbox_plan::testing::grub::adds;
use toolbox_plan::{KernelParameters, ParametersChange};

use super::write_kernel_cmdline;
use crate::builtin::FileChange;

/// `/etc/kernel/cmdline` of the Garuda Lima image.
const CMDLINE: &str = toolbox_state::testing::boot::KERNEL_CMDLINE;

fn image(root: &Path) {
    fs::create_dir_all(root.join("etc/kernel")).unwrap();
    fs::write(root.join("etc/kernel/cmdline"), CMDLINE).unwrap();
}

fn without_quiet() -> ParametersChange {
    let image = KernelParameters::parse(CMDLINE).unwrap();

    ParametersChange::between(&image, &image.clone().without("quiet"))
}

fn read(root: &Path, name: &str) -> String {
    fs::read_to_string(root.join("etc/kernel").join(name)).unwrap()
}

#[test]
fn the_images_file_gets_the_list_and_keeps_the_old_one_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    image(dir.path());

    let change = write_kernel_cmdline(dir.path(), &without_quiet()).unwrap();

    assert_eq!(change, FileChange::Written);
    assert_eq!(
        read(dir.path(), "cmdline"),
        "root=UUID=cd2fff21-4bb7-40f3-a158-406f545e11e6 rootflags=subvol=@ rw loglevel=3 console=tty0 console=ttyS0,115200\n"
    );
    assert_eq!(read(dir.path(), "cmdline.bak"), CMDLINE);
}

/// Someone else added a word after the change was queued.
#[test]
fn a_change_of_one_word_keeps_the_words_of_others() {
    let dir = tempfile::tempdir().unwrap();
    image(dir.path());
    let theirs = format!("{} gt4b=1\n", CMDLINE.trim_end());
    fs::write(dir.path().join("etc/kernel/cmdline"), theirs).unwrap();

    write_kernel_cmdline(dir.path(), &without_quiet()).unwrap();

    assert_eq!(
        read(dir.path(), "cmdline"),
        "root=UUID=cd2fff21-4bb7-40f3-a158-406f545e11e6 rootflags=subvol=@ rw loglevel=3 console=tty0 console=ttyS0,115200 gt4b=1\n"
    );
}

#[test]
fn a_change_of_one_word_starts_from_the_running_line_without_the_file() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("etc/kernel")).unwrap();
    fs::create_dir_all(dir.path().join("proc")).unwrap();
    fs::write(dir.path().join("proc/cmdline"), CMDLINE).unwrap();

    write_kernel_cmdline(dir.path(), &without_quiet()).unwrap();

    let written = read(dir.path(), "cmdline");
    assert!(written.starts_with("root=UUID="), "{written}");
    assert!(!written.contains("quiet"), "{written}");
    assert!(!dir.path().join("etc/kernel/cmdline.bak").exists());
}

#[test]
fn a_change_of_one_word_leaves_a_quoted_line_alone() {
    let dir = tempfile::tempdir().unwrap();
    image(dir.path());
    let quoted = format!("{} dyndbg=\"file a +p\"\n", CMDLINE.trim_end());
    fs::write(dir.path().join("etc/kernel/cmdline"), &quoted).unwrap();

    write_kernel_cmdline(dir.path(), &without_quiet()).unwrap_err();

    assert_eq!(read(dir.path(), "cmdline"), quoted);
}

#[test]
fn the_same_list_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    image(dir.path());

    assert_eq!(
        write_kernel_cmdline(dir.path(), &adds("quiet")).unwrap(),
        FileChange::Unchanged
    );
    assert!(!dir.path().join("etc/kernel/cmdline.bak").exists());
}

#[test]
fn a_symlinked_file_is_not_followed() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("etc/kernel")).unwrap();
    fs::write(dir.path().join("target"), CMDLINE).unwrap();
    symlink(
        dir.path().join("target"),
        dir.path().join("etc/kernel/cmdline"),
    )
    .unwrap();

    write_kernel_cmdline(dir.path(), &without_quiet()).unwrap_err();
    assert_eq!(
        fs::read_to_string(dir.path().join("target")).unwrap(),
        CMDLINE
    );
}
