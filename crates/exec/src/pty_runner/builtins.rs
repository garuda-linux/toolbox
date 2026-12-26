//! The built-in steps on a real system.

use std::path::Path;

use toolbox_plan::StepId;
use toolbox_plan::procedure::{Program, RootBuiltin, UserBuiltin};
use toolbox_plan::protocol::Outcome;

use super::PtyRunner;
use crate::apply::{BuiltinRunner, EventSink};
use crate::aur::build::BuildTools;
use crate::aur::review::{self, ReviewTools};
use crate::builtin::{self, SYSTEM_ROOT};
use crate::environment::Environment;

impl BuiltinRunner<RootBuiltin> for PtyRunner {
    fn builtin(
        &mut self,
        step: StepId,
        builtin: &RootBuiltin,
        sink: &mut dyn EventSink,
    ) -> Outcome {
        builtin::execute(Path::new(SYSTEM_ROOT), step, builtin, sink)
    }
}

impl BuiltinRunner<UserBuiltin> for PtyRunner {
    fn builtin(
        &mut self,
        step: StepId,
        builtin: &UserBuiltin,
        sink: &mut dyn EventSink,
    ) -> Outcome {
        let git = || crate::located::program(Program::Git, Environment::Clean);

        match builtin {
            UserBuiltin::EditUserConfig { edit, on } => {
                builtin::user_config(self.home.as_deref(), step, edit, *on, sink)
            }
            UserBuiltin::WriteHomeFile(write) => {
                builtin::home_write(self.home.as_deref(), step, write, sink)
            }
            UserBuiltin::ReviewAur { bases } => {
                let paru = crate::located::program(Program::Paru, Environment::Inherited);
                review::run(
                    self,
                    ReviewTools {
                        paru: paru.as_path(),
                        git: git().as_path(),
                    },
                    step,
                    bases,
                    sink,
                )
            }
            UserBuiltin::BuildAur { base, run } => {
                let makepkg = crate::located::program(Program::Makepkg, self.environment);
                self.build_aur(
                    step,
                    BuildTools {
                        makepkg: makepkg.as_path(),
                        git: git().as_path(),
                    },
                    base,
                    run,
                    sink,
                )
            }
        }
    }
}
