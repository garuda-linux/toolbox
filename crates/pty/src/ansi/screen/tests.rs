use core::fmt::Write as _;

use super::Screen;
use crate::testing::PACMAN_PROVIDER_TXT;

const NOTHING: [String; 0] = [];

/// What `script(1)` caught of this development host's pacman 7 (in a user
/// namespace, `-Syw` of zstd into a scratch cache): progress bars that
/// redraw with `\r` and move between two lines with `ESC [1F`, `ESC [2F`
/// and `ESC [1E`.
const PACMAN_DOWNLOAD: &str = include_str!("../fixtures/host/pacman-syw.pty");

/// This development host's `systemctl list-units` on a terminal: underlined
/// heads, a dimmed legend and CRLF line ends.
const SYSTEMCTL_UNITS: &str = include_str!("../fixtures/host/systemctl-list-units.pty");

const PROMPT: &str = "Enter a number (default=1): ";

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

fn whole(text: &str) -> Vec<String> {
    lines_of(text, usize::MAX)
}

/// `text` cut after the end of the first `marker`.
fn up_to<'text>(text: &'text str, marker: &str) -> (&'text str, &'text str) {
    text.split_at(text.find(marker).unwrap() + marker.len())
}

/// The capture's first `Total` bar at `percent`, up to its `\r`.
fn total_bar(percent: &str) -> &'static str {
    PACMAN_DOWNLOAD
        .split(['\r', '\n'])
        .filter_map(|piece| piece.get(piece.find(" Total (")?..))
        .find(|bar| bar.ends_with(percent))
        .unwrap()
}

#[test]
fn a_line_the_cursor_returns_to_ends_as_it_was_drawn_last() {
    let lines = whole(PACMAN_DOWNLOAD);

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
    let lines = whole(PACMAN_DOWNLOAD);

    for size in [1, 3, 7, 64] {
        assert_eq!(lines_of(PACMAN_DOWNLOAD, size), lines, "pieces of {size}");
    }
}

/// pacman's question for a provider waits without a line break. The
/// pause shows it, and what pacman prints next on that line follows it.
#[test]
fn a_pause_shows_a_question_and_the_rest_of_its_line_follows() {
    let (asked, answered) = up_to(PACMAN_PROVIDER_TXT, PROMPT);
    let mut screen = Screen::default();

    screen.feed(asked);
    let shown = screen.pause();

    assert_eq!(shown.last().unwrap(), PROMPT);
    assert!(shown.iter().rev().skip(1).all(|line| line.ends_with('\n')));
    assert!(
        shown.contains(&"   9) jre21-openjdk  10) jre25-openjdk  11) jre8-openjdk\n".to_owned())
    );
    assert_eq!(
        screen.feed(answered).first().unwrap(),
        "resolving dependencies..."
    );
}

/// The capture with pacman writing over its question from the start of
/// the line.
#[test]
fn text_a_pause_showed_and_the_program_then_redrew_starts_a_new_line() {
    let (asked, _) = up_to(PACMAN_PROVIDER_TXT, PROMPT);
    let mut screen = Screen::default();
    screen.feed(asked);
    screen.pause();

    assert_eq!(
        screen.feed("\r 1) jdk-openjdk\u{1b}[K\r\n"),
        ["", " 1) jdk-openjdk"]
    );
}

/// The capture up to its first `Total` bar at 0%: the cursor went back
/// to the start of the bar, which pacman draws again.
#[test]
fn a_pause_leaves_a_bar_the_cursor_went_back_over() {
    let (drawn, _) = up_to(PACMAN_DOWNLOAD, &format!("{}\r", total_bar("  0%")));
    let mut screen = Screen::default();
    screen.feed(drawn);

    assert_eq!(screen.pause(), NOTHING);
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

    assert_eq!(lines, whole(PACMAN_DOWNLOAD));
}

/// Before pacman moves the cursor up for the first time, a pause on the
/// empty line below its first line shows that line.
#[test]
fn a_pause_below_lines_never_redrawn_shows_them() {
    let (synchronising, _) = up_to(PACMAN_DOWNLOAD, "...\r\n");
    let mut screen = Screen::default();

    assert_eq!(screen.feed(synchronising), NOTHING);
    assert_eq!(screen.pause(), [":: Synchronising package databases...\n"]);
    assert_eq!(screen.end(), NOTHING);
}

