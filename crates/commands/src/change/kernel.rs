//! `kernels install`, `remove` and `headers`, as the Kernels page queues them.

use toolbox_core::ChangeSet;
use toolbox_core::features::kernels::{
    self, HeadersRefusal, Kernel, Listed, headers_refusal, lacks_headers, running,
};
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::kernels::RunningKernel;

use super::{KernelChange, Refused};
use crate::notes::{Queued, fresh};

/// A kernel installed or removed, or its headers installed, on an empty
/// queue. The kernel that runs and the last one stay.
///
/// # Errors
///
/// [`Refused`] for a package that is no kernel, a removal the Kernels page
/// refuses, or headers [`headers_refusal`] turns down.
pub fn kernel(
    kernels: &[Kernel],
    name: &PackageName,
    change: KernelChange,
    snapshot: &Snapshot,
) -> Result<Queued, Refused> {
    let state = match change {
        KernelChange::Remove => "not installed",
        KernelChange::Install | KernelChange::Headers => "installed already",
    };

    fresh(
        || format!("{name} is {state}"),
        |changes| kernel_onto(kernels, name, change, snapshot, changes),
    )
}

/// [`kernel`] onto `changes`, where a queued install counts as installed.
///
/// # Errors
///
/// As [`kernel`].
pub fn kernel_onto(
    kernels: &[Kernel],
    name: &PackageName,
    change: KernelChange,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let kernel = kernels
        .iter()
        .find(|kernel| kernel.name == *name)
        .ok_or_else(|| {
            Refused::Unknown(format!("`{name}` is no kernel, see `kernels list`")).hinted(
                name.as_str(),
                kernels.iter().map(|kernel| kernel.name.as_str()),
            )
        })?;

    let listed = Listed {
        kernels,
        running: snapshot
            .part::<RunningKernel>()
            .and_then(|booted| running(booted, kernels)),
    };

    match change {
        // The page's own click: the kernel with its headers.
        KernelChange::Install | KernelChange::Remove => {
            let wish = Toggle::from_on(change == KernelChange::Install);
            kernels::toggle(kernel, wish, listed, changes, snapshot).map_err(|refused| {
                let along = refused.subject.as_str();
                crate::packages::kept_package(name.as_str(), refused.refusal.into(), Some(along))
            })?;
        }
        KernelChange::Headers if let Some(refusal) = headers_refusal(kernel) => {
            return Err(headers_refused(kernel, refusal));
        }
        KernelChange::Headers if !lacks_headers(kernel, changes) => {
            return Err(Refused::nothing(format_args!(
                "the headers of {name} are installed"
            )));
        }
        KernelChange::Headers => {
            kernels::set_headers(kernel, Toggle::On, changes, snapshot);
        }
    }

    Ok(())
}

fn headers_refused(kernel: &Kernel, refusal: HeadersRefusal) -> Refused {
    let name = &kernel.name;

    match refusal {
        HeadersRefusal::NotInstalled => not_installed(name),
        HeadersRefusal::Unavailable => Refused::Rule(format!(
            "no repository offers headers for {name}, so dkms cannot build modules for it"
        )),
        HeadersRefusal::Outdated => Refused::Rule(format!(
            "{name} {} is older than {} in the repository and its headers would not fit, update first with `garuda-toolbox update`",
            kernel.installed.as_deref().unwrap_or_default(),
            kernel.version
        )),
    }
}

/// A kernel that is not installed is unknown to the commands that need
/// it installed, as to `kernels default`.
pub fn not_installed(kernel: &PackageName) -> Refused {
    Refused::Unknown(format!("{kernel} is not installed, see `kernels list`"))
}
