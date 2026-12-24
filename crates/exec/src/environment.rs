//! What a program the helper or the app starts finds in its environment.

use std::process::Command;

use toolbox_pty::PtyCommand;

/// pkexec gives a minimal environment. Programs get only this, never
/// anything the caller could have set.
const SYSTEM_PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/bin";

/// Programs print in English so their output stays parseable.
pub const LOCALE: &str = "C.UTF-8";

/// sudo asks in English whatever the language of the user: the command line
/// hides what is typed only for a question it knows, and a PKGBUILD may call
/// sudo itself.
const SUDO_PROMPT: (&str, &str) = ("SUDO_PROMPT", "[sudo] password for %p: ");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    /// Root steps: a fixed `PATH` and locale, nothing the caller could set.
    Clean,
    /// User steps: the user's own session, so paru finds `HOME`, the
    /// editor for its diff review and the user's language.
    Inherited,
}

impl Environment {
    /// What the program gets before the variables of its command.
    pub const fn variables(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Clean => &[("PATH", SYSTEM_PATH), ("LANG", LOCALE)],
            Self::Inherited => &[SUDO_PROMPT],
        }
    }

    /// Sets this environment on `command`. `extra` joins it after
    /// [`Self::variables`], so the command's own choice wins.
    pub fn apply(self, command: &mut Command, extra: &[(&str, &str)]) {
        if self == Self::Clean {
            command.env_clear();
        }

        command.envs(self.variables().iter().chain(extra).copied());
    }

    /// [`Self::apply`] for a program in a terminal.
    pub fn apply_to_pty(self, command: PtyCommand, extra: &[(&str, &str)]) -> PtyCommand {
        let command = match self {
            Self::Clean => command.env_clear(),
            Self::Inherited => command,
        };

        self.variables()
            .iter()
            .chain(extra)
            .fold(command, |pty, (key, value)| pty.env(key, value))
    }
}
