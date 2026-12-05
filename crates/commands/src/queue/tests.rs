use core::cell::RefCell;

use toolbox_cli::Exit;
use toolbox_core::domains::{Packages, all};
use toolbox_core::testing::Queue as _;
use toolbox_core::{ChangeSet, SavedChanges, Summary, planned};
use toolbox_instance::bus::queue::Refusal;
use toolbox_plan::Toggle;
use toolbox_services::queue::edit::QueueEdit;
use toolbox_state::Snapshot;
use toolbox_state::parts::InstalledPackages;

use super::store::{Store, StoreError};
use super::{Failed, add_change, clear_all, remove_change, restored, settle};
use crate::change::Refused;
use crate::out::{Json, Out, OutputSettings};

/// A queue kept in memory, in the window or not, that may refuse edits.
struct Kept {
    saved: RefCell<SavedChanges>,
    window: bool,
    refusal: Option<Refusal>,
    edits: RefCell<Vec<QueueEdit>>,
    /// A `queue apply` that held the queue took every change once the
    /// lock is free.
    applied_before_hold: bool,
}

impl Kept {
    fn new(names: &[&str]) -> Self {
        Self {
            saved: RefCell::new(packages(names).to_saved()),
            window: false,
            refusal: None,
            edits: RefCell::new(Vec::new()),
            applied_before_hold: false,
        }
    }

    fn keys(&self) -> Vec<String> {
        restored(&self.saved.borrow(), &Snapshot::default())
            .views()
            .into_iter()
            .map(|view| view.key)
            .collect()
    }
}

impl Store for Kept {
    fn in_window(&self) -> bool {
        self.window
    }

    fn saved(&self) -> Result<SavedChanges, StoreError> {
        Ok(self.saved.borrow().clone())
    }

    fn edit(&self, edit: &QueueEdit) -> Result<(), StoreError> {
        if let Some(refusal) = self.refusal {
            return Err(StoreError::Window(refusal));
        }

        let mut changes = restored(&self.saved.borrow(), &Snapshot::default());
        edit.apply(&mut changes, &all().unwrap(), &Snapshot::default());
        *self.saved.borrow_mut() = changes.to_saved();
        self.edits.borrow_mut().push(edit.clone());
        Ok(())
    }

    fn hold(&self) -> Result<(), StoreError> {
        if self.applied_before_hold {
            *self.saved.borrow_mut() = ChangeSet::default().to_saved();
        }

        Ok(())
    }
}

fn packages(names: &[&str]) -> ChangeSet {
    let mut changes = ChangeSet::default();
    for name in names {
        changes.want::<Packages>(name.parse().unwrap(), Toggle::On, &Snapshot::default());
    }

    changes
}

/// A click on a package against `snapshot`, as a change command makes it.
fn want(
    name: &'static str,
    wish: Toggle,
    snapshot: &Snapshot,
) -> impl FnOnce(&mut ChangeSet) -> Result<(), Refused> {
    move |changes| {
        changes.want::<Packages>(name.parse().unwrap(), wish, snapshot);
        Ok(())
    }
}

fn words(summary: &Summary) -> String {
    summary.code.as_str().to_owned()
}

#[test]
fn an_added_change_joins_the_queue_beside_the_others() {
    let kept = Kept::new(&["firefox"]);

    let waiting = add_change(
        &kept,
        &Snapshot::default(),
        want("vlc", Toggle::On, &Snapshot::default()),
    )
    .unwrap();

    assert_eq!(waiting, 2);
    assert_eq!(kept.keys(), ["firefox", "vlc"]);
    assert_eq!(kept.edits.borrow()[0].remove, []);
}

#[test]
fn an_add_while_an_apply_runs_counts_the_queue_the_apply_left() {
    let kept = Kept {
        applied_before_hold: true,
        ..Kept::new(&["firefox"])
    };

    let waiting = add_change(
        &kept,
        &Snapshot::default(),
        want("vlc", Toggle::On, &Snapshot::default()),
    )
    .unwrap();

    assert_eq!(waiting, 1);
    assert_eq!(kept.keys(), ["vlc"]);
}

