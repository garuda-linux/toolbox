use core::fmt::Write as _;

use toolbox_cli::Exit;
use toolbox_plan::VariantArray as _;

use super::drift;

/// The table as `docs/src/cli.md` writes it, with every code but `skipped`.
fn table(skipped: Option<Exit>) -> String {
    let mut text = String::from(
        "## Other\n\n| 1 | `elsewhere` | x |\n\n### Exit codes\n\nIntro.\n\n\
         | Code | Reason | Meaning |\n| ---- | ------ | ------- |\n",
    );

    for exit in Exit::VARIANTS.iter().filter(|exit| Some(**exit) != skipped) {
        writeln!(
            text,
            "| {:<4} | `{}` | {}. |",
            exit.code(),
            exit.reason(),
            exit.meaning()
        )
        .unwrap();
    }

    text.push_str("\nA read that prints an `error:` line ends with 1.\n");
    text
}

#[test]
fn the_guide_s_table_matches_the_exit_codes() {
    assert_eq!(drift(&table(None)), Vec::<String>::new());
    assert_eq!(
        drift(&std::fs::read_to_string(crate::root().join(super::GUIDE)).unwrap()),
        Vec::<String>::new()
    );
}

#[test]
fn a_missing_row_is_drift() {
    assert_eq!(
        drift(&table(Some(Exit::Terminated))),
        ["docs/src/cli.md lacks exit code 143 `terminated`"]
    );
}

#[test]
fn a_row_with_another_code_or_reason_is_drift() {
    let changed = table(None).replace("| 6    | `denied`", "| 7    | `denied`");

    assert_eq!(
        drift(&changed),
        [
            "docs/src/cli.md lacks exit code 6 `denied`",
            "docs/src/cli.md lists exit code 7 `denied`, which the command line never gives",
        ]
    );
}
