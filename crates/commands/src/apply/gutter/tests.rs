use super::Gutter;

/// This development host's pacman 7 refreshing three databases with its
/// parallel download bars in a 100 column pty, as `script(1)` caught it.
const PACMAN_SYNC: &str = include_str!("fixtures/host/pacman-sync.pty");

/// This development host's `pacman-key --init` in a 100 column pty, as
/// `script(1)` caught it. gpg's line of the revocation certificate is 115
/// columns wide.
const PACMAN_KEY_INIT: &str = include_str!("fixtures/host/pacman-key-init.pty");

fn gutter() -> Gutter {
    Gutter::new("| ".to_owned(), 2, "…")
}

fn fed(pieces: &[&str]) -> String {
    let mut gutter = gutter();
    pieces.iter().map(|piece| gutter.feed(piece)).collect()
}

fn fitted(pty: usize, ellipsis: &'static str, data: &str) -> String {
    let mut gutter = Gutter::new("| ".to_owned(), 2, ellipsis);
    gutter.fit(Some(pty + 2));
    gutter.feed(data)
}

#[test]
fn each_line_starts_behind_the_gutter() {
    assert_eq!(fed(&["one\r\ntwo\r\n"]), "| one\r\n| two\r\n");
}

#[test]
fn a_redraw_after_a_carriage_return_gets_the_gutter_again() {
    assert_eq!(fed(&[" 5%\r", "50%\r100%\r\n"]), "|  5%\r| 50%\r| 100%\r\n");
}

#[test]
fn an_empty_line_keeps_the_gutter() {
    assert_eq!(fed(&["one\r\n\r\ntwo\n"]), "| one\r\n\r| \n| two\n");
}

#[test]
fn a_line_split_over_two_pieces_gets_one_gutter() {
    assert_eq!(fed(&["Proceed? ", "[Y/n] "]), "| Proceed? [Y/n] ");
}

#[test]
fn a_line_with_output_is_closed_once() {
    let mut gutter = gutter();
    assert_eq!(gutter.close(), "", "nothing printed yet");

    gutter.feed("half");
    assert_eq!(gutter.close(), "\n");
    assert_eq!(gutter.close(), "");

    gutter.feed("bar\r");
    assert_eq!(gutter.close(), "\n", "the redrawn line still holds the bar");

    gutter.feed("done\r\n");
    assert_eq!(gutter.close(), "");
}

/// pacman moves between its bars with `CSI n F` and `CSI n E`, which
/// leave the cursor in column 0, so each bar is drawn behind the gutter.
#[test]
fn bars_reached_by_moving_up_or_down_get_the_gutter_again() {
    let text = fed(&[PACMAN_SYNC]);

    assert!(text.contains("\r\u{1b}[2F|  core "), "{text:?}");
    assert!(text.contains("\r\u{1b}[1E|  extra "), "{text:?}");
    assert!(text.contains("\r\u{1b}[1E|  multilib "), "{text:?}");
    assert!(
        !text.contains("| \u{1b}[1F"),
        "no gutter left on the line it leaves: {text:?}"
    );
}

/// The bars end with `CSI 2 E` on the line under the last bar, which
/// holds nothing yet, so the next line of our own needs no break first.
#[test]
fn the_line_under_the_bars_is_empty_after_they_end() {
    let mut gutter = gutter();

    gutter.feed(PACMAN_SYNC);

    assert_eq!(gutter.close(), "");
}

#[test]
fn a_move_to_column_one_draws_the_gutter_again() {
    assert_eq!(fed(&["ab\u{1b}[G", "cd"]), "| ab\u{1b}[G| cd");
    assert_eq!(fed(&["ab\u{1b}[1Gcd"]), "| ab\u{1b}[1G| cd");
    assert_eq!(fed(&["\u{1b}[3;1Hx"]), "\u{1b}[3;1H| x");
    assert_eq!(fed(&["\u{1b}[3Hx"]), "\u{1b}[3H| x");
    assert_eq!(fed(&["\u{1b}[fx"]), "\u{1b}[f| x");
}

