//! The app's Fluent texts for Transifex, which reads no Fluent: one
//! Structured JSON file per language with ICU messages, and back. The
//! source is `i18n/garuda-toolbox_en.json`, the translations are
//! `i18n/garuda-toolbox_<code>.json` in Transifex's language codes.

mod ftl;
mod icu;
mod incoming;
mod model;
mod screen;
mod task;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::Context as _;
use ftl::Edit;
pub use ftl::{plain_message, unmarked_values};
use incoming::translation;
pub use model::messages;
use model::{Choice, InvalidFluentError, Message, Value};
use serde_json::{Map, Value as Json};
pub use task::{folders, i18n_export, i18n_import};

/// The texts of the command line. Its output is English, so they have no
/// translation and never go to Transifex.
const ENGLISH_ONLY: &str = "cli";

/// A locale's Fluent files by name without `.ftl`.
type Files = BTreeMap<String, String>;

/// The English files' messages by name, or why a file is no valid Fluent.
type English = BTreeMap<String, Result<Vec<Message>, FileError>>;

/// The file that is no valid Fluent.
#[derive(Clone, Debug, thiserror::Error)]
#[error("{stem}.ftl: {error}")]
struct FileError {
    stem: String,
    error: InvalidFluentError,
}

/// The messages of `stem.ftl`, or why the file is no valid Fluent.
fn parsed(stem: &str, text: &str) -> Result<Vec<Message>, FileError> {
    messages(text).map_err(|error| FileError {
        stem: stem.to_owned(),
        error,
    })
}

/// Each English file parsed once, for every locale to read.
fn parse_english(files: &Files) -> English {
    files
        .iter()
        .map(|(stem, text)| (stem.clone(), parsed(stem, text)))
        .collect()
}

/// The Fluent files of `dir` that have a translation.
fn read_files(dir: &Path) -> anyhow::Result<Files> {
    let mut files = Files::new();
    let entries = fs::read_dir(dir).with_context(|| dir.display().to_string())?;

    for entry in entries {
        let path = entry.with_context(|| dir.display().to_string())?.path();
        if path.extension().is_some_and(|ext| ext == "ftl")
            && let Some(stem) = path.file_stem().and_then(|stem| stem.to_str())
            && stem != ENGLISH_ONLY
        {
            let text = fs::read_to_string(&path).with_context(|| path.display().to_string())?;

            files.insert(stem.to_owned(), text);
        }
    }

    Ok(files)
}

/// A language tag as the app's locale folders use them: a language of
/// two or three small letters, then subtags joined with `-`. Anything
/// else in the folder (tool leftovers) is no locale.
fn is_locale(name: &str) -> bool {
    let mut subtags = name.split('-');
    let language = subtags.next().unwrap_or_default();

    (2..=3).contains(&language.len())
        && language.chars().all(|letter| letter.is_ascii_lowercase())
        && subtags.all(|subtag| {
            !subtag.is_empty() && subtag.chars().all(|letter| letter.is_ascii_alphanumeric())
        })
}

/// The language subtag, or the whole tag with `_` when two folders share
/// the language.
fn tx_code(folder: &str, folders: &[String]) -> String {
    let language = folder.split('-').next().unwrap_or(folder);
    let shared = folders
        .iter()
        .filter(|other| other.split('-').next() == Some(language))
        .count();

    if shared > 1 {
        folder.replace('-', "_")
    } else {
        language.to_owned()
    }
}

fn folder_for(code: &str, folders: &[String]) -> String {
    let tag = code.replace('_', "-");
    if folders.contains(&tag) {
        return tag;
    }

    let mut same = folders
        .iter()
        .filter(|folder| folder.split('-').next() == Some(tag.as_str()));

    match (same.next(), same.next()) {
        (Some(folder), None) => folder.clone(),
        (Some(_), Some(_)) | (None, _) => tag,
    }
}

fn entry(icu: String, note: Option<&str>) -> Json {
    let mut object = Map::new();
    object.insert("string".to_owned(), Json::String(icu));
    if let Some(note) = note {
        object.insert(
            "developer_comment".to_owned(),
            Json::String(note.to_owned()),
        );
    }

    Json::Object(object)
}

fn to_json(value: &Value, note: Option<&str>) -> Json {
    match value {
        Value::Plain(parts) => entry(icu::icu(parts), note),
        Value::Choice(Choice {
            var,
            default: _,
            variants,
        }) => Json::Object(
            variants
                .iter()
                .map(|(key, parts)| {
                    let used = format!("Used when `{var}` is `{key}`.");
                    let note = match note {
                        Some(note) => format!("{note}\n{used}"),
                        None => used,
                    };

                    (key.clone(), entry(icu::icu(parts), Some(&note)))
                })
                .collect(),
        ),
    }
}

