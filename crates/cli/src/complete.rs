//! The shell hooks call the binary with `COMPLETE=<shell>`, and [`run`] answers before anything else starts.
//! A [`Source`] must be quick, never need root or the helper, and may give no names.

mod nested;
mod shell;
mod stem;
#[cfg(test)]
mod tests;
mod wanted;

use core::iter;
use std::ffi::{OsStr, OsString};
use std::panic::{self, catch_unwind};

use clap_complete::CompleteEnv;
use clap_complete::engine::{
    ArgValueCompleter, CompletionCandidate, PathCompleter, ValueCompleter as _,
};
use clap_complete::env::Shells;
use shell::{Quoting, quoted, requested_shell, unquoted};
use toolbox_plan::UnitScope;
use wanted::wanted;

const BIN: &str = "garuda-toolbox";

const VAR: &str = "COMPLETE";

/// An autoloaded zsh file runs as the function `_garuda-toolbox`. Its
/// first Tab would only register the completer, so this also answers it.
const ZSH_AUTOLOAD: &str = r#"
if [ "$funcstack[1]" = "_garuda-toolbox" ]; then
    _clap_dynamic_completer_garuda_toolbox "$@"
fi
"#;

const UNIT: Names = Names::Services(UnitScope::System, Masking::Any);

const UNMASKED: Names = Names::Services(UnitScope::System, Masking::Unmasked);

