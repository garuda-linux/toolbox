use super::super::{Pick, Row};
use super::{COPY, CURRENT, compare};

#[test]
fn the_rows_keep_the_context_around_each_change() {
    let comparison = compare(CURRENT, COPY);

    assert_eq!(
        comparison.rows(1),
        [
            Row::Hidden(2),
            Row::Same("Architecture = auto\n"),
            Row::Change {
                current: "#Color\n",
                copy: "Color\n",
            },
            Row::Same("CheckSpace\n"),
            Row::Change {
                current: "ParallelDownloads = 5\n",
                copy: "ParallelDownloads = 10\nDownloadUser = alpm\n",
            },
        ]
    );
}

#[test]
fn lines_between_two_changes_show_whole_when_the_context_covers_them() {
    let comparison = compare("a\n1\n2\n3\nb\n", "A\n1\n2\n3\nB\n");

    assert_eq!(
        comparison.rows(2).get(1),
        Some(&Row::Same("1\n2\n3\n")),
        "three lines fit the two after the first change and the two before the next"
    );
}

#[test]
fn lines_between_two_changes_hide_what_the_context_leaves_out() {
    let comparison = compare("a\n1\n2\n3\n4\n5\nb\n", "A\n1\n2\n3\n4\n5\nB\n");

    assert_eq!(
        comparison.rows(2),
        [
            Row::Change {
                current: "a\n",
                copy: "A\n",
            },
            Row::Same("1\n2\n"),
            Row::Hidden(1),
            Row::Same("4\n5\n"),
            Row::Change {
                current: "b\n",
                copy: "B\n",
            },
        ]
    );
}

#[test]
fn only_the_picks_of_a_change_count_as_taken() {
    let comparison = compare(CURRENT, COPY);

    assert_eq!(comparison.taken(&[]), 0);
    assert_eq!(comparison.taken(&[Pick::Keep, Pick::Take]), 1);
    assert_eq!(
        comparison.taken(&[Pick::Take, Pick::Take, Pick::Take]),
        2,
        "a pick past the last change is no change"
    );
}
