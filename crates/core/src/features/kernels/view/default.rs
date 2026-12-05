#[cfg(test)]
mod tests;

use toolbox_plan::sdboot::SdBootMenu;
use toolbox_plan::{DefaultEntry, GrubMenu, GrubState, MenuPosition, PackageName};
use toolbox_state::kernels::KernelReleases;

use crate::features::kernels::Kernel;

/// The kernel whose own entry `GRUB_DEFAULT` names by id or by title.
/// That entry leaves the menu with the kernel, and GRUB then starts the
/// first entry. The top-level entry stays and starts the next kernel, and
/// a position names the entry that takes its place, so neither counts.
/// `saved` keeps its entry in grubenv, which is not read.
pub fn grub_own_entry(state: &GrubState, menu: &GrubMenu) -> Option<PackageName> {
    if state.default == Ok(DefaultEntry::Saved) {
        return None;
    }

    let named = toolbox_text::checked_text(&state.default);
    if named.parse::<MenuPosition>().is_ok() {
        return None;
    }

    let entry = menu.find(named).filter(|entry| !entry.submenu)?;
    let kernel = entry.kernel.as_ref()?;
    let own = entry.id.as_str().rsplit('>').next().unwrap_or_default();

    // GRUB's `10_linux` names the entries of one kernel
    // `gnulinux-<kernel>-<kind>-<device>`, the top-level one
    // `gnulinux-simple-<device>`, and os-prober's start with `osprober-`.
    own.starts_with(&format!("gnulinux-{kernel}-"))
        .then(|| kernel.clone())
}

/// The kernel of the entry `GRUB_DEFAULT` names, resolved as the Boot
/// page resolves it.
pub fn grub(state: &GrubState, menu: &GrubMenu, kernels: &[Kernel]) -> Option<PackageName> {
    let entry = menu
        .find(toolbox_text::checked_text(&state.default))
        .filter(|entry| !entry.submenu)?;

    // The advanced id names the kernel of its entry. Other entries, such as
    // the top-level one, name the kernel their `linux` line boots.
    let by_id = kernels
        .iter()
        .filter(|kernel| kernel.is_installed())
        .find(|kernel| {
            menu.kernel_entry(&kernel.name)
                .is_some_and(|own| own.id == entry.id)
        });

    by_id
        .or_else(|| {
            kernels
                .iter()
                .filter(|kernel| kernel.is_installed())
                .find(|kernel| Some(&kernel.name) == entry.kernel.as_ref())
        })
        .map(|kernel| kernel.name.clone())
}

/// The installed kernel whose release is the one of the entry `bootctl`
/// marks. The release comes from the entry's own `.uname`.
pub fn sdboot(
    menu: &SdBootMenu,
    releases: &KernelReleases,
    kernels: &[Kernel],
) -> Option<PackageName> {
    let default = menu.default.as_ref()?;
    let release = menu
        .entries
        .iter()
        .find(|entry| &entry.id == default)?
        .uname
        .as_ref()?;

    kernels
        .iter()
        .filter(|kernel| kernel.is_installed())
        .find(|kernel| releases.0.get(&kernel.name) == Some(release))
        .map(|kernel| kernel.name.clone())
}
