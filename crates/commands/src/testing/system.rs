//! The system a command reads, from memory.

use core::cell::Cell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use toolbox_core::features::maintenance::Program;
use toolbox_plan::sdboot::SdBootMenu;
use toolbox_plan::{
    FetchRefusal, GrubMenu, GrubState, MergeCopy, PackageName, UnitName, UnitScope,
};
use toolbox_state::Snapshot;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::boot::CurrentGrub;
use toolbox_state::kernels::DkmsEntry;
use toolbox_state::packages::PackageGraph;
use toolbox_state::services::UnitInfo;
use toolbox_system::systemd::UnitList;
use toolbox_system::{ConfigReadError, MergePair, ProbeError};

use crate::queue::SystemReads;

/// The running system from memory, with garuda-update installed.
#[derive(Default)]
pub struct FakeSystem {
    pub units: Vec<UnitInfo>,
    pub dkms: Vec<DkmsEntry>,
    pub menu: Option<SdBootMenu>,
    pub merges: Vec<MergePair>,
    pub grub: Option<GrubMenu>,
    /// How often the GRUB menu was read, which starts the root helper.
    pub grub_reads: Cell<usize>,
    /// The dead links it has for any unit.
    pub links: Vec<PathBuf>,
}

impl SystemReads for FakeSystem {
    fn desktops(&self) -> Vec<String> {
        vec!["KDE".to_owned()]
    }

    fn units(&self, _scope: UnitScope) -> UnitList {
        Ok(Arc::new(self.units.clone()))
    }

    fn links_left(&self, _scope: UnitScope, _unit: &UnitName) -> Vec<PathBuf> {
        self.links.clone()
    }

    fn dkms(&self) -> Result<Vec<DkmsEntry>, ProbeError> {
        Ok(self.dkms.clone())
    }

    fn garuda_update(&self) -> Program {
        Program::Found
    }

    fn group_packages(&self, name: &PackageName) -> BTreeSet<PackageName> {
        let member = (name.as_str() == "ipa-fonts").then(|| "otf-ipafont".parse().unwrap());

        member.into_iter().collect()
    }

    /// A copy it holds no files of is gone, as is its file.
    fn merge_pair(&self, copy: &MergeCopy) -> MergePair {
        self.merges
            .iter()
            .find(|pair| pair.copy == *copy)
            .cloned()
            .unwrap_or_else(|| MergePair {
                copy: copy.clone(),
                copied: Err(ConfigReadError::Refused(FetchRefusal::Missing)),
                current: Ok(None),
            })
    }

    fn boot_menu(&self) -> Option<SdBootMenu> {
        self.menu.clone()
    }

    fn grub_menu(&self) -> Option<GrubMenu> {
        self.grub_reads.update(|reads| reads + 1);
        self.grub.clone()
    }

    fn locks(&self) -> Option<AccountLockFlags> {
        None
    }
}

/// The kernels of the capture with `GRUB_DEFAULT` set to `default`.
pub fn kernel_system(default: &str) -> Snapshot {
    let mut snapshot = toolbox_core::testing::features::kernels::system();
    let text = toolbox_plan::testing::grub::LIMA_DEFAULT_GRUB.replacen(
        "GRUB_DEFAULT=0",
        &format!("GRUB_DEFAULT='{default}'"),
        1,
    );

    snapshot.insert(CurrentGrub(GrubState::read(&text)));
    snapshot.insert(PackageGraph::default());
    snapshot
}
