use std::collections::VecDeque;

use toolbox_plan::procedure::{Builtin, Command, Program};
use toolbox_plan::protocol::{Failure, Outcome};
use toolbox_plan::{ConfigText, EditCopy, Editor, SecretInput, StepId, UserAction};
use toolbox_pty::Exit;

use super::super::targets::{repeated, unless_protected};
use super::super::{Procedure, run_once};
use super::FakeRunner;
use crate::apply::{EventSink, Runner};
use crate::capture::CaptureError;
use crate::report::ended;
use crate::{QueryError, QueryKind};

struct QueryFails(fn() -> QueryError);

impl Runner for QueryFails {
    fn run(&mut self, _step: StepId, _command: &Command, _sink: &mut dyn EventSink) -> Outcome {
        Outcome::Succeeded
    }

    fn run_always(
        &mut self,
        _step: StepId,
        _command: &Command,
        _sink: &mut dyn EventSink,
    ) -> Outcome {
        Outcome::Succeeded
    }

    fn query(&mut self, _command: &Command, _kind: QueryKind) -> Result<Vec<String>, QueryError> {
        Err(self.0())
    }

    fn finish_requested(&mut self) -> bool {
        false
    }

    fn wait_to_proceed(&mut self, _step: StepId, _sink: &mut dyn EventSink) -> bool {
        true
    }

    fn builtin(&mut self, _step: StepId, _builtin: &Builtin, _sink: &mut dyn EventSink) -> Outcome {
        Outcome::Succeeded
    }

    fn feed(
        &mut self,
        _step: StepId,
        _command: &Command,
        _input: &SecretInput,
        _sink: &mut dyn EventSink,
    ) -> Outcome {
        Outcome::Succeeded
    }

    fn check(
        &mut self,
        _step: StepId,
        _command: &Command,
        _text: &ConfigText,
        _sink: &mut dyn EventSink,
    ) -> Outcome {
        Outcome::Succeeded
    }
}

#[test]
fn user_actions_list_their_invocations() {
    let action = UserAction::EditFile {
        editor: Editor::Micro,
        copy: EditCopy::new("/tmp/garuda-toolbox/edit/7-a/copy").unwrap(),
    };

    assert_eq!(action.procedure().len(), 1);
    assert_eq!(
        <UserAction as Procedure>::procedure(&action).len(),
        1,
        "the runner asks the trait, not the action"
    );
}

#[test]
fn an_always_step_runs_through_run_always() {
    use toolbox_plan::procedure::Invocation;

    let mut runner = FakeRunner {
        outcomes: VecDeque::from([Outcome::Succeeded]),
        ..FakeRunner::default()
    };

    let mut events = Vec::new();

    let command = Command::new(Program::Mount);

    let outcome = run_once(
        StepId::new(1),
        &Invocation::Always(command),
        &mut runner,
        &mut events,
    );

    assert_eq!(outcome, Outcome::Succeeded);
    assert!(runner.ran[0].starts_with("always: "));
}

#[test]
fn a_failing_query_fails_its_step() {
    let mut runner = QueryFails(|| CaptureError::Missing.into());
    let mut events = Vec::new();
    let query = Command::new(Program::Pacman);
    let run = Command::new(Program::Pacman);

    let outcome = repeated(StepId::new(1), &query, &run, &mut runner, &mut events);

    assert_eq!(
        outcome,
        Outcome::Failed {
            cause: Failure::Unknown,
            cleanup_failed: Vec::new()
        }
    );
}

#[test]
fn a_signal_end_reports_its_number() {
    use toolbox_pty::Exit;

    assert_eq!(
        ended(Exit::Signal(9_i32)),
        Outcome::Failed {
            cause: Failure::Signal { signal: 9_i32 },
            cleanup_failed: Vec::new()
        }
    );
}

/// What the preview printed says why it failed, under one naming of it.
#[test]
fn a_failed_preview_says_what_its_program_printed_and_names_it_once() {
    let mut runner = QueryFails(|| QueryError::Ended {
        command: Command::new(Program::Pacman).args(["-Rs", "--print", "--", "perl"]),
        code: Some(1_i32),
        said: "what it would break\nit failed".to_owned(),
    });

    let mut events = Vec::new();
    let preview = Command::new(Program::Pacman).args(["-Rs", "--print", "--", "perl"]);
    let run = Command::new(Program::Pacman);

    let outcome = unless_protected(StepId::new(1), &preview, &run, &mut runner, &mut events);

    assert_eq!(outcome, ended(Exit::Code(1)));

    let printed = crate::test_support::printed(&events);
    assert!(
        printed.contains("what it would break\r\nit failed"),
        "{printed}"
    );
    assert_eq!(printed.matches("--print").count(), 1, "{printed}");
}