/// The program counts its columns from the gutter's edge.
#[test]
fn a_move_to_a_later_column_counts_the_gutter() {
    assert_eq!(fed(&["ab\u{1b}[5Gx"]), "| ab\u{1b}[7Gx");
    assert_eq!(fed(&["\u{1b}[3;5Hx"]), "\u{1b}[3H| \u{1b}[3;7Hx");
    assert_eq!(fed(&["\u{1b}[3;5fx"]), "\u{1b}[3H| \u{1b}[3;7fx");
}

#[test]
fn a_line_wider_than_the_pty_goes_on_behind_the_gutter() {
    let line = PACMAN_KEY_INIT
        .lines()
        .find(|line| line.starts_with("gpg: revocation certificate"))
        .unwrap()
        .trim_end_matches('\r');

    let text = fitted(100, "…", PACMAN_KEY_INIT);
    let (first, rest) = line.split_at(100);

    assert_eq!(line.len(), 118);
    assert!(
        text.contains(&format!("| {first}\n| {rest}\r\n| gpg: Done\r\n")),
        "{text:?}"
    );
}

/// Pipes and files get whole lines, their gutter knows no width.
#[test]
fn without_a_width_nothing_is_cut() {
    let text = fed(&[PACMAN_KEY_INIT]);

    assert!(text.contains(".rev'\r\n| gpg: Done"), "{text:?}");
}

/// Escape sequences take no column and still pass after the cut, so the
/// colour is reset.
#[test]
fn escape_sequences_count_no_column_and_pass_the_cut() {
    let line = PACMAN_KEY_INIT
        .split_inclusive('\n')
        .find(|line| line.contains("Generating pacman master key"))
        .unwrap();

    let redrawn = line.replace("\r\n", "\rx");
    assert_ne!(redrawn, line);
    assert_eq!(
        fitted(20, "…", &redrawn),
        "| \u{1b}[1m\u{1b}[32m==>\u{1b}(B\u{1b}[m\u{1b}[1m Generating pacm…\u{1b}(B\u{1b}[m\r| x"
    );
}

#[test]
fn a_line_as_wide_as_the_pty_stays_whole() {
    assert_eq!(fitted(3, "…", "abc\r\n"), "| abc\r\n");
    assert_eq!(fitted(3, "…", "abcd\r\n"), "| abc\n| d\r\n");
    assert_eq!(fitted(3, "…", "abcdefg\n"), "| abc\n| def\n| g\n");
    assert_eq!(fitted(5, "...", "abcdef\rx"), "| ab...\r| x");
}

#[test]
fn wide_characters_take_two_columns() {
    assert_eq!(fitted(5, "…", "日本語\r\n"), "| 日本\n| 語\r\n");
    assert_eq!(fitted(5, "…", "日本語\rx"), "| 日本…\r| x");
}

/// The last column waits for the next character. A line that ends there
/// shows it once our own line follows.
#[test]
fn a_character_in_the_last_column_shows_when_the_line_closes() {
    let mut gutter = gutter();
    gutter.fit(Some(4));

    assert_eq!(gutter.feed("ab"), "| a");
    assert_eq!(gutter.close(), "b\n");
}

/// Its lines count as the program's own, so nothing may be added to them.
#[test]
fn a_wide_line_above_the_lowest_one_is_cut() {
    assert_eq!(
        fitted(3, "…", "a\nb\u{1b}[1A\rabcd\n"),
        "| a\n| b\u{1b}[1A\r| ab…\n"
    );
}

/// A program that never ends its line fills no memory.
#[test]
fn an_endless_line_is_cut_at_last() {
    let text = fitted(80, "…", &"a".repeat(100_000));

    assert!(text.len() < 200, "{}", text.len());
    assert!(text.ends_with('…'));
}

/// After `\r` the next redraw starts at column 0 again and is cut anew.
#[test]
fn a_redraw_after_a_cut_is_cut_anew() {
    assert_eq!(fitted(3, "…", "abcd\rxy\r\n"), "| ab…\r| xy\r\n");
}

/// No terminal is that wide or high, but a program may still say so.
#[test]
fn a_move_past_every_terminal_is_cut_to_the_widest_one() {
    let far = usize::MAX;

    assert_eq!(fed(&[&format!("\u{1b}[{far}Gx")]), "| \u{1b}[65537Gx");

    for last in ['A', 'C', 'F'] {
        let sequence = format!("\u{1b}[{far}{last}");
        assert!(fed(&["x", &sequence, &sequence]).ends_with(&sequence));
    }
}
