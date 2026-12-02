//! winit's Wayland display and window surface as `wayland_client` objects,
//! for the global menu and the backdrop alike.

use raw_window_handle::{WaylandDisplayHandle, WaylandWindowHandle};
use wayland_client::backend::{Backend, InvalidId, ObjectId};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Proxy as _};

/// The connection on winit's display. Requests on it go out on winit's
/// socket. The caller drops it while it still borrows the window, or
/// forgets it.
pub fn connect(display: WaylandDisplayHandle) -> Connection {
    #[expect(
        unsafe_code,
        reason = "winit hands its display over as a libwayland pointer"
    )]
    // SAFETY: the display comes from a window the caller borrows while it
    // uses the connection. Nothing here closes it, and a caller that keeps
    // the connection longer forgets it, so the backend never drops late.
    let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
    Connection::from_backend(backend)
}

/// The window's surface on `connection`, by the id winit made it with.
pub fn surface(
    connection: &Connection,
    window: WaylandWindowHandle,
) -> Result<WlSurface, InvalidId> {
    #[expect(
        unsafe_code,
        reason = "winit hands its surface over as a libwayland pointer"
    )]
    // SAFETY: the surface comes from the same borrowed window handle as the
    // display, and is only used while the caller borrows it.
    let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), window.surface.as_ptr().cast()) };
    WlSurface::from_id(connection, id?)
}
