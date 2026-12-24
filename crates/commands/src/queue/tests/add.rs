use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, GroupArgs, QueueAdd};
use toolbox_core::ChangeSet;
use toolbox_core::features::boot::edit::Edit;
use toolbox_plan::{GrubState, Toggle};
use toolbox_services::catalogs::Catalogs;
use toolbox_state::Snapshot;
use toolbox_state::accounts::Accounts;
use toolbox_state::boot::{BootLoader, CurrentGrub};
use toolbox_state::parts::InstalledPackages;

use super::super::added::add_change;
use super::super::{Context, Failed, add};
use super::Kept;
use crate::accounts::group_onto;
use crate::boot::edit_onto;
use crate::out::{Out, OutputSettings};
use crate::testing::{NoAur, under_json};

/// The help of the command after `queue add` is asked for as any help is.
#[test]
fn help_of_the_change_after_queue_add_is_no_usage_error() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let store = Kept::new(&[]);
    let context = Context {
        store: &store,
        catalogs: &Catalogs::default(),
        system: &Snapshot::default(),
        runtime: &runtime,
        aur: &NoAur,
    };

    let args = QueueAdd {
        change: ["toggle", "on", "--help"].map(str::to_owned).to_vec(),
    };

    let (exit, _, _) = under_json(|out| add(&args, &context, out));

    assert_eq!(exit, Exit::Success);
}

/// The groups domain refuses a second new group of one name, which the
/// queue holds already.
#[test]
fn a_group_the_queue_adds_already_is_nothing_to_do() {
    let mut system = Snapshot::default();
    system.insert(Accounts {
        users: Vec::new(),
        groups: Vec::new(),
    });

    let args = GroupArgs {
        group: "gtqa".parse().unwrap(),
        confirm: Confirm::default(),
    };

    let store = Kept::new(&[]);
    let build = |changes: &mut ChangeSet| group_onto(&args, Toggle::On, &system, changes);

    add_change(&store, &system, build).unwrap();
    let failed = add_change(&store, &system, build).unwrap_err();

    assert!(matches!(failed, Failed::Nothing), "{failed:?}");
}

/// The system has firefox already, so the click queues nothing and the
/// queue has no part in it.
#[test]
fn a_change_the_system_has_already_says_so_and_not_the_queue() {
    let kept = Kept::new(&[]);
    let mut system = Snapshot::default();
    system.insert(InstalledPackages(["firefox".parse().unwrap()].into()));

    let failed =
        add_change(&kept, &system, super::want("firefox", Toggle::On, &system)).unwrap_err();

    assert!(matches!(failed, Failed::Met), "{failed:?}");
    assert_eq!(failed.exit(), Exit::Success);

    let mut written = Vec::new();
    let mut out = Out::new(&mut written, OutputSettings::default());
    failed.say(&mut out);
    drop(out);

    assert_eq!(
        written,
        b"Nothing to do: the system is like this already.\n"
    );
}

/// The parameters are one change, so the queue's holds more than the one
/// asked for.
#[test]
fn a_kernel_parameter_the_queue_holds_among_others_is_the_queues() {
    let mut system = Snapshot::default();
    system.insert(BootLoader::Grub);
    system.insert(CurrentGrub(GrubState::read(
        "GRUB_CMDLINE_LINUX_DEFAULT='quiet'\n",
    )));

    let store = Kept::new(&[]);
    let add = |parameter: &str| {
        let edit = Edit::AddParameter {
            text: parameter.to_owned(),
            confirmed: false,
        };

        add_change(&store, &system, |changes| {
            edit_onto(edit.clone(), &system, changes)
        })
    };

    add("gtb=1").unwrap();
    add("gtb=2").unwrap();

    let queued = add("gtb=1").unwrap_err();
    assert!(matches!(queued, Failed::Nothing), "{queued:?}");

    let met = add("quiet").unwrap_err();
    assert!(!matches!(met, Failed::Nothing), "{met:?}");
}
