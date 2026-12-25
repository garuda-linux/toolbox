//! What `queue add` reads of the running system beyond the snapshot, behind
//! one port so the parity test can answer from memory.

use core::sync::atomic::AtomicBool;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use tokio::runtime::Runtime;
use toolbox_core::features::maintenance::Program;
use toolbox_plan::sdboot::SdBootMenu;
use toolbox_plan::{GrubMenu, MergeCopy, PackageName, UnitName, UnitScope};
use toolbox_services::programs::Programs;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::kernels::DkmsEntry;
use toolbox_system::systemd::{Systemd, UnitList, UnitLister as _};
use toolbox_system::{Dkms, MergePair, ProbeError, SystemConfigFiles, read_pair};

use crate::out::{Out, OutputSettings};

pub trait SystemReads {
    /// The desktops of the session, which some switches belong on.
    fn desktops(&self) -> Vec<String>;

    /// The units of `scope`, for the lookup a service change starts from.
    fn units(&self, scope: UnitScope) -> UnitList;

    /// The links in `scope` that start `unit`, whose file was deleted.
    fn links_left(&self, scope: UnitScope, unit: &UnitName) -> Vec<PathBuf>;

    /// # Errors
    ///
    /// As [`toolbox_system::Dkms::status`].
    fn dkms(&self) -> Result<Vec<DkmsEntry>, ProbeError>;

    /// Whether garuda-update is installed, which the upgrade prefers.
    fn garuda_update(&self) -> Program;

    /// Both files of a copy pacman left, which a merge marks.
    fn merge_pair(&self, copy: &MergeCopy) -> MergePair;

    /// The systemd-boot menu, which a loader setting is checked against.
    fn boot_menu(&self) -> Option<SdBootMenu>;

    /// The GRUB menu, whose entries a default entry is checked against.
    fn grub_menu(&self) -> Option<GrubMenu>;

    /// The lock flags of the accounts, which a lock of an admin waits for.
    fn locks(&self) -> Option<AccountLockFlags>;

    /// The packages of the repository group `name`, none when it is no
    /// group.
    fn group_packages(&self, name: &PackageName) -> BTreeSet<PackageName>;
}

/// The real system: systemd over D-Bus, `dkms status`, the programs on
/// disk, the boot menu and the lock flags through the helper.
pub struct LiveReads<'a> {
    pub runtime: &'a Runtime,
    /// For the helper's password prompt.
    pub settings: OutputSettings,
}

impl<'a> LiveReads<'a> {
    pub const fn of(runtime: &'a Runtime, out: &Out<'_>) -> Self {
        Self {
            runtime,
            settings: out.settings(),
        }
    }
}

impl SystemReads for LiveReads<'_> {
    fn desktops(&self) -> Vec<String> {
        crate::switches::session_desktops()
    }

    fn units(&self, scope: UnitScope) -> UnitList {
        self.runtime.block_on(Systemd.list(scope))
    }

    fn links_left(&self, scope: UnitScope, unit: &UnitName) -> Vec<PathBuf> {
        crate::act::links_left(scope, unit)
    }

    fn dkms(&self) -> Result<Vec<DkmsEntry>, ProbeError> {
        Dkms::system().status()
    }

    fn garuda_update(&self) -> Program {
        Programs::check().garuda_update
    }

    fn merge_pair(&self, copy: &MergeCopy) -> MergePair {
        let source = SystemConfigFiles::system(Arc::new(crate::root::helper(self.settings)));

        read_pair(&source, copy, &Arc::new(AtomicBool::new(false)))
    }

    fn boot_menu(&self) -> Option<SdBootMenu> {
        crate::boot::sdboot::read_menu(self.settings)
    }

    fn grub_menu(&self) -> Option<GrubMenu> {
        crate::boot::read_menu(self.settings)
    }

    fn locks(&self) -> Option<AccountLockFlags> {
        crate::root::locks(self.settings)
    }

    fn group_packages(&self, name: &PackageName) -> BTreeSet<PackageName> {
        crate::packages::group_packages(name)
    }
}
