#[cfg(test)]
mod tests;

use toolbox_cli::Exit;
use toolbox_cli::args::{Completions, Help};
use toolbox_cli::output::{Stream, Style};
use toolbox_cli::suggest::did_you_mean;

use super::out::{say_error, style_on};
use crate::out::Out;

/// A word that names no command of its group. The second line is the
/// closest command, as `error_text` prints a hint.
#[derive(Debug, thiserror::Error)]
#[error("`{group}` has no command `{name}`{}", .hint.as_ref().map_or_else(String::new, |hint| format!("\n{hint}")))]
struct NoCommand {
    group: String,
    name: String,
    hint: Option<String>,
}

pub fn completions(args: &Completions, out: &mut Out<'_>) -> Exit {
    // toolbox-lint: allow(discarded-result) `Out` keeps the failed write, and the end of the run says it once.
    toolbox_cli::complete::registration(args.shell, out).ok();
    Exit::Success
}

/// The long help of the command the words name, the whole program without
/// words. A word that is no command ends with a usage error.
pub fn help(args: &Help, out: &mut Out<'_>) -> Exit {
    let command = match named(&args.command) {
        Ok(command) => command,
        Err(missing) => {
            say_error(out, &missing.to_string());
            return Exit::Usage;
        }
    };

    let style = style_on(out.settings().color, Stream::of(&std::io::stdout()));
    write!(out, "{}", long_help(&command, style));
    Exit::Success
}

/// The command the words name.
///
/// Only a built command hands its global flags and its full name down to
/// its subcommands.
///
/// # Errors
///
/// [`NoCommand`] for the first word that names none.
fn named(words: &[String]) -> Result<clap::Command, NoCommand> {
    let mut command = toolbox_cli::command();
    command.build();

    for name in words {
        let Some(found) = command.find_subcommand(name).cloned() else {
            let group = command.get_bin_name().unwrap_or_else(|| command.get_name());
            let known = command.get_subcommands().map(clap::Command::get_name);

            return Err(NoCommand {
                group: group.to_owned(),
                name: name.clone(),
                hint: did_you_mean(name, known),
            });
        };

        command = found;
    }

    Ok(command)
}

fn long_help(command: &clap::Command, style: Style) -> String {
    let mut command = command.clone();
    let help = command.render_long_help();

    match style {
        Style::Color => help.ansi().to_string(),
        Style::Plain => help.to_string(),
    }
}
