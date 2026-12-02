mod problems;

use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use core::time::Duration;
use std::path::PathBuf;
use std::sync::Arc;

use tokio::runtime::Runtime;
use toolbox_catalog::ConfigFileCatalog;
use toolbox_core::Snapshot;
use toolbox_core::features::configs::session::{Phase, ProblemCode};
use toolbox_core::features::configs::{ConfigEntrySpec, Found, Listing, Refusal, viewing};
use toolbox_exec::ConfigRead;
use toolbox_plan::protocol::Mode;
use toolbox_plan::{
    ConfigFilePath, ConfigText, Editor, HomePath, PlannedAction, RootAction, UserAction,
};
use toolbox_system::{ConfigFileSource, ConfigReadError, DryRunEditor, EditFolder};

use super::{Act, Configs, ConfigsSetup};
use crate::command::AppCommand;
use crate::page::PageId;
use crate::page_service::{Answer, PageService as _, PlanEnd};
use crate::testing::until;

const CATALOG: &str = r#"
[[section]]
id = "boot"
title = "Bootloader"
icon = "system-reboot"

[[section.entry]]
id = "grub"
name = "GRUB default"
path = "/etc/default/grub"

[[section]]
id = "users"
title = "Users"
icon = "system-users"

[[section.entry]]
id = "passwd"
name = "passwd"
path = "/etc/passwd"
read_only = true

[[section]]
id = "shell"
title = "Shell"
icon = "utilities-terminal"

[[section.entry]]
id = "fish"
name = "fish"
path = "~/.config/fish/config.fish"
"#;

/// A machine with GRUB's file and `/etc/passwd`. Counts the lists. With
/// `hold` a read waits until it is cancelled, as one behind the password
/// dialog does.
#[derive(Default)]
pub(super) struct Machine {
    lists: AtomicUsize,
    hold: bool,
    waiting: AtomicBool,
    cancelled: AtomicBool,
    home: Option<PathBuf>,
    leads_to: Option<ConfigFilePath>,
}

impl ConfigFileSource for Machine {
    fn listing(&self, _entries: &[ConfigEntrySpec]) -> Listing {
        self.lists.fetch_add(1, Ordering::SeqCst);
        let mut listing = Listing::default();
        listing.insert("grub".parse().unwrap(), Found::File { link: None });
        listing.insert("passwd".parse().unwrap(), Found::File { link: None });
        listing.insert("fish".parse().unwrap(), Found::File { link: None });
        listing
    }

    fn read(
        &self,
        path: &ConfigFilePath,
        cancel: &Arc<AtomicBool>,
    ) -> Result<ConfigRead, ConfigReadError> {
        if self.hold {
            self.waiting.store(true, Ordering::SeqCst);
            until("the read was never cancelled", || {
                cancel.load(Ordering::SeqCst)
            });
            self.cancelled.store(true, Ordering::SeqCst);
            return Err(ConfigReadError::Cancelled);
        }

        Ok(ConfigRead {
            path: self.leads_to.clone().unwrap_or_else(|| path.clone()),
            content: ConfigText::new("GRUB_TIMEOUT=5\n").unwrap(),
        })
    }

    fn installed(&self, _editor: Editor) -> bool {
        true
    }

    fn home_file(&self, path: &HomePath) -> Option<PathBuf> {
        self.home.as_ref().map(|home| home.join(path.as_str()))
    }
}

/// What the takes brought: the steps for App, and whether the edit needs
/// the user on the page again.
#[derive(Debug, Default)]
struct Taken {
    acts: Vec<Act>,
    review: bool,
}

impl Taken {
    fn add(&mut self, answers: Vec<AppCommand>) {
        for answer in answers {
            if let AppCommand::Answer(Answer::Configs(act)) = answer {
                self.acts.push(act);
            } else {
                assert_eq!(answer, AppCommand::Answer(Answer::CloseConsole));
                self.review = true;
            }
        }
    }
}

/// Home is in view, so nothing opens the page.
fn take(configs: &mut Configs) -> Vec<AppCommand> {
    configs.take(PageId::Home, &Snapshot::default())
}

fn configs() -> (Runtime, Arc<Machine>, tempfile::TempDir, Configs) {
    configs_on(Machine::default())
}

