//! A run that a power loss or a kill cuts off. Only the file tells of it.

use std::path::{Path, PathBuf};

use tempfile::TempDir;
use toolbox_config::RUN_LOCK;
use toolbox_core::Outcome;
use toolbox_core::domains::{DkmsBuilds, Locales, Packages};
use toolbox_plan::{LocaleEntry, Plan};
use toolbox_state::locales::{CurrentSystemLocale, EnabledLocales, SupportedLocales};

use super::*;
use crate::queue::{Flushed, Looked, Marked, applied_elsewhere, lock, store};
use crate::run_lock::try_hold;
use crate::testing::poll;

struct Desk {
    path: PathBuf,
    folder: TempDir,
}

impl Desk {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        Self {
            path: folder.path().join("changes.json"),
            folder,
        }
    }

    fn window(&self, system: &Snapshot) -> Queue {
        let (changes, problems) = read(&self.path, system);
        Queue::with_file(
            changes,
            self.path.clone(),
            &tokio::runtime::Handle::current(),
            Wake::none(),
            Restored::of(&problems),
        )
    }

    fn locale_queue(&self) -> Queue {
        let mut queue = self.window(&Snapshot::default());
        queue.edit(&Snapshot::default(), |changes, system| {
            changes.want::<Locales>(locale(), Toggle::On, system);
        });

        queue
    }

    fn run_lock(&self) -> PathBuf {
        self.folder.path().join(RUN_LOCK)
    }
}

fn locale() -> LocaleEntry {
    LocaleEntry::parse("de_DE.UTF-8 UTF-8").unwrap()
}

/// The system after the first of the two locale steps.
fn after_the_first_step() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(SupportedLocales(vec![locale()]));
    snapshot.insert(EnabledLocales(BTreeSet::from([locale()])));
    snapshot.insert(CurrentSystemLocale(None));
    snapshot
}

fn outcomes(changes: &ChangeSet) -> Vec<Outcome> {
    changes.views().iter().map(|view| view.outcome).collect()
}

fn in_file(path: &Path) -> Vec<Outcome> {
    outcomes(&read(path, &Snapshot::default()).0)
}

/// A look once the writer task has let go of the file.
fn looked(queue: &mut Queue) -> Looked {
    poll("the writer task held the file", || {
        Some(queue.look_now()).filter(|looked| *looked != Looked::Busy)
    })
}

/// Sends the plan of `queue` and waits as the service does before its first
/// step.
async fn started(queue: &mut Queue) -> (Plan, Marked) {
    let plan = sendable(queue);
    let mut marked = queue.sent(&plan, Mode::Run);
    marked.written().await;
    queue.plan_started();

    (plan, marked)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_whose_run_was_cut_off_after_its_first_step_stays_queued() {
    let desk = Desk::new();
    let mut queue = desk.locale_queue();
    drop(started(&mut queue).await);
    drop(queue);

    let mut next = desk.window(&after_the_first_step());
    next.meet(&after_the_first_step());

    assert_eq!(outcomes(next.changes()), [Outcome::Started]);
    assert!(next.plan().is_ok(), "Apply runs both steps again");
}

/// The page would say "cut off" for a run it shows as running.
#[tokio::test(flavor = "multi_thread")]
async fn the_window_that_runs_the_plan_shows_no_cut_run() {
    let desk = Desk::new();
    let mut queue = desk.locale_queue();
    drop(started(&mut queue).await);

    assert_eq!(outcomes(queue.changes()), [Outcome::Untried]);
    assert_eq!(in_file(&desk.path), [Outcome::Started]);
}

/// A click beside the run writes the file again, and closing the window
/// does too.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_queued_beside_the_run_keeps_the_marks_in_the_file() {
    let desk = Desk::new();
    let mut queue = desk.locale_queue();
    drop(started(&mut queue).await);

    queue.edit(&Snapshot::default(), |changes, system| {
        changes.want::<Packages>(package("firefox"), Toggle::On, system);
    });
    assert_eq!(queue.flush().unwrap(), Flushed::Kept);

    let mut marks = in_file(&desk.path);
    marks.sort_by_key(Outcome::is_started);
    assert_eq!(marks, [Outcome::Untried, Outcome::Started]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dry_run_writes_nothing() {
    let desk = Desk::new();
    let mut queue = desk.locale_queue();
    assert_eq!(queue.flush().unwrap(), Flushed::Kept);

    let plan = sendable(&queue);
    queue.sent(&plan, Mode::DryRun).written().await;
    assert_eq!(in_file(&desk.path), [Outcome::Untried]);

    queue.plan_started();
    queue.plan_finished(None);
    assert_eq!(in_file(&desk.path), [Outcome::Untried]);
}

/// A declined password: the run began and no step did.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_whose_steps_never_ran_leaves_no_mark() {
    let desk = Desk::new();
    let mut queue = desk.locale_queue();
    let (_, marked) = started(&mut queue).await;

    queue.plan_finished(Some(&|_| StepEnd::NeverRan));
    marked.settled().await;

    assert_eq!(in_file(&desk.path), [Outcome::Untried]);
}

/// A command was running, so the service refused the plan.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_plan_leaves_no_mark() {
    let desk = Desk::new();
    let mut queue = desk.locale_queue();
    let plan = sendable(&queue);
    queue.sent(&plan, Mode::Run).written().await;
    assert_eq!(in_file(&desk.path), [Outcome::Started]);

    queue.plan_refused();
    assert_eq!(queue.flush().unwrap(), Flushed::Kept);

    assert_eq!(in_file(&desk.path), [Outcome::Untried]);
}

