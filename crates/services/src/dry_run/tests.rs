use std::sync::Arc;

use toolbox_system::mirrors::MirrorRanking as _;

use super::{DryRunAddress, SampleMirrors};
use crate::address::lookup_address;

#[test]
fn the_dry_run_ranks_a_fixed_list_at_once() {
    let mirrorlist = SampleMirrors.rank(&Arc::default()).unwrap();

    assert!(mirrorlist.as_str().contains("Server = https://"));
}

#[test]
fn the_stand_in_answer_holds_an_address() {
    assert_eq!(
        lookup_address(&DryRunAddress).unwrap().to_string(),
        "203.0.113.7"
    );
}
