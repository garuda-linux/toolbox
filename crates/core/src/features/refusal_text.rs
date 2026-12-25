//! What every page's refusal shares: a code from its strum name, and the
//! id of its text. Each id is written out in full, so grep and the catalog
//! checks see every one.

#[cfg(test)]
mod tests;

use toolbox_plan::Protection;

use super::ReasonCode;

/// A refusal and what its text names as `$name`.
///
/// A rule that refuses on account of another package, such as a protected
/// dependency, names that one, so the subject comes from the rule and not
/// from the click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused<R, S = String> {
    pub refusal: R,
    pub subject: S,
}

pub trait RefusalText: Copy + Into<&'static str> {
    /// The id of the text that names this refusal, `None` for a refusal
    /// that no window words, because its page never shows it.
    fn text_id(self) -> Option<&'static str>;

    fn code(self) -> &'static str {
        self.into()
    }

    /// Why a protected package stays, the `$why` of its text.
    fn protection(self) -> Option<Protection> {
        None
    }
}

impl<R, S> Refused<R, S> {
    pub const fn new(refusal: R, subject: S) -> Self {
        Self { refusal, subject }
    }
}

impl RefusalText for super::boot::Refusal {
    fn text_id(self) -> Option<&'static str> {
        Some(match self {
            Self::Unavailable => "boot-refused-unavailable",
            Self::CustomCommandLine => "boot-refused-custom-command-line",
            Self::TooManyParameters => "boot-refused-too-many-parameters",
            Self::UnknownTheme => "boot-refused-unknown-theme",
            Self::NoKernelCmdline => "boot-refused-no-kernel-cmdline",
            Self::CustomKernelCmdline => "boot-refused-custom-kernel-cmdline",
            Self::ProtectedParameter => "boot-refused-protected-parameter",
            Self::Remembers => "boot-refused-remembers",
            Self::KernelLeaving => "boot-refused-kernel-leaving",
        })
    }
}

impl RefusalText for super::bootrepair::Refusal {
    fn text_id(self) -> Option<&'static str> {
        Some(match self {
            Self::NotOffered => "repair-refused-not-offered",
            Self::Unavailable => "repair-refused-unavailable",
            Self::UnknownSystem => "repair-refused-unknown-system",
            Self::InUse => "repair-refused-in-use",
            Self::UnknownTarget => "repair-refused-unknown-target",
            Self::NoPassphrase => "repair-refused-empty",
        })
    }
}

impl RefusalText for super::kernels::Refusal {
    fn text_id(self) -> Option<&'static str> {
        match self {
            Self::Package(refusal) => refusal.text_id(),
            Self::Running => Some("kernels-refusal-running"),
            Self::RunningUnknown => Some("kernels-refusal-running-unknown"),
            Self::LastKernel => Some("kernels-refusal-last-kernel"),
            Self::DefaultQueued => Some("kernels-refusal-default-queued"),
        }
    }

    fn protection(self) -> Option<Protection> {
        match self {
            Self::Package(refusal) => refusal.protection(),
            Self::Running | Self::RunningUnknown | Self::LastKernel | Self::DefaultQueued => None,
        }
    }
}

impl RefusalText for super::locales::Refusal {
    fn text_id(self) -> Option<&'static str> {
        match self {
            Self::Package(refusal) => refusal.text_id(),
            Self::SystemLocale => Some("locales-refused-system-locale"),
            Self::Category(_) => Some("locales-refused-category"),
            Self::LastLocale => Some("locales-refused-last-locale"),
            Self::NotEnabled => Some("locales-refused-not-enabled"),
            Self::SystemUnread => Some("locales-refused-system-unread"),
            Self::PackNotListed => Some("locales-refused-pack-not-listed"),
        }
    }

    fn protection(self) -> Option<Protection> {
        match self {
            Self::Package(refusal) => refusal.protection(),
            Self::SystemLocale
            | Self::Category(_)
            | Self::LastLocale
            | Self::NotEnabled
            | Self::SystemUnread
            | Self::PackNotListed => None,
        }
    }
}

