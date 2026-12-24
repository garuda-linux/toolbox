//! A command a page sends while it draws a frame that no input started,
//! such as one a finished read woke, runs in the frame after it.

use egui_kittest::Harness;

use super::super::{App, Setup};
use crate::command::{Command, UiCommand};

/// The app with a page that sends `command` in its next frame.
struct Sending {
    app: App,
    command: Option<Command>,
}

impl eframe::App for Sending {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.logic(ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if let Some(command) = self.command.take() {
            self.app.sender.send(command);
        }

        self.app.ui(ui, frame);
    }
}

#[test]
fn a_command_sent_in_a_frame_without_input_asks_for_the_next_frame() {
    let mut harness = Harness::builder().build_eframe(|cc| Sending {
        app: App::new(cc, Setup::default()),
        command: None,
    });

    harness.run();
    harness.step();
    assert!(
        !harness.ctx.has_requested_repaint(),
        "an idle frame asks for none"
    );

    let open = harness.state().app.state.console_open;
    harness.state_mut().command = Some(UiCommand::ToggleConsole.into());
    harness.step();
    assert!(harness.ctx.has_requested_repaint());

    harness.step();
    assert_ne!(harness.state().app.state.console_open, open);
}
