mod background;
mod flags;
mod recheck;
pub(super) mod sdboot;
mod sdboot_view;

use strum::VariantArray as _;
use toolbox_plan::{
    DefaultEntry, GrubKey, GrubPicture, GrubSetting, GrubState, GrubThemeFile, GrubTimeout,
    KernelParameter, MenuEntryId, Toggle,
};
use toolbox_state::boot::{CurrentGrub, PlymouthState};
use toolbox_state::parts::InstalledPackages;

use super::{
    Flag, Refusal, add_parameter, parameters, plymouth_queued, remove_parameter, set, set_flag,
    set_plymouth_theme, set_remember, shown,
};
use crate::domains::{GrubDefaults, PlymouthThemes};
use crate::test_support::{packages, plymouth_theme};
use crate::{ChangeSet, Single, Snapshot};

pub(super) const LIMA: &str = toolbox_plan::testing::grub::LIMA_DEFAULT_GRUB;

/// [`LIMA`] with `line` in place of its kernel command line, which is
/// `loglevel=3 quiet` there.
fn lima_line(line: &str) -> String {
    LIMA.replacen("GRUB_CMDLINE_LINUX_DEFAULT=\"loglevel=3 quiet\"", line, 1)
}

/// [`LIMA`] with `words` as its kernel command line.
pub(super) fn lima_cmdline(words: &str) -> String {
    lima_line(&format!("GRUB_CMDLINE_LINUX_DEFAULT=\"{words}\""))
}

pub(super) fn system(defaults: &str, installed: &[&str]) -> Snapshot {
    let mut snapshot = Snapshot::default();

    snapshot.insert(CurrentGrub(GrubState::read(defaults)));
    snapshot.insert(InstalledPackages(packages(installed)));
    snapshot
}

pub(super) fn with_plymouth(mut snapshot: Snapshot) -> Snapshot {
    snapshot.insert(PlymouthState {
        themes: vec![plymouth_theme("bgrt"), plymouth_theme("spinner")],
        current: Some(plymouth_theme("bgrt")),
    });
    snapshot
}

fn entry(id: &str) -> MenuEntryId {
    MenuEntryId::new(id).unwrap()
}

fn parameter(text: &str) -> KernelParameter {
    KernelParameter::new(text).unwrap()
}

/// The line a queued change makes of the one in `snapshot`.
fn queued_line(changes: &ChangeSet, snapshot: &Snapshot) -> Option<String> {
    GrubDefaults::queued(changes, GrubKey::KernelParameters)?;
    parameters(snapshot, changes)
        .ok()
        .map(|list| list.to_string())
}

#[test]
fn without_the_grub_file_nothing_is_shown_and_nothing_queues() {
    let empty = Snapshot::default();
    let mut changes = ChangeSet::default();

    assert_eq!(shown(&empty, &changes), None);
    assert_eq!(
        set(
            GrubSetting::Timeout(GrubTimeout::new(3).unwrap()),
            &mut changes,
            &empty
        ),
        Err(Refusal::Unavailable)
    );
    assert_eq!(
        set(
            GrubSetting::Default(DefaultEntry::Entry(entry("0"))),
            &mut changes,
            &empty
        ),
        Err(Refusal::Unavailable)
    );
    assert_eq!(
        set_flag(Flag::Splash, Toggle::On, &mut changes, &empty),
        Err(Refusal::Unavailable)
    );
    assert_eq!(
        add_parameter(parameter("quiet"), &mut changes, &empty),
        Err(Refusal::Unavailable)
    );
    assert_eq!(
        set_remember(Toggle::On, entry("0"), &mut changes, &empty),
        Err(Refusal::Unavailable)
    );
    assert_eq!(
        set(GrubSetting::Background(None), &mut changes, &empty),
        Err(Refusal::Unavailable)
    );
    assert_eq!(
        set(GrubSetting::Theme(None), &mut changes, &empty),
        Err(Refusal::Unavailable)
    );
    assert!(changes.is_empty());
}

#[test]
fn the_page_shows_the_file_with_the_queue_on_top() {
    let state = system(LIMA, &[]);
    let mut changes = ChangeSet::default();
    let before = shown(&state, &changes).unwrap();

    assert_eq!(before.default, Ok(DefaultEntry::Entry(entry("0"))));
    assert_eq!(before.timeout, GrubTimeout::new(5).ok());
    assert!(!before.remember && before.submenus.is_on() && before.os_prober.is_on());

    set(
        GrubSetting::Timeout(GrubTimeout::new(9).unwrap()),
        &mut changes,
        &state,
    )
    .unwrap();
    set(
        GrubSetting::Default(DefaultEntry::Entry(entry("a>b"))),
        &mut changes,
        &state,
    )
    .unwrap();
    set(
        GrubSetting::Background(Some(GrubPicture::new("/usr/share/a.png").unwrap())),
        &mut changes,
        &state,
    )
    .unwrap();
    set(
        GrubSetting::Theme(Some(
            GrubThemeFile::new("/usr/share/grub/themes/x/theme.txt").unwrap(),
        )),
        &mut changes,
        &state,
    )
    .unwrap();

    let after = shown(&state, &changes).unwrap();

    assert_eq!(after.default, Ok(DefaultEntry::Entry(entry("a>b"))));
    assert_eq!(after.timeout, GrubTimeout::new(9).ok());
    assert_eq!(
        after.background,
        Some(Ok(GrubPicture::new("/usr/share/a.png").unwrap()))
    );
    assert_eq!(
        after.theme,
        Some(Ok(
            GrubThemeFile::new("/usr/share/grub/themes/x/theme.txt").unwrap()
        ))
    );
    assert_eq!(changes.len(), 4);
}

