//! The app's own settings: `settings.toml`, shared with the window, and
//! the autostart link. Theme and motion live in the window's own state
//! and are only changed there.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use clap::ValueEnum as _;
use serde::Serialize;
use toolbox_catalog::{ColourSchemeCatalog, SchemeMode};
use toolbox_cli::Exit;
use toolbox_cli::args::{OnOff, Read, SettingKey, SettingsCommand};
use toolbox_cli::output::{Row, json};
use toolbox_config::{
    AUTOSTART_ENTRY, Autostart, Language, LogLevel, MAX_MINUTES, MIN_MINUTES, Minutes, Paths,
    RefreshInterval, SettingChange, Settings, SettingsError,
};
use toolbox_plan::{Area, SchemeId, Toggle};
use toolbox_services::catalogs::catalog_dir_from_env;
use toolbox_services::i18n::offered;

use super::out::Listing;
use crate::apply::Branch;
use crate::out::{Out, warn};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SettingRow {
    #[serde(rename = "id", serialize_with = "crate::lists::as_str")]
    pub key: SettingKey,
    pub value: String,
}

/// Why `set` refused a value.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SettingError {
    #[error("`{value}` is none of {offered} or system")]
    Language { value: String, offered: String },
    #[error("`{0}` is no number of minutes, {MIN_MINUTES} to {MAX_MINUTES}, or never")]
    Minutes(String),
    #[error(transparent)]
    OnOff(#[from] OnOffError),
    #[error(transparent)]
    LogLevel(#[from] LogLevelError),
    #[error("`{value}` is none of {offered}")]
    Scheme { value: String, offered: String },
    #[error("start at login is no setting of the file")]
    NotInFile,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is neither on nor off")]
pub struct OnOffError(String);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not error, warn, info, debug or trace")]
pub struct LogLevelError(String);

pub fn command(command: SettingsCommand, out: &mut Out<'_>) -> Exit {
    let paths = Paths::from_process();
    let file = paths.settings_file();
    let autostart = Autostart::new(paths.autostart_dir(), PathBuf::from(AUTOSTART_ENTRY));
    match command {
        SettingsCommand::List(list) => {
            let rows = rows(&shown(&file, out), autostart.is_enabled());
            super::filter::print_all(&list, &rows, out, setting_listing)
        }
        SettingsCommand::Get(args) => {
            let settings = shown(&file, out);
            let text = setting_text(args.read, &settings, args.key, autostart.is_enabled());
            write!(out, "{text}");
            Exit::Success
        }
        SettingsCommand::Set(args) if args.dry_run => {
            planned(args.key, &args.value, &schemes(), out)
        }
        SettingsCommand::Set(args) if args.key == SettingKey::StartAtLogin => {
            let switched = match on_off(&args.value) {
                Ok(true) => autostart.enable(),
                Ok(false) => autostart.disable(),
                Err(error) => return usage(&error.to_string(), out),
            };

            switched.map_or_else(
                |error| {
                    let text = format!("the autostart link was not changed: {error}");
                    crate::say_error(out, &text);
                    Exit::Failure
                },
                |()| Exit::Success,
            )
        }
        SettingsCommand::Set(args) => set_in_file(&file, args.key, &args.value, &schemes(), out),
    }
}

/// What `set` would change, the value checked as `set` checks it.
fn planned(key: SettingKey, value: &str, schemes: &ColourSchemeCatalog, out: &mut Out<'_>) -> Exit {
    let checked = if key == SettingKey::StartAtLogin {
        on_off(value).map(drop).map_err(SettingError::from)
    } else {
        change(key, value, schemes).map(drop)
    };

    if let Err(error) = checked {
        return usage(&error.to_string(), out);
    }

    let glyphs = crate::apply::glyphs(out.settings().glyphs, true);
    let paint = out.paint().glyphs(glyphs);
    let step = Branch {
        label: "Change a setting of the toolbox",
        area: Area::ConfigFiles,
        lines: vec![format!("set {} to {value}", key.into_str())],
    };

    let plan = crate::apply::tree_of(paint, &[step]);
    let hint = paint.hint("run it without --dry-run to carry it out");
    writeln!(out, "{plan}\n{hint}");
    Exit::Success
}

/// Changes `key` alone in the file at `path`, so what the window wrote
/// meanwhile stays. A file that cannot be understood is refused, as the
/// defaults written over it would lose its every key.
fn set_in_file(
    path: &Path,
    key: SettingKey,
    value: &str,
    schemes: &ColourSchemeCatalog,
    out: &mut Out<'_>,
) -> Exit {
    let change = match change(key, value, schemes) {
        Ok(change) => change,
        Err(error) => return usage(&error.to_string(), out),
    };

    let saved = Settings::update(path, |settings| change.apply(settings));

    match saved {
        Ok(()) => Exit::Success,
        Err(SettingsError::Parse { path: file, error }) => {
            let text = format!(
                "the settings were not saved: cannot understand {}\nfix the file, or remove it to start from the defaults",
                file.display()
            );

            crate::out::failure(out, &text, &error.to_string());
            Exit::Failure
        }
        Err(error) => {
            crate::say_error(out, &format!("the settings were not saved: {error}"));
            Exit::Failure
        }
    }
}

/// The settings of the file at `path`, the defaults in place of one that
/// cannot be used.
fn shown(path: &Path, out: &Out<'_>) -> Settings {
    let loaded = Settings::load(path);
    if let Some(problem) = &loaded.problem {
        unusable(problem, out);
    }

    loaded.settings
}

/// `key` set to `value`. Start at login is no part of the file and is
/// refused here.
///
/// # Errors
///
/// [`SettingError`], what `value` should have been.
pub fn change(
    key: SettingKey,
    value: &str,
    schemes: &ColourSchemeCatalog,
) -> Result<SettingChange, SettingError> {
    let switch = |word: &str| {
        on_off(word)
            .map(Toggle::from_on)
            .map_err(SettingError::from)
    };

    Ok(match key {
        SettingKey::Language if value == "system" => SettingChange::Language(None),
        SettingKey::Language => SettingChange::Language(Some(language(value)?)),
        SettingKey::UpdateCheck if value == "never" => SettingChange::Refresh(RefreshInterval::Off),
        SettingKey::UpdateCheck => {
            let minutes = value
                .parse()
                .ok()
                .and_then(|minutes| Minutes::new(minutes).ok())
                .ok_or_else(|| SettingError::Minutes(value.to_owned()))?;

            SettingChange::Refresh(RefreshInterval::Every(minutes))
        }
        SettingKey::UserServices => SettingChange::UserUnits(switch(value)?),
        SettingKey::CopyReports => SettingChange::CopyReports(switch(value)?),
        SettingKey::Aur => SettingChange::Aur(switch(value)?),
        SettingKey::BlurDesktop => SettingChange::BlurDesktop(switch(value)?),
        SettingKey::LogLevel => SettingChange::LogLevel(log_level(value)?),
        SettingKey::DarkScheme => {
            SettingChange::DarkScheme(scheme(value, SchemeMode::Dark, schemes)?)
        }
        SettingKey::LightScheme => {
            SettingChange::LightScheme(scheme(value, SchemeMode::Light, schemes)?)
        }
        SettingKey::StartAtLogin => return Err(SettingError::NotInFile),
    })
}

pub fn value(settings: &Settings, key: SettingKey, autostart: bool) -> String {
    let switch = |on: bool| on_off_text(on).to_owned();
    match key {
        SettingKey::Language => settings
            .general
            .language
            .as_ref()
            .map_or_else(|| "system".to_owned(), ToString::to_string),
        SettingKey::StartAtLogin => switch(autostart),
        SettingKey::UpdateCheck => match settings.status.refresh() {
            RefreshInterval::Off => "never".to_owned(),
            RefreshInterval::Every(minutes) => minutes.to_string(),
        },
        SettingKey::UserServices => switch(settings.services.show_user_units),
        SettingKey::CopyReports => switch(settings.diagnostics.copy_to_clipboard),
        SettingKey::Aur => switch(settings.packages.show_aur),
        SettingKey::BlurDesktop => switch(settings.window.blur_desktop),
        SettingKey::LogLevel => <&str>::from(settings.general.log_level).to_owned(),
        SettingKey::DarkScheme => scheme_name(settings.colours.dark_scheme.as_ref()),
        SettingKey::LightScheme => scheme_name(settings.colours.light_scheme.as_ref()),
    }
}

pub fn rows(settings: &Settings, autostart: bool) -> Vec<SettingRow> {
    SettingKey::value_variants()
        .iter()
        .map(|&key| SettingRow {
            key,
            value: value(settings, key, autostart),
        })
        .collect()
}

pub fn setting_text(read: Read, settings: &Settings, key: SettingKey, autostart: bool) -> String {
    let value = value(settings, key, autostart);
    if read.json {
        json(&SettingRow { key, value })
    } else {
        format!("{value}\n")
    }
}

/// What a setting takes is its help text from `settings set --help`.
pub fn setting_listing<'a>(rows: &[&'a SettingRow]) -> Listing<'a> {
    Listing {
        title: "Settings",
        summary: Some(rows.len().to_string()),
        head: &[],
        rows: rows
            .iter()
            .map(|row| {
                Row::plain([
                    Cow::from(row.key.into_str()),
                    Cow::from(row.value.as_str()),
                    Cow::from(about(row.key)),
                ])
            })
            .collect(),
        hint: Some(Cow::Borrowed(
            "garuda-toolbox settings set <setting> <value>",
        )),
    }
}

