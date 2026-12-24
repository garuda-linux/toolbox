use core::time::Duration;
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::{fs, thread};

use tokio::runtime::Runtime;
use toolbox_catalog::ConfigFileCatalog;
use toolbox_core::features::configs::session::{EditedFile, ProblemCode};
use toolbox_plan::protocol::Mode;
use toolbox_plan::{ConfigText, EditCopy, Editor, HomePath};
use toolbox_system::{DryRunEditor, EditFolder, EditFolderError, Editing};

use super::{ConfigsSetup, Jobs, Landed, Tools};
use crate::configs::tests::Machine;
use crate::configs::turns::Turns;
use crate::testing::{PATIENCE, until};

/// Stands for a compare that panics on what the editor left.
#[derive(Debug)]
struct Panics;

impl Editing for Panics {
    fn editor(&self, chosen: Option<Editor>) -> Option<Editor> {
        chosen
    }

    fn after_edit(&self, _copies: &EditFolder, _copy: &EditCopy) -> Result<(), EditFolderError> {
        panic!("the compare stops here")
    }
}

/// The next job's turn follows the end of the fetch's, so a fetch that
/// ended early would let it run beside the job before.
#[test]
fn a_failing_fetch_still_waits_for_the_turn_before_it() {
    let folder = tempfile::tempdir().unwrap();
    let tools = Tools {
        source: Arc::new(Machine::default()),
        copies: EditFolder::new(folder.path()),
        editing: Arc::new(DryRunEditor),
        visual: None,
        editor: None,
        cancel: Arc::default(),
    };

    let turns = Turns::default();
    let earlier = turns.take();
    let turn = turns.take();
    let file = EditedFile::Home(HomePath::new(".config/fish/config.fish").unwrap());
    let (done, ended) = mpsc::channel();

    thread::Builder::new()
        .name("fetch-test".to_owned())
        .spawn(move || {
            let fetched = tools.fetch(&file, "config.fish", turn);
            let _sent = done.send(fetched.is_err());
        })
        .unwrap();

    assert!(
        ended.recv_timeout(Duration::from_millis(200)).is_err(),
        "the fetch ended while the turn before it still ran"
    );
    drop(earlier);
    assert_eq!(ended.recv_timeout(PATIENCE), Ok(true));
}

#[test]
fn a_compare_that_panics_keeps_the_edit_and_names_it() {
    let runtime = Runtime::new().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let copies = EditFolder::new(folder.path());
    let text = ConfigText::new("GRUB_TIMEOUT=5\n").unwrap();
    let copy = copies.create("grub", &text).unwrap();

    let setup = ConfigsSetup {
        runtime: runtime.handle().clone(),
        source: Arc::new(Machine::default()),
        catalog: Ok(ConfigFileCatalog::default()),
        copies: copies.clone(),
        editing: Arc::new(Panics),
        visual: None,
        editor: None,
        mode: Mode::DryRun,
    };

    let (jobs, _catalog) = Jobs::new(setup, egui::Context::default());
    jobs.compare(copy.clone(), text);

    let mut landed = Vec::new();
    until("the compare never landed", || {
        landed = jobs.landed();
        !landed.is_empty()
    });

    let [Landed::Compared(Err(problem))] = landed.as_slice() else {
        panic!("the compare did not fail");
    };

    assert_eq!(
        (problem.code, problem.detail().as_ref()),
        (ProblemCode::EditUnread, copy.as_str())
    );

    let copy = Path::new(copy.as_str());
    until("the copy was never kept", || {
        fs::read(copy.with_file_name(".kept")).is_ok_and(|mark| !mark.is_empty())
    });
    copies.clear_at_end().unwrap();
    assert!(copy.exists());
}
