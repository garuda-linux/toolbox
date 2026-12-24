use super::KernelParameters;
use crate::KernelParameter;

fn removed(line: &str, parameter: &str) -> String {
    KernelParameters::parse(line)
        .unwrap()
        .removing(parameter)
        .to_string()
}

#[test]
fn a_name_without_a_value_removes_the_parameter_whatever_its_value() {
    assert_eq!(removed("gtb_test=1 quiet", "gtb_test"), "quiet");
    assert_eq!(removed("quiet loglevel=3 loglevel=4", "loglevel"), "quiet");
    assert_eq!(removed("quiet splash", "quiet"), "splash");
}

#[test]
fn a_name_with_a_value_removes_that_value_alone() {
    assert_eq!(
        removed("console=tty0 console=ttyS0 quiet", "console=ttyS0"),
        "console=tty0 quiet"
    );
}

#[test]
fn another_name_that_starts_alike_stays() {
    assert_eq!(
        removed("quietly gtb_test_x=1", "quiet"),
        "quietly gtb_test_x=1"
    );
    assert_eq!(removed("gtb_test_x=1", "gtb_test"), "gtb_test_x=1");
}

#[test]
fn a_word_goes_back_to_its_place_in_the_line() {
    let line = KernelParameters::parse("loglevel=3 quiet splash").unwrap();
    let with = |kept: &str, word: &str| {
        KernelParameters::parse(kept)
            .unwrap()
            .with_as_in(KernelParameter::new(word).unwrap(), &line)
            .unwrap()
            .to_string()
    };

    assert_eq!(
        with("quiet splash", "loglevel=3"),
        "loglevel=3 quiet splash"
    );
    assert_eq!(
        with("loglevel=3 splash gt=1", "quiet"),
        "loglevel=3 quiet splash gt=1"
    );
    assert_eq!(with("gt=1", "splash"), "splash gt=1");
    assert_eq!(with("quiet", "gt=1"), "quiet gt=1");
}
