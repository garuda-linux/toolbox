mod default;
#[cfg(test)]
mod tests;

use toolbox_plan::sdboot::SdBootMenu;
use toolbox_plan::{DefaultEntry, DkmsBuild, GrubMenu, KernelRelease, PackageName, Toggle};
use toolbox_state::boot::BootLoader;

use super::{
    DkmsEntry, Kernel, KernelReleases, Listed, ModuleState, ModuleStatus, RunningKernel,
    build_release, builds_for, kernels_of, lacks_headers, modules, releases_of,
};
use crate::domains::{DkmsBuilds, Packages};
use crate::features::toggles::shown::Control;
use crate::{ChangeSet, Snapshot, features};

/// The boot menus the default kernel is read from. A menu stays `None`
/// until the Boot page read it, and then the default is unknown.
#[derive(Clone, Copy, Debug, Default)]
pub struct BootMenus<'menus> {
    pub grub: Option<&'menus GrubMenu>,
    pub sdboot: Option<&'menus SdBootMenu>,
}

#[derive(Debug)]
pub struct Listing<'snapshot> {
    kernels: Vec<Kernel>,
    running: Option<PackageName>,
    releases: &'snapshot KernelReleases,
    default: DefaultKernel,
    /// The kernel whose removal takes the entry `GRUB_DEFAULT` names out
    /// of the menu.
    grub_default_goes_with: Option<PackageName>,
}

/// The kernel the boot loader starts first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DefaultKernel {
    /// The menu or the boot settings are not read yet.
    Unread,
    /// The menu names no installed kernel.
    NoKernel,
    Kernel(PackageName),
}

#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent state of the kernel's row"
)]
pub struct Row {
    pub kernel: Kernel,
    pub queued: Option<Toggle>,
    pub running: bool,
    /// The kernel the boot menu starts first. Never set while unknown.
    pub default: bool,
    pub headers_queued: Option<Toggle>,
    pub lacks_headers: bool,
    /// Empty until dkms answered, and for a kernel without its headers.
    pub modules: Vec<Module>,
    /// Installed once the queue is applied: the queued wish, else now.
    pub wanted: bool,
}

#[derive(Debug)]
pub struct Module {
    pub status: ModuleStatus,
    pub queued: bool,
}

/// `dkms` in the methods is what dkms said last, empty until it answered.
impl<'snapshot> Listing<'snapshot> {
    /// `None` without the kernel packages: pacman's databases were not read.
    pub fn of(snapshot: &'snapshot Snapshot, menus: BootMenus<'_>) -> Option<Self> {
        let (kernels, running) = kernels_of(snapshot)?;
        let releases = releases_of(snapshot);

        let default = default_kernel(snapshot, &kernels, releases, menus);
        let grub_default_goes_with = grub_own_default(snapshot, menus);

        Some(Self {
            kernels,
            running,
            releases,
            default,
            grub_default_goes_with,
        })
    }

    /// The kernel `changes` remove whose own entry `GRUB_DEFAULT` names.
    /// The removal goes ahead and leaves `GRUB_DEFAULT` as it is, so GRUB
    /// starts the first entry of the menu afterwards.
    pub fn default_removed(&self, changes: &ChangeSet) -> Option<&PackageName> {
        self.grub_default_goes_with
            .as_ref()
            .filter(|kernel| changes.wish::<Packages>(kernel) == Some(&Toggle::Off))
    }

    pub const fn default_kernel(&self) -> &DefaultKernel {
        &self.default
    }

    pub fn kernels(&self) -> &[Kernel] {
        &self.kernels
    }

    pub fn kernel(&self, name: &PackageName) -> Option<&Kernel> {
        self.kernels.iter().find(|kernel| &kernel.name == name)
    }

