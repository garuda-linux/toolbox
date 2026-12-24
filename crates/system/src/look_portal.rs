//! The desktop portal's appearance settings and GNOME's interface settings:
//! the dark preference, the accent colour and whether animations run. Without
//! a portal every setting is unset and no change comes.

use std::sync::Arc;

use ashpd::desktop::settings::{APPEARANCE_NAMESPACE, ColorScheme, Settings};
use futures_lite::StreamExt as _;
use futures_lite::future::Boxed;
use tokio::sync::{OnceCell, watch};

use crate::bus::CALL_TIMEOUT;

/// GNOME's interface settings, which the portal passes on where the desktop
/// keeps them in gsettings.
const INTERFACE_NAMESPACE: &str = "org.gnome.desktop.interface";
const ENABLE_ANIMATIONS: &str = "enable-animations";

/// What the portal says about the look. `None` is no preference, or a
/// setting the portal lacks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PortalSettings {
    pub scheme: Option<Scheme>,
    /// Red, green and blue from 0 to 1.
    pub accent: Option<(f64, f64, f64)>,
    /// GNOME's `enable-animations`.
    pub animations: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    Dark,
    Light,
}

pub trait LookPortal: Send + Sync {
    /// What the portal says now.
    fn read(&self) -> Boxed<PortalSettings>;

    /// Marked changed on each change of an appearance or GNOME interface
    /// setting, so changes the reader has not seen yet count once. It is
    /// closed at once without a portal or when the portal refuses the
    /// subscription.
    fn changes(&self) -> Boxed<watch::Receiver<()>>;
}

/// The session's portal, connected at the first use that reaches it and
/// kept for as long as the app runs.
///
/// The portal may start after the app does, so the next use tries a failed
/// connect again.
#[derive(Clone, Debug, Default)]
pub struct SystemLookPortal {
    settings: Arc<OnceCell<Settings>>,
}

#[derive(Debug, thiserror::Error)]
enum ConnectError {
    #[error("no desktop portal: {0}")]
    Missing(#[source] ashpd::Error),
    #[error("the desktop portal did not answer within {} s", CALL_TIMEOUT.as_secs())]
    TimedOut,
}

impl SystemLookPortal {
    async fn settings(cell: &OnceCell<Settings>) -> Option<&Settings> {
        cell.get_or_try_init(connect)
            .await
            .map_err(|error| tracing::info!("the look comes from files alone: {error}"))
            .ok()
    }
}

impl LookPortal for SystemLookPortal {
    fn read(&self) -> Boxed<PortalSettings> {
        let cell = Arc::clone(&self.settings);
        Box::pin(async move { read_settings(Self::settings(&cell).await).await })
    }

    fn changes(&self) -> Boxed<watch::Receiver<()>> {
        let cell = Arc::clone(&self.settings);
        Box::pin(async move {
            let (sender, receiver) = watch::channel(());
            if Self::settings(&cell).await.is_some() {
                tokio::spawn(forward(cell, sender));
            }

            receiver
        })
    }
}

/// zbus bounds neither the handshake nor a call, see
/// [`bounded`](crate::bus::bounded), whose bus error the portal's own error
/// type does not fit.
async fn connect() -> Result<Settings, ConnectError> {
    tokio::time::timeout(CALL_TIMEOUT, Settings::new())
        .await
        .map_err(|_elapsed| ConnectError::TimedOut)?
        .map_err(ConnectError::Missing)
}

async fn read_settings(settings: Option<&Settings>) -> PortalSettings {
    let Some(settings) = settings else {
        return PortalSettings::default();
    };

    let read = async {
        tokio::join!(
            settings.color_scheme(),
            settings.accent_color(),
            settings.read::<bool>(INTERFACE_NAMESPACE, ENABLE_ANIMATIONS),
        )
    };

    let Ok((scheme, accent, animations)) = tokio::time::timeout(CALL_TIMEOUT, read).await else {
        tracing::debug!(
            "the desktop portal did not answer within {} s, its settings stay unset",
            CALL_TIMEOUT.as_secs()
        );
        return PortalSettings::default();
    };

    let scheme = match scheme {
        Ok(ColorScheme::PreferDark) => Some(Scheme::Dark),
        Ok(ColorScheme::PreferLight) => Some(Scheme::Light),
        Ok(ColorScheme::NoPreference) | Err(_) => None,
    };

    let accent = accent
        .ok()
        .map(|color| (color.red(), color.green(), color.blue()));

    let animations = animations.ok();

    PortalSettings {
        scheme,
        accent,
        animations,
    }
}

/// Marks each change until the receiver is dropped or the portal ends its
/// signals.
async fn forward(cell: Arc<OnceCell<Settings>>, sender: watch::Sender<()>) {
    let Some(settings) = cell.get() else {
        return;
    };

    let subscribed = tokio::time::timeout(CALL_TIMEOUT, settings.receive_setting_changed()).await;

    let stream = match subscribed {
        Ok(Ok(stream)) => stream,
        Ok(Err(error)) => {
            tracing::info!("the desktop portal does not report changes: {error}");
            return;
        }
        Err(_elapsed) => {
            tracing::info!("the desktop portal did not confirm that it reports changes");
            return;
        }
    };

    let mut changes = Box::pin(
        stream
            .filter(|setting| {
                [APPEARANCE_NAMESPACE, INTERFACE_NAMESPACE].contains(&setting.namespace())
            })
            .map(|_| ()),
    );

    while changes.next().await.is_some() {
        if sender.send(()).is_err() {
            return;
        }
    }
}
