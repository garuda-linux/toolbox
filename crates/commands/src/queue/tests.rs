mod add;
mod beside_builds;
mod remove;
mod show;
pub(super) mod updater;

use core::cell::RefCell;

use toolbox_cli::Exit;
use toolbox_core::domains::{Packages, all};
use toolbox_core::testing::Queue as _;
use toolbox_core::testing::features::packages::installing;
use toolbox_core::{ChangeSet, SavedChanges, StepEnd, planned};
use toolbox_instance::bus::queue::Refusal;
use toolbox_plan::Toggle;
use toolbox_services::queue::edit::QueueEdit;
use toolbox_state::Snapshot;
use toolbox_state::parts::InstalledPackages;

use super::added::{self, Added};
use super::store::{Store, StoreError};
use super::{Failed, clear, clear_all, held, restore, settle};
use crate::change::Refused;
use crate::testing::under_json;

/// A queue kept in memory, in the window or not, that may refuse edits.
pub(super) struct Kept {
    saved: RefCell<SavedChanges>,
    pub(super) window: bool,
    pub(super) refusal: Option<Refusal>,
    edits: RefCell<Vec<QueueEdit>>,
    /// A `queue apply` that held the queue took every change once the
    /// lock is free.
    applied_before_hold: bool,
}

impl Kept {
    pub(super) fn new(names: &[&str]) -> Self {
        Self {
            saved: RefCell::new(installing(names).to_saved()),
            window: false,
            refusal: None,
            edits: RefCell::new(Vec::new()),
            applied_before_hold: false,
        }
    }

    fn keys(&self) -> Vec<String> {
        restore(&self.saved.borrow(), &Snapshot::default())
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

        let mut changes = restore(&self.saved.borrow(), &Snapshot::default());
        edit.apply(&mut changes, &all(), &Snapshot::default());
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

fn nothing_left_out(note: &str) {
    panic!("{note}");
}

/// [`added::add_change`] onto the queue of `store` against `snapshot`.
fn add_change(
    store: &dyn Store,
    snapshot: &Snapshot,
    build: impl Fn(&mut ChangeSet) -> Result<(), Refused>,
) -> Result<Added, Failed> {
    let queue = held(store, snapshot, nothing_left_out)?;
    added::add_change(store, queue.changes, build)
}

/// A click on a package against `snapshot`, as a change command makes it.
fn want(
    name: &'static str,
    wish: Toggle,
    snapshot: &Snapshot,
) -> impl Fn(&mut ChangeSet) -> Result<(), Refused> {
    move |changes| {
        changes.want::<Packages>(name.parse().unwrap(), wish, snapshot);
        Ok(())
    }
}

#[test]
fn an_added_change_joins_the_queue_beside_the_others() {
    let kept = Kept::new(&["firefox"]);

    let waiting = add_change(
        &kept,
        &Snapshot::default(),
        want("vlc", Toggle::On, &Snapshot::default()),
    )
    .unwrap()
    .after
    .len();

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
    .unwrap()
    .after
    .len();

    assert_eq!(waiting, 1);
    assert_eq!(kept.keys(), ["vlc"]);
}

#[test]
fn switching_a_queued_change_back_takes_it_out_as_a_click_would() {
    // Not installed, so taking the install back leaves nothing to do.
    let mut nothing = Snapshot::default();
    nothing.insert(InstalledPackages(std::collections::BTreeSet::new()));
    let kept = Kept::new(&["firefox"]);
    let added = add_change(&kept, &nothing, want("firefox", Toggle::Off, &nothing)).unwrap();

    assert_eq!(kept.keys(), Vec::<String>::new());
    assert!(added.after.is_empty());
    assert_eq!(added.taken_back[0].key, "firefox");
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

    assert!(matches!(failed, Failed::Nothing), "{failed:?}");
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

    assert!(
        matches!(failed, Failed::Store(StoreError::Window(Refusal::Busy))),
        "{failed:?}"
    );
    assert_eq!(failed.exit(), Exit::Failure);
    assert_eq!(kept.keys(), ["firefox"]);
}

/// A window that only starts a service is as busy as one that applies.
#[test]
fn a_busy_window_is_not_said_to_apply_its_queue() {
    let (mut written, mut errors) = (Vec::new(), Vec::new());
    let mut out = crate::out::Out::new(&mut written, crate::out::OutputSettings::default())
        .with_errors(&mut errors);

    Failed::Store(StoreError::Window(Refusal::Busy)).say(&mut out);

    assert_eq!(
        String::from_utf8(errors).unwrap(),
        "error: the window is still running something, so its queue takes no change\n\
         hint: wait until it is done, then try again\n"
    );
}

#[test]
fn clear_takes_every_change_back() {
    let kept = Kept::new(&["firefox", "vlc"]);

    assert_eq!(clear_all(&kept).unwrap(), 2);
    assert_eq!(kept.keys(), Vec::<String>::new());
    assert!(matches!(clear_all(&kept), Err(Failed::Nothing)));
}

/// An empty queue has nothing to show or apply.
#[test]
fn an_emptied_queue_hints_at_adding_a_change() {
    let kept = Kept::new(&["firefox"]);
    let mut written = Vec::new();
    let mut out = crate::out::Out::new(&mut written, crate::out::OutputSettings::default());

    clear(&kept, |_out| None, &mut out);

    let text = String::from_utf8(written).unwrap();
    assert_eq!(
        text,
        "Took back 1 change.\nhint: garuda-toolbox queue add <change>\n"
    );
}

/// Nothing to take back needs neither `--yes` nor a terminal.
#[test]
fn clearing_an_empty_queue_asks_nothing_and_has_nothing_to_do() {
    let kept = Kept::new(&[]);
    let mut written = Vec::new();
    let mut out = crate::out::Out::new(&mut written, crate::out::OutputSettings::default());

    let exit = clear(&kept, |_out| panic!("asked"), &mut out);

    assert_eq!(exit, Exit::Success);
    assert_eq!(written, b"Nothing to do: the queue is empty.\n");
}

#[test]
fn after_an_apply_the_queue_keeps_only_what_the_system_lacks() {
    let kept = Kept::new(&["firefox", "vlc"]);
    let mut after = Snapshot::default();
    after.insert(InstalledPackages(["firefox".parse().unwrap()].into()));

    let (_, owners) = planned(&restore(&kept.saved().unwrap(), &Snapshot::default()));
    settle(
        &kept,
        &after,
        (&owners, &ChangeSet::default()),
        |_| StepEnd::Well,
        &[],
    )
    .unwrap();

    assert_eq!(kept.keys(), ["vlc"]);
}

/// The install stopped, yet firefox is there: only vlc stays, marked.
#[test]
fn after_a_failed_apply_the_queue_keeps_what_the_system_lacks() {
    let kept = Kept::new(&["firefox", "vlc"]);
    let mut after = Snapshot::default();
    after.insert(InstalledPackages(["firefox".parse().unwrap()].into()));
    let (_, owners) = planned(&restore(&kept.saved().unwrap(), &Snapshot::default()));

    settle(
        &kept,
        &after,
        (&owners, &ChangeSet::default()),
        |_| StepEnd::Badly,
        &[],
    )
    .unwrap();
    let failed: Vec<bool> = restore(&kept.saved().unwrap(), &after)
        .views()
        .iter()
        .map(|change| change.outcome.is_unfinished())
        .collect();

    assert_eq!(kept.keys(), ["vlc"]);
    assert_eq!(failed, [true]);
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
            Some(toolbox_state::boot::CurrentLoader {
                settings: LoaderSettings::parse(text),
                ..toolbox_state::boot::CurrentLoader::default()
            })
        }
    }

