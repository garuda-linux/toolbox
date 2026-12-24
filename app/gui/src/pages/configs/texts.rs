use std::borrow::Cow;

use egui::Context;
use toolbox_catalog::LoadProblem;
use toolbox_core::features::RefusalText as _;
use toolbox_core::features::configs::EntryRow;
use toolbox_core::features::configs::session::{Edited, Editing, Problem, ProblemCode, Session};
use toolbox_plan::FetchRefusal;
use toolbox_state::configs::Link;

use crate::i18n::Arg;
use crate::{catalog_texts, i18n};

pub fn problem(ctx: &Context, code: ProblemCode, path: &str) -> Cow<'static, str> {
    code.text_id().map_or_else(Cow::default, |id| {
        i18n::text_with(ctx, id, &[("path", Arg::from(path))])
    })
}

/// The viewer shows a file instead of editing it, so a few problems read
/// differently there.
pub(super) fn view_problem(ctx: &Context, code: ProblemCode, path: &str) -> Cow<'static, str> {
    let id = match code {
        ProblemCode::TooLarge => "configs-view-too-large",
        ProblemCode::NotText => "configs-view-not-text",
        ProblemCode::Busy => "configs-view-busy",
        ProblemCode::Dismissed
        | ProblemCode::Denied
        | ProblemCode::NoAgent
        | ProblemCode::HelperMissing
        | ProblemCode::Broken
        | ProblemCode::Missing
        | ProblemCode::Link
        | ProblemCode::Dangling
        | ProblemCode::Outside
        | ProblemCode::NotRegular
        | ProblemCode::NotWritable
        | ProblemCode::NoEditor
        | ProblemCode::EditorFailed
        | ProblemCode::WriteFailed
        | ProblemCode::CopyFailed
        | ProblemCode::EditNotText
        | ProblemCode::EditTooLarge
        | ProblemCode::EditUnread
        | ProblemCode::ReadFailed
        | ProblemCode::NoHome
        | ProblemCode::Cancelled
        | ProblemCode::HelperStart
        | ProblemCode::HelperTooLong
        | ProblemCode::HelperPkexec
        | ProblemCode::HelperEnded
        | ProblemCode::HelperUnreadable
        | ProblemCode::HelperStopped
        | ProblemCode::Failed => return problem(ctx, code, path),
    };

    i18n::text_with(ctx, id, &[("path", Arg::from(path))])
}

/// The review keeps the edit after a failed write, which its text says.
pub(super) fn review_problem(ctx: &Context, code: ProblemCode, path: &str) -> Cow<'static, str> {
    match code {
        ProblemCode::WriteFailed => i18n::text_with(
            ctx,
            "configs-review-write-failed",
            &[("path", Arg::from(path))],
        ),
        ProblemCode::Dismissed
        | ProblemCode::Denied
        | ProblemCode::NoAgent
        | ProblemCode::HelperMissing
        | ProblemCode::Broken
        | ProblemCode::Missing
        | ProblemCode::Link
        | ProblemCode::Dangling
        | ProblemCode::Outside
        | ProblemCode::NotRegular
        | ProblemCode::NotWritable
        | ProblemCode::TooLarge
        | ProblemCode::NotText
        | ProblemCode::NoEditor
        | ProblemCode::Busy
        | ProblemCode::EditorFailed
        | ProblemCode::CopyFailed
        | ProblemCode::EditNotText
        | ProblemCode::EditTooLarge
        | ProblemCode::EditUnread
        | ProblemCode::ReadFailed
        | ProblemCode::NoHome
        | ProblemCode::Cancelled
        | ProblemCode::HelperStart
        | ProblemCode::HelperTooLong
        | ProblemCode::HelperPkexec
        | ProblemCode::HelperEnded
        | ProblemCode::HelperUnreadable
        | ProblemCode::HelperStopped
        | ProblemCode::Failed => problem(ctx, code, path),
    }
}

/// The system's own words below a problem, when its sentence does not
/// say it already.
pub fn detail(problem: &Problem) -> Option<Cow<'_, str>> {
    let detail = problem.detail();
    let shown = !detail.is_empty() && !restated(problem.code);
    shown.then_some(detail)
}

