//! The window's words for a failed probe. Each [`ProbeError`] picks its
//! sentence by a literal id here, the parts go in as arguments, and the
//! text the system printed stays data.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::borrow::Cow;
use std::path::Path;
use std::process::ExitStatus;

use egui::Context;
use toolbox_plan::{NameKind, Reason, ShownChar};
use toolbox_system::{InvalidCause, MissingFactError, ProbeError, SourceError, Stop, Subject};
use toolbox_text::OutsideText;

use crate::i18n::{self, Arg};

/// What a failed probe says, `None` when the source is not there.
pub fn failure(ctx: &Context, error: &ProbeError) -> Option<String> {
    let ProbeError::Failed(failure) = error else {
        return None;
    };

    // The parts are what the system printed. A Fluent argument is not
    // cleaned, so the whole sentence is.
    Some(OutsideText::keep_lines(&cause(ctx, failure)).into_string())
}

fn cause(ctx: &Context, failure: &SourceError) -> Cow<'static, str> {
    match failure {
        SourceError::Command {
            command_line,
            status,
            stderr,
        } => {
            let ended = ended(ctx, *status);
            i18n::text_with(
                ctx,
                "probe-cause-command",
                &[
                    ("command", Arg::from(command_line)),
                    ("status", Arg::from(&ended)),
                    ("stderr", Arg::from(stderr)),
                ],
            )
        }
        SourceError::TimedOut {
            command_line,
            after,
        } => timed_out(ctx, command_line, *after),
        SourceError::UnreadableOutput { command_line, line } => {
            let command = Arg::from(command_line);
            let args = [("command", command), ("line", Arg::from(line))];
            i18n::text_with(ctx, "probe-cause-unreadable-output", &args)
        }
        SourceError::Stopped { command_line, why } => stopped(ctx, command_line, *why),
        SourceError::Json { what, error: cause } => what_error(ctx, what, &cause.to_string()),
        SourceError::Invalid { what, error: value } => {
            let cause = invalid(ctx, &value.cause());
            what_error(ctx, what, &cause)
        }
        SourceError::Alpm { what, error: cause } => what_error(ctx, what, &cause.to_string()),
        SourceError::Syscall { what, error: cause } => what_error(ctx, what, &cause.to_string()),
        SourceError::Bus { what, error: cause } => what_error(ctx, what, &cause.to_string()),
        SourceError::Io { what, error: cause } => what_error(ctx, what, &cause.to_string()),
        SourceError::NotUtf8 { what, raw } => {
            let what = subject(ctx, what);
            let raw = raw.display().to_string();
            i18n::text_with(
                ctx,
                "probe-cause-not-utf8",
                &[("what", Arg::from(&what)), ("raw", Arg::from(&raw))],
            )
        }
        SourceError::Missing(fact) => missing(ctx, fact),
        SourceError::NotAFile { path } => path_words(ctx, "probe-cause-not-a-file", path),
        SourceError::NulInPath { path } => path_words(ctx, "probe-cause-nul-in-path", path),
        SourceError::UnreadRepositories { names } => i18n::text_with(
            ctx,
            "probe-cause-unread-repositories",
            &[("names", Arg::from(names))],
        ),
        SourceError::Panicked => i18n::text(ctx, "probe-cause-panicked"),
    }
}

fn stopped(ctx: &Context, command_line: &str, why: Stop) -> Cow<'static, str> {
    let id = match why {
        Stop::Cancelled => "probe-cause-cancelled",
        Stop::TooLarge => "probe-cause-too-large",
    };

    i18n::text_with(ctx, id, &[("command", Arg::from(command_line))])
}

fn timed_out(ctx: &Context, command_line: &str, after: Duration) -> Cow<'static, str> {
    let seconds = after.as_secs_f32().to_string();
    i18n::text_with(
        ctx,
        "probe-cause-timed-out",
        &[
            ("command", Arg::from(command_line)),
            ("seconds", Arg::from(&seconds)),
        ],
    )
}

fn ended(ctx: &Context, status: ExitStatus) -> Cow<'static, str> {
    status.code().map_or_else(
        || i18n::text(ctx, "probe-cause-signal"),
        |code| i18n::text_with(ctx, "probe-cause-exit-code", &[("code", Arg::from(code))]),
    )
}

fn what_error(ctx: &Context, what: &Subject, error: &str) -> Cow<'static, str> {
    let what = subject(ctx, what);
    i18n::text_with(
        ctx,
        "probe-cause-what",
        &[("what", Arg::from(&what)), ("error", Arg::from(error))],
    )
}

fn subject(ctx: &Context, what: &Subject) -> Cow<'static, str> {
    match what {
        Subject::Data(text) => Cow::Owned(text.to_owned()),
        Subject::LocalDatabase => i18n::text(ctx, "probe-subject-local-database"),
        Subject::Disks => i18n::text(ctx, "probe-subject-disks"),
        Subject::RunningKernel => i18n::text(ctx, "probe-subject-running-kernel"),
        Subject::RouteList => i18n::text(ctx, "probe-subject-route-list"),
        Subject::BuildOrder { package } => i18n::text_with(
            ctx,
            "probe-subject-build-order",
            &[("package", Arg::from(package.as_str()))],
        ),
    }
}

