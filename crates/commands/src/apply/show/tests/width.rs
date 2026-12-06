use toolbox_plan::protocol::Outcome;

use super::{FIRST, begun, finished, output, plain_run, shown, started};

/// On a terminal a program's line wider than its pty would wrap past the
/// gutter, so it is cut at the pty's edge.
#[test]
fn a_line_wider_than_the_program_s_pty_is_cut_on_a_terminal() {
    let mut show = plain_run().width(Some(12));
    let text = shown(
        &mut show,
        &[started(), begun(FIRST), output("abcdefghijkl\r\n")],
    );

    assert!(text.ends_with("│  abcdefgh…\r\n"), "{text:?}");
}

#[test]
fn a_piped_line_is_never_cut() {
    let mut show = plain_run().plain(true).width(Some(12));
    let text = shown(
        &mut show,
        &[
            started(),
            begun(FIRST),
            output("abcdefghijkl\r\n"),
            finished(Outcome::Succeeded),
        ],
    );

    assert!(text.contains("│  abcdefghijkl\n"), "{text:?}");
}
