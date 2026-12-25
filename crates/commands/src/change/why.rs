//! The one line of each page rule. The command line has no window to show
//! the page's text, so these say the same in one line, from the `cli-*`
//! texts in `crates/services/i18n`. The command line speaks English.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use toolbox_catalog::Requires;
use toolbox_core::features::boot::Refusal as BootRefusal;
use toolbox_core::features::boot::edit::BootEditError;
use toolbox_core::features::bootrepair::Refusal as RepairRefusal;
use toolbox_core::features::locales::Refusal as LocaleRefusal;
use toolbox_core::features::network::{Refusal as DriverRefusal, SwitchRefusal};
use toolbox_core::features::users::Refusal as AccountRefusal;
use toolbox_plan::{KernelModule, NameKind, Reason};
use toolbox_services::i18n::{Arg, FALLBACK, text_in, text_with_in};

/// A switch the catalog lacks. The commands check the id first, so this
/// stays a fallback.
pub(super) fn switch_unknown() -> Cow<'static, str> {
    text_in(&FALLBACK, "cli-switch-unknown")
}

/// `needs` names the switches that are off: each of an `all` requirement,
/// one of an `any` one.
pub(super) fn switch_unmet(needs: &Requires) -> String {
    let joint = match needs {
        Requires::Any(_) => " or ",
        Requires::All(_) | Requires::Nothing => " and ",
    };

    let switches = needs
        .ids()
        .iter()
        .map(|id| format!("`{id}`"))
        .collect::<Vec<_>>()
        .join(joint);

    text_with_in(
        &FALLBACK,
        "cli-switch-unmet",
        &[("switches", Arg::from(switches.as_str()))],
    )
    .into_owned()
}

pub fn repair(refusal: RepairRefusal) -> Cow<'static, str> {
    text_in(&FALLBACK, repair_id(refusal))
}

pub fn account(refusal: AccountRefusal) -> Cow<'static, str> {
    text_in(&FALLBACK, account_id(refusal))
}

pub fn no_admin_group() -> Cow<'static, str> {
    text_in(&FALLBACK, "cli-account-no-admin-group")
}

/// The second password question was closed, so there is nothing to compare.
pub fn password_not_repeated() -> Cow<'static, str> {
    text_in(&FALLBACK, "cli-password-not-repeated")
}

pub fn locale(refusal: LocaleRefusal) -> Cow<'static, str> {
    let id = match refusal {
        LocaleRefusal::Category(categories) => {
            let variables = categories.to_string();
            return text_with_in(
                &FALLBACK,
                "cli-locale-category",
                &[("variables", Arg::from(variables.as_str()))],
            );
        }
        LocaleRefusal::SystemLocale => "cli-locale-system-locale",
        LocaleRefusal::LastLocale => "cli-locale-last-locale",
        LocaleRefusal::NotEnabled => "cli-locale-not-enabled",
        LocaleRefusal::SystemUnread => "cli-locale-system-unread",
        LocaleRefusal::PackNotListed => "cli-locale-pack-not-listed",
        LocaleRefusal::Package(_) => "cli-locale-package",
    };

    text_in(&FALLBACK, id)
}

/// `module` is the module as the user named it.
pub fn driver(refusal: DriverRefusal, module: &KernelModule) -> String {
    let id = match refusal {
        DriverRefusal::OtherFile => "cli-driver-other-file",
        DriverRefusal::NotListed => "cli-driver-not-listed",
        DriverRefusal::Unavailable => "cli-driver-unavailable",
        DriverRefusal::Busy => "cli-busy",
        DriverRefusal::Package(_) => "cli-driver-package",
    };

    module_text(id, module)
}

/// The line of a load or an unload, which names `module` as [`driver`]
/// does.
pub fn driver_switch(refusal: SwitchRefusal, module: &KernelModule) -> String {
    let id = match refusal {
        SwitchRefusal::NoNetworkManager => "cli-driver-no-network-manager",
        SwitchRefusal::NotListed => "cli-driver-not-listed",
        SwitchRefusal::AlreadyLoaded => "cli-driver-loaded",
        SwitchRefusal::NotLoaded => "cli-driver-not-loaded",
    };

    module_text(id, module)
}

fn module_text(id: &str, module: &KernelModule) -> String {
    text_with_in(&FALLBACK, id, &[("module", Arg::from(module.as_str()))]).into_owned()
}

/// `value` is the value as the user gave it, which the page's text names.
pub fn boot_edit(problem: &BootEditError, value: &str) -> String {
    let first = match problem {
        BootEditError::Invalid(invalid) => first_rule(invalid.kind()),
        BootEditError::Refused(_) | BootEditError::OutOfRange | BootEditError::NeedsConfirm => "",
    };

    text_with_in(
        &FALLBACK,
        boot_edit_id(problem),
        &[("value", Arg::from(value)), ("first", Arg::from(first))],
    )
    .into_owned()
}

/// The key of `cli-boot-invalid-start` that names what a boot value of
/// `kind` may start with.
const fn first_rule(kind: NameKind) -> &'static str {
    if matches!(kind, NameKind::KernelParameter) {
        "parameter"
    } else if matches!(kind, NameKind::MenuEntry) {
        "no-dash"
    } else {
        "letter-or-digit"
    }
}