/// The capture with the cursor moved back into the line pacman erases,
/// once also with a wide name.
#[test]
fn erasing_keeps_the_text_before_the_cursor() {
    for (erase, name, line) in [
        ("\u{1b}[5D\u{1b}[K", " core", " core is up to"),
        ("\u{1b}[5D\u{1b}[1K", " core", "               date"),
        ("\u{1b}[2K", " core", ""),
        ("\u{1b}[14G\u{1b}[K", " 日本", " 日本 is up t"),
    ] {
        let changed = PACMAN_DOWNLOAD.replacen(
            " core is up to date\u{1b}[K",
            &format!("{name} is up to date{erase}"),
            1,
        );

        assert_eq!(whole(&changed).get(1).unwrap(), line, "{erase:?}");
    }
}

/// The capture with a tab instead of the two spaces before
/// `basic.target`.
#[test]
fn a_tab_moves_to_the_next_eighth_column() {
    let changed = SYSTEMCTL_UNITS.replacen("  basic.target", "\tbasic.target", 1);

    assert_eq!(
        whole(&changed).get(1).unwrap(),
        "        basic.target   loaded active active Basic System"
    );
}

#[test]
fn systemctl_s_table_keeps_its_text() {
    let lines = whole(SYSTEMCTL_UNITS);

    assert_eq!(
        lines.get(..3).unwrap(),
        [
            "  UNIT           LOAD   ACTIVE SUB    DESCRIPTION          ",
            "  basic.target   loaded active active Basic System",
            "  sysinit.target loaded active active System Initialization",
        ]
    );
}

/// The captures with a move far to the right and a mark, and with a move
/// far down at the end. The pty is 140 columns wide and the cursor stops
/// at its edge and at the last line drawn.
#[test]
fn the_cursor_stops_at_the_edge_and_the_last_line() {
    let right = SYSTEMCTL_UNITS.replacen("\r\n", "\u{1b}[999C|\r\n", 1);
    let first = whole(&right).first().unwrap().clone();

    assert_eq!(first.chars().count(), 140, "{first}");
    assert!(first.ends_with(" |"), "{first}");

    let down = format!("{PACMAN_DOWNLOAD}\u{1b}[20E\u{1b}[20B");
    assert_eq!(whole(&down), whole(PACMAN_DOWNLOAD));
}

/// Fourteen numbered copies of the capture's `Total` bar, as fourteen
/// parallel downloads. pacman goes up to the first when two have
/// left the held lines already. Its writes there are lost, not drawn over
/// the third.
#[test]
fn writes_above_the_lines_given_out_are_dropped() {
    let (zero, full) = (total_bar("  0%"), total_bar("100%"));
    let mut text = String::new();
    for bar in 0_u8..14 {
        write!(text, "{zero} #{bar}\r\n").unwrap();
    }

    text.push_str("\u{1b}[14F");
    for bar in 0_u8..14 {
        write!(text, "{full} #{bar}\u{1b}[1E").unwrap();
    }

    let expected: Vec<String> = [format!("{zero} #0"), format!("{zero} #1")]
        .into_iter()
        .chain((2_u8..14).map(|bar| format!("{full} #{bar}")))
        .collect();

    assert_eq!(whole(&text), expected);
}

/// The capture after a title (OSC) that never ends, and after one that
/// CAN or SUB ends. The rest still shows.
#[test]
fn a_string_without_its_end_hides_no_more_than_its_cap() {
    let lines = whole(PACMAN_DOWNLOAD);
    let endless = format!("\u{1b}]0;{}{PACMAN_DOWNLOAD}", "x".repeat(5_000));
    let shown = whole(&endless);

    assert_eq!(shown.get(1..), lines.get(1..));
    assert!(shown.first().unwrap().ends_with(lines.first().unwrap()));

    for end in ['\u{18}', '\u{1a}'] {
        assert_eq!(
            whole(&format!("\u{1b}]0;title{end}{PACMAN_DOWNLOAD}")),
            lines
        );
    }
}

/// The capture with a lone ESC before its first line break, which still
/// breaks the line.
#[test]
fn an_escape_before_a_line_break_keeps_the_break() {
    let changed = PACMAN_DOWNLOAD.replacen("...\r\n", "...\u{1b}\r\n", 1);

    assert_eq!(whole(&changed), whole(PACMAN_DOWNLOAD));
}
