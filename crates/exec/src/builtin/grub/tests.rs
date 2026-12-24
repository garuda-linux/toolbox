use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use toolbox_plan::protocol::{Event, Outcome};
use toolbox_plan::testing::grub::adds;
use toolbox_plan::{
    DefaultEntry, GrubPicture, GrubSetting, GrubSettings, GrubTimeout, KernelParameters,
    ParametersChange, ParametersChangeError, StepId,
};

use super::{GrubError, edit_grub_defaults, execute};
use crate::builtin::FileChange;
use crate::test_support::mode;

/// `/etc/default/grub` of a Garuda Mokka install.
const BEFORE: &str = toolbox_plan::testing::grub::INSTALLED_DEFAULT_GRUB;

/// What `settings` makes of it, line by line.
fn after() -> String {
    let mut after = BEFORE.to_owned();

    for (old, new) in [
        ("\nGRUB_DEFAULT=0\n", "\nGRUB_DEFAULT=saved\n"),
        ("\nGRUB_TIMEOUT=5\n", "\nGRUB_TIMEOUT=10\n"),
        (
            "\nGRUB_CMDLINE_LINUX_DEFAULT='quiet loglevel=3'\n",
            "\nGRUB_CMDLINE_LINUX_DEFAULT=\"quiet loglevel=3 splash\"\n",
        ),
        (
            "\n#GRUB_BACKGROUND=\"/path/to/wallpaper\"\n",
            "\nGRUB_BACKGROUND=\"/usr/share/my-wall.png\"\n",
        ),
        ("\n#GRUB_SAVEDEFAULT=true\n", "\nGRUB_SAVEDEFAULT=true\n"),
    ] {
        assert!(after.contains(old), "{old}");
        after = after.replacen(old, new, 1);
    }

    after
}

fn file(root: &Path) -> PathBuf {
    root.join("etc/default/grub")
}

fn system(content: &[u8]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();

    fs::create_dir_all(root.path().join("etc/default")).unwrap();
    fs::write(file(root.path()), content).unwrap();
    root
}

fn settings() -> GrubSettings {
    GrubSettings::new(vec![
        GrubSetting::Default(DefaultEntry::Saved),
        GrubSetting::Timeout(GrubTimeout::new(10).unwrap()),
        GrubSetting::KernelParameters(adds("quiet loglevel=3 splash")),
        GrubSetting::SaveDefault(toolbox_plan::Toggle::On),
        GrubSetting::Background(Some(GrubPicture::new("/usr/share/my-wall.png").unwrap())),
    ])
    .unwrap()
}

/// Adds `splash`, asked for while the line was the captured one.
fn adds_splash() -> GrubSettings {
    let captured = KernelParameters::parse("quiet loglevel=3").unwrap();
    let wanted = KernelParameters::parse("quiet loglevel=3 splash").unwrap();
    let change = ParametersChange::between(&captured, &wanted);

    GrubSettings::new(vec![GrubSetting::KernelParameters(change)]).unwrap()
}

fn with_line(line: &str) -> String {
    BEFORE.replacen("'quiet loglevel=3'", line, 1)
}

/// The change: someone else added `gt4b=1` to the captured line.
#[test]
fn a_parameter_someone_else_added_stays() {
    let root = system(with_line("'quiet loglevel=3 gt4b=1'").as_bytes());

    edit_grub_defaults(root.path(), &adds_splash()).unwrap();

    assert_eq!(
        fs::read_to_string(file(root.path())).unwrap(),
        with_line("\"quiet loglevel=3 gt4b=1 splash\"")
    );
}

/// The change: the captured line got a quoted value, then a `$` only a
/// shell can work out.
#[test]
fn a_line_written_by_hand_is_not_changed_word_by_word() {
    for custom in ["'quiet acpi_osi=\"Windows 2015\"'", "\"quiet $EXTRA\""] {
        let before = with_line(custom);
        let root = system(before.as_bytes());

        assert!(matches!(
            edit_grub_defaults(root.path(), &adds_splash()),
            Err(GrubError::Parameters(ParametersChangeError::Custom))
        ));
        assert_eq!(fs::read_to_string(file(root.path())).unwrap(), before);
    }
}

#[test]
fn several_settings_are_one_write_that_keeps_every_other_byte() {
    let root = system(BEFORE.as_bytes());

    assert_eq!(
        edit_grub_defaults(root.path(), &settings()).unwrap().change,
        FileChange::Written
    );
    assert_eq!(fs::read_to_string(file(root.path())).unwrap(), after());
    assert_eq!(mode(&file(root.path())), 0o644);
}

