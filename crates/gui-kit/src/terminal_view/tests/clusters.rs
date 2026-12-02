use super::super::paint::clusters;

/// A combining mark stays with its letter, and a wide character takes two
/// cells.
#[test]
fn each_cell_starts_a_cluster_and_marks_join_the_one_before() {
    let shown: Vec<(&str, usize)> = clusters("ae\u{301}\u{4e2d}=").collect();

    assert_eq!(
        shown,
        [("a", 1), ("e\u{301}", 1), ("\u{4e2d}", 2), ("=", 1)]
    );
}

#[test]
fn a_mark_at_the_start_is_a_cluster_of_its_own() {
    let shown: Vec<(&str, usize)> = clusters("\u{301}\u{302}a").collect();

    assert_eq!(shown, [("\u{301}\u{302}", 0), ("a", 1)]);
}
