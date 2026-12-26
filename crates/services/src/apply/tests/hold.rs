//! Which plans ask logind to hold a shutdown back.

use core::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use tokio::process::Command as Process;
use toolbox_exec::EventSink;
use toolbox_plan::protocol::{Answer, Event, Mode};
use toolbox_plan::{EditCopy, Editor, Plan, PlannedAction, Step, UserAction};

use super::{events_script, root_plan, run, shell};
use crate::apply::{Inhibitor, Launcher};

/// Counts the asks.
struct Counting(Arc<AtomicUsize>);

impl Launcher for Counting {
    fn command(&self) -> Process {
        shell(&events_script(&[Event::Done]))
    }

    fn mode(&self) -> Mode {
        Mode::Run
    }

    fn inhibitor(&self) -> Inhibitor {
        self.0.fetch_add(1, Ordering::Relaxed);

        Inhibitor::Off
    }

    fn user_steps(
        &self,
        _steps: &[Step<UserAction>],
        _answers: Receiver<Answer>,
        _sink: &mut dyn EventSink,
    ) -> bool {
        true
    }
}

async fn asks(plan: Plan) -> usize {
    let asked = Arc::new(AtomicUsize::new(0));
    run(plan, Counting(Arc::clone(&asked))).await;

    asked.load(Ordering::Relaxed)
}

#[tokio::test]
async fn an_editor_on_a_copy_holds_no_shutdown_back() {
    let copy = EditCopy::new("/run/user/1000/garuda-toolbox/edit/7-a/kdeglobals").unwrap();
    let edit = PlannedAction::User(UserAction::EditFile {
        editor: Editor::Micro,
        copy,
    });

    assert_eq!(asks(Plan::new([edit])).await, 0);
}

#[tokio::test]
async fn a_plan_of_the_helper_holds_shutdown_back() {
    assert_eq!(asks(root_plan()).await, 1);
}
