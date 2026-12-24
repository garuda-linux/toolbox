//! How the root helper starts: through pkexec normally, or directly in
//! dry-run mode for the self-test (validates and reports, runs nothing).

#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use fluent_templates::LanguageIdentifier;
use tokio::process::Command;
use toolbox_exec::{Environment, EventSink, PtyRunner, apply};
use toolbox_plan::protocol::{Answer, Mode, ReadKind};
use toolbox_plan::{BuildRun, ConfigFilePath, Step, UserAction};
use toolbox_system::pkexec::{self, Refusal};
use toolbox_system::{AgentError, HelperFetch, HelperReads};

use super::{Inhibitor, built};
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
const SUDO_NO_TERMINAL_MARK: &str = "a terminal is required";

/// Ctrl+D at the question. The words also follow [`SUDO_NO_TERMINAL_MARK`].
const SUDO_CLOSED_MARK: &str = "a password is required";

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
    ///
    /// # Errors
    ///
    /// Why the text agent does not run. A desktop agent may still ask.
    fn prepare(&self) -> Result<(), Arc<AgentError>> {
        Ok(())
    }

    /// The way to try once more when pkexec cannot ask at all. Only the
    /// command line has one, the window has no terminal for sudo.
    fn fallback(&self) -> Option<Arc<dyn Launcher>> {
        None
    }

    /// Only the real helper changes the system, so only it holds shutdown
    /// back. Fakes in tests leave logind alone.
    fn inhibitor(&self) -> Inhibitor {
        Inhibitor::Off
    }

    /// The lock a plan holds while it runs. `None` for the command line,
    /// which waits for the lock before it asks.
    fn run_lock(&self) -> Option<PathBuf> {
        None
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

        let mut runner = match built::home() {
            Some(home) => runner.with_home(home),
            None => runner,
        };

        apply(self.mode(), steps, &mut runner, sink)
    }

    /// The packages of `runs` are installed, so their folders in the user's
    /// cache may go. A launcher that builds nothing keeps this empty.
    fn remove_built(&self, _runs: &[BuildRun]) {}
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelperLauncher {
    helper: PathBuf,
    raise: Raise,
    /// The one the app or the command line shows, for the words logind
    /// shows while a plan runs.
    language: LanguageIdentifier,
    run_lock: Option<PathBuf>,
}

/// How the helper gets root, through the program each names.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Raise {
    Pkexec(PathBuf),
    /// The command line's way when pkexec cannot ask: sudo asks in the
    /// terminal. The helper still checks every plan it gets.
    Sudo(PathBuf),
    /// Without root, for the self-test.
    DryRun,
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

        let raise = if lookup("GARUDA_TOOLBOX_HELPER").is_some_and(|value| value == "dry-run") {
            Raise::DryRun
        } else {
            let path = lookup("PATH");
            let pkexec = root_tool(
                "pkexec",
                PKEXEC,
                path.as_deref(),
                Build::RUNNING,
                is_setuid_root,
            );

            Raise::Pkexec(pkexec)
        };

        Self {
            helper,
            raise,
            language,
            run_lock: None,
        }
    }

    /// Refuses a plan while another run holds the lock at `path`.
    #[must_use = "returns the launcher with the lock"]
    pub fn with_run_lock(self, path: Option<PathBuf>) -> Self {
        Self {
            run_lock: path,
            ..self
        }
    }

    /// The same helper through sudo, for the command line on a terminal.
    /// `None` in a dry run and without a sudo that can raise.
    pub fn through_sudo(&self) -> Option<Self> {
        let path = std::env::var_os("PATH");
        let sudo = root_tool(
            SUDO_NAME,
            SUDO,
            path.as_deref(),
            Build::RUNNING,
            is_setuid_root,
        );

        is_setuid_root(&sudo)
            .then(|| self.with_sudo(sudo))
            .flatten()
    }

    /// The same helper through the `sudo` at that path, `None` in a dry run.
    pub fn with_sudo(&self, sudo: PathBuf) -> Option<Self> {
        match &self.raise {
            Raise::Pkexec(_) | Raise::Sudo(_) => Some(Self {
                helper: self.helper.clone(),
                raise: Raise::Sudo(sudo),
                language: self.language.clone(),
                run_lock: self.run_lock.clone(),
            }),
            Raise::DryRun => None,
        }
    }

    /// Whether pkexec can raise at all: setuid root. Checked before a run,
    /// so a broken one is never tried first.
    pub fn pkexec_usable(&self) -> bool {
        match &self.raise {
            Raise::Pkexec(pkexec) => is_setuid_root(pkexec),
            Raise::Sudo(_) | Raise::DryRun => true,
        }
    }

    /// The helper with `arguments`, through pkexec or sudo unless in a dry
    /// run.
    fn helper(&self, arguments: &[&str]) -> std::process::Command {
        let helper = &self.helper;
        let mut command = match &self.raise {
            Raise::Pkexec(pkexec) => {
                let mut command = std::process::Command::new(pkexec);

                // `pkexec::refusal` tells refusals apart by pkexec's English
                // words. The helper sets its programs' locale itself.
                command.env("LC_ALL", "C");

                // Its own text prompt refuses the right password on polkit
                // 127 and 128 and leaves a failed unit each time.
                command.arg("--disable-internal-agent").arg(helper);

                // pkexec refuses to run while `/etc/shells` lacks its value.
                command.env_remove("SHELL");
                command
            }
            Raise::Sudo(sudo) => {
                let mut command = std::process::Command::new(sudo);

                // `sudo_refusal` reads sudo's English words.
                command.env("LC_ALL", "C").arg("--").arg(helper);
                command
            }
            Raise::DryRun => std::process::Command::new(helper),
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
        match &self.raise {
            Raise::Pkexec(_) | Raise::Sudo(_) => Mode::Run,
            Raise::DryRun => Mode::DryRun,
        }
    }

    fn inhibitor(&self) -> Inhibitor {
        Inhibitor::Logind {
            language: self.language.clone(),
        }
    }

    fn remove_built(&self, runs: &[BuildRun]) {
        if !self.mode().is_dry_run() {
            built::remove_below_home(runs);
        }
    }

    /// A dry run changes nothing, so it runs beside anything.
    fn run_lock(&self) -> Option<PathBuf> {
        let lock = self.run_lock.clone();
        lock.filter(|_| !self.mode().is_dry_run())
    }

    fn may_refuse(&self, code: Option<i32>) -> bool {
        match &self.raise {
            Raise::Pkexec(_) => pkexec::refusal(code, "").is_some(),
            Raise::Sudo(_) => code == Some(1_i32),
            Raise::DryRun => false,
        }
    }

    fn refusal(&self, code: Option<i32>, stderr: &str) -> Option<Refusal> {
        match &self.raise {
            Raise::Pkexec(_) => pkexec::refusal(code, stderr),
            Raise::Sudo(_) => sudo_refusal(code, stderr),
            Raise::DryRun => None,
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
    } else if words.contains(SUDO_NO_TERMINAL_MARK) {
        Some(Refusal::NoAgent)
    } else if words.contains(SUDO_CLOSED_MARK) {
        Some(Refusal::Dismissed)
    } else {
        None
    }
}
