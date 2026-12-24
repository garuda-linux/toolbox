//! The System Tweaks page's choices: the login shell, the DNS servers,
//! the Wi-Fi backend, hblock and garuda-update's options.

#[cfg(test)]
mod tests;
pub mod view;

use toolbox_plan::{DnsProvider, GarudaUpdateFlag, ShellPath, Toggle, UserName, WifiBackend};

use crate::domains::{Dns, GarudaUpdateFlags, Hblock, WifiBackends};
use crate::features::users::{self, Refusal};
use crate::{ChangeSet, Single, Snapshot};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tweak {
    Shell(UserName, ShellPath),
    Dns(DnsProvider),
    Wifi(WifiBackend),
    Hblock(Toggle),
    Flag(GarudaUpdateFlag, Toggle),
}

/// Queues `tweak`. One the system already has is not queued, and takes
/// back a different one queued before.
///
/// # Errors
///
/// [`Refusal`] for a shell the Users page refuses, see [`users::set_shell`].
pub fn queue(changes: &mut ChangeSet, tweak: Tweak, snapshot: &Snapshot) -> Result<(), Refusal> {
    match tweak {
        Tweak::Shell(user, shell) => return users::set_shell(&user, shell, changes, snapshot),
        Tweak::Dns(provider) => changes.want::<Dns>(Single, provider, snapshot),
        Tweak::Wifi(backend) => changes.want::<WifiBackends>(Single, backend, snapshot),
        Tweak::Hblock(wish) => changes.want::<Hblock>(Single, wish, snapshot),
        Tweak::Flag(flag, wish) => changes.want::<GarudaUpdateFlags>(flag, wish, snapshot),
    }

    Ok(())
}
