use std::sync::Arc;
use std::sync::mpsc::Receiver;

use tokio::process::Command as Process;
use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_cli::confirm::Prompt;
use toolbox_exec::EventSink;
use toolbox_plan::protocol::{Answer, Event, Mode, Outcome};
use toolbox_plan::{Plan, PlannedAction, RootAction, Step, TargetList, UserAction};
use toolbox_services::apply::Launcher;

use super::{Script, helper, plan, terminal, without_terminal};
use crate::apply::carry_out_steps;
use crate::out::{Out, OutputSettings};

/// Its helper runs the first step, then the review is answered no.
struct Reviewed(Arc<Script>);

impl Launcher for Reviewed {
    fn command(&self) -> Process {
        self.0.command()
    }

    fn mode(&self) -> Mode {
        self.0.mode()
    }

    fn user_steps(
        &self,
        steps: &[Step<UserAction>],
        _answers: Receiver<Answer>,
        sink: &mut dyn EventSink,
    ) -> bool {
        for step in steps {
            sink.send(Event::Started { step: step.id });
            sink.send(Event::Finished {
                step: step.id,
                outcome: Outcome::Cancelled,
            });
        }

        false
    }
}

/// `queue apply` marks its changes as started with this call.
fn agreed(confirm: Confirm, answers: &[&'static str]) -> (Exit, bool) {
    ran(
        plan(),
        confirm,
        helper(Outcome::Succeeded),
        terminal(answers),
    )
}

fn ran(
    plan: Plan,
    confirm: Confirm,
    launcher: Arc<dyn Launcher>,
    mut prompt: impl Prompt,
) -> (Exit, bool) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut called = false;
    let ended = carry_out_steps(
        plan,
        confirm,
        runtime.handle(),
        launcher,
        &mut prompt,
        &mut Out::new(&mut Vec::new(), OutputSettings::default()),
        || called = true,
    );

    (ended.exit, called)
}

#[test]
fn only_a_run_that_starts_is_told_before_it() {
    let dry = Confirm {
        dry_run: true,
        ..Confirm::default()
    };

    assert_eq!(agreed(Confirm::default(), &["y"]), (Exit::Success, true));
    assert_eq!(agreed(Confirm::default(), &["n"]), (Exit::Declined, false));
    assert_eq!(agreed(dry, &[]), (Exit::Success, false));
}

/// The steps before the review ran, so the queue has to be settled.
#[test]
fn a_no_at_a_review_comes_after_the_start() {
    let plan = Plan::new([
        PlannedAction::Root(RootAction::RefreshKeyring),
        PlannedAction::User(UserAction::ReviewAur {
            bases: TargetList::new(["sl-git".parse().unwrap()]).unwrap(),
        }),
    ]);

    let yes = Confirm {
        yes: true,
        ..Confirm::default()
    };

    let reviewed = Arc::new(Reviewed(helper(Outcome::Succeeded)));
    assert_eq!(
        ran(plan, yes, reviewed, terminal(&[])),
        (Exit::Declined, true)
    );
}

#[test]
fn a_run_nobody_can_be_asked_about_never_starts() {
    let asked = ran(
        plan(),
        Confirm::default(),
        helper(Outcome::Succeeded),
        without_terminal(),
    );

    assert_eq!(asked, (Exit::NeedsYes, false));
}
