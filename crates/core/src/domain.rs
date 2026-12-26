//! The extension point for queued changes.
//!
//! A feature that lets the user change something adds one [`Domain`]: what a
//! change targets, what the user wishes for it, the part of the system snapshot
//! it compares with, where it runs in a plan, the actions that carry it out and
//! how the list of changes shows it. Beside it the core needs only its codes in
//! [`SummaryCode`] and its line in the `domains!` list of [`crate::domains`].

use core::fmt::Debug;
use std::borrow::Cow;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use toolbox_plan::{EntryId, PlannedAction, Toggle};

use crate::Snapshot;
use crate::domains::sealed::Sealed;
use crate::domains::{AurPackages, Packages};
use crate::features::Guarded;
use crate::outcome::Outcome;
use crate::summary_code::SummaryCode;

/// The wish of a domain whose changes are work to do, not a state to
/// reach: being queued says it all, so no "off" can be filed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queued;

/// The item of a domain with one setting for the whole system, such as
/// the DNS provider: the wish is all there is to a change.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Single;

/// Where a domain's actions go in a plan. Lower runs first. The named
/// stages leave gaps, so a new domain can slot in between without moving
/// the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Stage(u16);

impl Stage {
    /// What the user reads and can refuse, before anything changes.
    pub const REVIEWS: Self = Self(10);
    pub const REPOSITORIES: Self = Self(100);
    /// After a system upgrade, which reads newer databases, and before the
    /// first step that takes something away.
    pub const DOWNLOADS: Self = Self(120);
    /// Switching off what a later stage takes away: a unit is disabled
    /// while the package that ships it is still installed.
    pub const TEARDOWN: Self = Self(150);
    pub const PACKAGES: Self = Self(200);
    /// A build may need what the repository stage installs, and the DKMS
    /// stage may build a module an AUR package ships.
    pub const AUR_BUILDS: Self = Self(300);
    /// A build needs the kernel headers the package stage may install.
    pub const DKMS_BUILDS: Self = Self(350);
    pub const ACCOUNTS: Self = Self(400);
    pub const FILES: Self = Self(500);
    pub const SERVICES: Self = Self(600);
    pub const LOCALES: Self = Self(700);
    pub const BOOT: Self = Self(800);
    pub const USER_SESSION: Self = Self(900);

    pub const fn rank(self) -> u16 {
        self.0
    }

    /// The stage `steps` ranks later, for a domain that runs right after
    /// another.
    #[must_use = "the stage is only computed"]
    pub const fn after(self, steps: u16) -> Self {
        Self(self.0 + steps)
    }

    /// The stage `steps` ranks earlier.
    #[must_use = "the stage is only computed"]
    pub const fn before(self, steps: u16) -> Self {
        Self(self.0 - steps)
    }
}

/// One action and where it runs in the plan. A domain's actions need not
/// share a stage: switching off goes to [`Stage::TEARDOWN`], switching on
/// to the domain's own stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Staged {
    pub stage: Stage,
    pub action: PlannedAction,
}

impl Staged {
    #[must_use = "a staged action does nothing until it is planned"]
    pub const fn at(stage: Stage, action: PlannedAction) -> Self {
        Self { stage, action }
    }
}

/// The UI owns the sentences, so the core holds no translated text and the
/// page takes no key apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub code: SummaryCode,
    /// What the sentence names, in the order of its placeables.
    pub values: Vec<String>,
    /// The catalog entry whose title names the change in place of its
    /// `name`, where the reader has its text.
    pub entry: Option<EntryId>,
}

impl Summary {
    pub const fn plain(code: SummaryCode) -> Self {
        Self {
            code,
            values: Vec::new(),
            entry: None,
        }
    }

    pub fn of(code: SummaryCode, value: impl Into<String>) -> Self {
        Self {
            code,
            values: vec![value.into()],
            entry: None,
        }
    }

    pub fn pair(code: SummaryCode, first: impl Into<String>, second: impl Into<String>) -> Self {
        Self {
            code,
            values: vec![first.into(), second.into()],
            entry: None,
        }
    }

