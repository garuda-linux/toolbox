//! `settings set`: a value checked, then planned, switched or saved.

use std::path::Path;

use toolbox_catalog::{CatalogError, ColourSchemeCatalog};
use toolbox_cli::Exit;
use toolbox_cli::args::{SettingKey, SettingSet};
use toolbox_config::{Autostart, SettingChange, Settings, SettingsError};
use toolbox_plan::Area;

use super::{SettingError, Wanted, change, value};
use crate::apply::Branch;
use crate::out::{Out, unavailable};

pub(super) fn set(
    args: &SettingSet,
    file: &Path,
    autostart: &Autostart,
    schemes: &Result<ColourSchemeCatalog, CatalogError>,
    out: &mut Out<'_>,
) -> Exit {
    let wanted = match change(args.key, &args.value, schemes) {
        Ok(wanted) => wanted,
        Err(error @ SettingError::NoSchemes(_)) => return unavailable(&error.to_string(), out),
        Err(error) => {
            crate::say_error(out, &error.to_string());

            return Exit::Usage;
        }
    };

    let kept = wanted.text(args.key);
    let loaded = Settings::load(file);
    let problem = loaded.problem.filter(|_| matches!(wanted, Wanted::File(_)));

    if problem.is_none() && value(&loaded.settings, args.key, autostart.is_enabled()) == kept {
        writeln!(
            out,
            "Nothing to do: {} is {kept} already.",
            args.key.into_str()
        );

        return Exit::Success;
    }
    if args.dry_run {
        return match problem {
            Some(problem) => not_saved(&problem, out),
            None => planned(args.key, &kept, out),
        };
    }

    let switched = match wanted {
        Wanted::File(change) => return set_in_file(file, &change, out),
        Wanted::Login(true) => autostart.enable(),
        Wanted::Login(false) => autostart.disable(),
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

/// What `set` would change, `kept` as `settings get` would print it.
fn planned(key: SettingKey, kept: &str, out: &mut Out<'_>) -> Exit {
    let glyphs = crate::apply::glyphs(out.settings().glyphs, true);
    let paint = out.paint().glyphs(glyphs);
    let step = Branch {
        label: "Change a setting of the toolbox",
        area: Area::ConfigFiles,
        lines: vec![format!("set {} to {kept}", key.into_str())],
    };

    let plan = crate::apply::tree_of(paint, &[step]);
    let hint = paint.hint(crate::apply::DRY_RUN_HINT);
    writeln!(out, "{plan}\n{hint}");
    Exit::Success
}

/// Makes `change` alone in the file at `path`, so what the window wrote
/// meanwhile stays. A file that cannot be understood, even one value of
/// it, is refused, as a save would drop what it cannot read.
fn set_in_file(path: &Path, change: &SettingChange, out: &mut Out<'_>) -> Exit {
    let saved = match Settings::load(path).problem {
        Some(problem) => Err(problem),
        None => Settings::update(path, |settings| change.apply(settings)),
    };

    saved.map_or_else(|problem| not_saved(&problem, out), |()| Exit::Success)
}

/// Why the settings were not saved, the same for `set` and its dry run.
fn not_saved(problem: &SettingsError, out: &mut Out<'_>) -> Exit {
    if let SettingsError::Parse { path: file, error } = problem {
        let text = format!(
            "the settings were not saved: cannot understand {}\nfix the file, or remove it to start from the defaults",
            file.display()
        );

        crate::out::failure(out, &text, Some(&error.to_string()));
    } else {
        crate::say_error(out, &format!("the settings were not saved: {problem}"));
    }

    Exit::Failure
}
