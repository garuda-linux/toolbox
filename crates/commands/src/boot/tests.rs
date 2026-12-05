use toolbox_cli::Exit;
use toolbox_cli::args::{BootKey, BootSet, Confirm, DkmsBuild};
use toolbox_plan::{
    DefaultEntry, DkmsModuleName, DkmsVersion, GrubMenu, GrubPlatform, GrubState, GrubTimeout,
    KernelRelease, MenuEntryId,
};
use toolbox_state::Snapshot;
use toolbox_state::boot::CurrentGrub;
use toolbox_state::kernels::DkmsState;
use toolbox_state::parts::InstalledPackages;
use toolbox_system::Host;

use super::{BootView, build, default_kernel, set};

/// `/etc/default/grub` and `grub.cfg` of a Garuda Mokka install, UUIDs
/// of `grub.cfg` replaced by `x`.
const DEFAULTS: &str = toolbox_plan::testing::grub::INSTALLED_DEFAULT_GRUB;
const GRUB_CFG: &str = toolbox_plan::testing::grub::INSTALLED_GRUB_CFG;

fn grub() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(Host::default());
    snapshot.insert(CurrentGrub(GrubState::read(DEFAULTS)));
    snapshot.insert(InstalledPackages::default());
    snapshot
}

fn setting(key: BootKey, value: &str) -> BootSet {
    BootSet {
        key,
        value: value.to_owned(),
        confirm: Confirm::default(),
    }
}

#[test]
fn a_new_timeout_is_one_grub_write() {
    let plan = set(&setting(BootKey::Timeout, "3"), &grub()).unwrap();
    let text = format!("{:?}", plan.steps());
    assert!(text.contains("Timeout"), "{text}");
}

#[test]
fn a_switch_takes_on_or_off_only() {
    let refused = set(&setting(BootKey::Quiet, "maybe"), &grub()).unwrap_err();
    assert!(refused.message().contains("neither on nor off"));

    set(&setting(BootKey::Quiet, "off"), &grub()).unwrap();
}

#[test]
fn a_timeout_outside_the_page_s_range_is_refused_with_its_rule() {
    let refused = set(&setting(BootKey::Timeout, "9000"), &grub()).unwrap_err();
    assert_eq!(refused.exit(), Exit::PageRule);
}

#[test]
fn without_grub_every_setting_is_refused() {
    let refused = set(&setting(BootKey::Timeout, "3"), &Snapshot::default()).unwrap_err();
    assert_eq!(refused.exit(), Exit::PageRule);
}

#[test]
fn remember_off_after_saved_boots_the_first_entry() {
    let mut system = grub();
    let saved = DEFAULTS.replace("GRUB_DEFAULT=0", "GRUB_DEFAULT=saved");
    system.insert(CurrentGrub(GrubState::read(&saved)));

    let plan = set(&setting(BootKey::Remember, "off"), &system).unwrap();
    let text = format!("{:?}", plan.steps());

    assert!(!text.contains("\"saved\""), "{text}");
    assert!(text.contains("Entry(\"0\")"), "{text}");
}

#[test]
fn a_kernel_s_entry_becomes_the_default() {
    let menu = GrubMenu::for_platform(GRUB_CFG, GrubPlatform::Efi);
    let plan = default_kernel(&"linux-garuda".parse().unwrap(), &menu, &grub()).unwrap();
    let text = format!("{:?}", plan.steps());
    assert!(text.contains("gnulinux-linux-garuda-advanced-"), "{text}");

    let refused = default_kernel(&"linux-zen".parse().unwrap(), &menu, &grub()).unwrap_err();
    assert_eq!(refused.exit(), Exit::Unavailable);
}

#[test]
fn without_pacman_s_databases_no_build_is_planned() {
    let args = DkmsBuild {
        kernel: None,
        confirm: Confirm::default(),
    };

    let refused = build(&args, &[], &Snapshot::default()).unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
    assert_eq!(
        refused.message(),
        "not available: pacman's databases could not be read"
    );
}

/// The module is a plain name in JSON.
#[test]
fn a_module_row_as_json_keeps_its_module_as_a_string() {
    use super::ModuleRow;

    let row = ModuleRow {
        module: DkmsModuleName::new("nvidia").unwrap(),
        version: DkmsVersion::new("550.1").unwrap(),
        kernel: Some(KernelRelease::new("6.18.60-1-lts").unwrap()),
        state: DkmsState::Installed,
    };

    assert_eq!(
        serde_json::to_string(&row).unwrap(),
        r#"{"id":"nvidia","version":"550.1","kernel":"6.18.60-1-lts","state":"installed"}"#
    );
}

#[test]
fn a_module_built_for_no_kernel_has_a_null_kernel_in_json() {
    use super::ModuleRow;

    let row = serde_json::to_value(ModuleRow {
        module: DkmsModuleName::new("v4l2loopback").unwrap(),
        version: DkmsVersion::new("0.15.4").unwrap(),
        kernel: None,
        state: DkmsState::Added,
    })
    .unwrap();

    assert_eq!(row["kernel"], serde_json::Value::Null);
    assert_eq!(row["state"], "added");
}