/// `name` is the account or the group the Users page's text names.
pub(super) fn membership(refusal: AccountRefusal, name: &str) -> String {
    let why = account(refusal);
    text_with_in(
        &FALLBACK,
        "cli-membership",
        &[("name", Arg::from(name)), ("why", Arg::from(&why))],
    )
    .into_owned()
}

const fn repair_id(refusal: RepairRefusal) -> &'static str {
    match refusal {
        RepairRefusal::NotOffered => "cli-repair-not-offered",
        RepairRefusal::Unavailable => "cli-repair-unavailable",
        RepairRefusal::UnknownSystem => "cli-repair-unknown-system",
        RepairRefusal::InUse => "cli-repair-in-use",
        RepairRefusal::UnknownTarget => "cli-repair-unknown-target",
        RepairRefusal::NoPassphrase => "cli-repair-no-passphrase",
    }
}

const fn account_id(refusal: AccountRefusal) -> &'static str {
    match refusal {
        AccountRefusal::Unavailable => "cli-account-unavailable",
        AccountRefusal::UnknownUser => "cli-account-unknown-user",
        AccountRefusal::UnknownGroup => "cli-account-unknown-group",
        AccountRefusal::Root => "cli-account-root",
        AccountRefusal::CurrentUser => "cli-account-current-user",
        AccountRefusal::CurrentUserHome => "cli-account-current-user-home",
        AccountRefusal::OwnAccountUnknown => "cli-account-own-account-unknown",
        AccountRefusal::SystemAccount => "cli-account-system-account",
        AccountRefusal::OutsideUserRange => "cli-account-outside-user-range",
        AccountRefusal::LastAdmin => "cli-account-last-admin",
        AccountRefusal::LastAdminLock => "cli-account-last-admin-lock",
        AccountRefusal::LockStateUnknown => "cli-account-lock-state-unknown",
        AccountRefusal::PrimaryGroup => "cli-account-primary-group",
        AccountRefusal::SystemGroup => "cli-account-system-group",
        AccountRefusal::UserExists => "cli-account-user-exists",
        AccountRefusal::GroupExists => "cli-account-group-exists",
        AccountRefusal::ShellNotListed => "cli-account-shell-not-listed",
        AccountRefusal::ShellsUnread => "cli-account-shells-unread",
        AccountRefusal::UidInUse => "cli-account-uid-in-use",
        AccountRefusal::UidOutOfRange => "cli-account-uid-out-of-range",
        AccountRefusal::HomeTaken => "cli-account-home-taken",
        AccountRefusal::HomeInsideAnother => "cli-account-home-inside-another",
        AccountRefusal::HomeAroundAnother => "cli-account-home-around-another",
        AccountRefusal::HomeOverlapsOwn => "cli-account-home-overlaps-own",
        AccountRefusal::HomeNotDeletable => "cli-account-home-not-deletable",
        AccountRefusal::HomeHoldsAnother => "cli-account-home-holds-another",
        AccountRefusal::UserLeaving => "cli-account-user-leaving",
        AccountRefusal::GroupLeaving => "cli-account-group-leaving",
        AccountRefusal::Busy => "cli-busy",
    }
}

const fn boot_edit_id(problem: &BootEditError) -> &'static str {
    match problem {
        BootEditError::NeedsConfirm => "cli-boot-needs-confirm",
        BootEditError::Refused(BootRefusal::Unavailable) => "cli-boot-unavailable",
        BootEditError::Refused(BootRefusal::CustomCommandLine) => "cli-boot-custom-command-line",
        BootEditError::Refused(BootRefusal::TooManyParameters) => "cli-boot-too-many-parameters",
        BootEditError::Refused(BootRefusal::UnknownTheme) => "cli-boot-unknown-theme",
        BootEditError::Refused(BootRefusal::NoKernelCmdline) => "cli-boot-no-kernel-cmdline",
        BootEditError::Refused(BootRefusal::CustomKernelCmdline) => {
            "cli-boot-custom-kernel-cmdline"
        }
        BootEditError::Refused(BootRefusal::ProtectedParameter) => "cli-boot-protected-parameter",
        BootEditError::Refused(BootRefusal::Remembers) => "cli-boot-remembers",
        BootEditError::Refused(BootRefusal::KernelLeaving) => "cli-boot-kernel-leaving",
        BootEditError::Invalid(invalid) => match invalid.reason() {
            Reason::Empty => "cli-boot-empty",
            Reason::TooLong { max: _ } => "cli-boot-too-long",
            Reason::InvalidStart(_) if is_path(invalid.kind()) => "cli-boot-invalid-component",
            Reason::InvalidStart(_) => "cli-boot-invalid-start",
            Reason::InvalidCharacter(_) => "cli-boot-invalid-character",
            Reason::InvalidComponent => "cli-boot-invalid-component",
            Reason::WrongFileType => "cli-boot-wrong-file-type",
            Reason::UnknownUnitType | Reason::UnknownDevice => "cli-boot-not-usable",
        },
        BootEditError::OutOfRange => "cli-boot-timeout-out-of-range",
    }
}

const fn is_path(kind: NameKind) -> bool {
    matches!(kind, NameKind::GrubPicture | NameKind::GrubTheme)
}
