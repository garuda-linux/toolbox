use toolbox_plan::testing::grub::adds;
use toolbox_plan::{KernelParameters, ParametersChange, PlymouthTheme};
use toolbox_state::boot::{CmdlineSource, KernelCmdline};

use super::{KernelKey, KernelSetting, SdBootKernel, SdBootKernelDomain};
use crate::test_support::{commands, failed_at, outcomes, plymouth_theme, stopped_at};
use crate::{ChangeSet, Domain as _, Snapshot, Summary, SummaryCode, plan};

/// `/etc/kernel/cmdline` of the Garuda Lima image.
const CMDLINE: &str = toolbox_state::testing::boot::KERNEL_CMDLINE;

fn image() -> Snapshot {
    let mut snapshot = Snapshot::default();

    snapshot.insert(SdBootKernel {
        cmdline: KernelCmdline::read(CMDLINE, CmdlineSource::KernelFile),
        theme: None,
    });
    snapshot
}

fn without_quiet() -> ParametersChange {
    let current = KernelParameters::parse(CMDLINE).unwrap();

    ParametersChange::between(&current, &current.clone().without("quiet"))
}

fn theme() -> PlymouthTheme {
    plymouth_theme("garuda-dr460nized")
}

#[test]
fn a_parameter_the_line_has_drops_out() {
    let state = image();
    let mut changes = ChangeSet::default();

    SdBootKernelDomain::want(
        &mut changes,
        KernelSetting::Parameters(adds("quiet")),
        &state,
    );

    assert!(changes.is_empty());
}

#[test]
fn a_new_command_line_is_written_and_the_ukis_built_without_dracut() {
    let state = image();
    let mut changes = ChangeSet::default();

    SdBootKernelDomain::want(
        &mut changes,
        KernelSetting::Parameters(without_quiet()),
        &state,
    );

    assert_eq!(
        commands(&plan(&changes)),
        [
            "write the parameters without quiet to /etc/kernel/cmdline",
            "kernel-install-uki add, or kernel-install add-all where kernel-install-uki is not installed",
        ]
    );
}

#[test]
fn a_theme_and_a_command_line_share_one_rebuild() {
    let state = image();
    let mut changes = ChangeSet::default();

    SdBootKernelDomain::want(&mut changes, KernelSetting::PlymouthTheme(theme()), &state);
    SdBootKernelDomain::want(
        &mut changes,
        KernelSetting::Parameters(without_quiet()),
        &state,
    );

    let shown = commands(&plan(&changes));

    assert_eq!(shown.len(), 4, "{shown:?}");
    assert!(shown[0].starts_with("write the parameters without quiet"));
    assert_eq!(shown[1], "plymouth-set-default-theme garuda-dr460nized");
    assert!(shown[2].starts_with("dracut-rebuild"));
    assert!(shown[3].starts_with("kernel-install-uki add"));
}

#[test]
fn the_theme_in_use_drops_out() {
    let mut state = image();
    let mut changes = ChangeSet::default();

    state.insert(SdBootKernel {
        cmdline: KernelCmdline::read(CMDLINE, CmdlineSource::KernelFile),
        theme: Some(theme()),
    });
    SdBootKernelDomain::want(&mut changes, KernelSetting::PlymouthTheme(theme()), &state);

    assert!(changes.is_empty());
}

#[test]
fn queued_values_are_read_back_by_their_key() {
    let state = image();
    let mut changes = ChangeSet::default();

    SdBootKernelDomain::want(&mut changes, KernelSetting::PlymouthTheme(theme()), &state);

    assert_eq!(SdBootKernelDomain::queued_theme(&changes), Some(theme()));
    assert_eq!(SdBootKernelDomain::parameters_change(&changes), None);
}

/// The theme is selected, but the UKIs that show it were never built.
#[test]
fn a_failed_uki_rebuild_keeps_the_theme_queued() {
    let mut changes = ChangeSet::default();
    SdBootKernelDomain::want(
        &mut changes,
        KernelSetting::PlymouthTheme(theme()),
        &image(),
    );

    stopped_at(&mut changes, 2);
    let mut themed = image();
    themed.insert(SdBootKernel {
        cmdline: KernelCmdline::read(CMDLINE, CmdlineSource::KernelFile),
        theme: Some(theme()),
    });
    changes.reconcile(&themed);

    assert_eq!(
        outcomes(&changes),
        [("plymouth-theme".to_owned(), failed_at(2))]
    );
}

/// The images are rebuilt with the theme, which the change of the
/// Plymouth theme alone does not do, so the queue words the two apart.
#[test]
fn a_theme_for_the_images_names_the_rebuild() {
    assert_eq!(
        SdBootKernelDomain::summary(
            &KernelKey::PlymouthTheme,
            &KernelSetting::PlymouthTheme(theme())
        ),
        Summary::of(SummaryCode::SdbootPlymouthTheme, "garuda-dr460nized")
    );
}
