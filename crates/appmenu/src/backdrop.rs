//! The blur behind the window. A compositor blurs what lies behind a
//! translucent surface once the window asks for it through a protocol the
//! compositor offers. Asked for at start, before the first frame.

mod choice;
#[cfg(test)]
mod tests;
mod wayland;
mod x11;

pub use choice::Blur;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the Wayland surface has no valid id: {0}")]
    Surface(wayland_client::backend::InvalidId),
    #[error("cannot read the Wayland globals: {0}")]
    Globals(wayland_client::globals::GlobalError),
    #[error("cannot bind a Wayland global: {0}")]
    Bind(wayland_client::globals::BindError),
    #[error("the Wayland roundtrip failed: {0}")]
    Dispatch(wayland_client::DispatchError),
    #[error("cannot connect to the X server: {0}")]
    X11Connect(x11rb::errors::ConnectError),
    #[error("the X server refused a request: {0}")]
    X11Connection(x11rb::errors::ConnectionError),
    #[error("the X server did not answer: {0}")]
    X11Reply(x11rb::errors::ReplyError),
    #[error("the X server has no screen {0}")]
    NoScreen(usize),
    #[error("the X window id {0} does not fit 32 bits")]
    WindowId(u64),
}

impl From<wayland_client::backend::InvalidId> for Error {
    fn from(error: wayland_client::backend::InvalidId) -> Self {
        Self::Surface(error)
    }
}

impl From<wayland_client::globals::GlobalError> for Error {
    fn from(error: wayland_client::globals::GlobalError) -> Self {
        Self::Globals(error)
    }
}

impl From<wayland_client::globals::BindError> for Error {
    fn from(error: wayland_client::globals::BindError) -> Self {
        Self::Bind(error)
    }
}

impl From<wayland_client::DispatchError> for Error {
    fn from(error: wayland_client::DispatchError) -> Self {
        Self::Dispatch(error)
    }
}

impl From<x11rb::errors::ConnectError> for Error {
    fn from(error: x11rb::errors::ConnectError) -> Self {
        Self::X11Connect(error)
    }
}

impl From<x11rb::errors::ConnectionError> for Error {
    fn from(error: x11rb::errors::ConnectionError) -> Self {
        Self::X11Connection(error)
    }
}

impl From<x11rb::errors::ReplyError> for Error {
    fn from(error: x11rb::errors::ReplyError) -> Self {
        Self::X11Reply(error)
    }
}

/// Asks the compositor which blur it offers for `window`, and applies it.
///
/// The request is made whatever the user's setting, which only decides
/// whether the background is translucent. A failure gives [`Blur::Opaque`]
/// and says why in the log.
#[must_use = "a blur path that is not applied leaves the window opaque"]
pub fn install(window: &(impl HasWindowHandle + HasDisplayHandle)) -> Blur {
    let (Ok(window_handle), Ok(display_handle)) = (window.window_handle(), window.display_handle())
    else {
        tracing::warn!("desktop blur: the window has no handles, the window stays opaque");

        return Blur::Opaque;
    };

    let asked = match (window_handle.as_raw(), display_handle.as_raw()) {
        (RawWindowHandle::Wayland(surface), RawDisplayHandle::Wayland(display)) => {
            wayland::apply(display, surface)
        }
        (RawWindowHandle::Xlib(xlib), RawDisplayHandle::Xlib(_)) => u32::try_from(xlib.window)
            .map_err(|_too_wide| Error::WindowId(xlib.window))
            .and_then(x11::apply),
        (RawWindowHandle::Xcb(xcb), RawDisplayHandle::Xcb(_)) => x11::apply(xcb.window.get()),
        _ => Ok(Blur::Opaque),
    };

    match asked {
        Ok(path) => {
            tracing::info!("desktop blur: {path}");
            path
        }
        Err(error) => {
            tracing::warn!(
                "desktop blur: cannot ask the compositor, the window stays opaque: {error}"
            );

            Blur::Opaque
        }
    }
}
