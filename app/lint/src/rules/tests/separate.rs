use super::count;

const RULE: &str = "separate-statements";

/// A function that is long enough for the rule, ending in `steps`.
fn long(steps: &str) -> String {
    format!("fn f() {{\n    one();\n    two();\n    three();\n{steps}}}\n")
}

#[test]
fn single_line_statements_pass() {
    let text = long("    let a = 1;\n    let b = 2;\n    let c = a + b;\n");
    assert_eq!(count(RULE, &text), 0);
}

#[test]
fn multiline_statement_without_blank_line_is_reported() {
    let text = long("    let map = data\n        .as_object()?;\n    let next = 1;\n");
    assert_eq!(count(RULE, &text), 1);
}

#[test]
fn multiline_statement_with_blank_line_passes() {
    let text = long("    let map = data\n        .as_object()?;\n\n    let next = 1;\n");
    assert_eq!(count(RULE, &text), 0);
}

#[test]
fn comment_between_passes() {
    let text = long(
        "    let map = data\n        .as_object()?;\n    // The entries follow.\n    let next = 1;\n",
    );

    assert_eq!(count(RULE, &text), 0);
}

#[test]
fn only_a_multiline_previous_statement_counts() {
    let short_then_long = long("    let a = 1;\n    let map = data\n        .as_object()?;\n");
    assert_eq!(count(RULE, &short_then_long), 0);
}

#[test]
fn builder_chains_ending_in_semicolon_pass() {
    let call_then_let = long(
        "    entries.sort_by(|left, right| {\n        left.cmp(right)\n    });\n    let index = 1;\n",
    );

    assert_eq!(count(RULE, &call_then_let), 0);
}

#[test]
fn closing_block_without_blank_line_is_reported() {
    for steps in [
        "    if ready {\n        go();\n    }\n    let next = 1;\n",
        "    for item in items {\n        take(item);\n    }\n    done();\n",
        "    match code {\n        0 => ok(),\n        _ => err(),\n    }\n    cleanup();\n",
    ] {
        assert_eq!(count(RULE, &long(steps)), 1, "{steps}");
    }
}

#[test]
fn closing_block_with_blank_line_passes() {
    let text = long("    if ready {\n        go();\n    }\n\n    let next = 1;\n");
    assert_eq!(count(RULE, &text), 0);
}

#[test]
fn single_line_block_passes() {
    let text = long("    if ready { go(); }\n    let next = 1;\n");
    assert_eq!(count(RULE, &text), 0);
}

#[test]
fn multiline_let_before_any_statement_counts() {
    let text = long(
        "    let entries = items\n        .iter()\n        .collect::<Vec<_>>();\n    entries.sort();\n",
    );

    assert_eq!(count(RULE, &text), 1);
}

#[test]
fn findings_name_the_block_and_point_at_the_next_statement() {
    let text = long("    if ready {\n        go();\n    }\n    let next = 1;\n");
    let findings = crate::rules::lint_text(&text);
    let hit = findings.iter().find(|finding| finding.rule == RULE);

    assert_eq!(
        hit.map(|finding| (finding.problem.as_str(), finding.at.row, finding.at.column)),
        Some(("Multiline block touches the next statement.", 7, 4))
    );
}

#[test]
fn a_block_of_three_statements_passes_and_one_of_four_is_reported() {
    let guarded = "    if ready {\n        go();\n    }\n";

    for (tail, found) in [
        ("    one();\n    two();\n", 0),
        ("    one();\n    two()\n", 0),
        ("    one();\n    two();\n    three();\n", 1),
        ("    one();\n    two();\n    three()\n", 1),
    ] {
        let text = format!("fn f() {{\n{guarded}{tail}}}\n");
        assert_eq!(count(RULE, &text), found, "{tail}");
    }
}

#[test]
fn a_comment_an_attribute_and_a_label_are_no_statements() {
    let text = "fn f() {\n    'steps: {\n        // The first step.\n        if ready {\n            go();\n        }\n        one(); // The second step.\n        #[cfg(unix)]\n        two();\n    }\n}\n";
    assert_eq!(count(RULE, text), 0);
}

#[test]
fn a_short_block_inside_a_long_one_passes_by_itself() {
    let short = "        if ready {\n            go();\n        }\n        one();\n";
    let closure = long(&format!("    let run = || {{\n{short}    }};\n"));
    assert_eq!(count(RULE, &closure), 0);

    let text = long(&format!("    loop {{\n{short}    }}\n    end();\n"));
    assert_eq!(count(RULE, &text), 1);
}

#[test]
fn guards_in_a_row_pass_however_they_leave() {
    for leave in [
        "return;",
        "return Err(error);",
        "break 'outer;",
        "continue;",
        "bail!(\"no\");",
        "anyhow::bail!(\"no\");",
        "unreachable!()",
        "log(1);\n        return; // The log says why.",
    ] {
        let guard = format!("    if a {{\n        {leave}\n    }}\n");
        let binding = format!("    let Some(b) = c else {{\n        {leave}\n    }};\n");
        let text = long(&format!("{guard}{guard}{binding}{binding}{guard}"));
        assert_eq!(count(RULE, &text), 0, "{leave}");
    }
}

#[test]
fn a_one_line_guard_below_a_guard_passes() {
    let text = long(
        "    if let Some(a) = b {\n        return a;\n    }\n    let Some(c) = d else { return };\n",
    );

    assert_eq!(count(RULE, &text), 0);
}

#[test]
fn a_guard_beside_another_statement_is_reported() {
    let guard = "    if a {\n        return;\n    }\n";

    for other in [
        "    if a {\n        go();\n    }\n",
        "    if a {\n        return;\n    } else {\n        return;\n    }\n",
        "    if a {\n        log!(\"no\");\n    }\n",
        "    if a {\n    }\n",
        "    for a in b {\n        return;\n    }\n",
        "    let Some(a) = b else {\n        std::process::exit(1);\n    };\n",
        "    let a = b\n        .c();\n",
    ] {
        let text = long(&format!("{guard}{other}"));
        assert_eq!(count(RULE, &text), 1, "guard first: {other}");

        let swapped = long(&format!("{other}{guard}"));
        assert_eq!(count(RULE, &swapped), 1, "guard second: {other}");
    }

    let text = long(&format!("{guard}    end();\n"));
    assert_eq!(count(RULE, &text), 1);
}
