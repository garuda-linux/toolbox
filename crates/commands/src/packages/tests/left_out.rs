use toolbox_core::ChangeSet;
use toolbox_plan::Toggle;

use super::super::wish::{left_out, left_out_of};
use super::super::{change, change_onto};
use super::{args, name, removed, snapshot};

#[test]
fn a_package_that_is_as_asked_already_is_left_out_of_the_others() {
    assert_eq!(removed("inkscape gimp"), ["gimp"]);
    assert_eq!(
        left_out(
            &args("inkscape gimp").packages,
            Toggle::Off,
            &snapshot(),
            &ChangeSet::default()
        ),
        ["`inkscape` is not installed, it is left out"]
    );
}

#[test]
fn a_refused_change_leaves_nothing_out() {
    let typed = args("inkscape gimp nosuch");
    let planned = change(&typed, Toggle::On, &snapshot());

    assert!(planned.is_err(), "{planned:?}");
    assert_eq!(
        left_out_of(&planned, &typed.packages, Toggle::On, &snapshot()),
        Vec::<String>::new()
    );
}

#[test]
fn a_package_taken_back_is_not_named_as_left_out() {
    let mut changes = ChangeSet::default();
    change_onto(&[name("gimp")], Toggle::Off, &snapshot(), &mut changes).unwrap();
    let typed = args("gimp krita inkscape");

    assert_eq!(
        left_out(&typed.packages, Toggle::On, &snapshot(), &changes),
        ["`krita` is installed, it is left out"]
    );
}