/// The cut run may have done half of it, and the declined one after it did
/// not change that.
#[tokio::test(flavor = "multi_thread")]
async fn a_declined_run_after_a_cut_one_keeps_the_change_cut_off() {
    let desk = Desk::new();
    let mut queue = desk.locale_queue();
    drop(started(&mut queue).await);
    drop(queue);

    let mut next = desk.window(&after_the_first_step());
    next.meet(&after_the_first_step());
    let (_, marked) = started(&mut next).await;
    next.plan_finished(Some(&|_| StepEnd::NeverRan));
    marked.settled().await;

    assert_eq!(in_file(&desk.path), [Outcome::Started]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_ended_well_settles_the_file() {
    let desk = Desk::new();
    let mut queue = desk.locale_queue();
    let (_, marked) = started(&mut queue).await;

    queue.plan_finished(Some(&|_| StepEnd::Well));
    marked.settled().await;
    assert!(!in_file(&desk.path).contains(&Outcome::Started));

    queue.meet(&after_the_first_step());
    assert_eq!(queue.flush().unwrap(), Flushed::Kept);
    assert_eq!(in_file(&desk.path), []);
}

/// The marks of a run that goes on are no cut run. Its changes come to the
/// second window once it ended.
#[tokio::test(flavor = "multi_thread")]
async fn a_second_window_waits_for_the_end_of_the_run() {
    let desk = Desk::new();
    let mut first = desk.locale_queue();
    assert_eq!(first.flush().unwrap(), Flushed::Kept);
    let mut second = desk.window(&Snapshot::default());

    let lock = try_hold(&desk.run_lock()).unwrap().unwrap();
    let (plan, marked) = started(&mut first).await;

    // This write sees the marks in the file.
    second.edit(&Snapshot::default(), |changes, system| {
        changes.want::<Packages>(package("firefox"), Toggle::On, system);
    });
    assert_eq!(second.flush().unwrap(), Flushed::Kept);

    assert!(applied_elsewhere(&desk.path));
    assert_eq!(looked(&mut second), Looked::Applied);
    assert!(!second.take_outside());
    assert!(!outcomes(second.changes()).contains(&Outcome::Started));

    first.plan_finished(Some(&|_| StepEnd::Badly));
    marked.settled().await;
    drop(lock);

    let step = plan.steps()[0].id;
    assert!(!applied_elsewhere(&desk.path));
    assert_eq!(looked(&mut second), Looked::Changed);
    assert!(outcomes(second.changes()).contains(&Outcome::Failed { step }));
}

/// A direct change of the command line holds the run lock too, and none of
/// the queue runs in it.
#[test]
fn a_run_beside_an_unmarked_queue_applies_nothing_of_it() {
    let desk = Desk::new();
    store(&desk.path, &two_packages().to_saved()).unwrap();
    let _lock = try_hold(&desk.run_lock()).unwrap().unwrap();

    assert!(!applied_elsewhere(&desk.path));
}

/// A `queue add` that read the file during the run writes it after the end.
/// The finished build would be back, marked as cut off, and run again.
#[tokio::test(flavor = "multi_thread")]
async fn a_command_that_read_the_marks_brings_no_finished_change_back() {
    let desk = Desk::new();
    let mut queue = desk.window(&Snapshot::default());
    queue.edit(&Snapshot::default(), |changes, system| {
        changes.want::<DkmsBuilds>(build(), Queued, system);
    });

    let (_, marked) = started(&mut queue).await;

    let command = lock(&desk.path).unwrap();
    let (mut added, _) = read(&desk.path, &Snapshot::default());
    added.want::<Packages>(package("firefox"), Toggle::On, &Snapshot::default());

    queue.plan_finished(Some(&|_| StepEnd::Well));
    tokio::time::sleep(Duration::from_millis(300)).await;
    store(&desk.path, &added.to_saved()).unwrap();
    drop(command);
    marked.settled().await;

    let (left, _) = read(&desk.path, &Snapshot::default());
    let left: Vec<String> = left.views().into_iter().map(|view| view.key).collect();
    assert_eq!(left, ["firefox"]);
}

/// A state folder that takes no file keeps no system from its repair.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_cannot_be_written_holds_no_run() {
    let mut desk = Desk::new();
    let blocker = desk.folder.path().join("not-a-folder");
    fs::write(&blocker, "").unwrap();
    desk.path = blocker.join("changes.json");
    let mut queue = desk.locale_queue();

    let (_, marked) = tokio::time::timeout(PATIENCE, started(&mut queue))
        .await
        .unwrap();

    queue.plan_finished(Some(&|_| StepEnd::Well));
    tokio::time::timeout(PATIENCE, marked.settled())
        .await
        .unwrap();

    assert_eq!(queue.views().len(), 1);
}
