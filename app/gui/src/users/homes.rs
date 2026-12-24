//! The home folders of users who were gone before their queued removal.
//! `/home` may lie on a network share, so no frame looks there itself.

use std::fmt;
use std::path::Path;

use crossbeam_channel::Receiver;
use tokio::runtime::Handle;
use toolbox_plan::UserName;
use toolbox_services::queue::home_stays;

use crate::waking::{self, Wake, Waking};

/// One home folder that was looked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoneUser {
    pub user: UserName,
    /// Whether the folder is still in `/home`.
    pub home_stays: bool,
}

pub(super) struct Homes {
    runtime: Handle,
    sender: Waking<GoneUser>,
    receiver: Receiver<GoneUser>,
}

impl fmt::Debug for Homes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Homes").finish_non_exhaustive()
    }
}

impl Homes {
    pub(super) fn new(runtime: Handle, wake: Wake) -> Self {
        let (sender, receiver) = waking::channel(wake);

        Self {
            runtime,
            sender,
            receiver,
        }
    }

    pub(super) fn look_for(&self, user: UserName) {
        let sender = self.sender.clone();

        drop(self.runtime.spawn_blocking(move || {
            let home_stays = home_stays(&user, Path::new("/"));
            sender.send(GoneUser { user, home_stays });
        }));
    }

    pub(super) fn found(&self) -> Vec<GoneUser> {
        self.receiver.try_iter().collect()
    }
}
