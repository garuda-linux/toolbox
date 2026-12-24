//! The window's words for a catalog that failed to load. Each [`RuleError`]
//! picks its sentence by a literal id here, its values go in as arguments,
//! and the text a TOML parser or the system printed stays data.

#[cfg(test)]
mod tests;

mod nested;

use std::borrow::Cow;

use egui::Context;
use toolbox_catalog::{CatalogError, LoadProblem, RuleError};
use toolbox_text::OutsideText;

use crate::i18n::{self, Arg};

/// Every file of `problem` with its sentence, one on each line.
pub fn files(ctx: &Context, problem: &LoadProblem) -> String {
    let sentences: Vec<String> = problem
        .problems
        .iter()
        .map(|failed| file(ctx, failed))
        .collect();

    sentences.join("\n")
}

/// The sentence of a file that failed to load, with its problem in it.
pub fn file(ctx: &Context, failed: &CatalogError) -> String {
    // A parser's message quotes the file, and a Fluent argument is not
    // cleaned, so the whole sentence is.
    OutsideText::keep_lines(&file_words(ctx, failed)).into_string()
}

fn file_words(ctx: &Context, failed: &CatalogError) -> Cow<'static, str> {
    match failed {
        CatalogError::Read { path, error } => {
            let path_text = path.display().to_string();
            let error_text = error.to_string();
            let args = [
                ("path", Arg::from(&path_text)),
                ("error", Arg::from(&error_text)),
            ];

            i18n::text_with(ctx, "catalog-error-read", &args)
        }
        CatalogError::Syntax { source_name, error } => {
            let error_text = error.to_string();
            let args = [
                ("source", Arg::from(source_name)),
                ("error", Arg::from(&error_text)),
            ];

            i18n::text_with(ctx, "catalog-error-syntax", &args)
        }
        CatalogError::Invalid {
            source_name,
            id,
            problem,
        } => {
            let id_text = escape(id);
            let sentence = problem_text(ctx, problem);
            let args = [
                ("source", Arg::from(source_name)),
                ("id", Arg::from(&id_text)),
                ("problem", Arg::from(&sentence)),
            ];

            i18n::text_with(ctx, "catalog-error-entry", &args)
        }
    }
}

