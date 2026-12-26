//! A new kind without a line here fails the test and a new page without an arm
//! does not compile, so the command line keeps up with the window.

mod tests;

use strum::VariantArray as _;
use toolbox_services::page::PageId;

pub const COMMANDS: &[(&str, &[&str])] = &[
    ("account-locks", &["users", "lock", "guest"]),
    ("aur-packages", &["packages", "install", "--aur", "yay-bin"]),
    (
        "config-merges",
        &["merges", "resolve", "/etc/pacman.conf.pacnew", "--take-new"],
    ),
    ("dkms-modules", &["dkms", "build"]),
    ("dns", &["tweaks", "dns", "cloudflare"]),
    (
        "full-names",
        &["users", "edit", "hopper", "--full-name", "Grace Hopper"],
    ),
    (
        "garuda-update-flags",
        &["tweaks", "update-flag", "skip-mirrorlist", "on"],
    ),
    ("grub-settings", &["boot", "set", "timeout", "3"]),
    ("loader-settings", &["boot", "set", "editor", "off"]),
    ("sdboot-kernel", &["boot", "param", "add", "nowatchdog"]),
    (
        "groups",
        &["users", "edit", "hopper", "--add-group", "wheel"],
    ),
    (
        "home-folders",
        &["users", "edit", "hopper", "--home", "/home/lovelace"],
    ),
    ("locales", &["locales", "enable", "de_DE.UTF-8"]),
    (
        "login-shells",
        &["users", "edit", "hopper", "--shell", "/usr/bin/fish"],
    ),
    (
        "module-blacklist",
        &["network", "drivers", "blacklist", "r8169"],
    ),
    ("new-groups", &["groups", "add", "family"]),
    ("operations", &["maintenance", "run", "clean-package-cache"]),
    ("packages", &["apps", "install", "firefox"]),
    ("plymouth-theme", &["boot", "set", "plymouth", "bgrt"]),
    ("removed-groups", &["groups", "remove", "media"]),
    ("removed-users", &["users", "remove", "guest"]),
    ("system-locale", &["locales", "system", "de_DE.UTF-8"]),
    ("unit-masks", &["services", "mask", "cups.service"]),
    ("units", &["services", "enable", "sshd.service"]),
    ("user-configs", &["toggle", "on", "kde-borderless-maximize"]),
    (
        "user-unit-masks",
        &["services", "mask", "foo.service", "--user"],
    ),
    (
        "user-units",
        &["services", "enable", "foo.service", "--user"],
    ),
    ("hblock", &["tweaks", "hblock", "on"]),
    ("wifi-backend", &["tweaks", "wifi-backend", "iwd"]),
];

/// The commands of what a page's clicks run at once, without the queue. What
/// can also wait in it, such as an operation of Maintenance, is in
/// [`COMMANDS`]. A desktop program that a click starts has none.
pub enum AtOnce {
    Commands(&'static [&'static [&'static str]]),
    Nothing { why: &'static str },
}

pub const fn at_once(page: PageId) -> AtOnce {
    match page {
        // The restart is left out: `systemctl reboot` is its command.
        PageId::Home => AtOnce::Commands(&[
            &["update", "--aur"],
            &["maintenance", "run", "health-check"],
            &["maintenance", "run", "health-fix"],
            &["maintenance", "run", "chroot"],
        ]),
        PageId::Setup => AtOnce::Commands(&[&["setup", "apply", "firefox", "steam"]]),
        PageId::Packages => AtOnce::Commands(&[&["update", "--aur"]]),
        PageId::Services => AtOnce::Commands(&[&["services", "restart", "sshd.service"]]),
        PageId::Users => AtOnce::Commands(&[
            &["users", "add", "grace", "--password-stdin"],
            &["users", "password", "hopper"],
        ]),
        PageId::Configs => AtOnce::Commands(&[&["configs", "edit", "pacman-config"]]),
        PageId::Network => AtOnce::Commands(&[
            &["network", "radio", "wifi", "off"],
            &["network", "public-address"],
            &["network", "drivers", "load", "mt76_usb"],
            &["network", "drivers", "unload", "r8169"],
            &["network", "ping", "garudalinux.org"],
            &["network", "traceroute", "garudalinux.org"],
        ]),
        PageId::Maintenance => AtOnce::Commands(&[
            &["maintenance", "run", "rank-mirrors"],
            &["maintenance", "run", "health-check"],
            &["maintenance", "run", "health-fix"],
            &["maintenance", "run", "remote-fix"],
            &["maintenance", "run", "remote-keyring"],
            &["maintenance", "run", "remote-full-fix"],
            &["maintenance", "run", "remote-reset-audio"],
            &["maintenance", "run", "remote-reset-snapper"],
            &["maintenance", "run", "remote-reinstall"],
            &["maintenance", "reset", "fish"],
        ]),
        PageId::BootRepair => AtOnce::Commands(&[
            &["bootrepair", "regenerate", "/dev/sda2"],
            &["bootrepair", "reinstall", "/dev/sda2"],
        ]),
        PageId::Diagnostics => AtOnce::Commands(&[&["diagnostics", "inxi", "--upload"]]),
        PageId::Settings => AtOnce::Commands(&[&["settings", "set", "copy-reports", "off"]]),
        PageId::Components
        | PageId::Gaming
        | PageId::Discover
        | PageId::SystemSettings
        | PageId::Kernels
        | PageId::Locales
        | PageId::Boot => AtOnce::Nothing {
            why: "every change of the page goes through the queue, as `COMMANDS` lists",
        },
        PageId::Guide => AtOnce::Nothing {
            why: "the page only shows the guide, as `guide show` does",
        },
        PageId::About => AtOnce::Nothing {
            why: "the page only opens addresses in the browser",
        },
    }
}

pub fn every_at_once() -> impl Iterator<Item = &'static [&'static str]> {
    PageId::VARIANTS
        .iter()
        .flat_map(|page| match at_once(*page) {
            AtOnce::Commands(commands) => commands,
            AtOnce::Nothing { why: _ } => &[],
        })
        .copied()
}
