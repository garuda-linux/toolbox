//! Finished installs and the disk check that decides what they start.

use std::path::Path;
use std::sync::Arc;

use toolbox_core::features::maintenance::opening::Next;
use toolbox_core::features::maintenance::page::{PageTool, RATE_MIRRORS_PROGRAM};

use super::jobs::Jobs;
use super::{Checking, Maintenance};
use crate::launch::ProgramStarter;
use crate::page_service::PlanEnd;

impl Maintenance {
    /// Starts what waited for the install that just ended, when `exists`
    /// finds its program now: the last check may have run before the end.
    /// A ranked list that waited goes out with the next take. `exists`
    /// and `launcher` stand apart from
    /// [`crate::page_service::PageService::plan_finished`], so a test hands
    /// in its own.
    pub(super) fn finish_plan(
        &mut self,
        end: PlanEnd,
        exists: fn(&Path) -> bool,
        launcher: Option<Arc<dyn ProgramStarter>>,
    ) {
        self.mirrorlist = core::mem::take(&mut self.mirrorlist).finished();
        let (next, left) = self.opening.finished(end.succeeded());
        self.opening = left;
        let Some(next) = next else {
            return;
        };

        // The disk is asked off the frame. Without jobs it is asked here.
        if let Some(jobs) = &self.jobs {
            jobs.check(next.program(), exists);
            self.checking = Some(Checking { next, launcher });
        } else {
            let found = exists(Path::new(next.program()));
            self.decide(next, found, launcher.as_deref());
        }
    }

    /// Acts on the disk check that landed, if one did.
    pub(super) fn land_check(&mut self) {
        let Some(found) = self.jobs.as_ref().and_then(Jobs::checked) else {
            return;
        };

        let Some(Checking { next, launcher }) = self.checking.take() else {
            return;
        };

        self.decide(next, found, launcher.as_deref());
    }

    /// Starts what waited for the install, or says it is missing.
    pub(super) fn decide(
        &mut self,
        next: Next,
        found: bool,
        launcher: Option<&dyn ProgramStarter>,
    ) {
        match next {
            Next::Tool(tool) if found => self.launch(tool, launcher),
            Next::Tool(tool) => self.absent(PageTool::Program(tool), tool.found_by()),
            Next::RankMirrors if found => self.rank(),
            Next::RankMirrors => self.absent(PageTool::ChaoticMirrors, RATE_MIRRORS_PROGRAM),
        }
    }
}
