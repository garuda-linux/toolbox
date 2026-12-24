//! The sentences of the values a catalog problem wraps: a name, a home or
//! config path, a config word or text, and the check of a duplicate. Each
//! variant has its own id, so the window words it as its own message does.

use std::borrow::Cow;

use egui::Context;
use toolbox_catalog::Check;
use toolbox_plan::{
    InvalidConfigFilePathError, InvalidConfigTextError, InvalidConfigWordError,
    InvalidHomePathError, InvalidNameError, InvalidPathShapeError,
};

use super::{counted_text, escaped_text};
use crate::i18n::{self, Arg};
use crate::probe_texts;

/// A name the workspace's rules refuse, worded as the probe texts word one.
pub(super) fn name(ctx: &Context, invalid: &InvalidNameError) -> Cow<'static, str> {
    let kind = i18n::text(ctx, probe_texts::kind_id(invalid.kind()));
    let reason = probe_texts::reason_words(ctx, invalid.kind(), invalid.reason());
    let value = invalid.shown_value();
    let args = [
        ("kind", Arg::from(&kind)),
        ("value", Arg::from(&value)),
        ("reason", Arg::from(&reason)),
    ];

    i18n::text_with(ctx, "catalog-problem-bad-name", &args)
}

/// The check another entry watches, with its kind of check in words.
pub(super) fn duplicate_check(ctx: &Context, check: &Check) -> Cow<'static, str> {
    let watched = match check {
        Check::Package(package) => named(ctx, "catalog-check-package", package.as_str()),
        Check::Service(unit) => named(ctx, "catalog-check-service", unit.as_str()),
        Check::UserService(unit) => named(ctx, "catalog-check-user-service", unit.as_str()),
        Check::Group(group) => named(ctx, "catalog-check-group", group.as_str()),
        Check::UserConfig(edit) => {
            let text = edit.to_string();
            let args = [("edit", Arg::from(&text))];

            i18n::text_with(ctx, "catalog-check-user-config", &args)
        }
    };

    escaped_text(ctx, "catalog-problem-duplicate-check", &watched)
}

/// A path below the home that breaks a rule of its type.
pub(super) fn home_path(ctx: &Context, error: &InvalidHomePathError) -> Cow<'static, str> {
    match error {
        InvalidHomePathError::Shape(InvalidPathShapeError::Empty) => {
            i18n::text(ctx, "catalog-problem-home-path-empty")
        }
        InvalidHomePathError::Shape(InvalidPathShapeError::TooLong { max }) => {
            counted_text(ctx, "catalog-problem-home-path-too-long", *max)
        }
        InvalidHomePathError::Absolute(path) => {
            escaped_text(ctx, "catalog-problem-home-path-absolute", path)
        }
        InvalidHomePathError::Shape(InvalidPathShapeError::InvalidCharacter(character)) => {
            escaped_text(
                ctx,
                "catalog-problem-home-path-invalid-character",
                &character.to_string(),
            )
        }
        InvalidHomePathError::Shape(InvalidPathShapeError::InvalidComponent(path)) => {
            escaped_text(ctx, "catalog-problem-home-path-invalid-component", path)
        }
    }
}

/// A config word that breaks a rule of its type.
pub(super) fn config_word(ctx: &Context, error: &InvalidConfigWordError) -> Cow<'static, str> {
    match error {
        InvalidConfigWordError::Empty => i18n::text(ctx, "catalog-problem-config-word-empty"),
        InvalidConfigWordError::TooLong { max } => {
            counted_text(ctx, "catalog-problem-config-word-too-long", *max)
        }
        InvalidConfigWordError::InvalidCharacter(character) => escaped_text(
            ctx,
            "catalog-problem-config-word-invalid-character",
            &character.to_string(),
        ),
        InvalidConfigWordError::Padded(word) => {
            escaped_text(ctx, "catalog-problem-config-word-padded", word)
        }
    }
}

/// A config file text the helper refuses to write.
pub(super) fn config_text(ctx: &Context, error: &InvalidConfigTextError) -> Cow<'static, str> {
    match error {
        InvalidConfigTextError::TooLarge { max } => {
            counted_text(ctx, "catalog-problem-config-text-too-large", *max)
        }
        InvalidConfigTextError::NotText => i18n::text(ctx, "catalog-problem-config-text-not-text"),
    }
}

/// A root-owned config file path that breaks a rule of its type.
pub(super) fn config_path(ctx: &Context, error: &InvalidConfigFilePathError) -> Cow<'static, str> {
    match error {
        InvalidConfigFilePathError::Shape(InvalidPathShapeError::Empty) => {
            i18n::text(ctx, "catalog-problem-config-path-empty")
        }
        InvalidConfigFilePathError::Shape(InvalidPathShapeError::TooLong { max }) => {
            counted_text(ctx, "catalog-problem-config-path-too-long", *max)
        }
        InvalidConfigFilePathError::Relative(path) => {
            escaped_text(ctx, "catalog-problem-config-path-relative", path)
        }
        InvalidConfigFilePathError::Shape(InvalidPathShapeError::InvalidCharacter(character)) => {
            escaped_text(
                ctx,
                "catalog-problem-config-path-invalid-character",
                &character.to_string(),
            )
        }
        InvalidConfigFilePathError::Shape(InvalidPathShapeError::InvalidComponent(path)) => {
            escaped_text(ctx, "catalog-problem-config-path-invalid-component", path)
        }
        InvalidConfigFilePathError::OutsideRoots(path) => {
            escaped_text(ctx, "catalog-problem-config-path-outside-roots", path)
        }
        InvalidConfigFilePathError::Withheld(path) => {
            escaped_text(ctx, "catalog-problem-config-path-withheld", path)
        }
    }
}

fn named(ctx: &Context, id: &str, name: &str) -> Cow<'static, str> {
    let args = [("name", Arg::from(name))];

    i18n::text_with(ctx, id, &args)
}