#[test]
fn parameters_are_added_once_and_removed_from_the_queued_list() {
    let state = system(LIMA, &[]);
    let mut changes = ChangeSet::default();

    add_parameter(parameter("nowatchdog"), &mut changes, &state).unwrap();
    add_parameter(parameter("nowatchdog"), &mut changes, &state).unwrap();
    add_parameter(parameter("ibt=off"), &mut changes, &state).unwrap();
    assert_eq!(
        queued_line(&changes, &state).as_deref(),
        Some("loglevel=3 quiet nowatchdog ibt=off")
    );

    remove_parameter("loglevel=3", &mut changes, &state).unwrap();
    assert_eq!(
        parameters(&state, &changes).unwrap().to_string(),
        "quiet nowatchdog ibt=off"
    );

    remove_parameter("nowatchdog", &mut changes, &state).unwrap();
    remove_parameter("ibt=off", &mut changes, &state).unwrap();
    add_parameter(parameter("loglevel=3"), &mut changes, &state).unwrap();

    assert!(changes.is_empty(), "the word is back in its place");
}

#[test]
fn taking_an_added_parameter_back_empties_the_queue() {
    let state = system(LIMA, &[]);
    let mut changes = ChangeSet::default();

    add_parameter(parameter("nowatchdog"), &mut changes, &state).unwrap();
    remove_parameter("nowatchdog", &mut changes, &state).unwrap();

    assert!(changes.is_empty());
}

#[test]
fn the_switches_write_their_parameters() {
    let state = system(LIMA, &["plymouth"]);
    let mut changes = ChangeSet::default();

    set_flag(Flag::MitigationsOff, Toggle::On, &mut changes, &state).unwrap();
    set_flag(Flag::SysRq, Toggle::On, &mut changes, &state).unwrap();
    set_flag(Flag::Splash, Toggle::On, &mut changes, &state).unwrap();
    set_flag(Flag::Quiet, Toggle::Off, &mut changes, &state).unwrap();

    assert_eq!(
        queued_line(&changes, &state).as_deref(),
        Some("loglevel=3 mitigations=off sysrq_always_enabled=1 splash")
    );
    assert_eq!(changes.len(), 1, "Plymouth is installed already");

    for flag in [Flag::MitigationsOff, Flag::SysRq, Flag::Splash] {
        set_flag(flag, Toggle::Off, &mut changes, &state).unwrap();
    }

    set_flag(Flag::Quiet, Toggle::On, &mut changes, &state).unwrap();
    assert!(
        changes.is_empty(),
        "the file says `loglevel=3 quiet` already"
    );
}

#[test]
fn the_splash_queues_plymouth_while_it_is_missing() {
    let state = system(LIMA, &[]);
    let mut changes = ChangeSet::default();

    set_flag(Flag::Splash, Toggle::On, &mut changes, &state).unwrap();
    assert!(plymouth_queued(&changes));
    assert_eq!(changes.len(), 2);

    set_flag(Flag::Splash, Toggle::Off, &mut changes, &state).unwrap();
    assert!(!plymouth_queued(&changes));
    assert!(changes.is_empty());
}

/// A command line the page could not write back word for word stays as
/// the administrator wrote it.
#[test]
fn a_command_line_with_quotes_a_variable_or_an_extension_is_left_alone() {
    for line in [
        "GRUB_CMDLINE_LINUX_DEFAULT='quiet acpi_osi=\"Windows 2015\"'",
        "GRUB_CMDLINE_LINUX_DEFAULT=\"quiet $EXTRA\"",
        "GRUB_CMDLINE_LINUX_DEFAULT=\"quiet\"\nGRUB_CMDLINE_LINUX_DEFAULT+=\" splash\"",
    ] {
        let state = system(&lima_line(line), &[]);
        let mut changes = ChangeSet::default();

        assert_eq!(shown(&state, &changes).unwrap().parameters, None, "{line}");
        assert_eq!(
            add_parameter(parameter("splash"), &mut changes, &state),
            Err(Refusal::CustomCommandLine)
        );
        assert_eq!(
            set_flag(Flag::Quiet, Toggle::Off, &mut changes, &state),
            Err(Refusal::CustomCommandLine)
        );
        assert_eq!(
            remove_parameter("quiet", &mut changes, &state),
            Err(Refusal::CustomCommandLine)
        );
        assert!(changes.is_empty());
    }
}

