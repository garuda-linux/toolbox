//! winit's Wayland display and window surface as `wayland_client` objects,
//! for the global menu and the backdrop alike.

use raw_window_handle::{WaylandDisplayHandle, WaylandWindowHandle};
use wayland_client::backend::{Backend, InvalidId, ObjectId};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Proxy as _};

/// The connection on winit's display, whose requests go out on winit's
/// socket, and the window's surface on it by the id winit made it with.
///
/// # Safety
///
/// `display` points to a live `wl_display`, and stays live as long as the
/// connection or a clone of it is reached. Nothing here closes it.
/// `window` points to a live `wl_surface` of that display, and stays live
/// as long as the surface is used.
#[expect(
    unsafe_code,
    reason = "the display and the surface are libwayland pointers"
)]
pub unsafe fn connected(
    display: WaylandDisplayHandle,
    window: WaylandWindowHandle,
) -> Result<(Connection, WlSurface), InvalidId> {
    #[expect(unsafe_code, reason = "the contract is the caller's")]
    // SAFETY: the caller keeps the display live while the backend is used.
    let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
    let connection = Connection::from_backend(backend);

    #[expect(unsafe_code, reason = "the contract is the caller's")]
    // SAFETY: the caller keeps the surface live while it is used.
    let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), window.surface.as_ptr().cast()) };
    let surface = WlSurface::from_id(&connection, id?)?;

    Ok((connection, surface))
}
