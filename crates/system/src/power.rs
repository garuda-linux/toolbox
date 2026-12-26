//! Restarting the computer through logind, which asks polkit itself, and
//! holding a shutdown back while an apply runs. No root helper is
//! involved.

use toolbox_plan::protocol::RealRun;
use zbus::OwnedFd;

use crate::bus::{Bus, CALL_TIMEOUT, CallError, INTERACTIVE_TIMEOUT, bounded, connect};

/// Interactive, so polkit may show a password prompt when other users are
/// logged in or the policy wants one.
const INTERACTIVE_REBOOT: bool = true;

/// Holds shutdown back until it is dropped, which closes logind's
/// descriptor.
#[derive(Debug)]
pub struct ShutdownLock {
    _descriptor: OwnedFd,
}

#[zbus::proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait Login {
    fn reboot(&self, interactive: bool) -> zbus::Result<()>;

    fn inhibit(&self, what: &str, who: &str, why: &str, mode: &str) -> zbus::Result<OwnedFd>;
}

/// Keeps shutdown and sleep back while the returned lock lives, so a
/// restart from the desktop's menu waits for pacman. logind lets an
/// active session's user take it without a password.
///
/// # Errors
///
/// The failure to reach logind or its refusal.
pub async fn inhibit_shutdown(why: &str) -> Result<ShutdownLock, CallError> {
    let connection = connect(Bus::System).await?;

    // `block` holds a shutdown back until the lock goes, `delay` would only
    // slow it down.
    let descriptor = bounded(CALL_TIMEOUT, async {
        LoginProxy::new(&connection)
            .await?
            .inhibit("shutdown:sleep", "Garuda Toolbox", why, "block")
            .await
    })
    .await?;

    Ok(ShutdownLock {
        _descriptor: descriptor,
    })
}

/// Asks for the restart. A restart that works ends the session, so only
/// a refusal comes back.
///
/// # Errors
///
/// The failure to reach logind or its refusal.
pub async fn reboot(_real: RealRun) -> Result<(), CallError> {
    let connection = connect(Bus::System).await?;

    bounded(INTERACTIVE_TIMEOUT, async {
        LoginProxy::new(&connection)
            .await?
            .reboot(INTERACTIVE_REBOOT)
            .await
    })
    .await
}
