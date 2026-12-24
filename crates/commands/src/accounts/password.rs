//! The password question of `users add` and `users password`.

use toolbox_cli::args::{Confirm, PasswordSource};
use toolbox_cli::confirm::{NoLine, Prompt};
use toolbox_plan::{InvalidPasswordError, MAX_PASSWORD_BYTES, Password};

use crate::change::{Refused, why};
use crate::terminal::{wipe, without_line_end};

/// The password from standard input's first line, or asked twice on the
/// terminal without echo. A dry run asks nothing, its plan never shows
/// the password.
pub(super) fn read_password(
    source: PasswordSource,
    confirm: Confirm,
    user: &str,
    prompt: &mut dyn Prompt,
) -> Result<Password, Refused> {
    let text = if source.password_stdin {
        prompt.line().map_err(|missing| match missing {
            NoLine::Missing => Refused::Rule("no password was given".to_owned()),
            NoLine::TooLong => unusable(InvalidPasswordError::TooLong {
                max: MAX_PASSWORD_BYTES,
            }),
        })?
    } else if confirm.dry_run {
        "dry-run".to_owned()
    } else {
        let first = prompt
            .secret(&format!("New password for {user}: "))?
            .ok_or_else(|| {
                Refused::NoTerminal(
                    "no terminal to ask the password on, pass --password-stdin".to_owned(),
                )
            })?;

        let again = match prompt.secret("Repeat the password: ") {
            Ok(Some(again)) => again,
            Ok(None) => {
                wipe(first);
                return Err(Refused::Rule(why::password_not_repeated().into_owned()));
            }
            Err(interrupted) => {
                wipe(first);
                return Err(interrupted.into());
            }
        };

        let matches = again == first;
        wipe(again);

        if !matches {
            wipe(first);
            return Err(Refused::Rule("the passwords do not match".to_owned()));
        }

        first
    };

    Password::for_account(without_line_end(text)).map_err(unusable)
}

fn unusable(invalid: InvalidPasswordError) -> Refused {
    Refused::Rule(format!("the password is not usable: {invalid}"))
}
