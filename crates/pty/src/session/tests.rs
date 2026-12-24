use std::os::unix::process::ExitStatusExt as _;
use std::process::ExitStatus;

use super::Exit;

#[test]
fn exits_keep_their_code_or_signal() {
    assert_eq!(Exit::from(ExitStatus::from_raw(3 << 8)), Exit::Code(3));
    assert_eq!(Exit::from(ExitStatus::from_raw(9)), Exit::Signal(9));
}

/// A program stopped by SIGSTOP has neither a code nor a signal of its end.
#[test]
fn a_status_without_code_or_signal_is_a_failed_code() {
    let stopped = ExitStatus::from_raw((19 << 8) | 0x7f);

    assert_eq!((stopped.code(), stopped.signal()), (None, None));
    assert_eq!(Exit::from(stopped), Exit::Code(1));
}
