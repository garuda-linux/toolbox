use super::Screen;

const NOTHING: [String; 0] = [];

/// What `script(1)` caught of this development host's pacman 7 (in a user
/// namespace, `-Syw` of zstd into a scratch cache): progress bars that
/// redraw with `\r` and move between two lines with `ESC [1F`, `ESC [2F`
/// and `ESC [1E`.
const PACMAN_DOWNLOAD: &str = include_str!("../fixtures/host/pacman-syw.pty");

/// This development host's `systemctl list-units` on a terminal: underlined
/// heads, a dimmed legend and CRLF line ends.
const SYSTEMCTL_UNITS: &str = include_str!("../fixtures/host/systemctl-list-units.pty");

/// Every line of `text` fed in pieces of `size` characters, then ended.
fn lines_of(text: &str, size: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut screen = Screen::default();

    let mut lines: Vec<String> = chars
        .chunks(size)
        .flat_map(|piece| screen.feed(&piece.iter().collect::<String>()))
        .collect();

    lines.extend(screen.end());
    lines
}

#[test]
fn a_line_the_cursor_returns_to_ends_as_it_was_drawn_last() {
    let lines = lines_of(PACMAN_DOWNLOAD, usize::MAX);

    assert_eq!(
        lines.get(..4).unwrap(),
        [
            ":: Synchronising package databases...",
            " core is up to date",
            "resolving dependencies...",
            "",
        ]
    );

    let totals: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("Total ("))
        .collect();

    assert_eq!(
        totals,
        [" Total (14/14)          18.7 MiB  5.24 MiB/s 00:04 [######################] 100%"]
    );

    assert!(
        lines.contains(
            &" glibc-2.44+r78+g...    10.4 MiB  5.33 MiB/s 00:02 [######################] 100%"
                .to_owned()
        ),
        "{lines:#?}"
    );
    assert_eq!(
        lines.iter().rfind(|line| !line.is_empty()).unwrap(),
        "(14/14) checking package integrity                 [######################] 100%"
    );

    for line in &lines {
        assert!(!line.contains(['\r', '\u{1b}']), "{line:?}");
        assert!(!line.ends_with("0%") || line.ends_with("100%"), "{line:?}");
    }
}

#[test]
fn output_cut_anywhere_gives_the_same_lines() {
    let whole = lines_of(PACMAN_DOWNLOAD, usize::MAX);

    for size in [1, 3, 7, 64] {
        assert_eq!(lines_of(PACMAN_DOWNLOAD, size), whole, "pieces of {size}");
    }
}

#[test]
fn a_pause_shows_a_question_but_not_a_bar_the_cursor_went_back_over() {
    let mut screen = Screen::default();

    assert_eq!(screen.feed("one\r\n:: Proceed? [Y/n] "), NOTHING);
    assert_eq!(screen.pause(), ["one\n", ":: Proceed? [Y/n] "]);
    assert_eq!(screen.feed("y\r\n"), ["y"]);

    assert_eq!(screen.feed(" Total 0%\r"), NOTHING);
    assert_eq!(screen.pause(), NOTHING, "a bar waits to be drawn again");
    assert_eq!(screen.feed(" Total 100%\r\n"), NOTHING);
    assert_eq!(screen.end(), [" Total 100%"]);
}

/// pacman draws its bars, leaves the cursor on the empty line below and
/// waits for the network before it goes back up to redraw them. A pause
/// there must not end the bars at 0%.
#[test]
fn a_pause_below_bars_drawn_for_the_first_time_shows_nothing() {
    let (drawn, redrawn) = PACMAN_DOWNLOAD.split_at(PACMAN_DOWNLOAD.find("\u{1b}[2F").unwrap());
    let mut screen = Screen::default();

    let mut lines = screen.feed(drawn);
    assert_eq!(screen.pause(), NOTHING);
    lines.extend(screen.feed(redrawn));
    lines.extend(screen.end());

    assert_eq!(lines, lines_of(PACMAN_DOWNLOAD, usize::MAX));
}

#[test]
fn text_a_pause_showed_and_the_program_then_redrew_starts_a_new_line() {
    let mut screen = Screen::default();

    screen.feed("50%");
    assert_eq!(screen.pause(), ["50%"]);

    assert_eq!(screen.feed("\r100%\r\n"), ["", "100%"]);
}

#[test]
fn erasing_keeps_the_text_before_the_cursor() {
    let mut screen = Screen::default();

    screen.feed("abcdef\r\u{1b}[3Cx\u{1b}[K\r\n");
    screen.feed("gone\u{1b}[2K\rnew\r\n");

    assert_eq!(screen.end(), ["abcx", "new"]);
}

#[test]
fn a_redrawn_line_keeps_only_its_last_text() {
    assert_eq!(
        lines_of(" core 0%\r core 50%\r core 100%\r\n", usize::MAX),
        [" core 100%"]
    );
    assert_eq!(lines_of("\u{1b}[?25l", usize::MAX), NOTHING);
}

#[test]
fn systemctl_s_table_keeps_its_text() {
    let lines = lines_of(SYSTEMCTL_UNITS, usize::MAX);

    assert_eq!(
        lines.get(..3).unwrap(),
        [
            "  UNIT           LOAD   ACTIVE SUB    DESCRIPTION          ",
            "  basic.target   loaded active active Basic System",
            "  sysinit.target loaded active active System Initialization",
        ]
    );
}
