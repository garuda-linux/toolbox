//! The `LC_*` lines of `locale.conf`: which locale each category of the
//! regional formats takes.

#[cfg(test)]
mod tests;

use core::fmt;
use core::str::FromStr as _;
use std::collections::BTreeMap;

use crate::LocaleName;

/// The categories `locale.conf` takes besides `LANG`, in glibc's order.
/// `LC_ALL` is no setting of the file and `LANGUAGE` holds languages, not a
/// locale.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    strum::EnumString,
    strum::IntoStaticStr,
    strum::EnumIter,
    strum::Display,
)]
pub enum LocaleCategory {
    #[strum(serialize = "LC_CTYPE")]
    Ctype,
    #[strum(serialize = "LC_NUMERIC")]
    Numeric,
    #[strum(serialize = "LC_TIME")]
    Time,
    #[strum(serialize = "LC_COLLATE")]
    Collate,
    #[strum(serialize = "LC_MONETARY")]
    Monetary,
    #[strum(serialize = "LC_MESSAGES")]
    Messages,
    #[strum(serialize = "LC_PAPER")]
    Paper,
    #[strum(serialize = "LC_NAME")]
    Name,
    #[strum(serialize = "LC_ADDRESS")]
    Address,
    #[strum(serialize = "LC_TELEPHONE")]
    Telephone,
    #[strum(serialize = "LC_MEASUREMENT")]
    Measurement,
    #[strum(serialize = "LC_IDENTIFICATION")]
    Identification,
}

/// Some categories, small enough to be `Copy` inside a refusal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocaleCategories(u16);

impl LocaleCategories {
    pub const fn insert(&mut self, category: LocaleCategory) {
        self.0 |= Self::bit(category);
    }

    pub const fn contains(self, category: LocaleCategory) -> bool {
        self.0 & Self::bit(category) != 0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn iter(self) -> impl Iterator<Item = LocaleCategory> {
        <LocaleCategory as strum::IntoEnumIterator>::iter()
            .filter(move |category| self.contains(*category))
    }

    const fn bit(category: LocaleCategory) -> u16 {
        let index: u16 = match category {
            LocaleCategory::Ctype => 0,
            LocaleCategory::Numeric => 1,
            LocaleCategory::Time => 2,
            LocaleCategory::Collate => 3,
            LocaleCategory::Monetary => 4,
            LocaleCategory::Messages => 5,
            LocaleCategory::Paper => 6,
            LocaleCategory::Name => 7,
            LocaleCategory::Address => 8,
            LocaleCategory::Telephone => 9,
            LocaleCategory::Measurement => 10,
            LocaleCategory::Identification => 11,
        };

        1_u16 << index
    }
}

impl FromIterator<LocaleCategory> for LocaleCategories {
    fn from_iter<I>(iter: I) -> Self
    where
        I: IntoIterator<Item = LocaleCategory>,
    {
        let mut set = Self::default();

        for category in iter {
            set.insert(category);
        }

        set
    }
}

/// The names as `locale.conf` writes them, joined by commas.
impl fmt::Display for LocaleCategories {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, category) in self.iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }

            write!(f, "{category}")?;
        }

        Ok(())
    }
}

/// The locale of every category `config` sets: its last assignment, as
/// systemd reads the file. A value that is no locale name is left out.
pub fn category_locales(config: &str) -> BTreeMap<LocaleCategory, LocaleName> {
    config
        .lines()
        .filter_map(|line| {
            let (key, value) = line.trim().split_once('=')?;
            let category = LocaleCategory::from_str(key.trim()).ok()?;
            let locale = LocaleName::new(value.trim().trim_matches(['"', '\''])).ok()?;

            Some((category, locale))
        })
        .collect()
}
