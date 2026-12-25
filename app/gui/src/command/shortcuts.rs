use core::cmp::Reverse;
use std::sync::LazyLock;

use egui::{Event, InputState, Key, KeyboardShortcut, Modifiers};
use toolbox_plan::VariantArray as _;

use super::UiCommand;
use crate::page::PageId;

/// Ctrl and a digit open the first nine pages, in sidebar order.
const PAGE_KEYS: [Key; 9] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
];

/// KDE's shortcut for an app's settings.
pub const CONFIGURE: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Comma);

/// The app's shortcuts never change, so the frame does not list and rank
/// them again.
static BOUND: LazyLock<Vec<(KeyboardShortcut, UiCommand)>> = LazyLock::new(|| {
    let pages = PageId::VARIANTS.iter().copied().map(UiCommand::Navigate);

    // `+` needs Shift on a US keyboard, so browsers zoom in on Ctrl+= too.
    let zoom_in = KeyboardShortcut::new(Modifiers::COMMAND, Key::Equals);
    let bound = UiCommand::ACTIONS
        .into_iter()
        .chain(pages)
        .filter_map(|command| Some((command.shortcut()?, command)))
        .chain([
            (zoom_in, UiCommand::ZoomIn),
            (CONFIGURE, UiCommand::Navigate(PageId::Settings)),
        ])
        .collect();

    ranked(bound)
});

static PAGES: LazyLock<Vec<(KeyboardShortcut, UiCommand)>> = LazyLock::new(|| {
    BOUND
        .iter()
        .filter(|(shortcut, _)| PAGE_KEYS.contains(&shortcut.logical_key))
        .copied()
        .collect()
});

/// Which dialog holds the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    /// The command palette, whose shortcut closes it.
    Palette,
    Other,
}

/// The presses of a shortcut in one frame, the strongest of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Press {
    /// Only repeats of a held key.
    Repeat,
    First,
}

impl UiCommand {
    pub fn shortcut(self) -> Option<KeyboardShortcut> {
        let key = match self {
            Self::Navigate(page) => PageId::VARIANTS
                .iter()
                .zip(PAGE_KEYS)
                .find_map(|(each, key)| (*each == page).then_some(key))?,
            Self::Apply => Key::Enter,
            Self::ToggleSidebar => Key::B,
            Self::ToggleConsole => Key::J,
            Self::OpenPalette => Key::K,
            Self::FocusSearch => Key::F,
            Self::ZoomIn => Key::Plus,
            Self::ZoomOut => Key::Minus,
            Self::ZoomReset => Key::Num0,
            Self::Help => return Some(KeyboardShortcut::new(Modifiers::NONE, Key::F1)),
            Self::ReviewChanges | Self::ClearChanges | Self::ReportBug => return None,
            Self::Quit => Key::Q,
        };

        Some(KeyboardShortcut::new(Modifiers::COMMAND, key))
    }

    /// Takes every shortcut pressed this frame out of `input`, so no
    /// widget sees it too. While a text field has the focus, the ones that
    /// edit text there leave it to the field.
    pub fn pressed(input: &mut InputState, text_focused: bool) -> Vec<Self> {
        consume(input, text_focused, &BOUND, Self::repeats)
    }

    /// The same for the pages' digits alone, while a program in the terminal
    /// owns the other keys. A terminal would send Ctrl+4 as `^\`, which ends
    /// the program with SIGQUIT.
    pub fn pressed_over_terminal(input: &mut InputState) -> Vec<Self> {
        consume(input, false, &PAGES, Self::repeats)
    }

    /// The same over an open dialog, where only Quit and the zoom work. The
    /// other shortcuts are taken too and do nothing, else they would act on
    /// what lies under the dialog, or Ctrl+Enter would press its button.
    pub fn pressed_over_dialog(
        input: &mut InputState,
        text_focused: bool,
        dialog: Dialog,
    ) -> Vec<Self> {
        let mut pressed = Self::pressed(input, text_focused);
        pressed.retain(|command| command.works_over(dialog));
        pressed
    }