impl RefusalText for super::network::Refusal {
    fn text_id(self) -> Option<&'static str> {
        match self {
            Self::Package(refusal) => refusal.text_id(),
            Self::OtherFile => Some("network-refused-other-file"),
            Self::NotListed => Some("network-refused-not-listed"),
            Self::Unavailable => Some("network-refused-unavailable"),
            Self::Busy => Some("common-busy-not-run"),
        }
    }

    fn protection(self) -> Option<Protection> {
        match self {
            Self::Package(refusal) => refusal.protection(),
            Self::OtherFile | Self::NotListed | Self::Unavailable | Self::Busy => None,
        }
    }
}

impl RefusalText for super::users::Refusal {
    fn text_id(self) -> Option<&'static str> {
        Some(match self {
            Self::Unavailable => "users-refused-unavailable",
            Self::UnknownUser => "users-refused-unknown-user",
            Self::UnknownGroup => "users-refused-unknown-group",
            Self::Root => "users-refused-root",
            Self::CurrentUser => "users-refused-current-user",
            Self::CurrentUserHome => "users-refused-current-user-home",
            Self::OwnAccountUnknown => "users-refused-own-account-unknown",
            Self::SystemAccount => "users-refused-system-account",
            Self::OutsideUserRange => "users-refused-outside-user-range",
            Self::LastAdmin => "users-refused-last-admin",
            Self::LastAdminLock => "users-refused-last-admin-lock",
            Self::LockStateUnknown => "users-refused-lock-state-unknown",
            Self::PrimaryGroup => "users-refused-primary-group",
            Self::SystemGroup => "users-refused-system-group",
            Self::UserExists => "users-refused-user-exists",
            Self::GroupExists => "users-refused-group-exists",
            Self::ShellNotListed => "users-refused-shell-not-listed",
            Self::ShellsUnread => "users-refused-shells-unread",
            Self::UidInUse => "users-refused-uid-in-use",
            Self::UidOutOfRange => "users-refused-uid-out-of-range",
            Self::HomeTaken => "users-refused-home-taken",
            Self::HomeInsideAnother => "users-refused-home-inside-another",
            Self::HomeAroundAnother => "users-refused-home-around-another",
            Self::HomeOverlapsOwn => "users-refused-home-overlaps-own",
            Self::HomeNotDeletable => "users-refused-home-not-deletable",
            Self::HomeHoldsAnother => "users-refused-home-holds-another",
            Self::UserLeaving => "users-refused-user-leaving",
            Self::GroupLeaving => "users-refused-group-leaving",
            Self::Busy => "users-refused-busy",
        })
    }
}

/// A protected package shares one text with the toggle pages.
impl RefusalText for super::packages::queue::Refusal {
    fn text_id(self) -> Option<&'static str> {
        Some(match self {
            Self::Protected(_) => "protected-refused",
            Self::TakesAlong(_) => "protected-along",
            Self::NotOffered => "packages-refused-not-offered",
            Self::Unread => "packages-refused-unread",
            Self::RunningKernel => "kernels-refusal-running",
            Self::RunningUnknown => "packages-refused-running-unknown",
            Self::LastKernel => "kernels-refusal-last-kernel",
            Self::DefaultQueued => "kernels-refusal-default-queued",
            Self::Conflicts => "packages-refused-conflicts",
            Self::NeedsConflicting => "packages-refused-needs-conflicting",
            Self::ConflictsQueued => "packages-refused-conflicts-queued",
            Self::Twice => "packages-refused-twice",
            Self::NeedsLeaving => "packages-refused-needs-leaving",
            Self::NeededBy => "packages-refused-needed-by",
            Self::ServiceQueued => "packages-refused-service-queued",
            Self::OwnerLeaving => "packages-refused-owner-leaving",
            Self::MakesRoom => "packages-refused-makes-room",
        })
    }

    fn protection(self) -> Option<Protection> {
        match self {
            Self::Protected(why) | Self::TakesAlong(why) => Some(why),
            Self::NotOffered
            | Self::Unread
            | Self::RunningKernel
            | Self::RunningUnknown
            | Self::LastKernel
            | Self::DefaultQueued
            | Self::Conflicts
            | Self::NeedsConflicting
            | Self::ConflictsQueued
            | Self::Twice
            | Self::NeedsLeaving
            | Self::NeededBy
            | Self::ServiceQueued
            | Self::OwnerLeaving
            | Self::MakesRoom => None,
        }
    }
}