#[test]
fn a_full_command_line_takes_no_more() {
    let many: Vec<String> = (0_u32..128_u32)
        .map(|number| format!("p{number}"))
        .collect();

    let state = system(&lima_cmdline(&many.join(" ")), &[]);
    let mut changes = ChangeSet::default();

    assert_eq!(
        add_parameter(parameter("one-more"), &mut changes, &state),
        Err(Refusal::TooManyParameters)
    );
    assert!(changes.is_empty());
}

#[test]
fn remembering_sets_both_variables_and_forgetting_names_an_entry_again() {
    let state = system(LIMA, &[]);
    let mut changes = ChangeSet::default();

    set_remember(Toggle::On, entry("fallback"), &mut changes, &state).unwrap();
    assert_eq!(
        GrubDefaults::queued(&changes, GrubKey::Default),
        Some(GrubSetting::Default(DefaultEntry::Saved))
    );
    assert_eq!(
        GrubDefaults::queued(&changes, GrubKey::SaveDefault),
        Some(GrubSetting::SaveDefault(Toggle::On))
    );
    assert!(shown(&state, &changes).unwrap().remember);

    set_remember(Toggle::Off, entry("fallback"), &mut changes, &state).unwrap();
    assert!(changes.is_empty(), "the file names entry 0 already");

    // The capture with its commented-out `GRUB_SAVEDEFAULT` in use.
    let saved = LIMA
        .replacen("GRUB_DEFAULT=0", "GRUB_DEFAULT=saved", 1)
        .replacen("#GRUB_SAVEDEFAULT=true", "GRUB_SAVEDEFAULT=true", 1);

    let saved = system(&saved, &[]);

    assert!(shown(&saved, &changes).unwrap().remember);
    set_remember(
        Toggle::Off,
        entry("gnulinux-simple-1"),
        &mut changes,
        &saved,
    )
    .unwrap();
    assert_eq!(
        GrubDefaults::queued(&changes, GrubKey::Default),
        Some(GrubSetting::Default(DefaultEntry::Entry(entry(
            "gnulinux-simple-1"
        ))))
    );
    assert_eq!(
        GrubDefaults::queued(&changes, GrubKey::SaveDefault),
        Some(GrubSetting::SaveDefault(Toggle::Off))
    );
}

/// The capture with `GRUB_DEFAULT="saved"`: its `GRUB_SAVEDEFAULT` stays
/// commented out, so GRUB remembers nothing.
#[test]
fn a_saved_default_without_savedefault_does_not_remember() {
    let saved = system(
        &LIMA.replace("GRUB_DEFAULT=0", "GRUB_DEFAULT=\"saved\""),
        &[],
    );

    assert!(!shown(&saved, &ChangeSet::default()).unwrap().remember);
}

#[test]
fn only_an_installed_plymouth_theme_can_be_chosen() {
    let without = system(LIMA, &[]);
    let with = with_plymouth(system(LIMA, &["plymouth"]));
    let mut changes = ChangeSet::default();

    assert_eq!(
        set_plymouth_theme(plymouth_theme("spinner"), &mut changes, &without),
        Err(Refusal::UnknownTheme)
    );
    assert_eq!(
        set_plymouth_theme(plymouth_theme("no-such-theme"), &mut changes, &with),
        Err(Refusal::UnknownTheme)
    );
    assert!(changes.is_empty());

    set_plymouth_theme(plymouth_theme("spinner"), &mut changes, &with).unwrap();
    assert_eq!(
        changes.wish::<PlymouthThemes>(&Single),
        Some(&plymouth_theme("spinner"))
    );

    set_plymouth_theme(plymouth_theme("bgrt"), &mut changes, &with).unwrap();
    assert!(changes.is_empty(), "the theme in use is no change");
}

/// The capture names Garuda's GRUB theme and no `GRUB_BACKGROUND`.
#[test]
fn clearing_picture_and_theme_queues_only_when_one_is_set() {
    let state = system(LIMA, &[]);
    let mut changes = ChangeSet::default();

    set(GrubSetting::Background(None), &mut changes, &state).unwrap();
    assert!(changes.is_empty());

    set(GrubSetting::Theme(None), &mut changes, &state).unwrap();
    assert_eq!(shown(&state, &changes).unwrap().theme, None);
    assert_eq!(changes.len(), 1);
}

#[test]
fn every_switch_has_its_kernel_parameter() {
    for &flag in Flag::VARIANTS {
        assert_eq!(flag.kernel_parameter().as_str(), flag.parameter());
    }
}