    pub fn works_over(self, dialog: Dialog) -> bool {
        match self {
            Self::Quit | Self::ZoomIn | Self::ZoomOut | Self::ZoomReset => true,
            Self::OpenPalette => dialog == Dialog::Palette,
            Self::Navigate(_)
            | Self::Apply
            | Self::ToggleSidebar
            | Self::ToggleConsole
            | Self::ReviewChanges
            | Self::ClearChanges
            | Self::FocusSearch
            | Self::Help
            | Self::ReportBug => false,
        }
    }

    /// Whether the command goes on while its keys stay down. Apply held
    /// would confirm the list of removals it opened.
    const fn repeats(self) -> bool {
        matches!(self, Self::ZoomIn | Self::ZoomOut)
    }
}

/// egui counts Ctrl+Shift+S as Ctrl+S pressed too, as Shift and
/// Alt sometimes only make a key, so the shortcut with the most modifiers
/// comes first and takes the press.
pub fn ranked<C>(mut bound: Vec<(KeyboardShortcut, C)>) -> Vec<(KeyboardShortcut, C)> {
    bound.sort_by_key(|(shortcut, _)| Reverse(modifier_count(shortcut.modifiers)));
    bound
}

/// The commands of the shortcuts pressed, tried in the order of `bound`,
/// which [`ranked`] makes. The repeats of a held key are taken too, but
/// only a command that `repeats` runs from them.
pub fn consume<C>(
    input: &mut InputState,
    text_focused: bool,
    bound: &[(KeyboardShortcut, C)],
    repeats: impl Fn(C) -> bool,
) -> Vec<C>
where
    C: Copy,
{
    bound
        .iter()
        .filter(|(shortcut, _)| !(text_focused && edits_text(*shortcut)))
        .filter(|(shortcut, command)| match take(input, *shortcut) {
            Some(Press::First) => true,
            Some(Press::Repeat) => repeats(*command),
            None => false,
        })
        .map(|(_, command)| *command)
        .collect()
}

/// Takes the presses of `shortcut`, matched as egui's `consume_shortcut`
/// does, which tells no repeat from the first press.
fn take(input: &mut InputState, shortcut: KeyboardShortcut) -> Option<Press> {
    // With Shift egui reports the character the layout types for the comma's
    // key, `;` on a German keyboard, and the physical key beside it.
    let shifted_comma = shortcut.modifiers.shift && shortcut.logical_key == Key::Comma;
    let mut taken = None;

    input.events.retain(|event| {
        let Event::Key {
            key,
            physical_key,
            pressed: true,
            repeat,
            modifiers,
        } = event
        else {
            return true;
        };

        let same_key = *key == shortcut.logical_key
            || (shifted_comma && *physical_key == Some(shortcut.logical_key));

        if !same_key || !modifiers.matches_logically(shortcut.modifiers) {
            return true;
        }

        taken = taken.max(Some(if *repeat { Press::Repeat } else { Press::First }));
        false
    });

    taken
}

/// egui's keys of a text field, and undo and redo, which a field has too.
fn edits_text(shortcut: KeyboardShortcut) -> bool {
    let modifiers = shortcut.modifiers;
    shortcut.conflicts_with_text_editing()
        || ((modifiers.command || modifiers.ctrl || modifiers.mac_cmd)
            && matches!(shortcut.logical_key, Key::Z | Key::Y))
}

/// Ctrl and the command key are one modifier on Linux, which egui sets
/// both of.
fn modifier_count(modifiers: Modifiers) -> u8 {
    [
        modifiers.alt,
        modifiers.shift,
        modifiers.ctrl || modifiers.command || modifiers.mac_cmd,
    ]
    .into_iter()
    .map(u8::from)
    .sum()
}