/// The problems whose sentence already says what the system found, so its
/// own message would repeat it.
const fn restated(code: ProblemCode) -> bool {
    match code {
        ProblemCode::Missing
        | ProblemCode::Link
        | ProblemCode::Dangling
        | ProblemCode::Outside
        | ProblemCode::NotRegular
        | ProblemCode::NotWritable
        | ProblemCode::TooLarge
        | ProblemCode::NotText => true,
        ProblemCode::Dismissed
        | ProblemCode::Denied
        | ProblemCode::NoAgent
        | ProblemCode::HelperMissing
        | ProblemCode::Broken
        | ProblemCode::NoEditor
        | ProblemCode::Busy
        | ProblemCode::EditorFailed
        | ProblemCode::WriteFailed
        | ProblemCode::CopyFailed
        | ProblemCode::EditNotText
        | ProblemCode::EditTooLarge
        | ProblemCode::EditUnread
        | ProblemCode::ReadFailed
        | ProblemCode::NoHome
        | ProblemCode::Cancelled
        | ProblemCode::HelperStart
        | ProblemCode::HelperTooLong
        | ProblemCode::HelperPkexec
        | ProblemCode::HelperEnded
        | ProblemCode::HelperUnreadable
        | ProblemCode::HelperStopped
        | ProblemCode::Failed => false,
    }
}

/// What the page says while an edit runs or after it ended. `None`
/// without an edit, or while it waits in the review dialog.
pub fn status(ctx: &Context, session: &Session) -> Option<Cow<'static, str>> {
    let (id, path, word) = match session {
        Session::Idle => return None,
        Session::Failed(path, failed) => {
            return Some(problem(ctx, failed.code, &path.to_string()));
        }
        Session::Reading(path) => ("configs-status-reading", path, None),
        Session::Editing(
            Editing {
                edit,
                before: _,
                cancelled: _,
            },
            _,
        ) => {
            let editor = Arg::from(edit.editor.program().name());
            (
                "configs-status-editing",
                &edit.path,
                Some(("editor", editor)),
            )
        }
        Session::Comparing(edit, _) | Session::Rereading(Edited { edit, changes: _ }) => {
            ("configs-status-comparing", &edit.path, None)
        }
        Session::Review(edited, _) => ("configs-status-review", &edited.edit.path, None),
        Session::Writing(edited, _) => ("configs-status-writing", &edited.edit.path, None),
        Session::Saved { path, backup } => {
            let backup = Arg::from(backup.as_str());
            ("configs-status-saved", path, Some(("backup", backup)))
        }
        Session::Unchanged(path) => ("configs-status-unchanged", path, None),
    };

    let path = path.to_string();
    let words: Vec<_> = word
        .into_iter()
        .chain([("path", Arg::from(path.as_str()))])
        .collect();

    Some(i18n::text_with(ctx, id, &words))
}

/// The one status line of a row: why it is not edited, that it is only
/// shown, or where its link leads.
pub(super) fn row_status(ctx: &Context, row: &EntryRow) -> Cow<'static, str> {
    let link = row.link();
    let id = match link.and_then(|link| link.refusal) {
        None if row.read_only => Some("configs-read-only"),
        None => None,
        Some(FetchRefusal::Dangling) => Some("configs-not-edited-dangling"),
        Some(FetchRefusal::NotRegular) => Some("configs-not-edited-not-regular"),
        Some(
            FetchRefusal::Outside
            | FetchRefusal::Missing
            | FetchRefusal::Link
            | FetchRefusal::TooLarge
            | FetchRefusal::NotText,
        ) => Some("configs-not-edited-outside"),
    };

    if let Some(id) = id {
        return i18n::text(ctx, id);
    }

    if let Some(link) = link {
        return self::link(ctx, link);
    }

    Cow::default()
}

pub fn link(ctx: &Context, link: &Link) -> Cow<'static, str> {
    i18n::text_with(
        ctx,
        "configs-link",
        &[("target", Arg::from(link.target.as_str()))],
    )
}

pub fn unreadable(ctx: &Context, problem: &LoadProblem) -> (Cow<'static, str>, String) {
    (
        i18n::text(ctx, "configs-unreadable"),
        catalog_texts::files(ctx, problem),
    )
}
