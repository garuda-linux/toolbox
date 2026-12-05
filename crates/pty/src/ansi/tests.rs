use super::{ESCAPE, final_line, strip_ansi};

/// What `script(1)` caught of pacman asking about a conflict and about a
/// provider, colours, cursor codes and carriage returns included.
const CONFLICT: &str = include_str!("../../tests/fixtures/pacman-conflict.txt");
const PROVIDER: &str = crate::testing::PACMAN_PROVIDER_TXT;

/// What `script(1)` caught of this development host's pacman 7 (in a user
/// namespace, `-Syw` of zstd into a scratch cache): progress bars that
/// redraw with `\r` and move between two lines with `ESC [1F` and `ESC [1E`.
const PACMAN_DOWNLOAD: &str = include_str!("fixtures/host/pacman-syw.pty");

/// This development host's `systemctl list-units` on a terminal: underlined
/// heads, a dimmed legend and CRLF line ends.
const SYSTEMCTL_UNITS: &str = include_str!("fixtures/host/systemctl-list-units.pty");

#[test]
fn ansi_is_stripped() {
    assert_eq!(strip_ansi("\u{1b}[1;32mok\u{1b}[0m done"), "ok done");
    assert_eq!(strip_ansi("\u{1b}]0;title\u{7}text"), "text");
    assert_eq!(strip_ansi("plain"), "plain");
    assert_eq!(strip_ansi("\u{1b}"), "");
}

#[test]
fn stripped_text_holds_no_control_characters() {
    for (text, stripped) in [
        ("ok\u{7}bell", "okbell"),
        ("a\u{8}b", "ab"),
        ("a\u{0}b", "ab"),
        ("a\u{84}b", "ab"),
        ("tab\there\r\n", "tab\there\r\n"),
        (
            "family \u{1f468}\u{200d}\u{1f469}",
            "family \u{1f468}\u{200d}\u{1f469}",
        ),
    ] {
        assert_eq!(strip_ansi(text), stripped, "{text:?}");
    }
}

#[test]
fn osc_and_other_escapes_are_stripped() {
    for (text, plain) in [
        ("\u{1b}]8;;https://x\u{1b}\\link\u{1b}]8;;\u{1b}\\", "link"),
        // `tput sgr0` writes `ESC ( B` before the colour reset.
        ("\u{1b}(B\u{1b}[mplain", "plain"),
        ("\u{1b}7saved\u{1b}8", "saved"),
        ("\u{1b}]0;never ends", ""),
        ("a\u{1b}[", "a"),
        ("a\u{1b}Ppayload\u{1b}\\b", "ab"),
        ("a\u{1b}_payload\u{1b}\\b", "ab"),
        ("a\u{1b}^payload\u{1b}\\b", "ab"),
        ("a\u{1b}Xpayload\u{1b}\\b", "ab"),
        ("a\u{1b}Pnever ends", "a"),
    ] {
        assert_eq!(strip_ansi(text), plain, "{text:?}");
    }
}

#[test]
fn pacman_s_questions_read_as_plain_text() {
    let conflict = strip_ansi(CONFLICT);
    let provider = strip_ansi(PROVIDER);

    for plain in [&conflict, &provider] {
        assert!(!plain.contains(ESCAPE), "{plain:?}");
    }

    let conflict_lines: Vec<&str> = conflict.lines().collect();

    assert!(
        conflict_lines.contains(
            &":: vlc-git-4.0.0.r39705.g978212a-1 and vlc-3.0.24-1 are in conflict. \
              Remove vlc? [y/N] error: unresolvable package conflicts detected"
        ),
        "{conflict_lines:#?}"
    );

    let provider_lines: Vec<&str> = provider.lines().collect();

    assert_eq!(
        provider_lines.get(2..6).unwrap(),
        [
            ":: There are 19 providers available for java-runtime:",
            ":: Repository extra",
            "   1) jdk-openjdk  2) jdk11-openjdk  3) jdk17-openjdk  4) jdk21-openjdk",
            "   5) jdk25-openjdk  6) jre-openjdk  7) jre11-openjdk  8) jre17-openjdk",
        ]
    );
    assert!(provider.contains("\r\nEnter a number (default=1): resolving dependencies..."));
    assert!(provider.ends_with("\r\n:: Proceed with installation? [Y/n] "));
}

fn final_lines(text: &str) -> Vec<String> {
    text.split_inclusive('\n').map(final_line).collect()
}

#[test]
fn a_redrawn_line_keeps_only_its_last_text() {
    assert_eq!(
        final_line(" core 0%\r core 50%\r core 100%\r\n"),
        " core 100%"
    );
    assert_eq!(final_line("done\r\n"), "done");
    assert_eq!(final_line("\u{1b}[1F a 0%\r\u{1b}[1E b\r"), " b");
    assert_eq!(final_line("\u{1b}[?25l"), "");
}

#[test]
fn pacman_s_progress_bars_leave_one_line_each() {
    let lines = final_lines(PACMAN_DOWNLOAD);

    for line in &lines {
        assert!(!line.contains(['\r', ESCAPE]), "{line:?}");
    }

    assert_eq!(
        lines.get(..2).unwrap(),
        [":: Synchronising package databases...", " core"]
    );
    assert!(
        lines.contains(&" bash-5.3.20-1-x86_64".to_owned()),
        "{lines:#?}"
    );
    assert_eq!(
        lines.iter().rfind(|line| !line.is_empty()).unwrap(),
        "(14/14) checking package integrity                 [######################] 100%"
    );
    assert!(lines.len() < 60, "{}", lines.len());
}

#[test]
fn systemctl_s_table_keeps_its_text() {
    let lines = final_lines(SYSTEMCTL_UNITS);

    assert_eq!(
        lines.get(..3).unwrap(),
        [
            "  UNIT           LOAD   ACTIVE SUB    DESCRIPTION          ",
            "  basic.target   loaded active active Basic System",
            "  sysinit.target loaded active active System Initialization",
        ]
    );
}
