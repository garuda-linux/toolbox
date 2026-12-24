//! Labels are the accessible names Orca reads, so a step finds a control
//! the way a user of a screen reader does.

use egui::accesskit::Role;
use egui::{Key, Modifiers};

#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use = "a step does nothing until a suite runs it"]
pub enum Step {
    Wait {
        role: Option<Role>,
        label: &'static str,
    },
    WaitContaining(&'static str),
    /// For what differs between machines, such as a page that needs a program one of them lacks.
    WaitEither(&'static str, &'static str),
    WaitGone(&'static str),
    Click {
        role: Option<Role>,
        label: &'static str,
    },
    Text(&'static str),
    Key {
        modifiers: Modifiers,
        key: Key,
    },
    Disabled {
        role: Option<Role>,
        label: &'static str,
    },
    Shot(&'static str),
    /// Clicks the global menu's item of that label over the session bus.
    /// `takes: false` expects no enabled item of it.
    MenuClick {
        label: &'static str,
        takes: bool,
    },
    /// Lets go of the queue the suite held from the start, as the end of
    /// `queue apply` in a terminal does.
    ReleaseQueue,
}

impl Step {
    pub const fn wait(label: &'static str) -> Self {
        Self::Wait { role: None, label }
    }

    pub const fn click(label: &'static str) -> Self {
        Self::Click { role: None, label }
    }

    pub const fn tab(label: &'static str) -> Self {
        Self::Click {
            role: Some(Role::Tab),
            label,
        }
    }

    pub const fn press(key: Key) -> Self {
        Self::Key {
            modifiers: Modifiers::NONE,
            key,
        }
    }

    pub const fn click_checkbox(label: &'static str) -> Self {
        Self::Click {
            role: Some(Role::CheckBox),
            label,
        }
    }

    pub const fn button(label: &'static str) -> Self {
        Self::Click {
            role: Some(Role::Button),
            label,
        }
    }

    pub const fn disabled_button(label: &'static str) -> Self {
        Self::Disabled {
            role: Some(Role::Button),
            label,
        }
    }

    pub const fn radio(label: &'static str) -> Self {
        Self::Click {
            role: Some(Role::RadioButton),
            label,
        }
    }

    pub const fn combo(label: &'static str) -> Self {
        Self::Click {
            role: Some(Role::ComboBox),
            label,
        }
    }

    pub const fn row(label: &'static str) -> Self {
        Self::Click {
            role: Some(Role::ListItem),
            label,
        }
    }

    pub const fn field(label: &'static str) -> Self {
        Self::Click {
            role: Some(Role::TextInput),
            label,
        }
    }

    pub const fn type_into(field: &'static str, text: &'static str) -> [Self; 2] {
        [Self::field(field), Self::Text(text)]
    }

    pub const fn menu_click(label: &'static str) -> Self {
        Self::MenuClick { label, takes: true }
    }

    pub const fn menu_refuses(label: &'static str) -> Self {
        Self::MenuClick {
            label,
            takes: false,
        }
    }

    pub const fn shortcut(key: Key) -> Self {
        Self::Key {
            modifiers: Modifiers::COMMAND,
            key,
        }
    }
}