    let mut queued = ChangeSet::default();
    set_loader(
        LoaderSetting::Timeout(None),
        &mut queued,
        &Snapshot::default(),
    )
    .unwrap();
    let kept = Kept::new(&[]);
    *kept.saved.borrow_mut() = queued.to_saved();
    let changes = restore(&kept.saved().unwrap(), &Snapshot::default());
    let (_, owners) = planned(&changes);

    let after = super::ready::after(Snapshot::default(), &changes, &Image);
    settle(
        &kept,
        &after,
        (&owners, &ChangeSet::default()),
        |_| StepEnd::Well,
        &[],
    )
    .unwrap();

    assert_eq!(kept.keys(), Vec::<String>::new());
}

/// Without a home the queue has no file. One error names the variables,
/// with no hint to add `--verbose`, which would show nothing more.
#[test]
fn a_queue_without_a_home_is_one_error_naming_home() {
    let (_, stdout, kept) = under_json(|out| Failed::Homeless.say(out));

    let said = serde_json::to_string(&kept).unwrap();
    assert_eq!((stdout.as_str(), kept.len()), ("", 1), "{said}");
    assert!(said.contains("set HOME or XDG_STATE_HOME"), "{said}");
    assert!(!said.contains("--verbose"), "{said}");
}

/// The file and its own error show without `--verbose`. No step ran, so it
/// is the error object on standard error, not an `error` line of standard
/// output.
#[test]
fn a_queue_file_failure_says_the_queue_could_not_be_saved_and_why() {
    let ((), stdout, kept) = under_json(|out| {
        Failed::Store(StoreError::File {
            path: "/state/changes.json".into(),
            error: std::sync::Arc::new(std::io::Error::other("no space left")),
        })
        .say(out);
    });

    assert_eq!(stdout, "");
    assert_eq!(
        serde_json::to_string(&kept).unwrap(),
        r#"[{"message":"the queue could not be saved: /state/changes.json: no space left"}]"#
    );
}

#[test]
fn an_unreadable_answer_of_the_window_is_no_refused_change() {
    let error = serde_json::from_str::<SavedChanges>("[").unwrap_err();
    let (_, _, kept) =
        under_json(|out| Failed::Store(StoreError::Answer(std::sync::Arc::new(error))).say(out));

    let said = serde_json::to_string(&kept).unwrap();
    assert!(
        said.contains(r#""message":"the window's queue could not be read""#),
        "{said}"
    );
}
