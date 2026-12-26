//! The exact programs an action runs. The helper executes these, and the
//! Console and `queue show` show them, so both always agree.

mod builtin;
mod home;
mod initramfs;
mod invocation;
mod notes;
mod program;
mod removal;
#[cfg(test)]
pub(crate) mod tests;
mod uki;

use core::fmt::{self, Write as _};

pub use builtin::{Builtin, RootBuiltin, UserBuiltin};
pub use home::home_folder;
pub use initramfs::{InitramfsRoot, initramfs_rebuilds};
pub use invocation::{Accepted, Invocation, PrintedFailure};
pub use notes::Shown;
use notes::root_why;
pub use program::Program;
pub use removal::AccountRemoval;
pub(crate) use uki::relaxed;
pub use uki::{in_root, uki_rebuilds};

/// Where [`RootBuiltin::InstallMirrorlist`] writes, relative to `/`.
pub const CHAOTIC_MIRRORLIST: &str = "etc/pacman.d/chaotic-mirrorlist";

/// The lock pacman holds while it runs, relative to `/`.
pub const DATABASE_LOCK: &str = "var/lib/pacman/db.lck";

/// A view of pacman's database without what a plan removes, relative to
/// `/`. The helper builds it for one download.
pub const STAYING_PACKAGES: &str = "run/garuda-toolbox-helper.db";

/// pacman's default `CacheDir`, relative to `/`. Another one in
/// `pacman.conf` is rare enough to be missed.
pub const PACKAGE_CACHE: &str = "var/cache/pacman/pkg";

/// The login shells the system allows, relative to `/`.
pub const SHELLS: &str = "etc/shells";

/// The account files the account guards read, relative to `/`.
pub const PASSWD: &str = "etc/passwd";
pub const GROUP: &str = "etc/group";

/// `UID_MIN` and `GID_MIN` of `/etc/login.defs`: ids below belong to the
/// system.
pub const FIRST_USER_ID: u32 = 1000;

/// An argument as a shown command holds it, in single quotes when a shell
/// would treat anything in it specially.
#[derive(Clone, Copy, Debug)]
pub struct Quoted<'a>(pub &'a str);

/// One program run: argv plus the variables it gets on top of the
/// helper's clean environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    program: Program,
    args: Vec<String>,
    env: Vec<(&'static str, &'static str)>,
    caller: Option<&'static str>,
    system_lang: bool,
}

impl Command {
    #[must_use = "a command does nothing until it is run"]
    pub const fn new(program: Program) -> Self {
        Self {
            program,
            args: Vec::new(),
            env: Vec::new(),
            caller: None,
            system_lang: false,
        }
    }

    /// The uid comes from the kernel's peer credentials of the helper's
    /// stdin, never from the request. Without a caller the variable stays
    /// unset.
    #[must_use = "builder methods return the changed command"]
    pub const fn caller_uid_in(mut self, key: &'static str) -> Self {
        self.caller = Some(key);
        self
    }

    /// `LANG` is the system language of `/etc/locale.conf`, which the
    /// helper reads itself, never the request. A file without a valid one
    /// leaves the clean environment's.
    #[must_use = "builder methods return the changed command"]
    pub const fn system_lang(mut self) -> Self {
        self.system_lang = true;
        self
    }

    #[must_use = "builder methods return the changed command"]
    pub fn arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    #[must_use = "builder methods return the changed command"]
    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    #[must_use = "builder methods return the changed command"]
    pub fn env(mut self, key: &'static str, value: &'static str) -> Self {
        self.env.push((key, value));
        self
    }

    pub const fn program(&self) -> Program {
        self.program
    }

    pub fn arguments(&self) -> &[String] {
        &self.args
    }

    pub fn variables(&self) -> &[(&'static str, &'static str)] {
        &self.env
    }

    pub const fn caller_variable(&self) -> Option<&'static str> {
        self.caller
    }

    pub const fn takes_system_lang(&self) -> bool {
        self.system_lang
    }
}

impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (key, value) in &self.env {
            write!(f, "{key}={value} ")?;
        }

        if let Some(key) = self.caller {
            write!(f, "{key}=<caller> ")?;
        }

        if self.system_lang {
            f.write_str("LANG=<locale.conf> ")?;
        }

        f.write_str(self.program.name())?;
        for arg in &self.args {
            write!(f, " {}", Quoted(arg))?;
        }

        Ok(())
    }
}

impl fmt::Display for Quoted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(arg) = *self;
        let plain = !arg.is_empty()
            && arg.chars().all(|character| {
                character.is_ascii_alphanumeric() || "-_./=:@+,".contains(character)
            });

        if plain {
            return f.write_str(arg);
        }

        f.write_char('\'')?;
        for (index, part) in arg.split('\'').enumerate() {
            if index > 0 {
                f.write_str(r"'\''")?;
            }

            f.write_str(part)?;
        }

        f.write_char('\'')
    }
}
