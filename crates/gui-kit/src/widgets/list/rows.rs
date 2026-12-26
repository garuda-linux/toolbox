//! What a list shows and says of each row.

pub trait ListItem {
    /// Unique within the list and the same from frame to frame, such as
    /// a package or unit name.
    fn key(&self) -> &str;

    /// What a screen reader says for the row: its title, and its state
    /// where the row's controls do not say it.
    fn name(&self) -> &str;

    /// Whether a click beside the row's controls does something, which the
    /// fill under the pointer promises.
    fn acts(&self) -> bool {
        true
    }
}

/// What a list shows, row by row. A slice is one, and a page with many
/// rows builds only those asked for, so a frame costs the rows on screen.
pub trait Rows {
    type Item<'a>: ListItem
    where
        Self: 'a;

    fn len(&self) -> usize;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn get(&self, index: usize) -> Option<Self::Item<'_>>;
}

impl<T: ListItem + ?Sized> ListItem for &T {
    fn key(&self) -> &str {
        (**self).key()
    }

    fn name(&self) -> &str {
        (**self).name()
    }

    fn acts(&self) -> bool {
        (**self).acts()
    }
}

impl<T: ListItem> Rows for [T] {
    type Item<'a>
        = &'a T
    where
        T: 'a;

    fn len(&self) -> usize {
        <[T]>::len(self)
    }

    fn get(&self, index: usize) -> Option<&T> {
        <[T]>::get(self, index)
    }
}

impl<T: ListItem, const N: usize> Rows for [T; N] {
    type Item<'a>
        = &'a T
    where
        T: 'a;

    fn len(&self) -> usize {
        N
    }

    fn get(&self, index: usize) -> Option<&T> {
        self.as_slice().get(index)
    }
}

impl<T: ListItem> Rows for Vec<T> {
    type Item<'a>
        = &'a T
    where
        T: 'a;

    fn len(&self) -> usize {
        Self::len(self)
    }

    fn get(&self, index: usize) -> Option<&T> {
        <[T]>::get(self, index)
    }
}
