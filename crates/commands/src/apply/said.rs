//! What the helper's failures and pkexec's refusals mean, for text and
//! JSON alike.

use toolbox_core::features::console::HelperFailure;
use toolbox_system::pkexec::Refusal;

/// What a failed helper means. Its own words show only with `--verbose`.
pub(super) const fn failed(kind: HelperFailure) -> &'static str {
    match kind {
        HelperFailure::MissingSecret => "a step needs a password that was not given",
        HelperFailure::Start => "the helper did not start",
        HelperFailure::Pkexec => "pkexec cannot run on this system",
        HelperFailure::NoPipes => "the helper could not be talked to",
        HelperFailure::Lost | HelperFailure::Ended => "the helper ended before the change was done",
        HelperFailure::UserSteps => "the steps run as you stopped",
    }
}

/// What pkexec's refusal means, and what helps.
pub(super) const fn refused(refusal: Refusal) -> (&'static str, &'static str) {
    match refusal {
        Refusal::Dismissed => (
            "the password dialog was closed",
            "run it again and enter your password",
        ),
        Refusal::Denied => (
            "the password dialog was closed, the password was wrong, or you are no administrator",
            "an administrator is a member of the group wheel",
        ),
        Refusal::NoAgent => (
            "no password dialog could appear",
            "run it in a terminal, or in a desktop session with a polkit agent",
        ),
        Refusal::HelperMissing => ("the helper is not installed", "reinstall garuda-toolbox"),
        Refusal::Broken => (
            "pkexec cannot run on this system",
            "check that pkexec is installed and setuid root",
        ),
    }
}
