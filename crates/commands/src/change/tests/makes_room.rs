use toolbox_catalog::Requires;
use toolbox_core::features::Refused;
use toolbox_core::features::packages::queue::Refusal as Rule;
use toolbox_core::features::toggles::{Refusal, Subject};
use toolbox_plan::PackageName;

use super::super::toggle_refused;

#[test]
fn a_switch_whose_removal_a_build_needs_names_the_build() {
    let build = Subject::Package(PackageName::new("docker-edge-bin").unwrap());
    let refused = toggle_refused(
        &Refused::new(Refusal::Package(Rule::MakesRoom), build),
        || Requires::Nothing,
    );

    assert_eq!(
        refused.message(),
        "the package has to go, as the queued docker-edge-bin conflicts with it. Take \
         docker-edge-bin back first."
    );
}
