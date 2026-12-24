use core::error::Error as _;

use toolbox_cli::Exit;
use toolbox_commands::window::NoDisplay;
use winit::error::EventLoopError;

use super::RunError;

#[test]
fn only_a_missing_display_leaves_the_window_unavailable() {
    let runtime = RunError::Runtime(std::io::Error::other("no threads"));
    let window = RunError::Window(eframe::Error::AppCreation("no adapter".into()));

    assert_eq!(RunError::NoDisplay(NoDisplay).exit(), Exit::Unavailable);
    assert_eq!(runtime.exit(), Exit::Failure);
    assert_eq!(window.exit(), Exit::Failure);
}

#[test]
fn the_message_is_the_cause_and_no_source_repeats_it() {
    let failures = [
        RunError::Runtime(std::io::Error::other("no threads")),
        RunError::NoDisplay(NoDisplay),
        RunError::Window(eframe::Error::AppCreation("no adapter".into())),
    ];

    let causes = [
        "no threads".to_owned(),
        NoDisplay.to_string(),
        eframe::Error::AppCreation("no adapter".into()).to_string(),
    ];

    for (failed, cause) in failures.iter().zip(causes) {
        assert_eq!(failed.to_string(), cause);
        assert!(failed.source().is_none(), "{failed}");
    }
}

/// winit's text of an OS error starts with the file and line of its build,
/// which mean nothing to the user. The path of the capture is cut to the
/// crate's own, the rest is as winit printed it.
#[test]
fn a_display_that_does_not_answer_says_so_without_winits_build_path() {
    let captured = "os error at \
         winit-0.30.13/src/platform_impl/linux/wayland/event_loop/mod.rs:89: \
         Could not find wayland compositor";

    assert_eq!(
        super::winit_text(captured),
        "the window cannot open: Could not find wayland compositor\n\
         run it in a desktop session, or use a command such as `garuda-toolbox status`"
    );
    assert_eq!(
        super::winit_text("EventLoop can't be recreated"),
        "the window cannot open: EventLoop can't be recreated\n\
         run it in a desktop session, or use a command such as `garuda-toolbox status`"
    );
}

#[test]
fn a_desktop_that_goes_away_under_the_open_window_is_no_failure_to_open_it() {
    let lost = RunError::Window(eframe::Error::WinitEventLoop(EventLoopError::ExitFailure(
        1,
    )));

    assert_eq!(
        lost.to_string(),
        "the window closed, because the connection to the desktop was lost"
    );
    assert_eq!(lost.exit(), Exit::Failure);
}

/// The text of a start where wgpu found no backend to try.
#[test]
fn a_system_without_a_graphics_driver_gets_a_hint() {
    let text = super::graphics_text("Failed to create surface for any enabled backend: {}");
    let (cause, hint) = text.split_once('\n').unwrap();

    assert_eq!(
        cause,
        "the window cannot open: no graphics driver can draw it (Failed to create surface for any enabled backend)"
    );
    assert!(hint.contains("vulkan-swrast"), "{hint}");
    assert!(hint.contains("WGPU_BACKEND"), "{hint}");
}
