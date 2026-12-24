use super::{ENTRY_CHARS, LIST_ENTRIES, list, optional};

#[test]
fn a_blank_optional_value_is_none() {
    assert_eq!(optional(Some(" \u{1b} "), 10), None);
    assert_eq!(optional(None, 10), None);
    assert_eq!(optional(Some("ada"), 10), Some(toolbox_text::plain("ada")));
}

#[test]
fn a_list_is_bounded_in_entries_and_length() {
    let long = "x".repeat(ENTRY_CHARS + 10);
    let entries: Vec<String> = core::iter::repeat_n(long, LIST_ENTRIES + 5).collect();

    let kept = list(&entries);

    assert_eq!(kept.len(), LIST_ENTRIES);
    assert!(
        kept.iter()
            .all(|entry| entry.chars().count() == ENTRY_CHARS)
    );
}

#[test]
fn empty_list_entries_are_left_out() {
    let entries = vec![String::new(), "\u{1b}".to_owned(), "glibc".to_owned()];

    assert_eq!(list(&entries), ["glibc"]);
}
