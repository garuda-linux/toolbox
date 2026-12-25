mod locale;

use std::fs::File;
use std::os::fd::{AsRawFd as _, OwnedFd};

use rustix::fs::Mode;
use rustix::io::Errno;
use toolbox_plan::procedure::AccountRemoval;
use toolbox_plan::testing::accounts::PASSWD;
use toolbox_plan::{
    ConfigFilePath, ConfigText, ConfigWrite, DefaultEntry, Fingerprint, GroupMark, GroupName,
    GrubSetting, GrubSettings, GrubTimeout, HomeDirectory, HomePath, KernelModule, UserConfigEdit,
    UserName, WritableConfigPath,
};

use super::*;
use crate::builtin::has_open;
use crate::secure::DIR_FLAGS;

#[test]
fn installing_the_mirrorlist_is_one_step() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("etc/pacman.d")).unwrap();
    let builtin = Builtin::InstallMirrorlist(mirrorlist());
    assert_eq!(outcome_of(root.path(), &builtin), Outcome::Succeeded);
    assert_eq!(
        fs::read_to_string(root.path().join("etc/pacman.d/chaotic-mirrorlist")).unwrap(),
        mirrorlist().as_str()
    );

    // A second install keeps the first one as the backup.
    let again = execute(root.path(), None, StepId::new(2), &builtin, &mut Vec::new());

    assert_eq!(again, Outcome::Succeeded);
    assert_eq!(
        fs::read_to_string(root.path().join("etc/pacman.d/chaotic-mirrorlist.bak")).unwrap(),
        mirrorlist().as_str()
    );
}

#[test]
fn a_missing_mirrorlist_folder_fails_the_step() {
    let root = tempfile::tempdir().unwrap();
    let builtin = Builtin::InstallMirrorlist(mirrorlist());

    assert_failed(outcome_of(root.path(), &builtin));
}

#[test]
fn accounts_and_homes_are_checked_as_steps() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("etc")).unwrap();
    fs::write(root.path().join("etc/passwd"), PASSWD).unwrap();
    fs::write(
        root.path().join("etc/group"),
        toolbox_plan::testing::accounts::GROUP,
    )
    .unwrap();

    let ordinary = Builtin::RequireOrdinaryUser(UserName::new("user").unwrap());

    assert_eq!(outcome_of(root.path(), &ordinary), Outcome::Succeeded);

    let member = Builtin::CheckRemoval(AccountRemoval::Group {
        group: GroupName::new("guest").unwrap(),
        mark: GroupMark::default(),
    });

    assert_eq!(outcome_of(root.path(), &member), Outcome::Succeeded);

    fs::create_dir_all(root.path().join("home/user.guest")).unwrap();
    let free = Builtin::RequireFreeHome(
        UserName::new("user").unwrap(),
        HomeDirectory::new("/home/fresh").unwrap(),
    );

    assert_eq!(outcome_of(root.path(), &free), Outcome::Succeeded);
}

#[test]
fn a_user_file_is_not_the_helpers_to_change() {
    let edit = Builtin::EditUserConfig {
        edit: UserConfigEdit::File {
            path: HomePath::new(".config/app.conf").unwrap(),
            content: "on = true\n".parse().unwrap(),
        },
        on: toolbox_plan::Toggle::On,
    };

    let root = tempfile::tempdir().unwrap();
    let (outcome, said) = run_builtin(root.path(), &edit);

    assert_failed(outcome);
    assert!(said.contains("only the app may change it"), "{said}");
    assert!(!root.path().join(".config").exists());
}

#[test]
fn blacklisting_a_module_is_one_step() {
    let root = tempfile::tempdir().unwrap();
    let builtin = Builtin::EditModprobeBlacklist {
        module: KernelModule::new("nouveau").unwrap(),
        on: toolbox_plan::Toggle::On,
    };

    assert_eq!(outcome_of(root.path(), &builtin), Outcome::Succeeded);
    assert!(
        fs::read_to_string(
            root.path()
                .join("etc/modprobe.d/garuda-toolbox-blacklist.conf")
        )
        .unwrap()
        .contains("blacklist nouveau")
    );

    let blocked = tempfile::tempdir().unwrap();
    fs::create_dir_all(blocked.path().join("etc")).unwrap();
    fs::write(blocked.path().join("etc/modprobe.d"), "").unwrap();
    let blocked_builtin = Builtin::EditModprobeBlacklist {
        module: KernelModule::new("nouveau").unwrap(),
        on: toolbox_plan::Toggle::Off,
    };

    assert_failed(outcome_of(blocked.path(), &blocked_builtin));
}

#[test]
fn grub_settings_are_one_step() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("etc/default")).unwrap();
    fs::write(
        root.path().join("etc/default/grub"),
        toolbox_plan::testing::grub::INSTALLED_DEFAULT_GRUB,
    )
    .unwrap();
    let builtin = Builtin::EditGrubDefaults(
        GrubSettings::new(vec![
            GrubSetting::Default(DefaultEntry::Saved),
            GrubSetting::Timeout(GrubTimeout::new(10).unwrap()),
        ])
        .unwrap(),
    );

    assert_eq!(outcome_of(root.path(), &builtin), Outcome::Succeeded);
    assert!(
        fs::read_to_string(root.path().join("etc/default/grub"))
            .unwrap()
            .contains("\nGRUB_TIMEOUT=10\n")
    );
}

