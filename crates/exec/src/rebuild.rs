//! Which program builds the initramfs or the UKIs again. Picked on the
//! system itself, since only it knows which of them it has.

#[cfg(test)]
mod tests;

use std::path::Path;

use toolbox_plan::procedure::{Command, InitramfsRoot, in_root, initramfs_rebuilds, uki_rebuilds};

pub fn initramfs(system: &Path, root: InitramfsRoot) -> Option<Command> {
    first_installed(system, root, initramfs_rebuilds()).map(|command| root.wrap(command))
}

pub fn ukis(system: &Path, root: InitramfsRoot) -> Option<Command> {
    first_installed(system, root, uki_rebuilds()).map(|command| in_root(command, root))
}

fn first_installed(
    system: &Path,
    root: InitramfsRoot,
    candidates: [Command; 2],
) -> Option<Command> {
    let below = system.join(root.folder());

    candidates
        .into_iter()
        .find(|command| command.program().below(&below).is_file())
}
