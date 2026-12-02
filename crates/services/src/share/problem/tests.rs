use std::io;
use std::sync::Arc;

use toolbox_https::ClientError;
use toolbox_privatebin::{RequestError, SealError, UploadError};
use toolbox_state::diagnostics::UploadFailure;

use super::UploadProblem;

fn problem(kind: UploadFailure, detail: Option<&str>) -> UploadProblem {
    UploadProblem {
        kind,
        detail: detail.map(str::to_owned),
    }
}

#[test]
fn each_upload_error_has_its_code_and_the_words_behind_it() {
    let cases = [
        (
            UploadError::Transport(RequestError::NoAnswer(Arc::new(ClientError::Io(
                io::Error::other("dns failed"),
            )))),
            problem(UploadFailure::Network, Some("io: dns failed")),
        ),
        (
            UploadError::Transport(RequestError::Unreadable(Arc::new(ClientError::Io(
                io::Error::other("reset"),
            )))),
            problem(
                UploadFailure::Network,
                Some("the answer could not be read: io: reset"),
            ),
        ),
        (
            UploadError::Refused(toolbox_text::plain("Paste is limited to 10 MiB")),
            problem(UploadFailure::Refused, Some("Paste is limited to 10 MiB")),
        ),
        (
            UploadError::BadAnswer,
            problem(UploadFailure::BadAnswer, None),
        ),
        (
            UploadError::Seal(SealError::NoRandomness),
            problem(
                UploadFailure::Seal,
                Some("the system gave no random numbers"),
            ),
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(UploadProblem::from(error), expected);
    }
}

#[test]
fn an_upload_that_stopped_has_no_words() {
    assert_eq!(
        UploadProblem::stopped(),
        problem(UploadFailure::Stopped, None)
    );
}
