use super::{Command, Program};
use crate::{HomeFiles, UserName};

/// The `usermod` that gives `user` another home folder.
///
/// `-m` moves the content of the old folder to the new one, which usermod
/// creates. Without it only the entry in `/etc/passwd` changes. usermod
/// refuses an account that still runs a program. `home` is text, since the
/// folder an account has may be no [`crate::HomeDirectory`].
pub fn home_folder(user: &UserName, home: &str, files: HomeFiles) -> Command {
    let command = Command::new(Program::Usermod).args(["-d", home]);
    let command = match files {
        HomeFiles::Move => command.arg("-m"),
        HomeFiles::Leave => command,
    };

    command.args(["--", user.as_str()])
}
