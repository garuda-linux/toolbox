use std::path::{Path, PathBuf};
use std::{fs, io};

use serde_json::Value as Json;

use super::{
    Files, folder_for, import_locale, is_locale, locale_json, parse_english, pretty, read_files,
    source_json, tx_code,
};
use crate::{ENGLISH, Failure, LOCALES_DIR, Mode, root, write_file};
const JSON_DIR: &str = "i18n";
const JSON_PREFIX: &str = "garuda-toolbox_";
pub(super) const SOURCE_CODE: &str = "en";

fn problem(line: String) -> Failure {
    Failure::Problems(vec![line])
}

/// The locale folders of the app, sorted. Other entries of the folder are
/// skipped, one that cannot be read fails the task.
pub fn folders() -> Result<Vec<String>, Failure> {
    let unreadable = |error: io::Error| problem(format!("{LOCALES_DIR}: {error}"));
    let mut found = Vec::new();

    for entry in fs::read_dir(root().join(LOCALES_DIR)).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        if let Some(name) = entry.file_name().to_str()
            && is_locale(name)
            && entry.path().is_dir()
        {
            found.push(name.to_owned());
        }
    }

    found.sort();
    Ok(found)
}

fn locale_files(folder: &str) -> Result<Files, Failure> {
    Ok(read_files(&root().join(LOCALES_DIR).join(folder))?)
}

pub(super) fn json_path(code: &str) -> PathBuf {
    root()
        .join(JSON_DIR)
        .join(format!("{JSON_PREFIX}{code}.json"))
}

/// `cargo xtask i18n-export [--translations] [--check]`: writes the
/// source JSON, with `--translations` also each locale's current
/// translations (to seed Transifex). `--check` fails when the source
/// JSON is out of date.
pub fn i18n_export(translations: bool, mode: Mode) -> Result<String, Failure> {
    let folders = folders()?;
    let english = parse_english(&locale_files(ENGLISH)?);
    let (source, untranslatable) = source_json(&english).map_err(problem)?;
    let mut outputs = vec![(json_path(SOURCE_CODE), pretty(&source))];

    if translations {
        for folder in folders.iter().filter(|folder| *folder != ENGLISH) {
            let json = locale_json(&english, &locale_files(folder)?)?;
            outputs.push((json_path(&tx_code(folder, &folders)), pretty(&json)));
        }
    }

    let mut stale = Vec::new();
    for (path, text) in &outputs {
        if fs::read_to_string(path).ok().as_deref() == Some(text.as_str()) {
            continue;
        }

        match mode {
            Mode::Check => stale.push(format!(
                "{} is out of date: run `cargo xtask i18n-export`",
                path.display()
            )),
            Mode::Write => {
                write_file(path, text)
                    .map_err(|error| problem(format!("{}: {error}", path.display())))?;
            }
            Mode::DryRun => {}
        }
    }

    if !stale.is_empty() {
        return Err(Failure::Problems(stale));
    }

    let mut report = format!("{} JSON files up to date", outputs.len());
    for line in untranslatable {
        report.push_str("\nnot for Transifex: ");
        report.push_str(&line);
    }

    Ok(report)
}

fn codes() -> Result<Vec<String>, Failure> {
    codes_in(&root().join(JSON_DIR))
}

pub(super) fn codes_in(dir: &Path) -> Result<Vec<String>, Failure> {
    let unreadable = |error: io::Error| problem(format!("{}: {error}", dir.display()));
    let mut found = Vec::new();

    for entry in fs::read_dir(dir).map_err(unreadable)? {
        let name = entry.map_err(unreadable)?.file_name();
        let code = name
            .to_str()
            .and_then(|name| name.strip_prefix(JSON_PREFIX)?.strip_suffix(".json"));

        if let Some(code) = code
            && code != SOURCE_CODE
            && is_locale(&code.replace('_', "-"))
        {
            found.push(code.to_owned());
        }
    }

    found.sort();
    Ok(found)
}

/// `cargo xtask i18n-import [--check] [--dry-run]`: writes the
/// translations of every `i18n/garuda-toolbox_<code>.json` into its
/// locale's Fluent files. English is never touched. Refused translations
/// fail the task after the others are written.
pub fn i18n_import(mode: Mode) -> Result<String, Failure> {
    let folders = folders()?;
    let english = parse_english(&locale_files(ENGLISH)?);
    let mut changed_paths = Vec::new();
    let mut problems = Vec::new();

    for code in codes()? {
        let folder = folder_for(&code, &folders);
        let path = json_path(&code);
        let text = fs::read_to_string(&path)
            .map_err(|error| problem(format!("{}: {error}", path.display())))?;

        let json: Json = serde_json::from_str(&text)
            .map_err(|error| problem(format!("{}: {error}", path.display())))?;

        let (changed, refused) = import_locale(&english, &locale_files(&folder)?, &json);
        problems.extend(refused.into_iter().map(|line| format!("{folder}/{line}")));

        for (stem, new) in changed {
            let shown = format!("{LOCALES_DIR}/{folder}/{stem}.ftl");
            let target = root().join(&shown);

            if mode == Mode::Write {
                write_file(&target, new).map_err(|error| problem(format!("{shown}: {error}")))?;
            }

            changed_paths.push(shown);
        }
    }

    if mode == Mode::Check {
        problems.extend(changed_paths.iter().map(|path| {
            format!("{path} is behind its translations: run `cargo xtask i18n-import`")
        }));
    }

    if !problems.is_empty() {
        return Err(Failure::Problems(problems));
    }

    let mut report = format!(
        "{} {} Fluent files",
        if mode == Mode::Write {
            "changed"
        } else {
            "would change"
        },
        changed_paths.len()
    );

    for path in changed_paths {
        report.push_str("\n  ");
        report.push_str(&path);
    }

    Ok(report)
}