/// The source JSON and every message that cannot go to Transifex.
///
/// # Errors
///
/// The first English file that is no valid Fluent.
fn source_json(english: &English) -> Result<(Json, Vec<String>), FileError> {
    let mut root = Map::new();
    let mut untranslatable = Vec::new();

    for (stem, messages) in english {
        let mut file = Map::new();

        for message in messages.as_ref().map_err(FileError::clone)? {
            match &message.value {
                Ok(value) => {
                    file.insert(message.id.clone(), to_json(value, message.note.as_deref()));
                }
                Err(reason) => untranslatable.push(format!("{stem}.ftl: {} {reason}", message.id)),
            }
        }

        root.insert(stem.clone(), Json::Object(file));
    }

    Ok((Json::Object(root), untranslatable))
}

/// The translations a locale has today, in the source's shape. Messages
/// still marked untranslated stay out.
///
/// # Errors
///
/// The first English or locale file that is no valid Fluent.
fn locale_json(english: &English, locale: &Files) -> anyhow::Result<Json> {
    let mut root = Map::new();

    for (stem, messages) in english {
        let Some(text) = locale.get(stem) else {
            continue;
        };

        let marked = ftl::marked(text);
        let shapes: BTreeMap<&str, &Value> = messages
            .as_ref()
            .map_err(FileError::clone)?
            .iter()
            .filter_map(|message| Some((message.id.as_str(), message.value.as_ref().ok()?)))
            .collect();

        let mut file = Map::new();

        for message in parsed(stem, text)? {
            let (Some(source), Ok(value)) = (shapes.get(message.id.as_str()), &message.value)
            else {
                continue;
            };

            if !marked.contains(&message.id) && same_shape(source, value) {
                file.insert(message.id, to_json(value, None));
            }
        }

        if !file.is_empty() {
            root.insert(stem.clone(), Json::Object(file));
        }
    }

    Ok(Json::Object(root))
}

fn same_shape(source: &Value, value: &Value) -> bool {
    match (source, value) {
        (Value::Plain(_), Value::Plain(_)) => true,
        (Value::Choice(english), Value::Choice(translated)) => english.var == translated.var,
        (Value::Plain(_), Value::Choice(_)) | (Value::Choice(_), Value::Plain(_)) => false,
    }
}

/// What `json` brings for one locale: the changed files and every
/// translation that was refused. A file that is no valid Fluent is left
/// as it is and reported, so no message is written twice.
fn import_locale(english: &English, locale: &Files, json: &Json) -> (Files, Vec<String>) {
    let mut changed = Files::new();
    let mut problems = Vec::new();

    for (stem, source) in english {
        let Some(incoming) = json.get(stem) else {
            continue;
        };

        let current = locale.get(stem).cloned().unwrap_or_default();
        let imported = source
            .as_ref()
            .map_err(FileError::clone)
            .and_then(|messages| Ok((messages, import_file(stem, messages, &current, incoming)?)));

        let (messages, (text, refused)) = match imported {
            Ok(imported) => imported,
            Err(error) => {
                problems.push(error.to_string());
                continue;
            }
        };

        problems.extend(
            refused
                .into_iter()
                .map(|line| format!("{stem}.ftl: {line}")),
        );

        if let Err(error) = screen::matches_english(stem, messages, &text) {
            problems.push(format!("{error:#}"));
            continue;
        }

        if text != current {
            changed.insert(stem.clone(), text);
        }
    }

    (changed, problems)
}

/// One locale file with `incoming` written in. Only a message whose
/// translation changed is rewritten, the rest keeps its bytes.
///
/// # Errors
///
/// The English or the locale file is no valid Fluent.
fn import_file(
    stem: &str,
    english: &[Message],
    current: &str,
    incoming: &Json,
) -> Result<(String, Vec<String>), FileError> {
    let existing: BTreeSet<String> = parsed(stem, current)?
        .into_iter()
        .map(|message| message.id)
        .collect();

    let marked = ftl::marked(current);
    let mut edits = Vec::new();
    let mut refused = Vec::new();
    let mut anchor: Option<String> = None;

    for message in english {
        let present = existing.contains(&message.id);
        let Ok(source) = &message.value else {
            continue;
        };

        match translation(source, incoming.get(&message.id)) {
            Some(Ok(value)) if value != *source => {
                let lines = ftl::render(&message.id, &value);
                let kept = !marked.contains(&message.id)
                    && ftl::message_lines(current, &message.id).as_ref() == Some(&lines);

                match (present, kept) {
                    (true, true) => {}
                    (true, false) => edits.push(Edit::Replace {
                        id: message.id.clone(),
                        lines,
                    }),
                    (false, _) => edits.push(Edit::Insert {
                        after: anchor.clone(),
                        lines,
                    }),
                }
            }
            Some(Err(reason)) => refused.push(format!("{} {reason}", message.id)),
            Some(Ok(_)) | None => {}
        }

        if present {
            anchor = Some(message.id.clone());
        }
    }

    Ok((ftl::apply(current, &edits), refused))
}

fn pretty(json: &Json) -> anyhow::Result<String> {
    let mut text = serde_json::to_string_pretty(json).context("cannot write the JSON")?;
    text.push('\n');
    Ok(text)
}
