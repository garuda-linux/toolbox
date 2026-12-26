//! A start of a unit whose file changed since systemd read it runs all the
//! same, and the Console names the command that reads the new file.

use core::time::Duration;
use std::sync::Arc;

use crossbeam_channel::Receiver;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use futures_lite::future::Boxed;
use tokio::runtime::Runtime;
use toolbox_plan::{UnitName, UnitOperation, UnitScope};

use super::{finished, launch, send, started};
use crate::app::{App, Setup, SystemPorts};
use crate::apply::{ApplyHandle, Report};
use crate::command::{AppCommand, ConsoleCommand, ServiceCommand};
use crate::testing::until;
use crate::units::{self, UnitList, UnitLister};
use crate::waking::{Wake, Waking};

/// Every unit file changed since systemd read it.
struct Edited {
    asked: crossbeam_channel::Sender<UnitName>,
}

impl UnitLister for Edited {
    fn list(&self, _scope: UnitScope) -> Boxed<UnitList> {
        Box::pin(core::future::ready(Ok(Arc::default())))
    }

    fn changed_on_disk(&self, _scope: UnitScope, unit: UnitName) -> Boxed<bool> {
        self.asked.send(unit).unwrap();
        Box::pin(core::future::ready(true))
    }
}

struct Fixture {
    harness: Harness<'static, App>,
    reports: Waking<Report>,
    asked: Receiver<UnitName>,
    _runtime: Runtime,
}

impl Fixture {
    fn new() -> Self {
        let runtime = Runtime::new().unwrap();
        let (reports, apply) = ApplyHandle::feeding(Wake::none());
        let (sender, asked) = crossbeam_channel::unbounded();
        let units = units::spawn(
            runtime.handle(),
            Wake::none(),
            Arc::new(Edited { asked: sender }),
            Duration::ZERO,
        );

        let harness = launch(Setup {
            apply: Some(apply),
            system: SystemPorts {
                units: Some(units),
                ..SystemPorts::default()
            },
            ..Setup::default()
        });

        Self {
            harness,
            reports,
            asked,
            _runtime: runtime,
        }
    }

    fn control(&mut self, operation: UnitOperation, scope: UnitScope) {
        let control = ServiceCommand::Control {
            scope,
            unit: UnitName::new("cups.service").unwrap(),
            operation,
        };

        send(&mut self.harness, AppCommand::Service(control));
    }

    fn shows(&self, text: &str) -> bool {
        self.harness.query_by_label_contains(text).is_some()
    }

    fn wait_for(&mut self, text: &str) {
        until("the note never came", || {
            self.harness.step();
            self.shows(text)
        });
    }
}

#[test]
fn a_restart_with_a_changed_file_names_the_command() {
    let commands = [
        (UnitScope::System, "Run sudo systemctl daemon-reload in"),
        (UnitScope::User, "Run systemctl --user daemon-reload in"),
    ];

    for (scope, command) in commands {
        let mut fixture = Fixture::new();
        fixture.control(UnitOperation::Restart, scope);
        fixture.reports.send(started());

        fixture.wait_for(command);
        assert!(fixture.shows("Restarting cups.service"));
        assert_eq!(fixture.asked.try_iter().count(), 1);
    }
}

#[test]
fn the_note_outlives_the_run_and_goes_with_the_output() {
    let mut fixture = Fixture::new();
    fixture.control(UnitOperation::Start, UnitScope::System);
    fixture.reports.send(started());
    fixture.reports.send(finished(true));
    fixture.wait_for("The unit file of cups.service changed");

    let clear = AppCommand::Console(ConsoleCommand::ClearOutput);
    send(&mut fixture.harness, clear);
    fixture.harness.run_steps(2);

    assert!(!fixture.shows("The unit file of cups.service changed"));
}

#[test]
fn a_stop_and_a_reload_ask_nothing() {
    for operation in [UnitOperation::Stop, UnitOperation::Reload] {
        let mut fixture = Fixture::new();
        fixture.control(operation, UnitScope::System);
        fixture.reports.send(started());
        fixture.harness.step();

        assert_eq!(fixture.asked.try_iter().count(), 0, "{operation:?}");
    }
}

/// The page's next run starts after the refusal, which is when a question
/// left behind would go out.
#[test]
fn a_refused_restart_asks_nothing() {
    let mut fixture = Fixture::new();
    fixture.reports.send(started());
    fixture.harness.step();
    fixture.control(UnitOperation::Restart, UnitScope::System);
    fixture.reports.send(finished(true));
    fixture.harness.step();

    let logs = ServiceCommand::Logs {
        scope: UnitScope::System,
        unit: UnitName::new("cups.service").unwrap(),
    };

    send(&mut fixture.harness, AppCommand::Service(logs));
    fixture.reports.send(started());
    fixture.harness.step();

    assert!(fixture.shows("Reading the log of cups.service"));
    assert_eq!(fixture.asked.try_iter().count(), 0);
}
