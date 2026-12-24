use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use serde_json::Value as Json;

use super::{
    Files, folder_for, import_locale, is_locale, locale_json, parse_english, pretty, read_files,
    source_json, tx_code,
};
use crate::{ENGLISH, Failure, ImportMode, LOCALES_DIR, Mode, root, write_file, write_or_stale};

const JSON_DIR: &str = "i18n";
const JSON_PREFIX: &str = "garuda-toolbox_";
pub(super) const SOURCE_CODE: &str = "en";

fn problem(line: String) -> Failure {
    Failure::Problems(vec![line])
}

/// The locale folders of the app, sorted. Other entries of the folder are
/// skipped, one that cannot be read fails the task.
pub fn folders() -> Result<Vec<String>, Failure> {
    let unlisted = || format!("cannot list {LOCALES_DIR}");

    let mut found = Vec::new();

    for entry in fs::read_dir(root().join(LOCALES_DIR)).with_context(unlisted)? {
        let entry = entry.with_context(unlisted)?;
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
/// translations (to seed Transifex). It fails when an English message
/// cannot be exported, `--check` also when the source JSON is out of date.
pub fn i18n_export(translations: bool, mode: Mode) -> Result<String, Failure> {
    let folders = folders()?;
    let english = parse_english(&locale_files(ENGLISH)?);
    let (source, untranslatable) =
        source_json(&english).map_err(|error| problem(error.to_string()))?;

    let mut outputs = vec![(json_path(SOURCE_CODE), pretty(&source)?)];

    if translations {
        for folder in folders.iter().filter(|folder| *folder != ENGLISH) {
            let json = locale_json(&english, &locale_files(folder)?)?;
            outputs.push((json_path(&tx_code(folder, &folders)), pretty(&json)?));
        }
    }

    let mut stale = Vec::new();
    for (path, text) in &outputs {
        stale.extend(write_or_stale(path, text, mode, "i18n-export")?);
    }

    export_outcome(outputs.len(), stale, untranslatable)
}

/// A message left out of the JSON would never be translated, so it fails
/// the task like a stale file.
pub(super) fn export_outcome(
    files: usize,
    mut problems: Vec<String>,
    untranslatable: Vec<String>,
) -> Result<String, Failure> {
    problems.extend(
        untranslatable
            .into_iter()
            .map(|line| format!("not for Transifex: {line}")),
    );

    if problems.is_empty() {
        Ok(format!("{files} JSON files up to date"))
    } else {
        Err(Failure::Problems(problems))
    }
}

pub(super) fn codes_in(dir: &Path) -> Result<Vec<String>, Failure> {
    let unlisted = || format!("cannot list {}", dir.display());

    let mut found = Vec::new();

    for entry in fs::read_dir(dir).with_context(unlisted)? {
        let name = entry.with_context(unlisted)?.file_name();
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
pub fn i18n_import(mode: ImportMode) -> Result<String, Failure> {
    let folders = folders()?;
    let english = parse_english(&locale_files(ENGLISH)?);
    let mut changed_paths = Vec::new();
    let mut problems = Vec::new();

    for code in codes_in(&root().join(JSON_DIR))? {
        let folder = folder_for(&code, &folders);
        let path = json_path(&code);
        let text =
            fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;

        let json: Json = serde_json::from_str(&text)
            .map_err(|error| problem(format!("{}: {error}", path.display())))?;

        let (changed, refused) = import_locale(&english, &locale_files(&folder)?, &json);
        problems.extend(refused.into_iter().map(|line| format!("{folder}/{line}")));

        for (stem, new) in changed {
            let shown = format!("{LOCALES_DIR}/{folder}/{stem}.ftl");
            let target = root().join(&shown);

            if mode == ImportMode::Write {
                write_file(&target, new).with_context(|| format!("cannot write {shown}"))?;
            }

            changed_paths.push(shown);
        }
    }

    if mode == ImportMode::Check {
        problems.extend(changed_paths.iter().map(|path| {
            format!("{path} is behind its translations: run `cargo xtask i18n-import`")
        }));
    }

    if !problems.is_empty() {
        return Err(Failure::Problems(problems));
    }

    let mut report = format!(
        "{} {} Fluent files",
        if mode == ImportMode::Write {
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
