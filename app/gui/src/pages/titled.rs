/// A title and the line under it, as texts or as text ids.
#[derive(Clone, Copy, Debug)]
pub struct Titled<'a> {
    pub title: &'a str,
    pub detail: &'a str,
}
