use std::time::Instant;

use toolbox_cli::output::{Paint, Style};
use toolbox_plan::protocol::Mode;
use toolbox_services::apply::{ApplyHandle, HelperFault, PlanId, Problem, Report};
use toolbox_services::waking::Wake;

use super::follow;
use crate::apply::Running;
use crate::apply::gate::Gate;
use crate::apply::look::Look;
use crate::apply::show::Show;
use crate::interrupt::{self, Stopper};
use crate::out::{Out, OutputSettings};

/// The service went away: no `PlanFinished` came after the problem.
#[test]
fn held_errors_show_when_the_reports_stop_before_the_plan_ends() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (sender, service) = ApplyHandle::feeding(Wake::none());
    sender.send(Report::PlanStarted {
        plan: PlanId::new(1),
        steps: Vec::new(),
    });
    sender.send(Report::Problem(Problem::HelperFailed(HelperFault::Lost(
        String::new(),
    ))));
    drop(sender);

    let run = Running {
        service,
        gate: Gate::default(),
        resized: crossbeam_channel::never(),
    };

    let look = Look::Text(Box::new(Show::new(
        Paint::new(Style::Plain),
        Mode::Run,
        Box::new(Instant::now),
    )));

    let (mut out, mut errors) = (Vec::new(), Vec::new());
    follow(
        &run,
        Stopper::new(interrupt::listen(runtime.handle())),
        look,
        false,
        &mut Out::new(&mut out, OutputSettings::default()).with_errors(&mut errors),
    );

    let errors = String::from_utf8(errors).unwrap();
    assert!(
        errors.starts_with("error: the helper ended before the change was done"),
        "{errors:?}"
    );
}