/// A switch that meets another page's rule shows that page's text. The Unknown
/// and Unmet refusals have none: no page words them, as an unknown entry has no
/// row and an unmet switch rests.
impl RefusalText for super::toggles::Refusal {
    fn text_id(self) -> Option<&'static str> {
        match self {
            Self::Account(refusal) => refusal.text_id(),
            Self::Kernel(refusal) => refusal.text_id(),
            Self::Protected(_) => Some("protected-refused"),
            Self::TakesAlong(_) => Some("protected-along"),
            Self::Package(refusal) => refusal.text_id(),
            Self::Unknown | Self::Unmet => None,
        }
    }

    fn protection(self) -> Option<Protection> {
        match self {
            Self::Kernel(refusal) => refusal.protection(),
            Self::Protected(why) | Self::TakesAlong(why) => Some(why),
            Self::Package(refusal) => refusal.protection(),
            Self::Account(_) | Self::Unknown | Self::Unmet => None,
        }
    }
}

/// The boot edit that asks first has no text: the Boot page asks in a
/// question and never words that refusal.
impl RefusalText for super::boot::edit::EditCode {
    fn text_id(self) -> Option<&'static str> {
        match self {
            Self::Refused(refusal) => refusal.text_id(),
            Self::Rule(reason) => Some(boot_rule_id(reason)),
            Self::NeedsConfirm => None,
        }
    }
}

impl RefusalText for super::configs::Refusal {
    fn text_id(self) -> Option<&'static str> {
        Some(match self {
            Self::Unknown => "configs-refused-unknown",
            Self::Busy => "configs-problem-busy",
            Self::ReadOnly => "configs-problem-read-only",
        })
    }
}

impl RefusalText for super::configs::session::ProblemCode {
    fn text_id(self) -> Option<&'static str> {
        Some(match self {
            Self::Dismissed => "configs-problem-dismissed",
            Self::Denied => "configs-problem-denied",
            Self::NoAgent => "configs-problem-no-agent",
            Self::HelperMissing => "configs-problem-helper-missing",
            Self::Broken => "configs-problem-broken",
            Self::Missing => "configs-problem-missing",
            Self::Link => "configs-problem-link",
            Self::Dangling => "configs-problem-dangling",
            Self::Outside => "configs-problem-outside",
            Self::NotRegular => "configs-problem-not-regular",
            Self::TooLarge => "configs-problem-too-large",
            Self::NotText => "configs-problem-not-text",
            Self::NotWritable => "configs-problem-not-writable",
            Self::NoEditor => "configs-problem-no-editor",
            Self::Busy => "configs-problem-busy",
            Self::EditorFailed => "configs-problem-editor-failed",
            Self::WriteFailed => "configs-problem-write-failed",
            Self::CopyFailed => "configs-problem-copy-failed",
            Self::EditNotText => "configs-problem-edit-not-text",
            Self::EditTooLarge => "configs-problem-edit-too-large",
            Self::EditUnread => "configs-problem-edit-unread",
            Self::ReadFailed => "configs-problem-read-failed",
            Self::NoHome => "configs-problem-no-home",
            Self::Cancelled => "configs-problem-cancelled",
            Self::Failed => "configs-problem-failed",
            Self::HelperStart => "configs-problem-helper-start",
            Self::HelperTooLong => "configs-problem-helper-too-long",
            Self::HelperPkexec => "configs-problem-helper-pkexec",
            Self::HelperEnded => "configs-problem-helper-ended",
            Self::HelperUnreadable => "configs-problem-helper-unreadable",
            Self::HelperStopped => "configs-problem-helper-stopped",
        })
    }
}

