//! How the root helper starts: through pkexec normally, or directly in
//! dry-run mode for the self-test (validates and reports, runs nothing).

#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use fluent_templates::LanguageIdentifier;
use tokio::process::Command;
use toolbox_config::Paths;
use toolbox_exec::{Environment, EventSink, PtyRunner, apply, home_below, route_user_id};
use toolbox_plan::protocol::{Answer, Mode, ReadKind};
use toolbox_plan::{ConfigFilePath, Step, UserAction};
use toolbox_system::pkexec::{self, Refusal};
use toolbox_system::{HelperFetch, HelperReads};

use super::Inhibitor;
use crate::catalogs::Build;

/// The installed helper. Off `PATH`, and the polkit actions pin it.
const INSTALLED_HELPER: &str = "/usr/lib/garuda-toolbox/garuda-toolbox-helper";
const HELPER_NAME: &str = "garuda-toolbox-helper";
pub const PKEXEC: &str = "/usr/bin/pkexec";
pub const SUDO: &str = "/usr/bin/sudo";

/// The name `PATH` is searched for, which the doctor looks up the same way.
pub const SUDO_NAME: &str = "sudo";

/// Wrong passwords three times, or a user sudo does not let in.
const SUDO_DENIED_MARKS: [&str; 2] = ["incorrect password attempt", "is not in the sudoers file"];

/// No terminal to ask on.
const SUDO_NO_TERMINAL_MARKS: [&str; 2] = ["a terminal is required", "a password is required"];

/// The helper's first argument, which the apply polkit action is bound to.
const APPLY: &str = "apply";
const FETCH: &str = "fetch";

pub trait Launcher: Send + Sync {
    fn command(&self) -> Command;

    /// Dry runs reach user steps too: the self-test never changes the
    /// machine.
    fn mode(&self) -> Mode;

    /// Runs on the caller's thread before a plan starts, never in the
    /// runtime. The command line waits here until its text agent is
    /// registered.
    fn prepare(&self) {}

    /// The way to try once more when pkexec cannot ask at all. Only the
    /// command line has one, the window has no terminal for sudo.
    fn fallback(&self) -> Option<std::sync::Arc<dyn Launcher>> {
        None
    }

    /// Only the real helper changes the system, so only it holds shutdown
    /// back. Fakes in tests leave logind alone.
    fn inhibitor(&self) -> Inhibitor {
        Inhibitor::Off
    }

    /// Whether `code` may be a refusal, before its words are read.
    fn may_refuse(&self, code: Option<i32>) -> bool {
        pkexec::refusal(code, "").is_some()
    }

    /// Why the program that raises the helper did not run it, read from
    /// its own exit status and words. `None` when the helper ran.
    fn refusal(&self, code: Option<i32>, stderr: &str) -> Option<Refusal> {
        pkexec::refusal(code, stderr)
    }

