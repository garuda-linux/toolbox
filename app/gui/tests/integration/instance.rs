//! A later start's wish reaching the running app: the page it names, and
//! the window asked to the front.

use std::sync::Arc;

use egui::{UserAttentionType, ViewportCommand};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use tokio::sync::oneshot;
use toolbox_core::ChangeSet;
use toolbox_gui::command::{self, AppCommand, CommandBus, CommandSender};
use toolbox_gui::instance::{Arrival, Arrivals, Front, Opens};
use toolbox_gui::{App, SessionPorts, Setup};
use toolbox_instance::bus::queue::{Answered, Ask, Desk as _, Question, Refusal};
use toolbox_services::page::PageId;
use toolbox_services::queue::edit::QueueEdit;
use toolbox_state::diagnostics::{Collector, Selection};

use crate::common::{installing, launch};

const EDITED: &str = "The queue was changed from the command line.";

fn app() -> (Harness<'static, App>, CommandSender) {
    let (sender, receiver) = command::channel();
    let commands = sender.clone();
    let harness = launch(Setup {
        session: SessionPorts {
            commands: Some(CommandBus { sender, receiver }),
            ..SessionPorts::default()
        },
        ..Setup::default()
    });

    (harness, commands)
}

fn window_commands(harness: &Harness<'static, App>) -> Vec<ViewportCommand> {
    harness
        .output()
        .viewport_output
        .values()
        .flat_map(|viewport| viewport.commands.clone())
        .collect()
}

#[test]
fn an_arrival_opens_its_page_and_asks_for_the_front() {
    let (mut harness, commands) = app();

    commands.send(AppCommand::Activated(Arrival {
        opens: Opens::Page(PageId::Maintenance),
        front: Front::Behind,
    }));
    harness.step();

    let asked = window_commands(&harness);
    assert!(asked.contains(&ViewportCommand::Minimized(false)));
    assert!(asked.contains(&ViewportCommand::Focus));
    assert!(asked.contains(&ViewportCommand::RequestUserAttention(
        UserAttentionType::Informational
    )));

    harness.run();
    assert!(
        harness
            .query_by_label_contains("Keep the system in a good state")
            .is_some()
    );
}

/// The page is hidden on an installed system, and the start that asked for
/// it has ended.
#[test]
fn an_arrival_for_a_hidden_page_says_why_it_does_not_open() {
    let (mut harness, commands) = app();

    commands.send(AppCommand::Activated(Arrival {
        opens: Opens::Page(PageId::BootRepair),
        front: Front::Behind,
    }));
    harness.run_steps(3);

    assert_ne!(
        harness
            .query_all_by_label_contains("Boot Repair is only offered on the live system.")
            .count(),
        0
    );
}

/// The app with a desk for queue commands, as the bus has.
fn with_desk() -> (Harness<'static, App>, Arc<Arrivals>) {
    let arrivals = Arc::new(Arrivals::new(command::channel().0));
    let harness = launch(Setup {
        session: SessionPorts {
            arrivals: Some(Arc::clone(&arrivals)),
            ..SessionPorts::default()
        },
        ..Setup::default()
    });

    (harness, arrivals)
}

fn ask(arrivals: &Arrivals, question: Question) -> oneshot::Receiver<Result<Answered, Refusal>> {
    let (ask, answered) = Ask::new(question);
    arrivals.ask(ask);
    answered
}

#[test]
fn an_edit_from_a_command_shows_a_note() {
    let (mut harness, arrivals) = with_desk();
    let edit = QueueEdit::between(&ChangeSet::default(), &installing(&["firefox"]));

    let mut answered = ask(&arrivals, Question::Edit(edit.to_text().unwrap()));
    harness.run();

    assert_eq!(answered.try_recv(), Ok(Ok(Answered::Edited)));
    assert!(harness.query_by_label(EDITED).is_some());
}

/// The command has told its user that nothing was queued.
#[test]
fn an_edit_whose_command_gave_up_is_never_queued() {
    let (mut harness, arrivals) = with_desk();
    let edit = QueueEdit::between(&ChangeSet::default(), &installing(&["firefox"]));

    drop(ask(&arrivals, Question::Edit(edit.to_text().unwrap())));
    harness.run();
    let mut told = ask(&arrivals, Question::Changes);
    harness.run();

    let Ok(Ok(Answered::Changes(queue))) = told.try_recv() else {
        panic!("the window did not tell its queue");
    };

    assert!(!queue.contains("firefox"), "{queue}");
    assert!(harness.query_by_label(EDITED).is_none());
}

#[test]
fn a_command_that_only_reads_the_queue_shows_no_note() {
    let (mut harness, arrivals) = with_desk();

    let mut answered = ask(&arrivals, Question::Changes);
    harness.run();

    assert!(matches!(answered.try_recv(), Ok(Ok(Answered::Changes(_)))));
    assert!(harness.query_by_label(EDITED).is_none());
}

#[test]
fn a_window_opened_for_its_start_asks_for_nothing_more() {
    let (mut harness, commands) = app();

    commands.send(AppCommand::Activated(Arrival {
        opens: Opens::Window,
        front: Front::Raised,
    }));
    harness.step();

    let asked = window_commands(&harness);
    assert!(asked.contains(&ViewportCommand::Minimized(false)));
    assert!(!asked.contains(&ViewportCommand::Focus));
}

/// A collection may ask for a password, so one from a start behind the
/// window only opens its page and waits for a click.
#[test]
fn a_collection_from_behind_opens_the_diagnostics_page() {
    let (mut harness, commands) = app();

    commands.send(AppCommand::Activated(Arrival {
        opens: Opens::Collect(Selection::One(Collector::Inxi)),
        front: Front::Behind,
    }));
    harness.run();

    assert!(
        harness
            .query_by_label("Collect System information")
            .is_some()
    );
}
