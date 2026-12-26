//! The two feeds the news reads: Garuda's forum announcements and Arch
//! Linux's news. Both are fixed addresses, nothing is built from input.

use serde::{Deserialize, Serialize};
use toolbox_plan::WebUrl;

/// Each host spelled once, so a feed's address and the host its transport
/// is pinned to cannot drift apart.
macro_rules! garuda {
    () => {
        "forum.garudalinux.org"
    };
}

macro_rules! arch {
    () => {
        "archlinux.org"
    };
}

/// The Garuda forum category whose posts ask for a step of the user,
/// as Arch's titles say "manual intervention".
const GARUDA_MAINTENANCE: &str = "Announcements - Maintenance";

const ARCH_MANUAL: &str = "manual intervention";

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, strum::VariantArray,
)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    #[default]
    Garuda,
    Arch,
}

impl Source {
    pub const fn feed(self) -> &'static str {
        match self {
            // The category's own feed. `/c/announcements.rss` redirects here.
            Self::Garuda => concat!("https://", garuda!(), "/c/announcements/16.rss"),
            Self::Arch => concat!("https://", arch!(), "/feeds/news/"),
        }
    }

    /// The one server [`Self::feed`] is fetched from.
    pub const fn host(self) -> &'static str {
        match self {
            Self::Garuda => garuda!(),
            Self::Arch => arch!(),
        }
    }

    pub const fn page(self) -> WebUrl {
        match self {
            Self::Garuda => {
                const { WebUrl::from_static(concat!("https://", garuda!(), "/c/announcements/16")) }
            }
            Self::Arch => const { WebUrl::from_static(concat!("https://", arch!(), "/news/")) },
        }
    }

    pub const fn post_prefix(self) -> &'static str {
        match self {
            Self::Garuda => concat!("https://", garuda!(), "/"),
            Self::Arch => concat!("https://", arch!(), "/news/"),
        }
    }

    /// Whose news it is, for the log and the command line.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Garuda => "Garuda's forum",
            Self::Arch => "Arch Linux",
        }
    }

    /// Stable code, for file names and text ids.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Garuda => "garuda",
            Self::Arch => "arch",
        }
    }

    pub fn asks_for_a_step(self, title: &str, categories: &[String]) -> bool {
        match self {
            Self::Garuda => categories
                .iter()
                .any(|category| category.trim() == GARUDA_MAINTENANCE),
            Self::Arch => title.to_lowercase().contains(ARCH_MANUAL),
        }
    }
}
