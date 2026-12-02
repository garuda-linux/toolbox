#[cfg(test)]
mod tests;

use core::fmt;
use core::num::ParseIntError;
use core::str::FromStr;

use serde::{Deserialize, Serialize};

use super::INSIDE;

/// The numbers `GRUB_DEFAULT` also takes: `0`, or `1>2` in a submenu.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MenuPosition(Vec<usize>);

impl MenuPosition {
    pub(super) fn top(number: usize) -> Self {
        Self(vec![number])
    }

    pub(super) fn inside(&self, number: usize) -> Self {
        let mut path = self.0.clone();

        path.push(number);
        Self(path)
    }
}

impl fmt::Display for MenuPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, number) in self.0.iter().enumerate() {
            if index > 0 {
                write!(f, "{INSIDE}")?;
            }

            write!(f, "{number}")?;
        }

        Ok(())
    }
}

impl FromStr for MenuPosition {
    type Err = ParseIntError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.split(INSIDE)
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

impl TryFrom<String> for MenuPosition {
    type Error = ParseIntError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<MenuPosition> for String {
    fn from(position: MenuPosition) -> Self {
        position.to_string()
    }
}
