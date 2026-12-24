//! Home's stat tiles: the updates, the free disk space, garuda-health's
//! findings and the last update, each fine, worth a look or not known.

#[cfg(test)]
mod tests;

use strum::VariantArray as _;
use toolbox_core::features::status::disk_low;
use toolbox_system::{Facts, HealthLevel};

use super::{Check, Overview};

const UNKNOWN: (Figure, Standing) = (Figure::Unknown, Standing::Unknown);

/// One tile, in the order Home shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "kebab-case")]
pub enum Stat {
    Updates,
    Disk,
    Health,
    LastUpdate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Fine,
    Attention,
    /// Not read yet, or the check gave no answer.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    Unknown,
    /// Pending updates of the repositories and the AUR together.
    Updates(usize),
    /// Bytes a user may still write on the root file system.
    Free(u64),
    /// The worst level garuda-health found, `None` for nothing above a
    /// note.
    Health(Option<HealthLevel>),
    /// The program behind the check is missing.
    NotInstalled,
    /// Days since the last update.
    Days(u64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub stat: Stat,
    pub figure: Figure,
    pub standing: Standing,
    /// The share of the disk in use, from 0 to 1, on the Disk tile alone.
    pub used: Option<f32>,
}

/// The four tiles. `overview` is `None` until the status was read,
/// `facts` until the facts were.
pub fn tiles(overview: Option<&Overview<'_>>, facts: Option<&Facts>) -> Vec<Tile> {
    Stat::VARIANTS
        .iter()
        .map(|&stat| {
            let (figure, standing) = match stat {
                Stat::Updates => updates(overview),
                Stat::Disk => disk(facts),
                Stat::Health => health(overview),
                Stat::LastUpdate => last_update(overview),
            };

            let used = match stat {
                Stat::Disk => facts
                    .and_then(|facts| facts.disk.as_ref().ok())
                    .and_then(|disk| used_share(disk.free, disk.total)),
                Stat::Updates | Stat::Health | Stat::LastUpdate => None,
            };

            Tile {
                stat,
                figure,
                standing,
                used,
            }
        })
        .collect()
}

/// `None` for a disk of no size. A file system that reports more free
/// than its whole counts as empty.
pub(crate) fn used_share(free: u64, total: u64) -> Option<f32> {
    const STEPS: u16 = 10_000;
    if total == 0 {
        return None;
    }

    let used = u128::from(total.saturating_sub(free));
    let steps = used * u128::from(STEPS) / u128::from(total);
    let steps = u16::try_from(steps).unwrap_or(STEPS);
    Some(f32::from(steps) / f32::from(STEPS))
}

fn updates(overview: Option<&Overview<'_>>) -> (Figure, Standing) {
    let Some(overview) = overview.filter(|overview| overview.ran.contains(&Check::Updates)) else {
        return UNKNOWN;
    };

    let count = overview.updates + overview.aur_updates;
    (Figure::Updates(count), standing(count > 0))
}

fn disk(facts: Option<&Facts>) -> (Figure, Standing) {
    let Some(disk) = facts.and_then(|facts| facts.disk.as_ref().ok()) else {
        return UNKNOWN;
    };

    (
        Figure::Free(disk.free),
        standing(disk_low(disk.free, disk.total)),
    )
}

fn health(overview: Option<&Overview<'_>>) -> (Figure, Standing) {
    if overview.is_some_and(|overview| overview.health_missing) {
        return (Figure::NotInstalled, Standing::Unknown);
    }

    let Some(overview) = overview.filter(|overview| overview.ran.contains(&Check::Health)) else {
        return UNKNOWN;
    };

    (
        Figure::Health(overview.health),
        standing(overview.health.is_some()),
    )
}

fn last_update(overview: Option<&Overview<'_>>) -> (Figure, Standing) {
    let Some(overview) = overview else {
        return UNKNOWN;
    };

    overview.days.map_or(UNKNOWN, |days| {
        (Figure::Days(days), standing(overview.stale))
    })
}

const fn standing(attention: bool) -> Standing {
    if attention {
        Standing::Attention
    } else {
        Standing::Fine
    }
}
