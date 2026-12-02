use std::ffi::OsString;
use std::path::PathBuf;

use super::Paths;

fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();

    move |key| {
        pairs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| OsString::from(value))
    }
}

#[test]
fn the_home_is_the_named_one_else_root() {
    let named = Paths::from_env(env(&[("HOME", "/home/ada")]));
    let unnamed = Paths::from_env(env(&[]));

    assert_eq!(named.home(), PathBuf::from("/home/ada"));
    assert_eq!(unnamed.home(), PathBuf::from("/root"));
}

#[test]
fn xdg_variables_win_over_home() {
    let paths = Paths::from_env(env(&[
        ("HOME", "/home/ada"),
        ("XDG_CONFIG_HOME", "/cfg"),
        ("XDG_STATE_HOME", "/state"),
        ("XDG_CACHE_HOME", "/cache"),
    ]));

    assert_eq!(
        paths.settings_file(),
        PathBuf::from("/cfg/garuda-toolbox/settings.toml")
    );
    assert_eq!(paths.state_dir(), PathBuf::from("/state/garuda-toolbox"));
    assert_eq!(
        paths.cache_dir(),
        Some(PathBuf::from("/cache/garuda-toolbox"))
    );
    assert_eq!(paths.aur_dir(), PathBuf::from("/cache/garuda-toolbox/aur"));
    assert_eq!(paths.autostart_dir(), PathBuf::from("/cfg/autostart"));
}

#[test]
fn home_gives_the_xdg_defaults() {
    let paths = Paths::from_env(env(&[("HOME", "/home/ada")]));

    assert_eq!(
        paths.settings_file(),
        PathBuf::from("/home/ada/.config/garuda-toolbox/settings.toml")
    );
    assert_eq!(
        paths.state_dir(),
        PathBuf::from("/home/ada/.local/state/garuda-toolbox")
    );
    assert_eq!(
        paths.cache_dir(),
        Some(PathBuf::from("/home/ada/.cache/garuda-toolbox"))
    );
}

#[test]
fn relative_xdg_values_are_ignored_as_the_spec_says() {
    let paths = Paths::from_env(env(&[("HOME", "/home/ada"), ("XDG_CONFIG_HOME", "cfg")]));

    assert_eq!(
        paths.autostart_dir(),
        PathBuf::from("/home/ada/.config/autostart")
    );
}

#[test]
fn state_files_live_below_the_state_dir() {
    let paths = Paths::from_env(env(&[("HOME", "/home/ada")]));

    assert_eq!(
        paths.staged_changes_file(),
        Some(PathBuf::from(
            "/home/ada/.local/state/garuda-toolbox/changes.json"
        ))
    );
    assert_eq!(
        paths.window_state_file(),
        Some(PathBuf::from(
            "/home/ada/.local/state/garuda-toolbox/state.json"
        ))
    );
    assert_eq!(
        paths.crash_file(),
        PathBuf::from("/home/ada/.local/state/garuda-toolbox/crash.log")
    );
}

#[test]
fn relative_folders_and_a_missing_home_fall_back() {
    let paths = Paths::from_env(env(&[
        ("HOME", "/home/ada"),
        ("XDG_STATE_HOME", "relative"),
    ]));

    assert_eq!(
        paths.state_dir(),
        PathBuf::from("/home/ada/.local/state/garuda-toolbox")
    );

    let rootless = Paths::from_env(env(&[]));

    assert_eq!(
        rootless.state_dir(),
        PathBuf::from("/root/.local/state/garuda-toolbox")
    );
}

#[test]
fn the_process_paths_name_the_app() {
    let paths = Paths::from_process();

    assert!(
        paths
            .settings_file()
            .ends_with("garuda-toolbox/settings.toml")
    );
    assert!(paths.crash_file().ends_with("garuda-toolbox/crash.log"));
}

