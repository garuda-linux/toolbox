/// `1 step`, `3 steps`, in the English of the command line and the helper.
pub fn counted(count: usize, one: &str, many: &str) -> String {
    let word = if count == 1 { one } else { many };
    format!("{count} {word}")
}

/// `items` with a comma between them.
pub fn joined<'a, T>(items: impl IntoIterator<Item = &'a T>) -> String
where
    T: AsRef<str> + ?Sized + 'a,
{
    let items: Vec<&str> = items.into_iter().map(AsRef::as_ref).collect();
    items.join(", ")
}