const PLACES: &[Place] = &[
    (&[], "page", Names::Pages),
    (&["apps", "list"], "category", Names::AppCategories),
    (&["services", "show"], "unit", UNIT),
    (&["services", "start"], "unit", UNMASKED),
    (&["services", "stop"], "unit", UNIT),
    (&["services", "restart"], "unit", UNMASKED),
    (&["services", "reload"], "unit", UNIT),
    (&["services", "enable"], "unit", UNMASKED),
    (&["services", "disable"], "unit", UNMASKED),
    (&["services", "mask"], "unit", UNIT),
    (
        &["services", "unmask"],
        "unit",
        Names::Services(UnitScope::System, Masking::Masked),
    ),
    (&["toggle", "show"], "id", Names::Switches),
    (&["toggle", "on"], "id", Names::Switches),
    (&["toggle", "off"], "id", Names::Switches),
    (&["apps", "install"], "id", Names::Apps),
    (&["apps", "remove"], "id", Names::InstalledApps),
    (&["kernels", "install"], "kernel", Names::Kernels),
    (&["kernels", "remove"], "kernel", Names::InstalledKernels),
    (&["kernels", "headers"], "kernel", Names::InstalledKernels),
    (&["kernels", "default"], "kernel", Names::InstalledKernels),
    (&["dkms", "build"], "kernel", Names::InstalledKernels),
    (&["maintenance", "run"], "task", Names::Tasks),
    (&["maintenance", "reset"], "entries", Names::ResetEntries),
    (&["locales", "enable"], "locale", Names::Locales),
    (&["locales", "disable"], "locale", Names::EnabledLocales),
    (&["locales", "system"], "locale", Names::EnabledLocales),
    (&["users", "add"], "groups", Names::Groups),
    (&["users", "add"], "shell", Names::Shells),
    (&["users", "edit"], "user", Names::Users),
    (&["users", "edit"], "shell", Names::Shells),
    (&["users", "edit"], "add_groups", Names::Groups),
    (&["users", "edit"], "remove_groups", Names::Groups),
    (&["users", "password"], "user", Names::Users),
    (&["users", "lock"], "user", Names::Users),
    (&["users", "unlock"], "user", Names::Users),
    (&["users", "remove"], "user", Names::Users),
    (&["groups", "remove"], "group", Names::Groups),
    (&["boot", "set"], "key", Names::BootKeys),
    (&["boot", "set"], "value", Names::BootValues),
    (&["settings", "get"], "key", Names::SettingKeys),
    (&["settings", "set"], "key", Names::SettingKeys),
    (&["settings", "set"], "value", Names::SettingValues),
    (&["configs", "show"], "key", Names::ConfigFiles),
    (&["configs", "edit"], "key", Names::ConfigFiles),
    (
        &["network", "drivers", "blacklist"],
        "module",
        Names::Drivers,
    ),
    (&["network", "drivers", "allow"], "module", Names::Drivers),
    (&["network", "drivers", "load"], "module", Names::Drivers),
    (&["network", "drivers", "unload"], "module", Names::Drivers),
    (&["packages", "install"], "packages", Names::OfferedPackages),
    (
        &["packages", "remove"],
        "packages",
        Names::InstalledPackages,
    ),
    (&["packages", "show"], "package", Names::InstalledPackages),
    (
        &["locales", "packs", "install"],
        "package",
        Names::LanguagePacks(PackState::Missing),
    ),
    (
        &["locales", "packs", "remove"],
        "package",
        Names::LanguagePacks(PackState::Installed),
    ),
    (&["guide", "show"], "page", Names::GuidePages),
    (&["setup", "apply"], "ids", Names::SetupChoices),
    (
        &["boot", "param", "remove"],
        "parameter",
        Names::KernelParameters,
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Names {
    Services(UnitScope, Masking),
    Switches,
    Apps,
    Kernels,
    /// The installed kernels, for the commands that refuse any other.
    InstalledKernels,
    Locales,
    Users,
    Groups,
    ConfigFiles,
    Tasks,
    /// The boot menu's entries, for `boot set default`.
    BootEntries,
    Drivers,
    /// The window's pages, for `--page`.
    Pages,
    AppCategories,
    /// The login shells `/etc/shells` allows.
    Shells,
    OnOff,
    LogLevels,
    BootKeys,
    BootValues,
    SettingKeys,
    SettingValues,
    /// `system` and the languages the app has texts for.
    Languages,
    /// `system` and the app's own colour schemes of dark or light mode.
    ColourSchemes(Shade),
    /// The packages the sync databases offer, as last synced.
    OfferedPackages,
    InstalledPackages,
    /// The AUR's packages, from the local copy of its package list.
    AurPackages,
    /// The language packs of the enabled locales.
    LanguagePacks(PackState),
    /// The guide built into the app, by file name without `.md`.
    GuidePages,
    SetupChoices,
    /// The kernel parameters the boot menu sets now.
    KernelParameters,
    /// The settings `maintenance reset` can put back.
    ResetEntries,
    /// The apps of the catalog that are installed.
    InstalledApps,
    EnabledLocales,
    /// The installed Plymouth themes.
    PlymouthThemes,
    /// What `settings set update-check` takes besides minutes.
    UpdateCheckWords,
    /// A picture file or `none`, found here rather than by a [`Source`].
    Pictures,
}

/// The mode of the desktop a colour scheme is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Dark,
    Light,
}

/// The units a command acts on by whether they are masked. A masked unit
/// cannot be started or enabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Masking {
    Any,
    Unmasked,
    Masked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackState {
    /// To install.
    Missing,
    /// To remove.
    Installed,
}

/// The names of a kind, as the app finds them now.
pub type Source = fn(Names) -> Vec<String>;

type Place = (&'static [&'static str], &'static str, Names);

/// Call it before anything prints, logs or checks root. `true` when the
/// process answered a completion request and ends.
///
/// # Errors
///
/// clap's error of a request it cannot answer, such as an unknown shell.
pub fn run(source: Source) -> clap::error::Result<bool> {
    let quoting = match std::env::var_os(VAR).filter(|shell| !shell.is_empty() && shell != "0") {
        Some(shell) => {
            requested_shell(&shell)?;
            Quoting::of(&shell)
        }
        None => Quoting::AsIs,
    };

    let mut args: Vec<OsString> = std::env::args_os().collect();
    if let Some(words) = args
        .iter()
        .position(|arg| arg == "--")
        .and_then(|at| args.get_mut(at + 1..))
    {
        let last = words.len().saturating_sub(1);
        nested::blank_window_values(words, cursor().unwrap_or(last));
    }

    let current = std::env::current_dir().ok();
    CompleteEnv::with_factory(move || command(source, quoting))
        .try_complete(args, current.as_deref())
}

/// The script calls the binary on the path for each Tab, so the names stay current.
///
/// # Errors
///
/// The writer's error, when the script cannot be written in full.
pub fn registration(
    shell: clap_complete::Shell,
    out: &mut dyn std::io::Write,
) -> std::io::Result<()> {
    let name = shell.to_string();
    let shells = Shells::builtins();
    let Some(completer) = shells.completer(&name) else {
        return Ok(());
    };

    completer.write_registration(VAR, BIN, BIN, BIN, out)?;
    if completer.name() == "zsh" {
        out.write_all(ZSH_AUTOLOAD.as_bytes())?;
    }

    Ok(())
}

fn command(source: Source, quoting: Quoting) -> clap::Command {
    let named = PLACES
        .iter()
        .fold(crate::command(), |command, &(path, arg, names)| {
            let completer = ArgValueCompleter::new(move |current: &OsStr| {
                candidates(source, quoting, names, current)
            });

            attach(command, path, arg, completer)
        });

    let queued =
        ArgValueCompleter::new(move |_: &OsStr| nested::queued(source, quoting, &before_cursor()));

    let help = ArgValueCompleter::new(|_: &OsStr| offered(nested::help_commands(&before_cursor())));
    let actions = ArgValueCompleter::new(|_: &OsStr| offered(nested::actions(&before_cursor())));
    let reports = ArgValueCompleter::new(|current: &OsStr| {
        offered(nested::reports(&current.to_string_lossy()))
    });

    let named = attach(named, &["queue", "add"], "change", queued);
    let named = attach(named, &["help"], "command", help);
    let named = attach(named, &[], "action", actions);
    attach(named, &["diagnostics"], "report", reports)
}

fn offered(names: Vec<String>) -> Vec<CompletionCandidate> {
    names.into_iter().map(CompletionCandidate::new).collect()
}

/// A place that does not exist leaves the command unchanged.
fn attach(
    command: clap::Command,
    path: &[&str],
    arg: &str,
    completer: ArgValueCompleter,
) -> clap::Command {
    match path.split_first() {
        None if command.get_arguments().any(|known| known.get_id() == arg) => {
            command.mut_arg(arg, |known| known.add(completer))
        }
        Some((first, rest)) if command.find_subcommand(first).is_some() => {
            command.mut_subcommand(first, |sub| attach(sub, rest, arg, completer))
        }
        None | Some(_) => command,
    }
}

fn candidates(
    source: Source,
    quoting: Quoting,
    names: Names,
    current: &OsStr,
) -> Vec<CompletionCandidate> {
    let words = typed();

    let (Some(current), Some(names)) = (current.to_str(), wanted(names, &words)) else {
        return Vec::new();
    };

    let current = match quoting {
        Quoting::Bash => unquoted(current),
        Quoting::AsIs => current.to_owned(),
    };

    let found = if names == Names::Pictures {
        pictures(&current)
    } else {
        let hook = panic::take_hook();
        panic::set_hook(Box::new(|_| {}));
        // toolbox-lint: allow(catch-unwind) The shell shows whatever a completer prints, so a panicking source quietly gives no names.
        let found = catch_unwind(|| source(names)).unwrap_or_default();
        panic::set_hook(hook);
        found
    };

    matching(found, &current)
        .into_iter()
        .map(|name| match quoting {
            Quoting::Bash => quoted(&name),
            Quoting::AsIs => name,
        })
        .map(CompletionCandidate::new)
        .collect()
}

/// `none` and the files below a full path, as `boot set background` and
/// `theme` take nothing else.
fn pictures(current: &str) -> Vec<String> {
    let files = if current.starts_with('/') {
        PathCompleter::file().complete(OsStr::new(current))
    } else {
        Vec::new()
    };

    iter::once("none".to_owned())
        .chain(
            files
                .iter()
                .map(|file| file.get_value().to_string_lossy().into_owned()),
        )
        .filter(|name| name.starts_with(current))
        .collect()
}

/// The words of the command line being completed, which the hooks pass
/// after `--`.
fn typed() -> Vec<String> {
    std::env::args_os()
        .skip_while(|word| word != "--")
        .skip(1)
        .filter_map(|word| word.into_string().ok())
        .collect()
}

/// The words up to the one being completed, which comes last. Bash and zsh
/// pass the words after the cursor too and name the cursor's word by its
/// index.
fn before_cursor() -> Vec<String> {
    let mut words = typed();

    if let Some(index) = cursor() {
        words.truncate(index.saturating_add(1));
    }

    words
}

fn cursor() -> Option<usize> {
    std::env::var("_CLAP_COMPLETE_INDEX").ok()?.parse().ok()
}

fn matching(found: Vec<String>, current: &str) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();

    found
        .into_iter()
        .filter(|name| name.starts_with(current) && seen.insert(name.clone()))
        .collect()
}
