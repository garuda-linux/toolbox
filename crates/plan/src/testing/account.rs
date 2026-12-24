use crate::{HomeFolder, UserRemoval};

pub const SHADOW: &str = include_str!("../account/fixtures/shadow");

/// A removal without a mark, by the name alone.
impl From<HomeFolder> for UserRemoval {
    fn from(home: HomeFolder) -> Self {
        Self {
            home,
            account: None,
        }
    }
}