#[test]
fn the_own_state_folder_needs_a_home_or_a_state_home() {
    let homed = Paths::from_env(env(&[("HOME", "/home/ada")]));
    let stated = Paths::from_env(env(&[("XDG_STATE_HOME", "/state")]));
    let relative = Paths::from_env(env(&[("XDG_STATE_HOME", "state")]));

    assert_eq!(
        homed.own_state_dir(),
        Some(PathBuf::from("/home/ada/.local/state/garuda-toolbox"))
    );
    assert_eq!(
        stated.own_state_dir(),
        Some(PathBuf::from("/state/garuda-toolbox"))
    );
    assert_eq!(relative.own_state_dir(), None);
    assert_eq!(Paths::from_env(env(&[])).own_state_dir(), None);
}

/// A relative home would put the app's files below whatever folder the
/// app was started in.
#[test]
fn a_relative_home_counts_as_none() {
    let paths = Paths::from_env(env(&[("HOME", "home/ada")]));

    assert_eq!(paths.home(), PathBuf::from("/root"));
    assert_eq!(paths.own_state_dir(), None);
    assert_eq!(paths.own_home(), None);
    assert_eq!(paths.staged_changes_file(), None);
    assert_eq!(paths.window_state_file(), None);
    assert_eq!(paths.cache_dir(), None);
}

#[test]
fn a_cache_folder_counts_as_own_only_when_named() {
    let cached = Paths::from_env(env(&[("XDG_CACHE_HOME", "/cache")]));

    assert_eq!(
        cached.cache_dir(),
        Some(PathBuf::from("/cache/garuda-toolbox"))
    );
    assert_eq!(
        Paths::from_env(env(&[("XDG_CACHE_HOME", "cache")])).cache_dir(),
        None
    );
    assert_eq!(Paths::from_env(env(&[])).cache_dir(), None);
}

#[test]
fn the_own_home_is_only_a_named_absolute_one() {
    let named = Paths::from_env(env(&[("HOME", "/home/ada")]));

    assert_eq!(named.own_home(), Some(PathBuf::from("/home/ada").as_path()));
    assert_eq!(Paths::from_env(env(&[])).own_home(), None);
}

#[test]
fn data_and_config_homes_follow_the_spec() {
    let homed = Paths::from_env(env(&[("HOME", "/home/ada")]));
    let named = Paths::from_env(env(&[
        ("HOME", "/home/ada"),
        ("XDG_DATA_HOME", "/data"),
        ("XDG_CONFIG_HOME", "/cfg"),
    ]));

    assert_eq!(homed.data_home(), PathBuf::from("/home/ada/.local/share"));
    assert_eq!(homed.config_home(), PathBuf::from("/home/ada/.config"));
    assert_eq!(named.data_home(), PathBuf::from("/data"));
    assert_eq!(named.config_home(), PathBuf::from("/cfg"));
}

#[test]
fn search_folders_keep_their_order_and_drop_relative_ones() {
    let paths = Paths::from_env(env(&[
        ("XDG_DATA_DIRS", "/opt/share:relative:/usr/share"),
        ("XDG_CONFIG_DIRS", "/etc/xdg/ada:/etc/xdg"),
    ]));

    assert_eq!(
        paths.data_dirs(),
        [PathBuf::from("/opt/share"), PathBuf::from("/usr/share")]
    );
    assert_eq!(
        paths.config_dirs(),
        [PathBuf::from("/etc/xdg/ada"), PathBuf::from("/etc/xdg")]
    );
}

#[test]
fn without_search_folders_the_spec_defaults_hold() {
    let unset = Paths::from_env(env(&[]));
    let only_relative =
        Paths::from_env(env(&[("XDG_DATA_DIRS", "share"), ("XDG_CONFIG_DIRS", "")]));

    for paths in [unset, only_relative] {
        assert_eq!(
            paths.data_dirs(),
            [
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share")
            ]
        );
        assert_eq!(paths.config_dirs(), [PathBuf::from("/etc/xdg")]);
    }
}