#[test]
fn switching_a_queued_change_back_takes_it_out_as_a_click_would() {
    // Not installed, so taking the install back leaves nothing to do.
    let mut nothing = Snapshot::default();
    nothing.insert(InstalledPackages(std::collections::BTreeSet::new()));
    let kept = Kept::new(&["firefox"]);
    add_change(&kept, &nothing, want("firefox", Toggle::Off, &nothing)).unwrap();

    assert_eq!(kept.keys(), Vec::<String>::new());
}

#[test]
fn a_change_the_queue_has_already_is_nothing_to_do() {
    let kept = Kept::new(&["firefox"]);

    let failed = add_change(
        &kept,
        &Snapshot::default(),
        want("firefox", Toggle::On, &Snapshot::default()),
    )
    .unwrap_err();

    assert_eq!(failed, Failed::Nothing);
    assert_eq!(failed.exit(), Exit::Success);
    assert!(kept.edits.borrow().is_empty());
}

#[test]
fn a_busy_window_keeps_its_queue_and_says_so() {
    let mut kept = Kept::new(&["firefox"]);
    kept.window = true;
    kept.refusal = Some(Refusal::Busy);

    let failed = add_change(
        &kept,
        &Snapshot::default(),
        want("vlc", Toggle::On, &Snapshot::default()),
    )
    .unwrap_err();

    assert_eq!(failed, Failed::Store(StoreError::Window(Refusal::Busy)));
    assert_eq!(failed.exit(), Exit::Failure);
    assert_eq!(kept.keys(), ["firefox"]);
}

#[test]
fn a_change_goes_by_its_number_or_its_name() {
    let kept = Kept::new(&["firefox", "gimp", "vlc"]);

    assert_eq!(
        remove_change(&kept, &Snapshot::default(), "2", words).unwrap(),
        2
    );
    assert_eq!(kept.keys(), ["firefox", "vlc"]);

    remove_change(&kept, &Snapshot::default(), "vlc", words).unwrap();
    assert_eq!(kept.keys(), ["firefox"]);

    let unknown = remove_change(&kept, &Snapshot::default(), "7", words).unwrap_err();
    assert_eq!(unknown.exit(), Exit::Unavailable);
}

#[test]
fn clear_takes_every_change_back() {
    let kept = Kept::new(&["firefox", "vlc"]);

    assert_eq!(clear_all(&kept).unwrap(), 2);
    assert_eq!(kept.keys(), Vec::<String>::new());
    assert_eq!(clear_all(&kept).unwrap_err(), Failed::Nothing);
}

#[test]
fn after_an_apply_the_queue_keeps_only_what_the_system_lacks() {
    let kept = Kept::new(&["firefox", "vlc"]);
    let mut after = Snapshot::default();
    after.insert(InstalledPackages(["firefox".parse().unwrap()].into()));

    let (_, owners) = planned(&restored(&kept.saved().unwrap(), &Snapshot::default()));
    settle(&kept, &after, &owners, |_| true, &[]).unwrap();

    assert_eq!(kept.keys(), ["vlc"]);
}

/// The install stopped, yet firefox is there: the change stays, marked,
/// until an apply finishes its plan.
#[test]
fn after_a_failed_apply_the_queue_keeps_what_the_system_shows() {
    let kept = Kept::new(&["firefox", "vlc"]);
    let mut after = Snapshot::default();
    after.insert(InstalledPackages(["firefox".parse().unwrap()].into()));
    let (_, owners) = planned(&restored(&kept.saved().unwrap(), &Snapshot::default()));

    settle(&kept, &after, &owners, |_| false, &[]).unwrap();
    let failed: Vec<bool> = restored(&kept.saved().unwrap(), &after)
        .views()
        .iter()
        .map(|change| change.outcome.is_failed())
        .collect();

    assert_eq!(failed, [true, true]);

    settle(&kept, &after, &owners, |_| true, &[]).unwrap();
    assert_eq!(kept.keys(), ["vlc"]);
}