    /// The user steps of a segment, run as the user with the Console's
    /// answers. A test launcher replaces the runner here.
    fn user_steps(
        &self,
        steps: &[Step<UserAction>],
        answers: Receiver<Answer>,
        sink: &mut dyn EventSink,
    ) -> bool {
        let runner = PtyRunner::new(answers, Environment::Inherited);

        // The helper takes the home from `/etc/passwd`, so a build in another
        // `HOME` would never be found by it.
        let uid = rustix::process::getuid().as_raw();
        let home = route_user_id(uid)
            .and_then(|uid| home_below(Path::new("/"), uid))
            .inspect_err(|error| {
                tracing::warn!("no home in /etc/passwd for the build, using HOME: {error}");
            })
            .ok()
            .or_else(|| Paths::from_process().own_home().map(Path::to_path_buf));

        let mut runner = match home {
            Some(home) => runner.with_home(home),
            None => runner,
        };

        apply(self.mode(), steps, &mut runner, sink)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelperLauncher {
    way: Way,
    /// The one the app or the command line shows, for the words logind
    /// shows while a plan runs.
    language: LanguageIdentifier,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Way {
    Pkexec {
        helper: PathBuf,
        pkexec: PathBuf,
    },
    /// The command line's way when pkexec cannot ask: sudo asks in the
    /// terminal. The helper still checks every plan it gets.
    Sudo {
        helper: PathBuf,
        sudo: PathBuf,
    },
    /// Without root, for the self-test.
    DryRun {
        helper: PathBuf,
    },
}

impl HelperLauncher {
    pub fn from_process(language: LanguageIdentifier) -> Self {
        Self::from_lookup(|key| std::env::var_os(key), language)
    }

    /// `GARUDA_TOOLBOX_HELPER=dry-run` selects the dry run. Development
    /// builds use the helper built next to the app.
    pub(crate) fn from_lookup(
        lookup: impl Fn(&str) -> Option<OsString>,
        language: LanguageIdentifier,
    ) -> Self {
        let helper = helper_path();

        let way = if lookup("GARUDA_TOOLBOX_HELPER").is_some_and(|value| value == "dry-run") {
            Way::DryRun { helper }
        } else {
            let path = lookup("PATH");
            let pkexec = root_tool(
                "pkexec",
                PKEXEC,
                path.as_deref(),
                Build::ROOT_TOOL_SOURCE,
                is_setuid_root,
            );

            Way::Pkexec { helper, pkexec }
        };

        Self { way, language }
    }

    /// The same helper through sudo, for the command line on a terminal.
    /// `None` in a dry run and without a sudo that can raise.
    pub fn through_sudo(&self) -> Option<Self> {
        let path = std::env::var_os("PATH");
        let sudo = root_tool(
            SUDO_NAME,
            SUDO,
            path.as_deref(),
            Build::ROOT_TOOL_SOURCE,
            is_setuid_root,
        );

        is_setuid_root(&sudo)
            .then(|| self.with_sudo(sudo))
            .flatten()
    }

    fn with_sudo(&self, sudo: PathBuf) -> Option<Self> {
        match &self.way {
            Way::Pkexec { helper, pkexec: _ } | Way::Sudo { helper, sudo: _ } => Some(Self {
                way: Way::Sudo {
                    helper: helper.clone(),
                    sudo,
                },
                language: self.language.clone(),
            }),
            Way::DryRun { helper: _ } => None,
        }
    }

    /// Whether pkexec can raise at all: setuid root. Checked before a run,
    /// so a broken one is never tried first.
    pub fn pkexec_usable(&self) -> bool {
        match &self.way {
            Way::Pkexec { helper: _, pkexec } => is_setuid_root(pkexec),
            Way::Sudo { helper: _, sudo: _ } | Way::DryRun { helper: _ } => true,
        }
    }

    /// The helper with `arguments`, through pkexec or sudo unless in a dry
    /// run.
    fn helper(&self, arguments: &[&str]) -> std::process::Command {
        let mut command = match &self.way {
            Way::Pkexec { helper, pkexec } => {
                let mut command = std::process::Command::new(pkexec);

                // `pkexec::refusal` tells refusals apart by pkexec's English
                // words. The helper sets its programs' locale itself.
                command.env("LC_ALL", "C").arg(helper);
                command
            }
            Way::Sudo { helper, sudo } => {
                let mut command = std::process::Command::new(sudo);

                // `sudo_refusal` reads sudo's English words.
                command.env("LC_ALL", "C").arg("--").arg(helper);
                command
            }
            Way::DryRun { helper } => std::process::Command::new(helper),
        };

        command.args(arguments);
        command
    }
}

impl Launcher for HelperLauncher {
    fn command(&self) -> Command {
        self.helper(&[APPLY]).into()
    }

    fn mode(&self) -> Mode {
        match &self.way {
            Way::Pkexec {
                helper: _,
                pkexec: _,
            }
            | Way::Sudo { helper: _, sudo: _ } => Mode::Run,
            Way::DryRun { helper: _ } => Mode::DryRun,
        }
    }

    fn inhibitor(&self) -> Inhibitor {
        Inhibitor::Logind {
            language: self.language.clone(),
        }
    }

    fn may_refuse(&self, code: Option<i32>) -> bool {
        match &self.way {
            Way::Pkexec {
                helper: _,
                pkexec: _,
            } => pkexec::refusal(code, "").is_some(),
            Way::Sudo { helper: _, sudo: _ } => code == Some(1_i32),
            Way::DryRun { helper: _ } => false,
        }
    }

    fn refusal(&self, code: Option<i32>, stderr: &str) -> Option<Refusal> {
        match &self.way {
            Way::Pkexec {
                helper: _,
                pkexec: _,
            } => pkexec::refusal(code, stderr),
            Way::Sudo { helper: _, sudo: _ } => sudo_refusal(code, stderr),
            Way::DryRun { helper: _ } => None,
        }
    }
}

/// The Diagnostics page's reads of logs the user may not read.
impl HelperReads for HelperLauncher {
    fn read_command(&self, kind: ReadKind) -> std::process::Command {
        self.helper(&[kind.command(), kind.into_str()])
    }
}

/// The Config Files page's reads of files the user may not read.
impl HelperFetch for HelperLauncher {
    fn fetch_command(&self, path: &ConfigFilePath) -> std::process::Command {
        self.helper(&[FETCH, path.as_str()])
    }
}

/// A root tool (`pkexec`, `sudo`) at its Arch place `fixed`.
///
/// A development build also looks on `PATH`, as NixOS keeps them in
/// `/run/wrappers/bin`, but only takes a setuid root copy: a dev shell may
/// put the Nix store's plain one first. A release never searches `PATH`
/// for the program it hands root to.
pub fn root_tool(
    name: &str,
    fixed: &str,
    path: Option<&std::ffi::OsStr>,
    build: Build,
    setuid_root: impl Fn(&Path) -> bool,
) -> PathBuf {
    let on_path = path
        .filter(|_| build == Build::Development)
        .into_iter()
        .flat_map(std::env::split_paths)
        .map(|dir| dir.join(name))
        .find(|candidate| setuid_root(candidate));

    on_path.unwrap_or_else(|| PathBuf::from(fixed))
}

/// Only a root-owned setuid program can raise its child to root.
pub fn is_setuid_root(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt as _;

    const SETUID: u32 = 0o4000;
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.uid() == 0 && meta.mode() & SETUID != 0)
}

/// The installed helper, or in a debug build the one built beside the
/// app (polkit then uses pkexec's generic action and asks every time).
pub fn helper_path() -> PathBuf {
    let beside_app = std::env::current_exe()
        .ok()
        .and_then(|app| app.parent().map(|dir| dir.join(HELPER_NAME)))
        .filter(|helper| helper.is_file());

    match beside_app {
        Some(helper) if cfg!(debug_assertions) => helper,
        Some(_) | None => PathBuf::from(INSTALLED_HELPER),
    }
}

/// Exit code 1 means a refusal of sudo or a failed helper. sudo's words
/// in the C locale tell them apart. Unknown words leave the failure to
/// the helper's report.
fn sudo_refusal(code: Option<i32>, stderr: &str) -> Option<Refusal> {
    if code != Some(1_i32) {
        return None;
    }

    let words = stderr.to_lowercase();
    if SUDO_DENIED_MARKS.iter().any(|mark| words.contains(mark)) {
        Some(Refusal::Denied)
    } else if SUDO_NO_TERMINAL_MARKS
        .iter()
        .any(|mark| words.contains(mark))
    {
        Some(Refusal::NoAgent)
    } else {
        None
    }
}
