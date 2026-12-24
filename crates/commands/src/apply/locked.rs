//! pacman's word that its database is locked, seen in a step's output.
//! Root steps run pacman in the C locale, so the English words hold.

const LOCKED: &str = "could not lock database";

#[derive(Default)]
pub(super) struct Locked {
    /// The end of the output so far, for words split between two reads.
    tail: String,
    seen: bool,
}

impl Locked {
    pub(super) fn feed(&mut self, data: &str) {
        if self.seen {
            return;
        }

        self.tail.push_str(data);
        self.seen = self.tail.contains(LOCKED);

        let keep = self.tail.len().saturating_sub(LOCKED.len());
        self.tail.drain(..self.tail.ceil_char_boundary(keep));
    }

    pub(super) fn forget(&mut self) {
        *self = Self::default();
    }

    pub(super) const fn seen(&self) -> bool {
        self.seen
    }
}
