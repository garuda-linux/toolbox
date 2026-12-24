//! The name rules of the Boot options page. Every value but the Plymouth theme
//! lands inside a double quoted string of `/etc/default/grub`, which a shell
//! reads as root, so none may hold a character that ends the quotes or starts
//! an expansion there. The Plymouth theme is an argument of a program.

#[cfg(test)]
mod tests;

use super::rules::{check_characters, check_shape, check_word};
use super::{Name, NameKind, Reason, Rule};
use crate::PackageName;
use crate::component::has_plain_components;

const SHELL_ACTIVE: &str = "\"\\$`";

/// `/etc/grub.d/00_header` expands the theme and the background unquoted,
/// so a path holds letters, digits and only these marks: anything else
/// could split it or add a command to `grub.cfg`.
const PATH_MARKS: &str = "_.-/+@,=:";

/// The other characters real kernel parameters use beside letters and
/// digits (`root=UUID=…`, `video=1920x1080@60`, `acpi_osi=!`, `ip=[::1]`).
const PARAMETER_MARKS: &str = "_-.,:=/@+%!~^[]";

/// Parameters that open a root shell at boot or switch a security layer
/// off. One ending in `=` matches every value, one with a value only that
/// value, a bare one itself with or without a value. The name is compared
/// with `_` read as `-`, the value never.
const RISKY_PARAMETERS: [&str; 19] = [
    "init=",
    "rd.break",
    "rdinit=",
    "rd.shell",
    "rd.emergency",
    "rd.rescue",
    "rd.systemd.unit=",
    "rescue",
    "single",
    "emergency",
    "s",
    "S",
    "1",
    "systemd.unit=",
    "systemd.debug-shell",
    "lockdown=",
    "module.sig_enforce",
    "selinux=0",
    "apparmor=0",
];

const PICTURE_TYPES: [&str; 4] = [".png", ".jpg", ".jpeg", ".tga"];

/// A GRUB theme is a folder, chosen by its description file.
const THEME_TYPES: [&str; 1] = [".txt"];

/// The kinds of entry GRUB's `10_linux` writes for each kernel.
const KERNEL_ENTRY_KINDS: [&str; 3] = ["advanced", "fallback", "recovery"];

const MAX_PATH_CHARS: usize = 1024;
const MAX_KERNEL_PARAMETER_CHARS: usize = 255;
const MAX_PLYMOUTH_THEME_CHARS: usize = 64;
const MAX_MENU_ENTRY_CHARS: usize = 512;

pub type KernelParameter = Name<KernelParameterRule>;
/// A folder name below `/usr/share/plymouth/themes`.
pub type PlymouthTheme = Name<PlymouthThemeRule>;
/// What `GRUB_DEFAULT` names: a menu entry's id or title, with `>`
/// between a submenu and its entry.
pub type MenuEntryId = Name<MenuEntryRule>;
/// The picture behind the GRUB menu, as an absolute path.
pub type GrubPicture = Name<GrubPictureRule>;
/// The `theme.txt` of a GRUB theme, as an absolute path.
pub type GrubThemeFile = Name<GrubThemeRule>;

#[derive(Debug)]
pub struct KernelParameterRule;
#[derive(Debug)]
pub struct PlymouthThemeRule;
#[derive(Debug)]
pub struct MenuEntryRule;
#[derive(Debug)]
pub struct GrubPictureRule;
#[derive(Debug)]
pub struct GrubThemeRule;

impl KernelParameter {
    /// One of [`RISKY_PARAMETERS`], which the page adds only after a
    /// confirm.
    pub fn is_risky(&self) -> bool {
        let (name, value) = match self.as_str().split_once('=') {
            Some((name, value)) => (fold_name(name), Some(value)),
            None => (fold_name(self.as_str()), None),
        };

        RISKY_PARAMETERS
            .iter()
            .any(|risky| match risky.split_once('=') {
                Some((risky_name, "")) => value.is_some() && name == fold_name(risky_name),
                Some((risky_name, risky_value)) => {
                    name == fold_name(risky_name) && value == Some(risky_value)
                }
                None => name == fold_name(risky),
            })
    }
}