/// `/etc/hosts` of the Lima image, replaced by the first 80 lines of the
/// one hblock wrote there.
#[test]
fn writing_a_config_file_is_one_step() {
    let old = crate::testing::settings::HOSTS;
    let new = crate::testing::settings::HOSTS_HBLOCK;
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("etc")).unwrap();
    fs::write(root.path().join("etc/hosts"), old).unwrap();
    let builtin = Builtin::WriteConfigFile(ConfigWrite::new(
        WritableConfigPath::try_from(ConfigFilePath::new("/etc/hosts").unwrap()).unwrap(),
        ConfigText::new(new).unwrap(),
        Fingerprint::of(old.as_bytes()),
    ));

    assert_eq!(outcome_of(root.path(), &builtin), Outcome::Succeeded);
    assert_eq!(
        fs::read_to_string(root.path().join("etc/hosts")).unwrap(),
        new
    );
}

#[test]
fn an_unreadable_lock_file_fails_the_lock_step() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("file");
    fs::write(&blocker, "").unwrap();

    assert!(
        remove_database_lock(dir.path(), &blocker.join("db.lck")).is_err(),
        "a lock below a file is no lock at all"
    );
}

#[test]
fn a_process_without_readable_descriptors_is_no_holder() {
    let dir = tempfile::tempdir().unwrap();
    let proc_root = dir.path().join("proc");
    let lock = dir.path().join("db.lck");

    fs::write(&lock, "").unwrap();
    fs::create_dir_all(proc_root.join("5")).unwrap();

    assert_eq!(
        remove_database_lock(&proc_root, &lock).unwrap(),
        LockRemoval::Removed
    );
}

/// A file in place of the folder or of a link fails for root too.
#[test]
fn a_process_whose_descriptors_cannot_be_read_keeps_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let lock = dir.path().join("db.lck");
    fs::write(&lock, "").unwrap();

    for (case, file) in [("folder", "5/fd"), ("link", "5/fd/3")] {
        let proc_root = dir.path().join(case);
        let file = proc_root.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();

        let error = remove_database_lock(&proc_root, &lock).unwrap_err();
        assert!(error.to_string().contains("process 5"), "{case}: {error}");
        assert!(lock.exists(), "{case}");
    }
}

/// The kernel names no path above 4096 bytes, which any user can make.
#[test]
fn a_file_with_a_path_too_long_to_name_is_not_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let name = "d".repeat(255);
    let mut deepest = OwnedFd::from(File::open(dir.path()).unwrap());
    for _ in 0..17_u8 {
        rustix::fs::mkdirat(&deepest, &name, Mode::RWXU).unwrap();
        deepest = rustix::fs::openat(&deepest, &name, DIR_FLAGS, Mode::empty()).unwrap();
    }

    let link = format!("/proc/self/fd/{}", deepest.as_raw_fd());
    let error = fs::read_link(link).unwrap_err();
    assert_eq!(Errno::from_io_error(&error), Some(Errno::NAMETOOLONG));

    assert!(!has_open(Path::new("/proc/self"), |_| false).unwrap());
}

#[test]
fn a_held_lock_fails_its_step_with_the_holder() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("root");
    fs::create_dir_all(root.join("proc/777")).unwrap();
    fs::create_dir_all(root.join("var/lib/pacman")).unwrap();
    let lock = root.join("var/lib/pacman/db.lck");
    fs::write(&lock, "").unwrap();
    fs::write(root.join("proc/777/cmdline"), "pacman").unwrap();

    let held = lock_holder(&root.join("proc"), &lock).unwrap();

    assert_eq!(held, None, "a cmdline is no open file");

    process(&root.join("proc"), "778", &[&lock]);

    assert_failed(outcome_of(&root, &Builtin::RemoveDatabaseLock));
    assert!(lock.exists());
}

#[test]
fn an_uncheckable_home_fails_its_step() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("srv"), "").unwrap();
    fs::create_dir_all(root.path().join("etc")).unwrap();
    fs::write(root.path().join("etc/passwd"), PASSWD).unwrap();
    let builtin = Builtin::RequireFreeHome(
        UserName::new("user").unwrap(),
        HomeDirectory::new("/srv/taken").unwrap(),
    );

    let (outcome, text) = run_builtin(root.path(), &builtin);

    assert_failed(outcome);
    assert!(text.contains("cannot check"), "{text}");
}

#[test]
fn taking_a_module_off_a_missing_folder_changes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let builtin = Builtin::EditModprobeBlacklist {
        module: KernelModule::new("nouveau").unwrap(),
        on: toolbox_plan::Toggle::Off,
    };

    assert_eq!(outcome_of(root.path(), &builtin), Outcome::Skipped);
}