fn path_words(ctx: &Context, id: &str, path: &Path) -> Cow<'static, str> {
    let path = path.display().to_string();
    i18n::text_with(ctx, id, &[("path", Arg::from(&path))])
}

fn missing(ctx: &Context, fact: &MissingFactError) -> Cow<'static, str> {
    match fact {
        MissingFactError::UserId { path } => path_words(ctx, "probe-cause-user-id", path),
        MissingFactError::Root { path } => path_words(ctx, "probe-cause-root", path),
        MissingFactError::Entries { path } => path_words(ctx, "probe-cause-entries", path),
        MissingFactError::UpdateAhead { path } => path_words(ctx, "probe-cause-update-ahead", path),
        MissingFactError::BootTime => i18n::text(ctx, "probe-cause-boot-time"),
        MissingFactError::KernelRelease => i18n::text(ctx, "probe-cause-kernel-release"),
    }
}

fn invalid(ctx: &Context, cause: &InvalidCause) -> Cow<'static, str> {
    match cause {
        InvalidCause::Name {
            kind,
            value,
            reason,
        } => {
            let reason = reason_words(ctx, *kind, *reason);
            let kind = i18n::text(ctx, kind_id(*kind));
            i18n::text_with(
                ctx,
                "probe-cause-name",
                &[
                    ("kind", Arg::from(&kind)),
                    ("value", Arg::from(value)),
                    ("reason", Arg::from(&reason)),
                ],
            )
        }
        InvalidCause::Listing { words } => {
            i18n::text_with(ctx, "probe-cause-listing", &[("words", Arg::from(words))])
        }
        InvalidCause::OrderLine { line } => {
            i18n::text_with(ctx, "probe-cause-order-line", &[("line", Arg::from(line))])
        }
    }
}

pub fn reason_words(ctx: &Context, kind: NameKind, reason: Reason) -> Cow<'static, str> {
    match reason {
        Reason::Empty => i18n::text(ctx, "name-reason-empty"),
        Reason::TooLong { max } => {
            i18n::text_with(ctx, "name-reason-too-long", &[("max", Arg::from(max))])
        }
        Reason::InvalidStart(_) => i18n::text(ctx, start_id(kind)),
        Reason::InvalidCharacter(character) => {
            let character = ShownChar(character).to_string();
            i18n::text_with(
                ctx,
                "name-reason-invalid-character",
                &[("character", Arg::from(&character))],
            )
        }
        Reason::UnknownUnitType => i18n::text(ctx, "name-reason-unknown-unit-type"),
        Reason::InvalidComponent => i18n::text(ctx, "name-reason-invalid-component"),
        Reason::WrongFileType => i18n::text(ctx, "name-reason-wrong-file-type"),
        Reason::UnknownDevice => i18n::text(ctx, "name-reason-unknown-device"),
    }
}

/// What a value of `kind` may start with, as the command line says it.
const fn start_id(kind: NameKind) -> &'static str {
    match kind {
        NameKind::Package => "name-start-package",
        NameKind::Unit => "name-start-unit",
        NameKind::User | NameKind::Group => "name-start-account",
        NameKind::Locale => "name-start-locale",
        NameKind::Host => "name-start-host",
        NameKind::KernelParameter => "name-start-kernel-parameter",
        NameKind::MenuEntry => "name-start-menu-entry",
        NameKind::GrubPicture | NameKind::GrubTheme => "name-start-path",
        NameKind::LoaderDefault => "name-start-loader-default",
        NameKind::BuildRun => "name-start-build-run",
        NameKind::KernelModule
        | NameKind::Charset
        | NameKind::DkmsModule
        | NameKind::DkmsVersion
        | NameKind::KernelRelease
        | NameKind::PlymouthTheme
        | NameKind::Disk
        | NameKind::Partition
        | NameKind::Volume
        | NameKind::Mapper
        | NameKind::BootloaderId
        | NameKind::LoaderEntry => "name-start-letter-or-digit",
    }
}

pub const fn kind_id(kind: NameKind) -> &'static str {
    match kind {
        NameKind::Package => "name-kind-package",
        NameKind::Unit => "name-kind-unit",
        NameKind::User => "name-kind-user",
        NameKind::Group => "name-kind-group",
        NameKind::Locale => "name-kind-locale",
        NameKind::KernelModule => "name-kind-kernel-module",
        NameKind::Charset => "name-kind-charset",
        NameKind::DkmsModule => "name-kind-dkms-module",
        NameKind::DkmsVersion => "name-kind-dkms-version",
        NameKind::KernelRelease => "name-kind-kernel-release",
        NameKind::Host => "name-kind-host",
        NameKind::KernelParameter => "name-kind-kernel-parameter",
        NameKind::PlymouthTheme => "name-kind-plymouth-theme",
        NameKind::MenuEntry => "name-kind-menu-entry",
        NameKind::GrubPicture => "name-kind-grub-picture",
        NameKind::GrubTheme => "name-kind-grub-theme",
        NameKind::Disk => "name-kind-disk",
        NameKind::Partition => "name-kind-partition",
        NameKind::Volume => "name-kind-volume",
        NameKind::Mapper => "name-kind-mapper",
        NameKind::BootloaderId => "name-kind-bootloader-id",
        NameKind::LoaderEntry => "name-kind-loader-entry",
        NameKind::LoaderDefault => "name-kind-loader-default",
        NameKind::BuildRun => "name-kind-build-run",
    }
}
