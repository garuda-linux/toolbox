//! What the queue commands print: each failure as an `error:` line with
//! its hint, and how an edit ended.

use toolbox_cli::Exit;
use toolbox_core::Summary;
use toolbox_instance::bus::queue::Refusal;
use toolbox_services::boot_menu::Menu;

use super::Failed;
use super::store::{Store, StoreError};
use crate::out::{Out, failure, say_error};

impl Failed {
    pub const fn exit(&self) -> Exit {
        match self {
            Self::Refused(refused) => refused.exit(),
            Self::Unpicked(unpicked) => unpicked.exit(),
            Self::Store(StoreError::Stopped(exit)) => *exit,
            Self::Store(_) | Self::Homeless => Exit::Failure,
            Self::Nothing | Self::Met => Exit::Success,
        }
    }

    pub(super) fn say(&self, out: &mut Out<'_>) -> Exit {
        match self {
            Self::Refused(refused) => return refused.say(out),
            Self::Unpicked(unpicked) => match unpicked.message().split_once('\n') {
                Some((error, hint)) => say(out, error, hint),
                None => say_error(out, unpicked.message()),
            },
            Self::Store(problem @ StoreError::File { path: _, error: _ }) => {
                say_error(out, &format!("the queue could not be saved: {problem}"));
            }
            Self::Store(problem @ StoreError::Domains(_)) => {
                failure(
                    out,
                    "the queue could not be saved",
                    Some(&problem.to_string()),
                );
            }
            Self::Store(problem @ StoreError::Read { path: _, error: _ }) => {
                say_error(out, &problem.to_string());
            }
            Self::Store(problem @ StoreError::Answer(_)) => {
                failure(
                    out,
                    "the window's queue could not be read",
                    Some(&problem.to_string()),
                );
            }
            Self::Store(problem @ StoreError::Edit(_)) => {
                failure(
                    out,
                    "the change could not be handed to the window",
                    Some(&problem.to_string()),
                );
            }
            Self::Store(StoreError::Stopped(_)) => {}
            Self::Homeless => say_error(
                out,
                "the queue has no folder: set HOME or XDG_STATE_HOME to an absolute folder",
            ),
            Self::Store(StoreError::Window(refusal)) => {
                let (error, hint) = refused_words(*refusal);
                say(out, error, hint);
            }
            Self::Nothing => {
                writeln!(out, "Nothing to do: the queue is like this already.");
            }
            Self::Met => {
                writeln!(out, "Nothing to do: the system is like this already.");
            }
        }

        self.exit()
    }
}

const fn refused_words(refusal: Refusal) -> (&'static str, &'static str) {
    match refusal {
        Refusal::Busy => (
            "the window is still running something, so its queue takes no change",
            "wait until it is done, then try again",
        ),
        Refusal::Invalid => (
            "the window did not take the change",
            "see the window's log for why",
        ),
        Refusal::TooLarge => (
            "the change is too large to hand to the window",
            "apply part of the queue in the window first",
        ),
        Refusal::TooMany => (
            "the window has too many queue commands waiting",
            "try again in a moment",
        ),
        Refusal::NoAnswer => (
            "the window did not answer",
            "try again, or close the window",
        ),
        Refusal::Unsupported => (
            "the running window takes no queue commands",
            "close the window and open it again",
        ),
    }
}

pub(super) fn say(out: &mut Out<'_>, error: &str, hint: &str) {
    say_error(out, &format!("{error}\n{hint}"));
}

/// What an edit ends with: where the queue is now, and what comes next
/// for the `left` changes waiting.
pub(super) fn done(said: &str, left: usize, store: &dyn Store, out: &mut Out<'_>) -> Exit {
    let hint = if store.in_window() {
        "the window shows it under Changes"
    } else if left == 0 {
        "garuda-toolbox queue add <change>"
    } else {
        "garuda-toolbox queue show, then garuda-toolbox queue apply"
    };

    writeln!(out, "{said}.\n{}", out.paint().hint(hint));
    Exit::Success
}

pub(super) fn waiting(count: usize) -> String {
    format!("{} waiting", changes(count))
}

pub(super) fn changes(count: usize) -> String {
    toolbox_text::counted(count, "change", "changes")
}

/// A change in the words of the window's Changes list, in English as all
/// command line output, whatever the session. A boot entry goes by the
/// title it had when the menu was last read, as `grub.cfg` is root's.
pub(super) fn words() -> impl Fn(&Summary) -> String {
    let language = toolbox_services::i18n::FALLBACK;
    let menu = Menu::kept();

    move |summary| {
        let mut named = summary.clone();
        menu.name_default(&mut named);
        toolbox_services::i18n::changes::sentence_in(&language, &named)
    }
}
