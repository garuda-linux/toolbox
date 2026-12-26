mod dkms;
mod setting;
mod show;

use toolbox_cli::Exit;
use toolbox_cli::args::{BootKey, BootSet, Confirm, DkmsBuild};
use toolbox_plan::{
    DefaultEntry, DkmsModuleName, DkmsVersion, GrubMenu, GrubPlatform, GrubState, GrubTimeout,
    KernelRelease, MenuEntryId,
};
use toolbox_state::Snapshot;
use toolbox_state::boot::CurrentGrub;
use toolbox_state::parts::InstalledPackages;
use toolbox_state::probes::{FailedProbes, Probe};
use toolbox_system::Host;

use super::modules::DkmsRowState;
use super::show::without_settings;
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

fn menu() -> GrubMenu {
    GrubMenu::for_platform(GRUB_CFG, GrubPlatform::Efi)
}

/// The menu as the helper reads it.
fn read() -> impl FnOnce() -> Option<GrubMenu> {
    || Some(menu())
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
    let plan = set(&setting(BootKey::Timeout, "3"), &grub(), read())
        .unwrap()
        .plan();

    let text = format!("{:?}", plan.steps());
    assert!(text.contains("Timeout"), "{text}");
}

#[test]
fn a_switch_takes_on_or_off_only() {
    let refused = set(&setting(BootKey::Quiet, "maybe"), &grub(), read()).unwrap_err();

    assert!(refused.message().contains("neither on nor off"));

    drop(set(&setting(BootKey::Quiet, "off"), &grub(), read()).unwrap());
}

#[test]
fn without_grub_every_setting_is_refused() {
    let refused = set(
        &setting(BootKey::Timeout, "3"),
        &Snapshot::default(),
        read(),
    )
    .unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
}

#[test]
fn remember_off_after_saved_boots_the_first_entry() {
    let mut system = grub();
    let saved = DEFAULTS.replace("GRUB_DEFAULT=0", "GRUB_DEFAULT=saved");
    system.insert(CurrentGrub(GrubState::read(&saved)));

    let plan = set(&setting(BootKey::Remember, "off"), &system, read())
        .unwrap()
        .plan();

    let text = format!("{:?}", plan.steps());

    assert!(!text.contains("\"saved\""), "{text}");
    assert!(text.contains("Entry(\"0\")"), "{text}");
}

#[test]
fn a_kernel_s_entry_becomes_the_default() {
    let menu = menu();
    let plan = default_kernel(&"linux-garuda".parse().unwrap(), &menu, &grub())
        .unwrap()
        .plan();

    let text = format!("{:?}", plan.steps());
    assert!(text.contains("gnulinux-linux-garuda-advanced-"), "{text}");

    let refused = default_kernel(&"linux-zen".parse().unwrap(), &menu, &grub()).unwrap_err();
    assert_eq!(refused.exit(), Exit::Unavailable);
}

#[test]
fn a_kernel_that_is_the_default_already_is_named_by_its_entry() {
    let menu = menu();
    let kernel = "linux-garuda".parse().unwrap();
    let entry = menu.kernel_entry(&kernel).unwrap();
    let mut system = grub();
    let chosen = DEFAULTS.replace(
        "GRUB_DEFAULT=0",
        &format!("GRUB_DEFAULT=\"{}\"", entry.id.as_str()),
    );

    system.insert(CurrentGrub(GrubState::read(&chosen)));

    let refused = default_kernel(&kernel, &menu, &system).unwrap_err();

    assert_eq!(
        refused.message(),
        format!(
            "Nothing to do: `{}` is the default entry already.",
            entry.title.as_str()
        )
    );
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
        state: DkmsRowState::Installed,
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
        state: DkmsRowState::Added,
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
        row("nvidia", DkmsRowState::Installed),
        row("zfs", DkmsRowState::Built),
        row("vbox", DkmsRowState::Added),
        row("v4l2", DkmsRowState::Broken),
    ];

    let listing = module_listing(&rows.iter().collect::<Vec<_>>());
    let marks: Vec<Mark> = listing.rows.iter().map(|shown| shown.mark).collect();

    assert_eq!(marks, [Mark::On, Mark::On, Mark::Off, Mark::Problem]);
    assert_eq!(listing.head, Vec::<&str>::new());
    assert_eq!(listing.summary.as_deref(), Some("4, 2 built, 1 broken"));
    assert_eq!(listing.hint.as_deref(), Some("garuda-toolbox dkms build"));

    let built = module_listing(&rows[..2].iter().collect::<Vec<_>>());
    assert_eq!(built.summary.as_deref(), Some("2, 2 built"));
    assert_eq!(built.hint.as_deref(), Some("garuda-toolbox dkms build"));
}

