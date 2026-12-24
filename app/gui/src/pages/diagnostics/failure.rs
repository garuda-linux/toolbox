//! The window's words for a failed collection. Each [`Failure`] picks its
//! sentence by a literal id here, the parts go in as arguments, and the
//! text a program printed stays data.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use egui::Context;
use toolbox_state::diagnostics::{AnswerFault, Failure, HelperFault, Refusal};
use toolbox_text::OutsideText;

use crate::i18n::{self, Arg};

/// What a failed collection says, in the window's language.
pub(super) fn text(ctx: &Context, failure: &Failure) -> String {
    // A program's words are outside text, and a Fluent argument is not
    // cleaned, so the whole sentence is.
    OutsideText::keep_lines(&words(ctx, failure)).into_string()
}

fn words(ctx: &Context, failure: &Failure) -> Cow<'static, str> {
    match failure {
        Failure::NoProgramRan => i18n::text(ctx, "diagnostics-failed-no-program"),
        Failure::ExitCode(code) => i18n::text_with(
            ctx,
            "diagnostics-failed-exit-code",
            &[("code", Arg::from(code))],
        ),
        Failure::Signal => i18n::text(ctx, "diagnostics-failed-signal"),
        Failure::Stderr(text) => Cow::Owned(text.to_owned()),
        Failure::Start { program, error } => i18n::text_with(
            ctx,
            "diagnostics-failed-start",
            &[("program", Arg::from(program)), ("error", Arg::from(error))],
        ),
        Failure::TimedOut { program, seconds } => i18n::text_with(
            ctx,
            "diagnostics-failed-timed-out",
            &[
                ("program", Arg::from(program)),
                ("seconds", Arg::from(seconds)),
            ],
        ),
        Failure::TooLarge { program } => i18n::text_with(
            ctx,
            "diagnostics-failed-too-large",
            &[("program", Arg::from(program))],
        ),
        Failure::Read { path, error } => i18n::text_with(
            ctx,
            "diagnostics-failed-read",
            &[("path", Arg::from(path)), ("error", Arg::from(error))],
        ),
        Failure::Helper(fault) => helper(ctx, fault),
        Failure::Answer(fault) => {
            let fault = answer(ctx, fault);
            i18n::text_with(
                ctx,
                "diagnostics-failed-answer",
                &[("fault", Arg::from(&fault))],
            )
        }
        Failure::NotInstalled => i18n::text(ctx, "diagnostics-failed-not-installed"),
        Failure::Refused(refusal) => i18n::text(ctx, refused_id(*refusal)),
    }
}

const fn refused_id(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Dismissed => "diagnostics-failed-dismissed",
        Refusal::Denied => "diagnostics-failed-denied",
        Refusal::NoAgent => "diagnostics-failed-no-agent",
        Refusal::HelperMissing => "diagnostics-failed-helper-not-installed",
    }
}

fn helper(ctx: &Context, fault: &HelperFault) -> Cow<'static, str> {
    match fault {
        HelperFault::Missing => i18n::text(ctx, "diagnostics-failed-helper-missing"),
        HelperFault::Start { error } => i18n::text_with(
            ctx,
            "diagnostics-failed-helper-start",
            &[("error", Arg::from(error))],
        ),
        HelperFault::TooLong => i18n::text(ctx, "diagnostics-failed-helper-too-long"),
        HelperFault::Pkexec { words } => i18n::text_with(
            ctx,
            "diagnostics-failed-helper-pkexec",
            &[("words", Arg::from(words))],
        ),
        HelperFault::Ended { code, words } => {
            let ending = code.map_or_else(
                || i18n::text(ctx, "diagnostics-failed-ending-signal"),
                |code| {
                    i18n::text_with(
                        ctx,
                        "diagnostics-failed-ending-code",
                        &[("code", Arg::from(code))],
                    )
                },
            );

            i18n::text_with(
                ctx,
                "diagnostics-failed-helper-ended",
                &[("ending", Arg::from(&ending)), ("words", Arg::from(words))],
            )
        }
        HelperFault::Unreadable => i18n::text(ctx, "diagnostics-failed-helper-unreadable"),
        HelperFault::Stopped => i18n::text(ctx, "diagnostics-failed-helper-stopped"),
    }
}

fn answer(ctx: &Context, fault: &AnswerFault) -> Cow<'static, str> {
    match fault {
        AnswerFault::TooLong { length, limit } => i18n::text_with(
            ctx,
            "diagnostics-failed-answer-too-long",
            &[("length", Arg::from(length)), ("limit", Arg::from(limit))],
        ),
        AnswerFault::Json(text) => Cow::Owned(text.to_owned()),
    }
}
