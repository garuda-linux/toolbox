//! Why the window did not open or stay open, and the exit code that says
//! so.

#[cfg(test)]
mod tests;

use toolbox_cli::Exit;
use toolbox_commands::window::NoDisplay;
use winit::error::EventLoopError;

/// Each message is the text of its cause, so no cause is a `source` that
/// a report would print twice.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// The tokio runtime did not start.
    #[error("{0}")]
    Runtime(std::io::Error),
    #[error("{0}")]
    NoDisplay(NoDisplay),
    /// eframe did not open the window or the missing catalog's window.
    #[error("{}", window_text(.0))]
    Window(eframe::Error),
}

impl RunError {
    pub const fn exit(&self) -> Exit {
        match self {
            Self::NoDisplay(_) => Exit::Unavailable,
            Self::Runtime(_) | Self::Window(_) => Exit::Failure,
        }
    }
}

/// winit fails this way when the display server that `WAYLAND_DISPLAY` or
/// `DISPLAY` names does not answer, so the message says what [`NoDisplay`]
/// says to do.
fn window_text(error: &eframe::Error) -> String {
    match error {
        eframe::Error::Winit(os) => winit_text(&os.to_string()),
        // The loop ran, and winit ends it this way when the display server
        // behind the open window closes the connection.
        eframe::Error::WinitEventLoop(EventLoopError::ExitFailure(_)) => {
            "the window closed, because the connection to the desktop was lost".to_owned()
        }
        eframe::Error::WinitEventLoop(event_loop) => winit_text(&event_loop.to_string()),
        eframe::Error::Wgpu(wgpu) => graphics_text(&wgpu.to_string()),
        eframe::Error::AppCreation(_) => error.to_string(),
    }
}

/// `wgpu` without the empty list of reasons it ends with when it tried no
/// backend at all.
fn graphics_text(wgpu: &str) -> String {
    let cause = wgpu.strip_suffix(": {}").unwrap_or(wgpu);

    format!(
        "the window cannot open: no graphics driver can draw it ({cause})\n\
         install the Vulkan driver of your graphics card, or vulkan-swrast to draw without one, \
         and unset WGPU_BACKEND if it is set\n\
         a command such as `garuda-toolbox status` needs no window"
    )
}

/// `winit` without the file and line of winit's build that start the text
/// of an OS error.
fn winit_text(winit: &str) -> String {
    let cause = winit
        .strip_prefix("os error at ")
        .and_then(|located| located.split_once(": "))
        .map_or(winit, |(_, cause)| cause);

    format!(
        "the window cannot open: {cause}\n\
         run it in a desktop session, or use a command such as `garuda-toolbox status`"
    )
}
