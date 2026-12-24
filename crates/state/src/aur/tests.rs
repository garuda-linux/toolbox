use toolbox_plan::PackageName;

use super::AurPackage;
use crate::packages::OptionalDependency;

fn with_optional(lines: &[&str]) -> AurPackage {
    AurPackage {
        name: PackageName::new("yay").unwrap(),
        version: toolbox_text::plain("12.0-1"),
        description: toolbox_text::plain("About yay"),
        url: None,
        votes: 0,
        popularity: 0.0,
        out_of_date: None,
        maintainer: None,
        first_submitted: None,
        last_modified: None,
        depends: Vec::new(),
        make_depends: Vec::new(),
        opt_depends: lines.iter().map(|line| toolbox_text::plain(line)).collect(),
        provides: Vec::new(),
        conflicts: Vec::new(),
        licenses: Vec::new(),
        keywords: Vec::new(),
    }
}

#[test]
fn an_optional_dependency_splits_into_its_name_and_what_it_adds() {
    let package = with_optional(&["git: for -git packages", "sudo", "no name: at all"]);

    assert_eq!(
        package.optional().collect::<Vec<_>>(),
        [
            OptionalDependency {
                name: PackageName::new("git").unwrap(),
                reason: toolbox_text::plain("for -git packages"),
            },
            OptionalDependency {
                name: PackageName::new("sudo").unwrap(),
                reason: toolbox_text::plain(""),
            },
        ]
    );
}