fn about(key: SettingKey) -> String {
    key.to_possible_value()
        .and_then(|value| value.get_help().map(ToString::to_string))
        .unwrap_or_default()
}

pub fn on_off(value: &str) -> Result<bool, OnOffError> {
    OnOff::from_str(value, false)
        .map(OnOff::on)
        .map_err(|_unknown| OnOffError(value.to_owned()))
}

pub fn on_off_text(on: bool) -> &'static str {
    OnOff::from(on).into()
}

/// One of the languages the window offers. It shows the system's language
/// for any other code, so such a code would change nothing.
fn language(value: &str) -> Result<Language, SettingError> {
    let offered = offered();
    if let Some((code, _)) = offered.iter().find(|(code, _)| code.as_str() == value) {
        return Ok(code.clone());
    }

    let codes: Vec<&str> = offered.iter().map(|(code, _)| code.as_str()).collect();
    Err(SettingError::Language {
        value: value.to_owned(),
        offered: codes.join(", "),
    })
}

fn log_level(value: &str) -> Result<LogLevel, LogLevelError> {
    value
        .parse()
        .map_err(|_unknown| LogLevelError(value.to_owned()))
}

fn schemes() -> ColourSchemeCatalog {
    let dir = catalog_dir_from_env();
    ColourSchemeCatalog::load(&dir).unwrap_or_else(|error| {
        tracing::warn!("the colour schemes are unavailable: {error}");
        ColourSchemeCatalog::default()
    })
}

