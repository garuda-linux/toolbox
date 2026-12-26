use crate::protocol::{PROTOCOL_VERSION, RequestError, names_older_app};

#[test]
fn only_a_helper_newer_than_the_app_names_an_older_app() {
    let reason = |got| {
        RequestError::VersionMismatch {
            expected: PROTOCOL_VERSION,
            got,
        }
        .to_string()
    };

    assert!(names_older_app(&reason(PROTOCOL_VERSION - 1)));
    assert!(!names_older_app(&reason(PROTOCOL_VERSION + 1)));
    assert!(!names_older_app(&RequestError::NoSteps.to_string()));
}

/// Apps in use read these words from the helper of a later version.
#[test]
fn the_words_of_a_version_mismatch_stay_as_they_are() {
    let mismatch = RequestError::VersionMismatch {
        expected: 39,
        got: 38,
    };

    assert_eq!(
        mismatch.to_string(),
        "protocol version 38 does not match the helper's 39"
    );
}
