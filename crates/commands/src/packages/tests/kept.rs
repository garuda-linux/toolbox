use toolbox_core::features::packages::queue::Refusal;

use super::super::kept_package;

#[test]
fn a_conflict_of_a_dependency_names_all_three_packages() {
    let along = Some("pulseaudio, pipewire-pulse");
    let refused = kept_package("pulseaudio-support", Refusal::NeedsConflicting, along);

    assert_eq!(
        refused.message(),
        "pulseaudio-support needs the first of pulseaudio, pipewire-pulse, which conflicts with \
         the second, and that one stays installed."
    );
}

/// Not the words of an unknown running kernel, which a restart would help.
#[test]
fn unread_packages_are_named_as_the_reason() {
    let refused = kept_package("docker", Refusal::Unread, None);

    assert_eq!(
        refused.message(),
        "docker is left as it is: the installed packages and what they need could not be read. \
         Try again."
    );
}

#[test]
fn a_package_no_repository_offers_is_named_as_that() {
    let refused = kept_package("docker", Refusal::NotOffered, None);

    assert_eq!(
        refused.message(),
        "no configured repository offers docker, so it cannot be installed."
    );
}