#[test]
fn boot_entries_name_the_command_that_takes_them() {
    use toolbox_core::features::boot::view::entries;

    use super::entry_listing;

    let rows = entries(Some(&menu()));
    let listing = entry_listing(&rows);

    assert_eq!(listing.summary.as_deref(), Some(&*rows.len().to_string()));
    assert_eq!(listing.head, ["ENTRY", "TITLE"]);
    assert_eq!(
        listing.hint.as_deref(),
        Some("garuda-toolbox boot set default <entry>")
    );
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
        plymouth: None,
    };

    assert_eq!(
        serde_json::to_string(&view).unwrap(),
        r#"{"default":"0","remember":false,"timeout":5,"parameters":null,"submenus":true,"os_prober":false,"background":null,"theme":"/usr/share/a b/theme.txt","plymouth":null}"#
    );
}

#[test]
fn none_clears_the_picture_and_an_empty_path_is_refused() {
    // The capture has the line of the picture commented out.
    let picture = DEFAULTS.replace("#GRUB_BACKGROUND", "GRUB_BACKGROUND");
    let mut snapshot = grub();
    snapshot.insert(CurrentGrub(GrubState::read(&picture)));

    let plan = set(&setting(BootKey::Background, "none"), &snapshot, read())
        .unwrap()
        .plan();

    let text = format!("{:?}", plan.steps());
    assert!(text.contains("Background"), "{text}");

    let nothing = set(&setting(BootKey::Background, "none"), &grub(), read()).unwrap_err();
    assert_eq!(nothing.exit(), Exit::Success);
    assert_eq!(
        nothing.message(),
        "Nothing to do: the menu has no background."
    );

    let empty = set(&setting(BootKey::Background, ""), &grub(), read()).unwrap_err();
    assert_eq!(empty.exit(), Exit::Usage);
}

/// After `dkms remove -k`, dkms no longer names the kernel. The list still
/// shows the module for it, as the Kernels page does.
#[test]
fn a_module_missing_for_a_kernel_with_headers_is_listed() {
    use toolbox_core::testing::features::kernels::system;
    use toolbox_state::kernels::parse_status;

    use super::{module_listing, modules};

    let entries = parse_status(
        "nvidia/550.90.07, 6.13.0-arch1-1, x86_64: installed\n\
         vboxhost/7.1.6_OSE, 6.14.0-arch3-1, x86_64: installed\n",
    );

    let rows = modules(&entries, &system());

    let shown: Vec<(&str, Option<&str>, DkmsRowState)> = rows
        .iter()
        .map(|row| {
            let kernel = row.kernel.as_ref().map(KernelRelease::as_str);
            (row.module.as_str(), kernel, row.state)
        })
        .collect();

    assert_eq!(
        shown,
        [
            ("nvidia", Some("6.13.0-arch1-1"), DkmsRowState::Installed),
            ("nvidia", Some("6.14.0-arch3-1"), DkmsRowState::Missing),
            ("vboxhost", Some("6.14.0-arch3-1"), DkmsRowState::Installed),
        ]
    );
    assert_eq!(serde_json::to_value(&rows[1]).unwrap()["state"], "missing");

    let listing = module_listing(&rows.iter().collect::<Vec<_>>());
    assert_eq!(listing.summary.as_deref(), Some("3, 2 built, 1 missing"));
    assert_eq!(listing.hint.as_deref(), Some("garuda-toolbox dkms build"));
}

/// Without pacman's databases no kernel is known, and the list is dkms's.
#[test]
fn without_kernels_the_list_is_what_dkms_said() {
    use toolbox_state::kernels::parse_status;

    use super::modules;

    let entries = parse_status("vboxhost/7.1.6_OSE: added\n");
    let rows = modules(&entries, &Snapshot::default());

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].kernel, None);
}

#[test]
fn settings_that_could_not_be_read_are_no_other_boot_loader() {
    let mut snapshot = Snapshot::default();
    assert_eq!(
        without_settings(&snapshot),
        "GRUB is not the boot loader here"
    );

    snapshot.insert(FailedProbes::new([Probe::Grub]));
    assert_eq!(
        without_settings(&snapshot),
        "the GRUB settings in /etc/default/grub could not be read"
    );
}
