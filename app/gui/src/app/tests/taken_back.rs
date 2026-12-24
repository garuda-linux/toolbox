use std::sync::Arc;

use egui_kittest::kittest::Queryable as _;
use toolbox_catalog::ToggleCatalog;
use toolbox_core::ChangeSet;
use toolbox_core::features::packages::aur::{AurNames, toggle};
use toolbox_core::features::toggles;
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::aur::AurRoute;
use toolbox_state::packages::PackageGraph;
use toolbox_state::parts::InstalledPackages;

use super::launch;
use crate::app::Setup;
use crate::catalogs::{Catalogs, Toggles};
use crate::command::AppCommand;
use crate::queue::Queue;

const AUDIO: &str = r#"
[[section]]
id = "audio"
title = "Audio"
icon = "x"

[[section.entry]]
id = "pipewire-support"
title = "PipeWire"
description = "P"
check = { package = "pipewire-support" }
conflicts = ["pulseaudio-support"]

[[section.entry]]
id = "pulseaudio-support"
title = "PulseAudio"
description = "P"
check = { package = "pulseaudio-support" }
conflicts = ["pipewire-support"]
"#;

fn name(text: &str) -> PackageName {
    PackageName::new(text).unwrap()
}

/// `micro` leaves for `micro-git`, so its removal is not taken back alone.
#[test]
fn the_list_of_changes_keeps_a_removal_a_queued_build_needs() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages([name("micro")].into()));
    snapshot.insert(PackageGraph::default());
    snapshot.insert(AurRoute::Accepted);
    snapshot.insert(AurNames {
        names: [name("micro-git")].into(),
        conflicts: [(name("micro-git"), vec![name("micro")])].into(),
    });

    let mut changes = ChangeSet::default();
    toggle(&name("micro"), Toggle::Off, &snapshot, &mut changes).unwrap();
    toggle(&name("micro-git"), Toggle::On, &snapshot, &mut changes).unwrap();

    let mut harness = launch(Setup {
        queue: Queue::in_memory(changes),
        ..Setup::default()
    });

    harness.state_mut().seen = Arc::new(snapshot);
    let ctx = harness.ctx.clone();
    let mut take_back = |package: &str| {
        let [domain] = harness
            .state()
            .queue
            .views()
            .iter()
            .filter(|view| view.key == package)
            .map(|view| view.domain)
            .collect::<Vec<_>>()[..]
        else {
            panic!("{package} is not queued once");
        };

        harness.state_mut().run_app(
            &ctx,
            AppCommand::RemoveChange {
                domain,
                key: package.to_owned(),
            },
        );

        harness.state().queue.changes().len()
    };

    assert_eq!(take_back("micro"), 2);
    assert_eq!(take_back("micro-git"), 1);
    assert_eq!(take_back("micro"), 0);

    harness.run_steps(5);
    let said = "micro-git is queued for install and conflicts with the package you want to keep, \
                so the removal of that package stays queued. Take micro-git back first.";

    assert!(harness.query_by_label(said).is_some());
}

/// The change of mind about `PulseAudio` does not leave the removal of
/// `PipeWire` behind.
#[test]
fn a_change_taken_back_in_the_list_takes_its_partner_and_says_so() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages([name("pipewire-support")].into()));
    snapshot.insert(PackageGraph::default());

    let audio = ToggleCatalog::parse(AUDIO, "components.toml").unwrap();
    let mut changes = ChangeSet::default();
    let pulseaudio = "pulseaudio-support".parse().unwrap();
    toggles::toggle(&audio, &pulseaudio, Toggle::On, &snapshot, &mut changes).unwrap();
    assert_eq!(changes.len(), 2);

    let mut harness = launch(Setup {
        queue: Queue::in_memory(changes),
        catalogs: Catalogs {
            components: Toggles {
                catalog: Ok(audio),
                ..Toggles::default()
            },
            ..Catalogs::default()
        },
        ..Setup::default()
    });

    harness.state_mut().seen = Arc::new(snapshot);
    let ctx = harness.ctx.clone();
    harness.state_mut().run_app(
        &ctx,
        AppCommand::RemoveChange {
            domain: "packages",
            key: "pulseaudio-support".to_owned(),
        },
    );
    harness.run_steps(5);

    assert!(harness.state().queue.changes().is_empty());
    let said = "Taken back: Remove pipewire-support, Install pulseaudio-support";
    assert!(harness.query_by_label(said).is_some());
}