/// The sentence of a problem of the catalog, its values as arguments.
pub fn problem_text(ctx: &Context, problem: &RuleError) -> Cow<'static, str> {
    let plain = |id: &str| i18n::text(ctx, id);
    let escaped = |id: &str, value: &str| escaped_text(ctx, id, value);
    let counted = |id: &str, value: usize| counted_text(ctx, id, value);

    match problem {
        RuleError::BadId => plain("catalog-problem-bad-id"),
        RuleError::DuplicateId => plain("catalog-problem-duplicate-id"),
        RuleError::DuplicateCheck(check) => nested::duplicate_check(ctx, check),
        RuleError::DuplicatePath(path) => escaped("catalog-problem-duplicate-path", path),
        RuleError::AdminGroup(group) => escaped("catalog-problem-admin-group", group),
        RuleError::EmptyName => plain("catalog-problem-empty-name"),
        RuleError::EmptyTitle => plain("catalog-problem-empty-title"),
        RuleError::EmptyDescription => plain("catalog-problem-empty-description"),
        RuleError::HiddenCharacter(text) => escaped("catalog-problem-hidden-character", text),
        RuleError::EmptyIcon => plain("catalog-problem-empty-icon"),
        RuleError::NoEntries => plain("catalog-problem-no-entries"),
        RuleError::BadName(name) => nested::name(ctx, name),
        RuleError::EmptyRequirement => plain("catalog-problem-empty-requirement"),
        RuleError::UnknownRequirement(id) => escaped("catalog-problem-unknown-requirement", id),
        RuleError::RequirementRepeats(id) => escaped("catalog-problem-requirement-repeats", id),
        RuleError::RequiresItself => plain("catalog-problem-requires-itself"),
        RuleError::RequirementCycle(ids) => {
            escaped("catalog-problem-requirement-cycle", &cycle(ids))
        }
        RuleError::NoFiles => plain("catalog-problem-no-files"),
        RuleError::OutsideSkel(file) => escaped("catalog-problem-outside-skel", file),
        RuleError::ParentComponent(file) => escaped("catalog-problem-parent-component", file),
        RuleError::BadHomePath(error) => nested::home_path(ctx, error),
        RuleError::BadConfigPath(error) => nested::config_path(ctx, error),
        RuleError::NotWritable(path) => escaped("catalog-problem-not-writable", path),
        RuleError::ReadOnlyWritable(path) => escaped("catalog-problem-read-only-writable", path),
        RuleError::ReadOnlyHome => plain("catalog-problem-read-only-home"),
        RuleError::BadConfigWord(error) => nested::config_word(ctx, error),
        RuleError::BadConfigText(error) => nested::config_text(ctx, error),
        RuleError::EmptyContent => plain("catalog-problem-empty-content"),
        RuleError::ReloadWithoutUserConfig => plain("catalog-problem-reload-without-user-config"),
        RuleError::UnknownReload(name) => escaped("catalog-problem-unknown-reload", name),
        RuleError::RestartWithoutUserConfig => plain("catalog-problem-restart-without-user-config"),
        RuleError::RestartRepeats(unit) => escaped("catalog-problem-restart-repeats", unit),
        RuleError::EmptyDesktop => plain("catalog-problem-empty-desktop"),
        RuleError::AlsoWithoutPackage => plain("catalog-problem-also-without-package"),
        RuleError::EmptyAlso => plain("catalog-problem-empty-also"),
        RuleError::AlsoRepeats(name) => escaped("catalog-problem-also-repeats", name),
        RuleError::EmptyConflicts => plain("catalog-problem-empty-conflicts"),
        RuleError::ConflictRepeats(id) => escaped("catalog-problem-conflict-repeats", id),
        RuleError::UnknownConflict(id) => escaped("catalog-problem-unknown-conflict", id),
        RuleError::ConflictsItself => plain("catalog-problem-conflicts-itself"),
        RuleError::ConflictsRequirement(id) => escaped("catalog-problem-conflicts-requirement", id),
        RuleError::BadIcon(icon) => escaped("catalog-problem-bad-icon", icon),
        RuleError::MissingIcon(icon) => escaped("catalog-problem-missing-icon", icon),
        RuleError::BadGlyph(glyph) => escaped("catalog-problem-bad-glyph", glyph),
        RuleError::ProtectedAlso(package) => escaped("catalog-problem-protected-also", package),
        RuleError::BadUrl(url) => escaped("catalog-problem-bad-url", url),
        RuleError::BadColour(colour) => escaped("catalog-problem-bad-colour", &colour.0),
        RuleError::AnsiCount(count) => counted("catalog-problem-ansi-count", *count),
        RuleError::EmptyLicence => plain("catalog-problem-empty-licence"),
    }
}

/// The entries of a cycle, closed back on the first one.
fn cycle(ids: &[String]) -> String {
    let first = ids.first().map_or("", String::as_str);

    format!("{} -> {first}", ids.join(" -> "))
}

fn escaped_text(ctx: &Context, id: &str, value: &str) -> Cow<'static, str> {
    let escaped = escape(value);
    let args = [("value", Arg::from(&escaped))];

    i18n::text_with(ctx, id, &args)
}

fn counted_text(ctx: &Context, id: &str, value: usize) -> Cow<'static, str> {
    let args = [("value", Arg::from(value))];

    i18n::text_with(ctx, id, &args)
}

/// The value with its control characters and bidi overrides spelled out,
/// so the sentence shows what the file holds rather than hiding it.
fn escape(value: &str) -> String {
    value.chars().flat_map(char::escape_debug).collect()
}
