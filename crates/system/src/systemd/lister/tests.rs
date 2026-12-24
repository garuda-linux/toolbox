use super::cut_off;
use crate::bus::CallError;

/// The runtime cancels what did not start before it shut down.
#[tokio::test]
async fn a_cancelled_read_is_an_error_and_no_panic() {
    let read = tokio::spawn(core::future::pending::<()>());
    read.abort();

    let error = cut_off(read.await.unwrap_err());

    assert!(matches!(error, CallError::Bus { error: _ }), "{error:?}");
}

#[tokio::test]
#[should_panic(expected = "a unit file broke the read")]
async fn a_panicking_read_panics_on() {
    let read = tokio::spawn(async { panic!("a unit file broke the read") });
    let failed = read.await.unwrap_err();

    cut_off(failed);
}
