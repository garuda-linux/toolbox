//! `garuda-toolbox-helper read <kind>` and `logs <kind>`: fixed questions
//! about files and logs only root may read. The caller picks one of a
//! closed list of kinds, never a path or a command, and gets back only
//! what the app shows. The answer is one JSON line on stdout.
//!
//! Two commands, because polkit tells them apart by the first argument:
//! `read` may run without a password in an active session, `logs` (the
//! kernel log and the journal, which the system keeps from ordinary
//! users) never may.

#[cfg(test)]
mod capped_tests;
#[cfg(test)]
mod tests;

use core::time::Duration;
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::AsFd;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::sync::Arc;

use toolbox_exec::{
    CaptureError, Captured, Environment, Policy, SdBootError, capture, read_capped_secret,
    sdboot_menu,
};
use toolbox_plan::lines::lossy;
use toolbox_plan::procedure::PASSWD;
use toolbox_plan::protocol::{MAX_READ_OUTPUT_BYTES, ProgramAnswer, ReadKind, encode};
use toolbox_plan::sdboot::default_only;
use toolbox_plan::{
    Caller, EFI_FIRMWARE, GRUB_CONFIG, GrubMenu, GrubPlatform, SHADOW, ShadowLocks,
};
use zeroize::Zeroizing;

use crate::io::{print_answer, refuse};

/// Far above any real `/etc/shadow` or `grub.cfg`. A larger file is
/// refused once one byte past this is read.
const MAX_FILE_BYTES: usize = 4 << 20;

