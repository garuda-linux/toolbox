//! Restarting the computer through logind, which asks polkit itself, and
//! holding a shutdown back while an apply runs. No root helper is
//! involved.

#[cfg(test)]
mod tests;

use core::fmt::Debug;

use futures_lite::future::Boxed;
use toolbox_plan::UnitScope;
use zbus::OwnedFd;

use crate::bus::{CALL_TIMEOUT, CallError, INTERACTIVE_TIMEOUT, bounded, connect};

/// Interactive, so polkit may show a password prompt when other users are
/// logged in or the policy wants one.
const INTERACTIVE_REBOOT: bool = true;

/// The arguments of `Inhibit(what, who, why, mode)`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Inhibit<'why> {
    what: &'static str,
    who: &'static str,
    why: &'why str,
    mode: &'static str,
}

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

/// Restarts the computer. Tests answer from a fake.
pub trait Restart: Debug + Send + Sync {
    /// Asks for the restart. A restart that works ends the session, so only
    /// a refusal comes back.
    ///
    /// # Errors
    ///
    /// The failure to reach logind or its refusal.
    fn restart(&self) -> Boxed<Result<(), CallError>>;
}

#[derive(Clone, Copy, Debug)]
pub struct SystemRestart;

impl Restart for SystemRestart {
    fn restart(&self) -> Boxed<Result<(), CallError>> {
        Box::pin(reboot())
    }
}

/// Keeps shutdown and sleep back while the returned lock lives, so a
/// restart from the desktop's menu waits for pacman. logind lets an
/// active session's user take it without a password.
///
/// # Errors
///
/// The failure to reach logind or its refusal.
pub async fn inhibit_shutdown(why: &str) -> Result<ShutdownLock, CallError> {
    let connection = connect(UnitScope::System).await?;
    let Inhibit {
        what,
        who,
        why,
        mode,
    } = inhibit(why);

    let descriptor = bounded(CALL_TIMEOUT, async {
        LoginProxy::new(&connection)
            .await?
            .inhibit(what, who, why, mode)
            .await
    })
    .await?;

    Ok(ShutdownLock {
        _descriptor: descriptor,
    })
}

const fn inhibit(why: &str) -> Inhibit<'_> {
    Inhibit {
        what: "shutdown:sleep",
        who: "Garuda Toolbox",
        why,
        mode: "block",
    }
}

async fn reboot() -> Result<(), CallError> {
    let connection = connect(UnitScope::System).await?;

    bounded(INTERACTIVE_TIMEOUT, async {
        LoginProxy::new(&connection)
            .await?
            .reboot(INTERACTIVE_REBOOT)
            .await
    })
    .await
}
