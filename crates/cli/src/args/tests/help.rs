fn help_of(path: &[&str]) -> String {
    let mut top = crate::command();
    top.build();

    path.iter()
        .fold(&mut top, |command, name| {
            command
                .find_subcommand_mut(name)
                .unwrap_or_else(|| panic!("no subcommand {name}"))
        })
        .render_long_help()
        .to_string()
}

#[test]
fn diagnostics_offers_no_json() {
    assert!(!help_of(&["diagnostics"]).contains("--json"));
}

#[test]
fn every_example_of_the_help_parses() {
    let mut top = crate::command();
    top.build();
    let mut pending = vec![&top];
    let mut examples = 0_usize;

    while let Some(command) = pending.pop() {
        let after = command
            .get_after_help()
            .map(ToString::to_string)
            .unwrap_or_default();

        for example in after
            .lines()
            .filter_map(|line| line.trim().split("  ").next())
        {
            let Some(words) = example.strip_prefix("garuda-toolbox") else {
                continue;
            };

            let words: Vec<&str> = words
                .split('"')
                .enumerate()
                .flat_map(|(at, part)| {
                    if at % 2 == 1 {
                        vec![part]
                    } else {
                        part.split_whitespace().collect()
                    }
                })
                .take_while(|word| !matches!(*word, ">" | "|"))
                .collect();

            super::parse(&words).unwrap_or_else(|error| panic!("`{example}`: {error}"));
            examples += 1_usize;
        }

        pending.extend(command.get_subcommands());
    }

    assert!(examples > 100_usize, "only {examples} examples were found");
}

#[test]
fn the_value_of_settings_set_points_at_its_key_not_at_itself() {
    let help = help_of(&["settings", "set"]);

    assert!(help.contains("as its key above says"), "{help}");
}

#[test]
fn only_adding_a_kernel_parameter_takes_force() {
    assert!(help_of(&["boot", "param", "add"]).contains("--force"));
    assert!(!help_of(&["boot", "param", "remove"]).contains("--force"));
    super::parse(&["boot", "param", "remove", "quiet", "--force"]).unwrap_err();
}