    pub fn toggle(
        wish: Toggle,
        on: SummaryCode,
        off: SummaryCode,
        value: impl Into<String>,
    ) -> Self {
        Self::of(if wish.is_on() { on } else { off }, value)
    }

    #[must_use = "returns the new value, the old one stays as it was"]
    pub fn of_entry(mut self, entry: EntryId) -> Self {
        self.entry = Some(entry);
        self
    }
}

/// One queued change, as the list of changes shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeView {
    pub domain: &'static str,
    pub key: String,
    pub summary: Summary,
    pub outcome: Outcome,
}

impl ChangeView {
    /// See [`SummaryCode::destructive`].
    pub const fn removes(&self) -> bool {
        self.summary.code.destructive()
    }

    /// Whether [`Self::key`] is the package the change installs or removes.
    pub fn names_package(&self) -> bool {
        self.domain == Packages::ID || self.domain == AurPackages::ID
    }
}

/// Implementations are plain types without state: everything they need comes
/// in through the arguments.
pub trait Domain: Sealed + 'static {
    /// What a change targets, for example a package name.
    type Item: Clone + Debug + Ord + Serialize + DeserializeOwned + Send + Sync + 'static;
    type Wish: Clone + Debug + PartialEq + Serialize + DeserializeOwned + Send + Sync + 'static;
    /// The part of the [`crate::Snapshot`] this domain compares with.
    type State: toolbox_state::Part;

    /// Stable name: the saved queue and the edits between windows and commands
    /// find the domain by it.
    const ID: &'static str;
    /// Where the domain's changes are listed and, unless `plan` says otherwise
    /// for an action, where they run. No other domain has it, as the planner
    /// orders by it alone.
    const STAGE: Stage;
    /// Every code [`Domain::summary`] can give, so each code has one
    /// domain that words it.
    const CODES: &'static [SummaryCode];
    /// What checks a change that did not come through the page, from the
    /// saved file or another program. Apply waits for it.
    const GUARDS: Guarded;
    /// One-off work (clean the cache, upgrade the system) rather than a
    /// state of the system. No probe sees that it ran, so
    /// [`crate::ChangeSet::drop_done_one_offs`] drops it once the steps of
    /// the change planned alone succeeded. [`Domain::plan`] therefore gives
    /// a change the same actions alone as in a batch, never one shared
    /// with another change (`changes/tests/one_offs.rs`).
    const ONE_OFF: bool = false;

    /// Whether a change leaves the queue when the system shows it, even after
    /// an apply that failed. That fits where
    ///
    /// - the state shows only once all of the work is done, as pacman records
    ///   a package last
    /// - a second try could only fail, as for an account that is gone
    /// - the changes of one step are done one by one, as for services
    const SHOWN_IS_DONE: bool = false;

    /// This domain's part of `snapshot`, `None` while no probe delivered it
    /// (every wish then stays queued). A domain without a probe returns its
    /// state directly.
    fn state(snapshot: &Snapshot) -> Option<&Self::State> {
        snapshot.part::<Self::State>()
    }

    /// Whether `wish` belongs to `item`. A wish that names its own target
    /// as well (a GRUB setting names its variable) must name this one, or
    /// a saved file could file it under another target.
    fn fits(_item: &Self::Item, _wish: &Self::Wish) -> bool {
        true
    }

    fn is_satisfied(item: &Self::Item, wish: &Self::Wish, state: &Self::State) -> bool;

    /// The actions for all queued changes of this domain, each with its
    /// stage. Batching (one pacman call for many packages) happens here.
    ///
    /// An action that a plan without a change lacks is that change's, any other
    /// belongs to all. A change with one that failed or was cut off stays, also
    /// when [`Domain::is_satisfied`] holds, unless [`Domain::SHOWN_IS_DONE`]
    /// is set.
    fn plan(changes: &[(&Self::Item, &Self::Wish)]) -> Vec<Staged>;

    /// Never taken apart again: what a sentence names comes from
    /// [`Domain::summary`].
    fn key(item: &Self::Item) -> Cow<'_, str>;

    fn summary(item: &Self::Item, wish: &Self::Wish) -> Summary;
}
