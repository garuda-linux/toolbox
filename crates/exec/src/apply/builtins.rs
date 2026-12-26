//! The builtins of each side beside the programs of its steps.

use std::path::Path;

use toolbox_plan::StepId;
use toolbox_plan::procedure::{Builtin, Command, RootBuiltin, UserBuiltin};
use toolbox_plan::protocol::Outcome;

use super::{BuiltinRunner, EventSink, Runner, home, run_procedure, snapshot};
use crate::builtin::SYSTEM_ROOT;
use crate::report::failure;
use crate::{aur, merge, rebuild, repair};

/// A builtin with its own way to run.
pub trait RunBuiltin: Builtin + Sized {
    fn run(
        &self,
        step: StepId,
        runner: &mut dyn BuiltinRunner<Self>,
        sink: &mut dyn EventSink,
    ) -> Outcome;
}

impl RunBuiltin for UserBuiltin {
    fn run(
        &self,
        step: StepId,
        runner: &mut dyn BuiltinRunner<Self>,
        sink: &mut dyn EventSink,
    ) -> Outcome {
        runner.builtin(step, self, sink)
    }
}

/// Those that run programs start them through the runner, the others are
/// its own.
impl RunBuiltin for RootBuiltin {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per builtin, a new builtin fails to compile until it has its way to run"
    )]
    fn run(
        &self,
        step: StepId,
        runner: &mut dyn BuiltinRunner<Self>,
        sink: &mut dyn EventSink,
    ) -> Outcome {
        let root = Path::new(SYSTEM_ROOT);

        match self {
            Self::RebuildInitramfs { root: place } => rebuilt(
                step,
                rebuild::initramfs(root, *place),
                "neither dracut-rebuild nor mkinitcpio is installed, so the initramfs was not built again",
                runner,
                sink,
            ),
            Self::RebuildUkis { root: place } => rebuilt(
                step,
                rebuild::ukis(root, *place),
                "neither kernel-install-uki nor kernel-install is installed, so the UKIs were not built again",
                runner,
                sink,
            ),
            Self::SnapshotBeforeMerges => snapshot::before_merges(root, step, runner, sink),
            Self::MoveHome(user, folder) => home::moved(root, step, user, folder, runner, sink),
            Self::RepairBootLoader { system, work } => {
                match repair::boot_loader_steps(root, system, work) {
                    Ok(steps) => run_procedure(step, &steps, runner, sink),
                    Err(error) => failure(step, sink, error),
                }
            }
            Self::ResolveMerge(resolve) => {
                merge::execute(root, step, resolve, sink, |command, text, sink| {
                    runner.check(step, command, text, sink)
                })
            }
            Self::InstallBuilt {
                run,
                packages,
                reason,
            } => {
                let built = aur::Install {
                    run,
                    packages,
                    reason: *reason,
                };

                aur::install(root, runner.caller(), built, |command| {
                    runner.run(step, command, sink)
                })
                .unwrap_or_else(|error| failure(step, sink, error))
            }
            // They run no program.
            Self::RemoveDatabaseLock
            | Self::RemovePartialDownloads
            | Self::InstallMirrorlist(_)
            | Self::RequireListedShell(_)
            | Self::WriteDnsConfig(_)
            | Self::WriteWifiBackend(_)
            | Self::SetGarudaUpdateFlag { flag: _, on: _ }
            | Self::EditLocaleGen { entry: _, on: _ }
            | Self::SetSystemLocale(_)
            | Self::RequireOrdinaryUser(_)
            | Self::CheckHomeMove(_, _)
            | Self::RequireFreeHome(_, _)
            | Self::RequireSafeHome(_)
            | Self::CheckRemoval(_)
            | Self::WriteConfigFile(_)
            | Self::EditModprobeBlacklist { module: _, on: _ }
            | Self::EditGrubDefaults(_)
            | Self::EditLoaderConf(_)
            | Self::WriteKernelCmdline(_)
            | Self::PrepareRepairMount
            | Self::RequireInstalledSystem(_)
            | Self::RecheckRepairDevices { system: _, work: _ } => runner.builtin(step, self, sink),
        }
    }
}

pub(super) fn rebuilt(
    step: StepId,
    command: Option<Command>,
    missing: &str,
    runner: &mut dyn Runner,
    sink: &mut dyn EventSink,
) -> Outcome {
    match command {
        Some(command) => runner.run(step, &command, sink),
        None => failure(step, sink, missing),
    }
}
