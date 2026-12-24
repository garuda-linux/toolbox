//! `maintenance run rank-mirrors`: the Chaotic-AUR mirrors ranked by
//! `rate-mirrors` as the user, then the list installed as root, as the
//! Maintenance page's tool does. The tool is installed first when it is
//! missing.

#[cfg(test)]
mod tests;

use core::sync::atomic::{AtomicBool, Ordering};
use std::path::Path;
use std::sync::Arc;

use crossbeam_channel::RecvTimeoutError;
use tokio::runtime::Runtime;
use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_core::features::maintenance::RATE_MIRRORS_PACKAGE;
use toolbox_core::features::maintenance::page::{RATE_MIRRORS_PROGRAM, install};
use toolbox_plan::{Mirrorlist, Plan, RootAction, SAMPLE_MIRRORS};
use toolbox_system::mirrors::{MirrorRanking, RankError, RateMirrors};

use crate::act::run;
use crate::out::{Out, failure, warn};
use crate::{interrupt, spinner};

const RANKING: &str = "Ranking the Chaotic-AUR mirrors, this takes a few minutes…";

pub fn rank(confirm: Confirm, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    let installed = Path::new(RATE_MIRRORS_PROGRAM).exists();

    steps(
        installed,
        confirm,
        &RateMirrors::system(),
        out,
        |plan, out| run(Ok(plan), confirm, None, runtime, out),
    )
}

/// `carry_out` runs each plan as `run` does, a stand-in in tests.
fn steps(
    installed: bool,
    confirm: Confirm,
    ranking: &dyn MirrorRanking,
    out: &mut Out<'_>,
    mut carry_out: impl FnMut(Plan, &mut Out<'_>) -> Exit,
) -> Exit {
    if !installed {
        let exit = carry_out(install(&RATE_MIRRORS_PACKAGE), out);
        if exit != Exit::Success || confirm.dry_run {
            return exit;
        }

        // The install may have ended well before the signal could stop it.
        if let Some(signal) = interrupt::heard() {
            warn(out.settings(), "stopped before the mirrors were ranked");
            return signal.exit();
        }
    }

    // The plan tests keep the sample valid, so its error arm is the ranking's.
    let ranked = if confirm.dry_run {
        Mirrorlist::new(SAMPLE_MIRRORS).map_err(|problem| problem.to_string())
    } else {
        spinner::while_working(out.spin(), RANKING, || until_stopped(ranking))
            .map_err(|problem| problem.to_string())
    };

    // The install counts signals from its own start, so it would miss this one.
    if let Some(signal) = interrupt::heard() {
        warn(out.settings(), "stopped before the mirrors were saved");
        return signal.exit();
    }

    match ranked {
        Ok(mirrorlist) => carry_out(
            Plan::root(RootAction::InstallMirrorlist { mirrorlist }),
            out,
        ),
        Err(problem) => {
            failure(
                out,
                "the Chaotic-AUR mirrors could not be ranked",
                Some(&problem),
            );
            Exit::Failure
        }
    }
}

/// Ranks until a signal is heard. rate-mirrors runs in a process group of
/// its own, so Ctrl+C does not reach it.
fn until_stopped(ranking: &dyn MirrorRanking) -> Result<Mirrorlist, RankError> {
    let cancel = Arc::new(AtomicBool::new(false));
    let (ranks, ended) = crossbeam_channel::bounded::<()>(0);

    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("cli-rank-stop".to_owned())
            .spawn_scoped(scope, || {
                while ended.recv_timeout(interrupt::LOOK_AGAIN) == Err(RecvTimeoutError::Timeout) {
                    if interrupt::heard().is_some() {
                        cancel.store(true, Ordering::Relaxed);
                        return;
                    }
                }
            })
            .inspect_err(|error| tracing::warn!("a signal cannot stop the ranking: {error}"))
            .ok();

        let ranked = ranking.rank(&cancel);
        drop(ranks);
        ranked
    })
}