    pub fn listed(&self) -> Listed<'_> {
        Listed {
            kernels: &self.kernels,
            running: self.running.as_ref().and_then(|name| self.kernel(name)),
        }
    }

    pub fn builds(&self, kernel: &Kernel, dkms: &[DkmsEntry]) -> Vec<DkmsBuild> {
        builds_for(kernel, self.releases, dkms)
    }

    pub fn all_builds(&self, dkms: &[DkmsEntry]) -> Vec<DkmsBuild> {
        self.kernels
            .iter()
            .flat_map(|kernel| self.builds(kernel, dkms))
            .collect()
    }

    /// The builds of [`Self::all_builds`] dkms has nothing for, neither
    /// built nor broken, which `dkms status` leaves out.
    pub fn missing(&self, dkms: &[DkmsEntry]) -> Vec<DkmsBuild> {
        self.kernels
            .iter()
            .filter_map(|kernel| build_release(kernel, self.releases))
            .flat_map(|release| {
                modules(release, dkms)
                    .into_iter()
                    .filter(|status| status.state == ModuleState::Missing)
                    .map(|status| DkmsBuild {
                        module: status.module,
                        version: status.version,
                        kernel: release.clone(),
                    })
            })
            .collect()
    }

    pub fn rows(&self, changes: &ChangeSet, dkms: &[DkmsEntry]) -> Vec<Row> {
        self.kernels
            .iter()
            .map(|kernel| self.row(kernel, changes, dkms))
            .collect()
    }

    pub fn headers_missing(&self, changes: &ChangeSet) -> usize {
        self.kernels
            .iter()
            .filter(|kernel| lacks_headers(kernel, changes))
            .count()
    }

    pub fn modules_missing(&self, changes: &ChangeSet, dkms: &[DkmsEntry]) -> usize {
        self.all_builds(dkms)
            .iter()
            .filter(|build| changes.wish::<DkmsBuilds>(build).is_none())
            .count()
    }

    /// The row owns its kernel, so a page keeps rows without the listing.
    fn row(&self, kernel: &Kernel, changes: &ChangeSet, dkms: &[DkmsEntry]) -> Row {
        let release = build_release(kernel, self.releases);
        let modules = release.map_or_else(Vec::new, |release| {
            modules(release, dkms)
                .into_iter()
                .map(|status| {
                    let build = DkmsBuild {
                        module: status.module.clone(),
                        version: status.version.clone(),
                        kernel: release.clone(),
                    };

                    Module {
                        queued: changes.wish::<DkmsBuilds>(&build).is_some(),
                        status,
                    }
                })
                .collect()
        });

        let queued = changes.wish::<Packages>(&kernel.name).copied();

        Row {
            kernel: kernel.clone(),
            queued,
            running: self.running.as_ref() == Some(&kernel.name),
            default: matches!(&self.default, DefaultKernel::Kernel(name) if name == &kernel.name),
            headers_queued: changes.wish::<Packages>(&kernel.headers).copied(),
            lacks_headers: lacks_headers(kernel, changes),
            modules,
            wanted: queued.map_or_else(|| kernel.is_installed(), Toggle::is_on),
        }
    }
}

impl Row {
    /// The same buttons as a package of Components. A queued wish offers
    /// Unqueue, so a restored queue never strands the running kernel.
    pub const fn control(&self) -> Control {
        match (self.queued, self.kernel.is_installed()) {
            (Some(_), _) => Control::TakeBack,
            (None, true) => Control::Remove,
            (None, false) => Control::Install,
        }
    }

    pub fn unbuilt(&self) -> usize {
        self.unbuilt_modules().count()
    }

    pub fn builds_queued(&self) -> bool {
        self.unbuilt() > 0 && self.unbuilt_modules().all(|module| module.queued)
    }

    fn unbuilt_modules(&self) -> impl Iterator<Item = &Module> {
        self.modules
            .iter()
            .filter(|module| module.status.state != ModuleState::Installed)
    }
}

/// The boot loader decides which menu counts: systemd-boot's `bootctl`
/// answer, else the GRUB entry `GRUB_DEFAULT` names.
fn default_kernel(
    snapshot: &Snapshot,
    kernels: &[Kernel],
    releases: &KernelReleases,
    menus: BootMenus<'_>,
) -> DefaultKernel {
    let named = if snapshot.part::<BootLoader>() == Some(&BootLoader::SystemdBoot) {
        let Some(menu) = menus.sdboot else {
            return DefaultKernel::Unread;
        };

        default::sdboot(menu, releases, kernels)
    } else {
        let (Ok(state), Some(menu)) = (features::boot::grub(snapshot), menus.grub) else {
            return DefaultKernel::Unread;
        };

        // `saved` keeps its entry in grubenv, which is not read.
        if state.default == Ok(DefaultEntry::Saved) {
            return DefaultKernel::Unread;
        }

        default::grub(state, menu, kernels)
    };

    named.map_or(DefaultKernel::NoKernel, DefaultKernel::Kernel)
}

/// `None` on systemd-boot, and until the boot settings and the GRUB menu
/// are read.
fn grub_own_default(snapshot: &Snapshot, menus: BootMenus<'_>) -> Option<PackageName> {
    if snapshot.part::<BootLoader>() == Some(&BootLoader::SystemdBoot) {
        return None;
    }

    default::grub_own_entry(features::boot::grub(snapshot).ok()?, menus.grub?)
}

/// What `uname -r` printed, `None` when unknown.
pub fn release(snapshot: &Snapshot) -> Option<&KernelRelease> {
    snapshot
        .part::<RunningKernel>()
        .map(|booted| &booted.release)
}