/// No probe reads loader.conf, so only the read after a run can show a
/// loader change as met.
#[test]
fn after_an_apply_a_met_loader_setting_leaves_the_queue() {
    use toolbox_core::features::boot::set_loader;
    use toolbox_plan::sdboot::{LoaderSetting, LoaderSettings};

    /// The loader.conf of the Garuda Lima image, as the helper reads it once
    /// the run wrote it. The image names no timeout.
    struct Image;

    impl toolbox_services::unprobed::UnprobedReads for Image {
        fn locks(&self) -> Option<toolbox_state::accounts::AccountLockFlags> {
            None
        }

        fn aur_names(
            &self,
        ) -> Option<std::sync::Arc<toolbox_core::features::packages::aur::AurNames>> {
            None
        }

        fn loader(&self) -> Option<toolbox_state::boot::CurrentLoader> {
            let text = toolbox_plan::testing::sdboot::LOADER_CONF;
            Some(toolbox_state::boot::CurrentLoader(LoaderSettings::parse(
                text,
            )))
        }
    }

    let mut queued = ChangeSet::default();
    set_loader(
        LoaderSetting::Timeout(None),
        &mut queued,
        &Snapshot::default(),
    );
    let kept = Kept::new(&[]);
    *kept.saved.borrow_mut() = queued.to_saved();
    let changes = restored(&kept.saved().unwrap(), &Snapshot::default());
    let (_, owners) = planned(&changes);

    let after = super::ready::after(Snapshot::default(), &changes, &Image);
    settle(&kept, &after, &owners, |_| true, &[]).unwrap();

    assert_eq!(kept.keys(), Vec::<String>::new());
}

/// `queue apply --json` keeps its errors as JSON Lines on standard output.
#[test]
fn a_window_refusal_under_apply_json_is_one_error_line() {
    let mut out = Vec::new();
    let settings = OutputSettings {
        json: Json::Lines,
        ..OutputSettings::default()
    };

    super::said::say(
        &mut Out::new(&mut out, settings),
        "the window holds the queue, so only the window applies it",
        "apply it in the window, or close the window",
    );

    assert_eq!(
        String::from_utf8(out).unwrap(),
        concat!(
            r#"{"schema":1,"event":"error","message":"the window holds the queue, so only the window applies it","hint":"apply it in the window, or close the window"}"#,
            "\n"
        )
    );
}

/// Without a home the queue has no file. One line names the variables,
/// with no hint to add `--verbose`, which would show nothing more.
#[test]
fn a_queue_without_a_home_is_one_error_line_naming_home() {
    let mut out = Vec::new();
    let settings = OutputSettings {
        json: Json::Lines,
        ..OutputSettings::default()
    };

    Failed::Homeless.say(&mut Out::new(&mut out, settings));

    let said = String::from_utf8(out).unwrap();
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(said.contains("set HOME or XDG_STATE_HOME"), "{said}");
    assert!(!said.contains("--verbose"), "{said}");
}

/// The file and its own error show under `--verbose` and in JSON.
#[test]
fn a_queue_file_failure_says_the_queue_could_not_be_saved_and_why() {
    let mut out = Vec::new();
    let settings = OutputSettings {
        json: Json::Lines,
        ..OutputSettings::default()
    };

    Failed::Store(StoreError::File {
        path: "/state/changes.json".into(),
        error: std::sync::Arc::new(std::io::Error::other("no space left")),
    })
    .say(&mut Out::new(&mut out, settings));

    assert_eq!(
        String::from_utf8(out).unwrap(),
        concat!(
            r#"{"schema":1,"event":"error","message":"the queue could not be saved","detail":"/state/changes.json: no space left"}"#,
            "\n"
        )
    );
}

#[test]
fn an_unreadable_answer_of_the_window_is_no_refused_change() {
    let mut out = Vec::new();
    let settings = OutputSettings {
        json: Json::Lines,
        ..OutputSettings::default()
    };

    let error = serde_json::from_str::<SavedChanges>("[").unwrap_err();

    Failed::Store(StoreError::Answer(std::sync::Arc::new(error)))
        .say(&mut Out::new(&mut out, settings));

    let said = String::from_utf8(out).unwrap();
    assert!(
        said.contains(r#""message":"the window's queue could not be read""#),
        "{said}"
    );
}
