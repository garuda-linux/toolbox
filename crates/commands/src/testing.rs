//! What the tests of several commands share.

mod ends;
mod prompt;
mod system;

use core::cell::Cell;
use core::time::Duration;
use std::time::Instant;

use clap::Parser as _;
use toolbox_aur::{AurError, AurSource};
use toolbox_cli::Exit;
use toolbox_cli::args::{Cli, Command, Confirm};
use toolbox_plan::{GroupName, HomeDirectory, Plan, UserName};
use toolbox_state::accounts::{Group, User};
use toolbox_state::aur::{AurIndex, AurPackage};

pub use self::ends::Ends;
pub use self::prompt::{Reply, Scripted, terminal, without_terminal};
pub use self::system::{FakeSystem, kernel_system};
use crate::change::Refused;
use crate::out::{Json, Out, OutputSettings, Said, kept_errors};

pub const JSON: Confirm = Confirm {
    yes: false,
    dry_run: false,
    json: true,
};

pub const JSON_YES: Confirm = Confirm { yes: true, ..JSON };

pub const JSON_DRY: Confirm = Confirm {
    dry_run: true,
    ..JSON
};

pub struct NoAur;

impl AurSource for NoAur {
    fn index(&self) -> Result<AurIndex, AurError> {
        Err(AurError::Waiting {
            next: jiff::Timestamp::UNIX_EPOCH,
        })
    }
}

/// A package of the AUR that asks for nothing.
pub fn aur_package(text: &str) -> AurPackage {
    AurPackage {
        name: text.parse().unwrap(),
        version: toolbox_text::plain("1-1"),
        description: toolbox_text::plain(""),
        url: None,
        votes: 0,
        popularity: 0.0,
        out_of_date: None,
        maintainer: None,
        first_submitted: None,
        last_modified: None,
        depends: Vec::new(),
        make_depends: Vec::new(),
        opt_depends: Vec::new(),
        provides: Vec::new(),
        conflicts: Vec::new(),
        licenses: Vec::new(),
        keywords: Vec::new(),
    }
}

/// What `say` leaves under a change's `--json`: what it returned,
/// standard output and the errors kept for standard error.
pub fn under_json<T>(say: impl FnOnce(&mut Out<'_>) -> T) -> (T, String, Vec<Said>) {
    let settings = OutputSettings {
        json: Json::Lines,
        ..OutputSettings::default()
    };

    let mut stdout = Vec::new();
    let mut out = Out::new(&mut stdout, settings);
    let said = say(&mut out);
    let kept = out.finish().kept;

    (said, String::from_utf8(stdout).unwrap(), kept)
}

/// [`crate::act::run`] of `planned` under `--json --yes`: the exit, standard
/// output and the error objects for standard error.
pub fn run_json(planned: Result<Plan, Refused>) -> (Exit, String, String) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (exit, stdout, kept) = under_json(|out| crate::act::run(planned, JSON_YES, &runtime, out));

    (exit, stdout, kept_errors(&kept, exit))
}

/// The command that `args` name, without the program in front.
pub fn command(args: &[&str]) -> Command {
    Cli::try_parse_from(core::iter::once("garuda-toolbox").chain(args.iter().copied()))
        .unwrap()
        .command
        .unwrap()
}

/// A clock that is `tick` further at each look.
pub fn ticking(tick: Duration) -> Box<dyn Fn() -> Instant> {
    let start = Instant::now();
    let reads = Cell::new(0_u32);

    Box::new(move || {
        let read = reads.get();
        reads.set(read + 1);
        start + tick * read
    })
}

pub fn user(name: &str, uid: u32) -> User {
    User {
        name: UserName::new(name).unwrap(),
        uid,
        gid: uid,
        gecos: toolbox_text::plain(""),
        home: Ok(HomeDirectory::new(format!("/home/{name}")).unwrap()),
        shell: Ok("/usr/bin/bash".parse().unwrap()),
    }
}

pub fn group_of(name: &str, gid: u32, members: &[&str]) -> Group {
    Group {
        name: GroupName::new(name).unwrap(),
        gid,
        members: members
            .iter()
            .map(|member| UserName::new(*member).unwrap())
            .collect(),
    }
}