impl MenuEntryId {
    /// Whether the entry leaves the menu with `kernel`: `10_linux` gives a
    /// kernel's own entries the id `gnulinux-<kernel>-<kind>-<device>`. The
    /// top-level entry `gnulinux-simple-<device>` stays and starts the next
    /// kernel.
    pub fn goes_with(&self, kernel: &PackageName) -> bool {
        self.as_str()
            .rsplit('>')
            .next()
            .and_then(|own| own.strip_prefix("gnulinux-"))
            .and_then(|own| own.strip_prefix(kernel.as_str()))
            .and_then(|own| own.strip_prefix('-'))
            .and_then(|own| own.split_once('-'))
            .is_some_and(|(kind, _device)| KERNEL_ENTRY_KINDS.contains(&kind))
    }
}

/// A word with a leading `-` reads as an option to a tool that takes the
/// line apart, and `--` hands the rest of the line to init.
impl Rule for KernelParameterRule {
    const KIND: NameKind = NameKind::KernelParameter;

    fn check(value: &str) -> Result<(), Reason> {
        let allowed = |character: char| {
            character.is_ascii_alphanumeric() || PARAMETER_MARKS.contains(character)
        };

        check_shape(value, MAX_KERNEL_PARAMETER_CHARS, |first| {
            allowed(first) && !"-=".contains(first)
        })?;
        check_characters(value, allowed)
    }
}

/// `plymouth-set-default-theme` knows no `--`, so the first character
/// keeps the name from being an option.
impl Rule for PlymouthThemeRule {
    const KIND: NameKind = NameKind::PlymouthTheme;

    fn check(value: &str) -> Result<(), Reason> {
        check_shape(value, MAX_PLYMOUTH_THEME_CHARS, |first| {
            first.is_ascii_alphanumeric()
        })?;
        check_word(value)
    }
}

/// Titles hold blanks (grub-btrfs even starts with them), commas and brackets,
/// so this is a deny list: no hidden character and nothing a shell acts on
/// inside double quotes. No `-` at the start, so an id never reads as an
/// option.
impl Rule for MenuEntryRule {
    const KIND: NameKind = NameKind::MenuEntry;

    fn check(value: &str) -> Result<(), Reason> {
        check_shape(value, MAX_MENU_ENTRY_CHARS, |first| first != '-')?;
        check_quotable(value)?;
        check_characters(value, |character| !toolbox_text::is_hidden(character))
    }
}

impl Rule for GrubPictureRule {
    const KIND: NameKind = NameKind::GrubPicture;

    fn check(value: &str) -> Result<(), Reason> {
        check_file(value, &PICTURE_TYPES)
    }
}

impl Rule for GrubThemeRule {
    const KIND: NameKind = NameKind::GrubTheme;

    fn check(value: &str) -> Result<(), Reason> {
        check_file(value, &THEME_TYPES)
    }
}

fn check_quotable(value: &str) -> Result<(), Reason> {
    check_characters(value, |character| {
        !character.is_control() && !SHELL_ACTIVE.contains(character)
    })
}

/// A path that also survives the unquoted expansion in `/etc/grub.d`.
fn check_path(value: &str) -> Result<(), Reason> {
    check_characters(value, |character| {
        character.is_ascii_alphanumeric() || PATH_MARKS.contains(character)
    })
}

/// An absolute path without `.`, `..` or empty components whose name ends
/// in one of `types`, whatever the case.
fn check_file(value: &str, types: &[&str]) -> Result<(), Reason> {
    check_shape(value, MAX_PATH_CHARS, |first| first == '/')?;
    check_path(value)?;

    let plain = value.strip_prefix('/').is_some_and(has_plain_components);

    if !plain {
        return Err(Reason::InvalidComponent);
    }

    let name = value.to_lowercase();

    if types.iter().any(|suffix| name.ends_with(suffix)) {
        Ok(())
    } else {
        Err(Reason::WrongFileType)
    }
}

/// The kernel and systemd take `_` and `-` alike in a parameter name, so
/// `systemd.debug_shell` is `systemd.debug-shell`.
fn fold_name(name: &str) -> String {
    name.replace('_', "-")
}
