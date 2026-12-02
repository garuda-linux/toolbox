use core::time::Duration;
use std::sync::{Arc, mpsc};
use std::thread;

use toolbox_core::features::configs::session::EditedFile;
use toolbox_plan::HomePath;
use toolbox_system::{DryRunEditor, EditFolder};

use super::Tools;
use crate::configs::tests::Machine;
use crate::configs::turns::Turns;
use crate::testing::PATIENCE;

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