/// A field's rule shows the text of that field, a refusal the page's own.
impl RefusalText for super::users::input::InputProblem {
    fn text_id(self) -> Option<&'static str> {
        match self {
            Self::Name(reason) => Some(user_name_id(reason)),
            Self::FullName(rule) => Some(full_name_id(rule)),
            Self::Home(rule) => Some(home_id(rule)),
            Self::Refused(refusal) => refusal.text_id(),
            Self::UidInvalid => Some("users-refused-uid-invalid"),
        }
    }
}

impl From<super::users::input::InputProblem> for &'static str {
    fn from(problem: super::users::input::InputProblem) -> Self {
        use super::users::input::InputProblem;

        match problem {
            InputProblem::Name(rule) => rule.code(),
            InputProblem::FullName(rule) => rule.into_str(),
            InputProblem::Home(rule) => rule.into_str(),
            InputProblem::Refused(refusal) => refusal.code(),
            InputProblem::UidInvalid => "uid-invalid",
        }
    }
}

/// The text of why `protection` keeps a package, the `$why` of
/// `protected-refused` and `protected-along`.
pub const fn protection_text_id(protection: Protection) -> &'static str {
    match protection {
        Protection::Boot => "protected-boot",
        Protection::Root => "protected-root",
        Protection::Login => "protected-login",
        Protection::Network => "protected-network",
        Protection::PackageManager => "protected-package-manager",
        Protection::Desktop => "protected-desktop",
    }
}

/// The boot values that break a rule name it in the boot page's words.
const fn boot_rule_id(reason: ReasonCode) -> &'static str {
    match reason {
        ReasonCode::Empty => "boot-refused-empty",
        ReasonCode::TooLong => "boot-refused-too-long",
        ReasonCode::InvalidStart | ReasonCode::InvalidCharacter => "boot-refused-invalid-character",
        ReasonCode::InvalidPath => "boot-refused-invalid-path",
        ReasonCode::WrongType => "boot-refused-wrong-type",
        ReasonCode::Invalid => "boot-refused-invalid",
    }
}

const fn user_name_id(reason: ReasonCode) -> &'static str {
    match reason {
        ReasonCode::Empty => "users-name-empty",
        ReasonCode::TooLong => "users-name-too-long",
        ReasonCode::InvalidStart => "users-name-invalid-start",
        ReasonCode::InvalidCharacter => "users-name-invalid-character",
        ReasonCode::InvalidPath | ReasonCode::WrongType | ReasonCode::Invalid => {
            "users-name-invalid"
        }
    }
}

const fn full_name_id(rule: toolbox_plan::InvalidFullNameError) -> &'static str {
    use toolbox_plan::InvalidFullNameError;

    match rule {
        InvalidFullNameError::TooLong { max: _ } => "users-full-name-too-long",
        InvalidFullNameError::InvalidCharacter(_) => "users-full-name-invalid-character",
        InvalidFullNameError::LeadingDash => "users-full-name-leading-dash",
        InvalidFullNameError::OuterBlank => "users-full-name-outer-blank",
    }
}

const fn home_id(rule: toolbox_plan::InvalidHomeDirectoryError) -> &'static str {
    use toolbox_plan::InvalidHomeDirectoryError;

    match rule {
        InvalidHomeDirectoryError::Empty => "users-home-empty",
        InvalidHomeDirectoryError::TooLong { max: _ } => "users-home-too-long",
        InvalidHomeDirectoryError::NotAbsolute => "users-home-not-absolute",
        InvalidHomeDirectoryError::InvalidCharacter(_) => "users-home-invalid-character",
        InvalidHomeDirectoryError::InvalidComponent => "users-home-invalid-component",
        InvalidHomeDirectoryError::OuterBlank => "users-home-outer-blank",
        InvalidHomeDirectoryError::OutsideRoots => "users-home-outside-roots",
    }
}