/// A bootctl that hangs on a dead ESP mount must not leave a root process
/// behind that anyone could start.
const BOOTCTL_DEADLINE: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum KindReadError {
    #[error("it answers only the app, which asks through a socket")]
    NotSocket,
    #[error("it answers only the account of a person")]
    SystemAccount,
    #[error("nobody asked")]
    NoCaller,
    #[error("the file is no text")]
    NotText,
    #[error("this kind runs no program")]
    NoProgram,
    #[error("the read was stopped")]
    Stopped,
    #[error("the read printed too much")]
    TooMuch,
    #[error("the file is too large")]
    TooLarge,
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    SdBoot(#[from] SdBootError),
    #[error("the answer could not be encoded: {0}")]
    Encode(serde_json::Error),
}

impl From<serde_json::Error> for KindReadError {
    fn from(error: serde_json::Error) -> Self {
        Self::Encode(error)
    }
}

pub fn run(command: &str, kind: &str) -> ExitCode {
    let Some(kind) = ReadKind::from_args(command, kind) else {
        return refuse("it does not know this kind of read");
    };

    let caller = match kind {
        ReadKind::ShadowLocks => match caller_of(io::stdin()) {
            Ok(caller) => Some(caller),
            Err(error) => return refuse(&error.to_string()),
        },
        ReadKind::GrubMenu
        | ReadKind::SdBootMenu
        | ReadKind::SdBootDefault
        | ReadKind::Dmesg
        | ReadKind::Journal => None,
    };

    print_answer(
        answer(Path::new("/"), kind, caller),
        &format!("cannot answer {}", kind.into_str()),
    )
}

/// The account on the other end of `stdin`, which the app makes a socket
/// for this read. The kernel names its uid, so `PKEXEC_UID` or an argument
/// a caller could set is not trusted.
///
/// # Errors
///
/// [`KindReadError::NotSocket`] when `stdin` is no socket,
/// [`KindReadError::SystemAccount`] when the uid is root's or a system
/// account's.
pub fn caller_of(stdin: impl AsFd) -> Result<Caller, KindReadError> {
    let peer = rustix::net::sockopt::socket_peercred(&stdin)
        .map_err(|_not_a_socket| KindReadError::NotSocket)?;

    Caller::new(peer.uid.as_raw()).ok_or(KindReadError::SystemAccount)
}

/// # Errors
///
/// When the file behind the kind cannot be read, is too large or is no
/// text, or when its program cannot be started. A program that is not
/// installed or exits with an error is an answer, not an error. The lock
/// flags need a `caller`.
pub fn answer(
    root: &Path,
    kind: ReadKind,
    caller: Option<Caller>,
) -> Result<String, KindReadError> {
    match kind {
        ReadKind::ShadowLocks => {
            let caller = caller.ok_or(KindReadError::NoCaller)?;
            let passwd = lossy(capped::<Vec<u8>>(File::open(root.join(PASSWD))?)?);

            read_text(&root.join(SHADOW), |text| {
                encode(&ShadowLocks::for_caller(text, &passwd, caller))
            })
        }
        ReadKind::GrubMenu => {
            let platform = GrubPlatform::from_efi_firmware(root.join(EFI_FIRMWARE).is_dir());

            read_text(&root.join(GRUB_CONFIG), |text| {
                encode(&GrubMenu::for_platform(text, platform))
            })
        }
        ReadKind::SdBootMenu => Ok(encode(&sdboot_menu(root)?)?),
        ReadKind::Dmesg | ReadKind::Journal => Ok(encode(&run_program(
            root,
            kind,
            &Policy::tail(MAX_READ_OUTPUT_BYTES),
        )?)?),
        ReadKind::SdBootDefault => {
            let policy = Policy::tail(MAX_READ_OUTPUT_BYTES).within(BOOTCTL_DEADLINE);

            Ok(encode(&default_entry(run_program(root, kind, &policy)?))?)
        }
    }
}

/// The answer `answer` makes of the text at `path`. Both files may hold
/// password hashes, so their bytes are overwritten once the answer, which
/// holds none, is made, and also when the read fails.
fn read_text(
    path: &Path,
    answer: impl FnOnce(&str) -> Result<String, serde_json::Error>,
) -> Result<String, KindReadError> {
    let content = capped::<Zeroizing<Vec<u8>>>(File::open(path)?)?;
    let text = core::str::from_utf8(&content).map_err(|_not_text| KindReadError::NotText)?;

    Ok(answer(text)?)
}

/// At most [`MAX_FILE_BYTES`] of `source`. `B` decides whether what was
/// read is overwritten when it is dropped, which a failed or overlong
/// read does at once.
fn capped<B>(source: impl Read) -> Result<B, KindReadError>
where
    B: Default + AsMut<Vec<u8>>,
{
    read_capped_secret(source, MAX_FILE_BYTES)?.ok_or(KindReadError::TooLarge)
}

/// Nothing of the command comes from the caller.
fn run_program(
    root: &Path,
    kind: ReadKind,
    policy: &Policy,
) -> Result<ProgramAnswer, KindReadError> {
    let (program, arguments) = kind.program().ok_or(KindReadError::NoProgram)?;
    let mut command = Command::new(program.below(root));

    command.args(arguments);

    match capture(
        &mut command,
        Environment::Clean,
        kind.environment(),
        policy,
        &Arc::default(),
    ) {
        Ok(Captured {
            output,
            errors,
            code,
            truncated,
        }) => Ok(ProgramAnswer::Ran {
            output,
            errors,
            code,
            truncated,
        }),
        Err(CaptureError::Missing) => Ok(ProgramAnswer::Missing),
        Err(CaptureError::Failed(error)) => Err(error.into()),
        // No cancel: this read passes a flag nobody sets. Only bootctl has
        // a deadline.
        Err(CaptureError::Cancelled | CaptureError::TimedOut) => Err(KindReadError::Stopped),
        // A tail policy keeps the end instead.
        Err(CaptureError::TooLarge) => Err(KindReadError::TooMuch),
    }
}

/// What a password-less read hands out of bootctl's answer: the default
/// entry's id, and nothing bootctl wrote beside it.
fn default_entry(answer: ProgramAnswer) -> ProgramAnswer {
    match answer {
        ProgramAnswer::Ran {
            output,
            errors: _,
            code,
            truncated,
        } => ProgramAnswer::Ran {
            output: default_only(&output),
            errors: String::new(),
            code,
            truncated,
        },
        ProgramAnswer::Missing => ProgramAnswer::Missing,
    }
}
