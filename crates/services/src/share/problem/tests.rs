use std::io;
use std::sync::Arc;

use toolbox_https::ClientError;
use toolbox_privatebin::{RequestError, SealError, UploadError};
use toolbox_state::diagnostics::UploadFailure;

use super::UploadProblem;

#[test]
fn each_upload_error_has_its_code_and_the_words_behind_it() {
    let cases = [
        (
            UploadError::Transport(RequestError::NoAnswer(Arc::new(ClientError::Io(
                io::Error::other("dns failed"),
            )))),
            UploadFailure::Network,
            Some("io: dns failed"),
        ),
        (
            UploadError::Transport(RequestError::Unreadable(Arc::new(ClientError::Io(
                io::Error::other("reset"),
            )))),
            UploadFailure::Network,
            Some("the answer could not be read: io: reset"),
        ),
        (
            UploadError::Refused(toolbox_text::plain("Paste is limited to 10 MiB")),
            UploadFailure::Refused,
            Some("Paste is limited to 10 MiB"),
        ),
        (UploadError::BadAnswer, UploadFailure::BadAnswer, None),
        (
            UploadError::Seal(SealError::NoRandomness),
            UploadFailure::Seal,
            Some("the system gave no random numbers"),
        ),
    ];

    for (error, kind, detail) in cases {
        let problem = UploadProblem::from(error);

        assert_eq!((problem.kind(), problem.detail()), (kind, detail));
    }
}

#[test]
fn an_upload_that_stopped_has_no_words() {
    let stopped = UploadProblem::Stopped;

    assert_eq!(
        (stopped.kind(), stopped.detail()),
        (UploadFailure::Stopped, None)
    );
}
