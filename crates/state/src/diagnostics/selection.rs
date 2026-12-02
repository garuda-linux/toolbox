use core::str::FromStr;

use strum::VariantArray as _;

use super::Collector;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    One(Collector),
    All,
}

impl Selection {
    const ALL_ID: &'static str = "all";

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::One(collector) => collector.into_str(),
            Self::All => Self::ALL_ID,
        }
    }

    pub fn collectors(self) -> Vec<Collector> {
        match self {
            Self::One(collector) => vec![collector],
            Self::All => Collector::VARIANTS.to_vec(),
        }
    }
}

impl FromStr for Selection {
    type Err = strum::ParseError;

    fn from_str(id: &str) -> Result<Self, Self::Err> {
        if id == Self::ALL_ID {
            Ok(Self::All)
        } else {
            id.parse().map(Self::One)
        }
    }
}
