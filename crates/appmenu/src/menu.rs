//! What the global menu shows, as plain values the app builds from its
//! state.

#[cfg(test)]
mod tests;

/// The menus of the bar, left to right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu<A> {
    pub menus: Vec<Submenu<A>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Submenu<A> {
    pub label: String,
    pub entries: Vec<Entry<A>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry<A> {
    Item(Item<A>),
    Separator,
}

/// A line of a menu. A click hands `action` back to the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item<A> {
    pub action: A,
    pub label: String,
    pub enabled: bool,
    pub toggle: Toggle,
    pub shortcut: Option<Shortcut>,
}

/// The names are dbusmenu's `toggle-type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr)]
#[strum(serialize_all = "lowercase")]
pub enum Toggle {
    None,
    #[strum(serialize = "checkmark")]
    Check(bool),
    Radio(bool),
}

/// A key with the modifiers held for it. `key` is named as Qt names it
/// (`Q`, `F1`, `plus`), which Plasma's menu reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub modifiers: Vec<Modifier>,
    pub key: &'static str,
}

/// The names are the ones Qt gives a shortcut's modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr)]
pub enum Modifier {
    Control,
    Alt,
    Shift,
    Super,
}

impl<A> Item<A> {
    /// An enabled item without a check mark or shortcut.
    pub const fn new(action: A, label: String) -> Self {
        Self {
            action,
            label,
            enabled: true,
            toggle: Toggle::None,
            shortcut: None,
        }
    }
}

impl Toggle {
    pub(crate) fn kind(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Check(_) | Self::Radio(_) => Some(self.into()),
        }
    }

    pub(crate) const fn state(self) -> Option<i32> {
        match self {
            Self::None => None,
            Self::Check(on) | Self::Radio(on) => Some(if on { 1 } else { 0 }),
        }
    }
}

impl Shortcut {
    pub(crate) fn chords(&self) -> Vec<Vec<String>> {
        let names = self
            .modifiers
            .iter()
            .map(|&modifier| <&str>::from(modifier));

        vec![names.chain([self.key]).map(String::from).collect()]
    }
}