fn configs_on(machine: Machine) -> (Runtime, Arc<Machine>, tempfile::TempDir, Configs) {
    let runtime = Runtime::new().unwrap();
    let machine = Arc::new(machine);
    let folder = tempfile::tempdir().unwrap();
    let setup = ConfigsSetup {
        runtime: runtime.handle().clone(),
        source: Arc::<Machine>::clone(&machine),
        catalog: Ok(ConfigFileCatalog::parse(CATALOG, "test.toml").unwrap()),
        copies: EditFolder::new(folder.path()),
        editing: Arc::new(DryRunEditor),
        visual: None,
        editor: None,
        mode: Mode::DryRun,
    };

    let configs = Configs::new(Some(setup), egui::Context::default());
    (runtime, machine, folder, configs)
}

fn settle(configs: &mut Configs, done: impl Fn(&Configs, &Taken) -> bool) -> Taken {
    let mut all = Taken::default();
    until("the results never came", || {
        all.add(take(configs));
        done(configs, &all)
    });
    all
}

fn only(act: &Act) -> Option<&PlannedAction> {
    match act {
        Act::Run(plan) => match plan.steps() {
            [step] => Some(&step.action),
            _ => None,
        },
        Act::Cancel => None,
    }
}

fn is_editor(act: &Act) -> bool {
    matches!(
        only(act),
        Some(PlannedAction::User(UserAction::EditFile {
            editor: _,
            copy: _
        }))
    )
}

#[test]
fn the_files_are_listed_once_the_page_opens() {
    let (_runtime, machine, _folder, mut configs) = configs();

    assert_eq!(machine.lists.load(Ordering::SeqCst), 0);

    configs.open();
    settle(&mut configs, |configs, _| configs.listing().is_some());
    configs.open();

    // A second listing would run on a blocking thread, so it gets the time
    // to land before the count.
    std::thread::sleep(Duration::from_millis(50));
    take(&mut configs);

    assert_eq!(machine.lists.load(Ordering::SeqCst), 1);
}

#[test]
fn each_listing_that_lands_changes_the_revision_and_nothing_else_does() {
    let (_runtime, _machine, _folder, mut configs) = configs();
    let first = configs.revision();

    configs.open();
    settle(&mut configs, |configs, _| configs.listing().is_some());
    assert_eq!(configs.revision(), first.wrapping_add(1));

    take(&mut configs);
    assert_eq!(configs.revision(), first.wrapping_add(1));

    configs.refresh();
    settle(&mut configs, |configs, _| {
        configs.revision() == first.wrapping_add(2)
    });
}

#[test]
fn a_page_opened_every_frame_still_gets_its_one_listing() {
    let (_runtime, machine, _folder, mut configs) = configs();

    until("the listing never landed", || {
        configs.open();
        take(&mut configs);
        configs.listing().is_some()
    });

    assert_eq!(machine.lists.load(Ordering::SeqCst), 1);
}

#[test]
fn an_edit_runs_the_editor_and_writes_after_the_review() {
    let (_runtime, _machine, _folder, mut configs) = configs();
    configs.open();
    settle(&mut configs, |configs, _| configs.listing().is_some());

    assert_eq!(configs.edit(&"grub".parse().unwrap()), Ok(None));

    let edited = settle(&mut configs, |_, taken| taken.acts.iter().any(is_editor));
    assert!(!edited.review);

    assert_eq!(configs.plan_started(), []);
    assert_eq!(configs.plan_finished(PlanEnd::Succeeded), []);

    let reviewed = settle(&mut configs, |_, taken| taken.review);
    assert_eq!(
        configs.session().phase(),
        Phase::Review,
        "{:?}",
        configs.session().problem()
    );
    assert_eq!(reviewed.acts, []);

    let write = configs.apply().unwrap();
    assert!(matches!(
        only(&write),
        Some(PlannedAction::Root(RootAction::WriteConfigFile {
            write: _
        }))
    ));
}