/// The timeout and another variable were set by hand after the change was
/// queued: the queued value wins, the Console names what it replaced, and
/// the variable nobody queued stays.
#[test]
fn an_edit_made_meanwhile_is_kept_or_named() {
    let outside = BEFORE
        .replacen("\nGRUB_TIMEOUT=5\n", "\nGRUB_TIMEOUT=9\n", 1)
        .replacen("\nGRUB_DEFAULT=0\n", "\nGRUB_DEFAULT=2\n", 1);

    let root = system(outside.as_bytes());
    let queued = GrubSettings::new(vec![GrubSetting::Timeout(GrubTimeout::new(7).unwrap())]);
    let mut events = Vec::new();

    let outcome = execute(root.path(), StepId::new(1), &queued.unwrap(), &mut events);

    assert_eq!(outcome, Outcome::Succeeded);
    assert_eq!(
        fs::read_to_string(file(root.path())).unwrap(),
        outside.replacen("\nGRUB_TIMEOUT=9\n", "\nGRUB_TIMEOUT=7\n", 1)
    );

    let printed =
        ["GRUB_TIMEOUT=7 replaces 9", "wrote /etc/default/grub"].map(|line| Event::Output {
            step: StepId::new(1),
            data: format!("{line}\r\n"),
        });

    assert_eq!(events, printed);
}

#[test]
fn the_file_as_it_was_stays_beside_it_and_no_temporary_file_is_left() {
    let root = system(BEFORE.as_bytes());

    edit_grub_defaults(root.path(), &settings()).unwrap();

    let mut names: Vec<String> = fs::read_dir(root.path().join("etc/default"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();

    names.sort();
    assert_eq!(names, ["grub", "grub.bak"]);
    assert_eq!(
        fs::read_to_string(root.path().join("etc/default/grub.bak")).unwrap(),
        BEFORE
    );
}

#[test]
fn a_file_that_already_says_it_is_not_written() {
    let root = system(after().as_bytes());

    assert_eq!(
        edit_grub_defaults(root.path(), &settings()).unwrap().change,
        FileChange::Unchanged
    );
    assert!(!root.path().join("etc/default/grub.bak").exists());
}

/// Without the file GRUB is not the boot loader. Creating it would make
/// the page of a systemd-boot system look editable.
#[test]
fn a_missing_file_is_never_created() {
    let root = tempfile::tempdir().unwrap();

    edit_grub_defaults(root.path(), &settings()).unwrap_err();
    assert!(!root.path().join("etc").exists());

    fs::create_dir_all(root.path().join("etc/default")).unwrap();

    let error = edit_grub_defaults(root.path(), &settings()).unwrap_err();

    assert!(matches!(error, GrubError::Missing), "{error}");
    assert!(!file(root.path()).exists());
}

#[test]
fn a_symlinked_folder_or_file_is_refused() {
    let elsewhere = tempfile::tempdir().unwrap();
    let target = elsewhere.path().join("grub");
    fs::write(&target, BEFORE).unwrap();

    let linked_folder = tempfile::tempdir().unwrap();
    fs::create_dir_all(linked_folder.path().join("etc")).unwrap();
    symlink(elsewhere.path(), linked_folder.path().join("etc/default")).unwrap();

    edit_grub_defaults(linked_folder.path(), &settings()).unwrap_err();

    let linked_file = tempfile::tempdir().unwrap();
    fs::create_dir_all(linked_file.path().join("etc/default")).unwrap();
    symlink(&target, file(linked_file.path())).unwrap();

    edit_grub_defaults(linked_file.path(), &settings()).unwrap_err();
    assert_eq!(fs::read_to_string(&target).unwrap(), BEFORE);
    assert_eq!(fs::read_dir(elsewhere.path()).unwrap().count(), 1);
}

#[test]
fn a_file_that_is_no_text_stays_untouched() {
    let root = system(&[b'G', 0xff, 0xfe, b'\n']);

    edit_grub_defaults(root.path(), &settings()).unwrap_err();
    assert_eq!(
        fs::read(file(root.path())).unwrap(),
        [b'G', 0xff, 0xfe, b'\n']
    );
}

/// The change: a comment line in Latin-1 at the end of the captured file.
#[test]
fn a_file_that_is_no_utf8_names_the_line_and_stays() {
    let before = [BEFORE.as_bytes(), b"# men\xfc\n"].concat();
    let root = system(&before);

    let refused = edit_grub_defaults(root.path(), &settings()).unwrap_err();

    assert_eq!(
        refused.to_string(),
        format!(
            "line {} holds a character that is not saved as UTF-8, so the file stays as it is. \
             Save it as UTF-8 in an editor and try again",
            BEFORE.lines().count() + 1
        )
    );
    assert_eq!(fs::read(file(root.path())).unwrap(), before);
}