#[test]
fn dkms_modules_are_marked_by_their_build() {
    use toolbox_cli::output::Mark;

    use super::{ModuleRow, module_listing};

    let row = |module: &str, state| ModuleRow {
        module: DkmsModuleName::new(module).unwrap(),
        version: DkmsVersion::new("1.0").unwrap(),
        kernel: Some(KernelRelease::new("6.1.0").unwrap()),
        state,
    };

    let rows = [
        row("nvidia", DkmsState::Installed),
        row("zfs", DkmsState::Built),
        row("vbox", DkmsState::Added),
        row("v4l2", DkmsState::Broken),
    ];

    let listing = module_listing(&rows.iter().collect::<Vec<_>>());
    let marks: Vec<Mark> = listing.rows.iter().map(|shown| shown.mark).collect();

    assert_eq!(marks, [Mark::On, Mark::On, Mark::Off, Mark::Problem]);
    assert_eq!(listing.head, Vec::<&str>::new());
    assert_eq!(listing.summary.as_deref(), Some("4, 2 built, 1 broken"));
    assert_eq!(listing.hint.as_deref(), Some("garuda-toolbox dkms build"));

    let built = module_listing(&rows[..2].iter().collect::<Vec<_>>());
    assert_eq!(built.summary.as_deref(), Some("2, 2 built"));
    assert_eq!(built.hint, None);
}

#[test]
fn boot_entries_name_the_command_that_takes_them() {
    use toolbox_core::features::boot::view::entries;

    use super::entry_listing;

    let rows = entries(Some(&GrubMenu::for_platform(GRUB_CFG, GrubPlatform::Efi)));
    let listing = entry_listing(&rows);

    assert_eq!(listing.summary.as_deref(), Some(&*rows.len().to_string()));
    assert_eq!(listing.head, ["ENTRY", "TITLE"]);
    assert_eq!(
        listing.hint.as_deref(),
        Some("garuda-toolbox boot set default <entry>")
    );
}

#[test]
fn a_dkms_row_as_json_names_its_state() {
    use super::ModuleRow;

    let row = serde_json::to_value(ModuleRow {
        module: DkmsModuleName::new("nvidia").unwrap(),
        version: DkmsVersion::new("1.0").unwrap(),
        kernel: Some(KernelRelease::new("6.1.0").unwrap()),
        state: DkmsState::Installed,
    })
    .unwrap();

    assert_eq!(row["id"], "nvidia");
    assert_eq!(row["state"], "installed");
    assert!(row.get("status").is_none(), "{row}");
}

/// The value `boot set default` takes, named like every other list's id.
#[test]
fn a_boot_entry_as_json_has_its_id() {
    use toolbox_core::features::boot::view::{BootEntryId, EntryRow};
    use toolbox_plan::{LoaderEntryId, MenuEntryId};

    let row = |entry| {
        serde_json::to_string(&EntryRow {
            entry,
            title: toolbox_text::plain("Garuda Linux"),
            parent: None,
        })
        .unwrap()
    };

    assert_eq!(
        row(BootEntryId::Grub(
            MenuEntryId::new("gnulinux-simple-1").unwrap()
        )),
        r#"{"id":"gnulinux-simple-1","title":"Garuda Linux","parent":null}"#
    );
    assert_eq!(
        row(BootEntryId::SdBoot(
            LoaderEntryId::new("garuda-linux-zen.conf").unwrap()
        )),
        r#"{"id":"garuda-linux-zen.conf","title":"Garuda Linux","parent":null}"#
    );
}

/// A refused boot change under `--json` is one JSON Lines error on standard
/// output, and the exit code is the refusal's.
#[test]
fn a_refused_boot_change_under_json_is_one_error_line() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let planned = set(&setting(BootKey::Timeout, "3"), &Snapshot::default());
    let confirm = Confirm {
        yes: true,
        json: true,
        ..Confirm::default()
    };

    let mut out = Vec::new();
    let exit = crate::act::run(
        planned,
        confirm,
        None,
        &runtime,
        &mut crate::out::Out::new(&mut out, crate::out::OutputSettings::default()),
    );

    let text = String::from_utf8(out).unwrap();
    assert_eq!(exit, Exit::PageRule);
    assert!(
        text.starts_with(r#"{"schema":1,"event":"error","message":"#),
        "{text}"
    );
    assert_eq!(text.lines().count(), 1, "{text}");
}

/// Default, background and theme are one string each, and an unset picture
/// is null, as every unset field of the JSON.
#[test]
fn a_boot_view_as_json_keeps_its_strings() {
    let view = BootView {
        default: Ok(DefaultEntry::Entry(MenuEntryId::new("0").unwrap())),
        remember: false,
        timeout: GrubTimeout::new(5).ok(),
        parameters: None,
        submenus: true,
        os_prober: false,
        background: None,
        theme: Some(Err(toolbox_text::plain("/usr/share/a b/theme.txt"))),
    };

    assert_eq!(
        serde_json::to_string(&view).unwrap(),
        r#"{"default":"0","remember":false,"timeout":5,"parameters":null,"submenus":true,"os_prober":false,"background":null,"theme":"/usr/share/a b/theme.txt"}"#
    );
}

#[test]
fn none_clears_the_picture_and_an_empty_path_is_refused() {
    if let Err(refused) = set(&setting(BootKey::Background, "none"), &grub()) {
        assert_eq!(refused.exit(), Exit::Success, "{refused:?}");
    }

    let empty = set(&setting(BootKey::Background, ""), &grub()).unwrap_err();
    assert_eq!(empty.exit(), Exit::PageRule);
}
