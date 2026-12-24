//! Desktop notifications through `org.freedesktop.Notifications`, which
//! every desktop with a notification daemon offers.

use core::fmt::Debug;
use std::collections::BTreeMap;

use tokio::runtime::Handle;
use zbus::Variant;

use crate::bus::{Bus, CALL_TIMEOUT, CallError, bounded, connect};

const APP_NAME: &str = "Garuda Toolbox";
const APP_ICON: &str = "garuda-toolbox";

/// The daemon decides how long the bubble stays.
const EXPIRE_DEFAULT: i32 = -1;

/// One bubble. The texts come translated from the UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub summary: String,
    pub body: String,
}

/// Sends each notification to the session's daemon on `runtime`.
#[derive(Debug)]
pub struct DesktopNotifier {
    runtime: Handle,
}

#[zbus::proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications"
)]
trait Notifications {
    /// The daemon answers with the id of the new notification.
    #[expect(
        clippy::too_many_arguments,
        reason = "the D-Bus method takes eight arguments"
    )]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: &[&str],
        hints: &BTreeMap<&str, Variant<'_>>,
        expire_timeout: i32,
    ) -> zbus::Result<u32>;
}

/// Shows notifications. Tests record them instead.
pub trait Notifier: Debug + Send + Sync {
    fn show(&self, notification: Notification);
}

impl DesktopNotifier {
    pub const fn new(runtime: Handle) -> Self {
        Self { runtime }
    }
}

impl Notifier for DesktopNotifier {
    fn show(&self, notification: Notification) {
        drop(self.runtime.spawn(async move {
            // Without a notification daemon the bubble is only logged.
            if let Err(error) = send(&notification).await {
                tracing::info!("no desktop notification: {error}");
            }
        }));
    }
}

async fn send(notification: &Notification) -> Result<(), CallError> {
    let connection = connect(Bus::Session).await?;

    bounded(CALL_TIMEOUT, async {
        NotificationsProxy::new(&connection)
            .await?
            .notify(
                APP_NAME,
                0,
                APP_ICON,
                &notification.summary,
                &notification.body,
                &[],
                &BTreeMap::new(),
                EXPIRE_DEFAULT,
            )
            .await
    })
    .await
    .map(drop)
}
