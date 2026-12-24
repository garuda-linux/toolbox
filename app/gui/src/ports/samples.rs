//! The samples a self-test build's dry run answers with, so the self-test
//! never reaches the network nor shows the disks it runs on. A release
//! build has none and reads the real sources, which change nothing.

pub use self::answers::{aur, aur_orders, merges, news, repair, route};

#[cfg(feature = "selftest")]
#[expect(
    clippy::unnecessary_wraps,
    reason = "a release build answers None through the same signature"
)]
mod answers {
    use std::path::PathBuf;
    use std::sync::Arc;

    use toolbox_aur::AurSource;
    use toolbox_news::NewsSource;
    use toolbox_system::{AurOrderSource, MergeSource, RepairSource, RouteSource};

    pub fn repair() -> Option<Arc<dyn RepairSource>> {
        Some(Arc::new(toolbox_system::DryRunRepair))
    }

    pub fn aur() -> Option<Arc<dyn AurSource>> {
        Some(Arc::new(toolbox_gui::packages::SampleAur))
    }

    pub fn aur_orders() -> Option<Arc<dyn AurOrderSource>> {
        Some(Arc::new(toolbox_system::SampleAurOrders))
    }

    pub fn route() -> Option<Arc<dyn RouteSource>> {
        Some(Arc::new(toolbox_system::SampleRoute))
    }

    pub fn news() -> Option<Arc<dyn NewsSource>> {
        Some(Arc::new(toolbox_gui::news::SampleNews))
    }

    pub fn merges(root: PathBuf) -> Option<Arc<dyn MergeSource>> {
        Some(Arc::new(toolbox_system::FoundCopies::new(root)))
    }
}

#[cfg(not(feature = "selftest"))]
mod answers {
    use std::path::PathBuf;
    use std::sync::Arc;

    use toolbox_aur::AurSource;
    use toolbox_news::NewsSource;
    use toolbox_system::{AurOrderSource, MergeSource, RepairSource, RouteSource};

    pub const fn repair() -> Option<Arc<dyn RepairSource>> {
        None
    }

    pub const fn aur() -> Option<Arc<dyn AurSource>> {
        None
    }

    pub const fn aur_orders() -> Option<Arc<dyn AurOrderSource>> {
        None
    }

    pub const fn route() -> Option<Arc<dyn RouteSource>> {
        None
    }

    pub const fn news() -> Option<Arc<dyn NewsSource>> {
        None
    }

    pub fn merges(_root: PathBuf) -> Option<Arc<dyn MergeSource>> {
        None
    }
}
