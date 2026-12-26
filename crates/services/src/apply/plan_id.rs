/// Names a sent plan. Its sender counts them, so two plans sent within
/// one frame still tell their reports apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlanId(u64);

impl PlanId {
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    /// The id of the plan its sender sends after this one.
    #[must_use = "returns the next id, this one stays as it was"]
    pub const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}
