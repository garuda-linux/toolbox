//! The change commands `queue add` takes, for the completion. Whether a
//! typed change can wait is decided where it is queued, and a test there
//! holds this list against it.

/// The words of each command up to its arguments.
pub const COMMANDS: &[&[&str]] = &[
    &["toggle", "on"],
    &["toggle", "off"],
    &["apps", "install"],
    &["apps", "remove"],
    &["packages", "install"],
    &["packages", "remove"],
    &["services", "enable"],
    &["services", "disable"],
    &["services", "mask"],
    &["services", "unmask"],
    &["kernels", "install"],
    &["kernels", "remove"],
    &["kernels", "headers"],
    &["kernels", "default"],
    &["maintenance", "run"],
    &["dkms", "build"],
    &["locales", "enable"],
    &["locales", "disable"],
    &["locales", "system"],
    &["locales", "packs", "install"],
    &["locales", "packs", "remove"],
    &["users", "edit"],
    &["users", "lock"],
    &["users", "unlock"],
    &["users", "remove"],
    &["groups", "add"],
    &["groups", "remove"],
    &["boot", "set"],
    &["boot", "param", "add"],
    &["boot", "param", "remove"],
    &["network", "drivers", "blacklist"],
    &["network", "drivers", "allow"],
    &["tweaks", "dns"],
    &["tweaks", "wifi-backend"],
    &["tweaks", "hblock"],
    &["tweaks", "update-flag"],
    &["merges", "resolve"],
];

/// Whether `path` leads to one of the [`COMMANDS`] or is one.
pub(crate) fn leads_to_one(path: &[&str]) -> bool {
    COMMANDS.iter().any(|command| command.starts_with(path))
}