#[test]
fn a_reviewed_edit_is_unapplied_and_leaving_removes_its_copy() {
    let (_runtime, _machine, folder, mut configs) = configs();
    let copies = EditFolder::new(folder.path()).path().unwrap().to_owned();
    let count = || std::fs::read_dir(&copies).map_or(0, Iterator::count);
    configs.open();
    settle(&mut configs, |configs, _| configs.listing().is_some());
    assert_eq!(configs.edit(&"grub".parse().unwrap()), Ok(None));
    settle(&mut configs, |_, taken| taken.acts.iter().any(is_editor));
    assert!(!configs.unapplied(), "the editor did not run yet");

    assert_eq!(configs.plan_started(), []);
    assert_eq!(configs.plan_finished(PlanEnd::Succeeded), []);
    settle(&mut configs, |_, taken| taken.review);
    assert!(configs.unapplied());
    assert_eq!(count(), 1);

    configs.leave();

    assert_eq!(count(), 0);
}

#[test]
fn a_read_only_file_is_viewed_and_never_edited() {
    let (_runtime, _machine, _folder, mut configs) = configs();
    configs.open();
    settle(&mut configs, |configs, _| configs.listing().is_some());

    assert_eq!(
        configs.edit(&"passwd".parse().unwrap()),
        Err(Refusal::ReadOnly)
    );
    assert_eq!(configs.view(&"passwd".parse().unwrap()), Ok(()));
    assert_eq!(configs.view(&"passwd".parse().unwrap()), Err(Refusal::Busy));

    settle(&mut configs, |configs, _| {
        configs.viewing().phase() == viewing::Phase::Shown
    });

    configs.close_view();

    assert_eq!(configs.viewing().phase(), viewing::Phase::Idle);
    assert_eq!(
        configs.edit(&"nothing".parse().unwrap()),
        Err(Refusal::Unknown)
    );
}

fn read_behind_the_password_dialog() -> (Runtime, Arc<Machine>, tempfile::TempDir, Configs) {
    let (runtime, machine, folder, mut configs) = configs_on(Machine {
        hold: true,
        ..Machine::default()
    });

    configs.open();
    settle(&mut configs, |configs, _| configs.listing().is_some());

    assert_eq!(configs.view(&"passwd".parse().unwrap()), Ok(()));
    until("the read never started", || {
        machine.waiting.load(Ordering::SeqCst)
    });
    (runtime, machine, folder, configs)
}

#[test]
fn a_read_behind_the_password_dialog_ends_with_the_page() {
    let (_runtime, machine, _folder, configs) = read_behind_the_password_dialog();
    drop(configs);

    until("the read never ended", || {
        machine.cancelled.load(Ordering::SeqCst)
    });
}

#[test]
fn a_read_behind_the_password_dialog_ends_when_the_window_closes() {
    let (_runtime, machine, _folder, configs) = read_behind_the_password_dialog();
    configs.leave();
    until("the read never ended", || {
        machine.cancelled.load(Ordering::SeqCst)
    });
}

/// The page shows a problem's detail as the system's own words, so the
/// app's own reasons are codes with a Fluent text instead.
#[test]
fn a_file_of_the_user_without_a_home_folder_fails_with_a_code_of_its_own() {
    let (_runtime, _machine, _folder, mut configs) = configs();
    configs.open();
    settle(&mut configs, |configs, _| configs.listing().is_some());

    assert_eq!(configs.edit(&"fish".parse().unwrap()), Ok(None));
    settle(&mut configs, |configs, _| {
        configs.session().phase() == Phase::Failed
    });

    let problem = configs.session().problem().unwrap();
    assert_eq!(
        (problem.code, problem.detail().as_ref()),
        (ProblemCode::NoHome, "")
    );
}

#[test]
fn a_file_of_the_user_is_edited_as_a_copy_and_written_as_the_user() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join(".config/fish")).unwrap();
    std::fs::write(home.path().join(".config/fish/config.fish"), "set a 1\n").unwrap();
    let (_runtime, _machine, _folder, mut configs) = configs_on(Machine {
        home: Some(home.path().to_path_buf()),
        ..Machine::default()
    });

    configs.open();
    settle(&mut configs, |configs, _| configs.listing().is_some());

    assert_eq!(configs.edit(&"fish".parse().unwrap()), Ok(None));
    settle(&mut configs, |_, taken| taken.acts.iter().any(is_editor));
    configs.plan_started();
    configs.plan_finished(PlanEnd::Succeeded);
    settle(&mut configs, |_, taken| taken.review);

    let write = configs.apply().unwrap();
    assert!(
        matches!(
            only(&write),
            Some(PlannedAction::User(UserAction::WriteHomeFile { write: _ }))
        ),
        "{write:?}"
    );
}
