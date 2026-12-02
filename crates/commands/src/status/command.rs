//! `garuda-toolbox status`: the facts read from the system once, or with
//! `--watch` again and again.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::time::Instant;

use jiff::Timestamp;
use tokio::runtime::Handle;
use toolbox_cli::Exit;
use toolbox_cli::args::StatusArgs;
use toolbox_system::{
    FactSources, HostSource as _, StatusSources, SystemHost, probe_facts, probe_status,
};

use super::watch::{Shape, Watch, watch};
use super::{StatusView, brief, exit, text, view};
use crate::interrupt::{self, Stopper};
use crate::out::{Out, print_one};
use crate::spinner;

pub fn status(args: StatusArgs, runtime: &Handle, out: &mut Out<'_>) -> Exit {
    if args.watch {
        return watched(args, runtime, out);
    }

    let view = read(args.read.json || out.quiet());
    let verbose = out.verbose();
    print_one(args.read, &view, out, |paint, view| {
        if args.brief {
            format!("{}\n", brief(view))
        } else {
            text(view, paint, verbose)
        }
    });

    exit(&view)
}

fn watched(args: StatusArgs, runtime: &Handle, out: &mut Out<'_>) -> Exit {
    let shape = if args.read.json {
        Shape::Json
    } else if args.brief {
        Shape::Brief
    } else {
        Shape::Text {
            paint: out.paint(),
            verbose: out.verbose(),
        }
    };

    let quiet = args.read.json || out.quiet();
    let mut stopper = Stopper::new(interrupt::listen(runtime));
    let interval = args.interval.duration();

    watch(
        Watch::new(shape),
        || read(quiet),
        || waited(&mut stopper, interval),
        || jiff::ZonedDateTime::now().strftime("%H:%M").to_string(),
        out,
    )
}

/// `quiet` leaves the spinner out.
fn read(quiet: bool) -> StatusView {
    let (found, facts, restart) = spinner::while_reading(quiet, || {
        let found = probe_status(&StatusSources::system());
        let facts = probe_facts(&FactSources::system());
        (found, facts, SystemHost::from_process().is_reboot_pending())
    });

    let now = Timestamp::now();
    view(&found, &restart, now).with_facts(&facts, now)
}

/// Waits `interval`, or until a signal. A Ctrl+C during the read before
/// counts too.
fn waited(stopper: &mut Stopper, interval: Duration) -> bool {
    // Past the clock's end only a signal ends the wait.
    let until = Instant::now().checked_add(interval);

    while stopper.take().is_empty() {
        // A wake of an earlier run ends this one early, so the loop looks
        // at the count again.
        let woken = stopper.woken();
        let woke = until.map_or_else(
            || woken.recv().is_ok(),
            |until| woken.recv_deadline(until).is_ok(),
        );

        if !woke {
            return !stopper.take().is_empty();
        }
    }

    true
}