/// `value` as the scheme of `mode`, `None` for `system`.
fn scheme(
    value: &str,
    mode: SchemeMode,
    schemes: &ColourSchemeCatalog,
) -> Result<Option<SchemeId>, SettingError> {
    if value == "system" {
        return Ok(None);
    }

    let found = SchemeId::new(value)
        .ok()
        .filter(|id| schemes.find(id, mode).is_some());

    found.map(Some).ok_or_else(|| {
        let offered: Vec<&str> = core::iter::once("system")
            .chain(schemes.of(mode).map(|scheme| scheme.id().as_str()))
            .collect();

        SettingError::Scheme {
            value: value.to_owned(),
            offered: offered.join(", "),
        }
    })
}

fn scheme_name(id: Option<&SchemeId>) -> String {
    id.map_or_else(|| "system".to_owned(), ToString::to_string)
}

/// The defaults are shown in place of a file that cannot be used. The note
/// goes where the command's `--json` keeps notes, never to standard output.
fn unusable(problem: &SettingsError, out: &Out<'_>) {
    let text = format!("the settings file is unusable, the defaults are shown: {problem}");
    warn(out.settings(), &text);
}

fn usage(message: &str, out: &mut Out<'_>) -> Exit {
    crate::say_error(out, message);
    Exit::Usage
}
