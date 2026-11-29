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

use std::fs::File;
use std::io::{self, Read};
use std::os::fd::AsFd;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::time::Duration;

use toolbox_exec::{CaptureError, Captured, Environment, Policy, capture, sdboot_menu};
use toolbox_plan::lines::lossy;
use toolbox_plan::procedure::PASSWD;
use toolbox_plan::protocol::{MAX_READ_OUTPUT_BYTES, ProgramAnswer, ReadKind, encode};
use toolbox_plan::sdboot::default_only;
use toolbox_plan::{
    Caller, EFI_FIRMWARE, GRUB_CONFIG, GrubMenu, GrubPlatform, SHADOW, ShadowLocks,
};

use crate::io::{print_answer, refuse};

/// Far above any real `/etc/shadow` or `grub.cfg`. A larger file is not
/// read at all.
const MAX_FILE_BYTES: u64 = 4 << 20;

/// A bootctl that hangs on a dead ESP mount must not leave a root process
/// behind that anyone could start.
const BOOTCTL_DEADLINE: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
enum ReadError {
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
        &format!("cannot answer {}", kind.as_str()),
    )
}

/// The account on the other end of `stdin`, which the app makes a socket
/// for this read. The kernel names its uid, so `PKEXEC_UID` or an argument
/// a caller could set is not trusted.
///
/// # Errors
///
/// [`io::ErrorKind::PermissionDenied`] when `stdin` is no socket or the
/// uid is root's or a system account's.
pub fn caller_of(stdin: impl AsFd) -> io::Result<Caller> {
    let peer = rustix::net::sockopt::socket_peercred(&stdin).map_err(|_not_a_socket| {
        io::Error::new(io::ErrorKind::PermissionDenied, ReadError::NotSocket)
    })?;

    Caller::new(peer.uid.as_raw())
        .ok_or_else(|| io::Error::new(io::ErrorKind::PermissionDenied, ReadError::SystemAccount))
}

/// # Errors
///
/// When the file behind the kind cannot be read, is too large or is no
/// text, or when its program cannot be started. A program that is not
/// installed or exits with an error is an answer, not an error. The lock
/// flags need a `caller`.
pub fn answer(root: &Path, kind: ReadKind, caller: Option<Caller>) -> io::Result<String> {
    match kind {
        ReadKind::ShadowLocks => {
            let caller = caller.ok_or_else(|| {
                io::Error::new(io::ErrorKind::PermissionDenied, ReadError::NoCaller)
            })?;

            let passwd = lossy(read_capped(&root.join(PASSWD))?);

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
        ReadKind::SdBootMenu => encode(&sdboot_menu(root)?).map_err(io::Error::other),
        ReadKind::Dmesg | ReadKind::Journal => encode(&run_program(
            root,
            kind,
            &Policy::tail(MAX_READ_OUTPUT_BYTES),
        )?)
        .map_err(io::Error::other),
        ReadKind::SdBootDefault => {
            let policy = Policy::tail(MAX_READ_OUTPUT_BYTES).within(BOOTCTL_DEADLINE);

            encode(&default_entry(run_program(root, kind, &policy)?)).map_err(io::Error::other)
        }
    }
}

/// The answer `answer` makes of the text at `path`. Both files may hold
/// password hashes, so their bytes are overwritten once the answer, which
/// holds none, is made.
fn read_text<E>(path: &Path, answer: impl FnOnce(&str) -> Result<String, E>) -> io::Result<String>
where
    E: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let mut content = Vec::new();
    let line = text_answer(path, &mut content, answer);

    content.fill(0);
    line
}

fn text_answer<E>(
    path: &Path,
    content: &mut Vec<u8>,
    answer: impl FnOnce(&str) -> Result<String, E>,
) -> io::Result<String>
where
    E: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    fill_capped(File::open(path)?, content)?;

    let text = std::str::from_utf8(content.as_slice())
        .map_err(|_not_text| io::Error::new(io::ErrorKind::InvalidData, ReadError::NotText))?;

    answer(text).map_err(io::Error::other)
}

/// Nothing of the command comes from the caller.
fn run_program(root: &Path, kind: ReadKind, policy: &Policy) -> io::Result<ProgramAnswer> {
    let (program, arguments) = kind
        .program()
        .ok_or_else(|| io::Error::other(ReadError::NoProgram))?;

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
        Err(CaptureError::Failed(error)) => Err(error),
        // No cancel: this read passes a flag nobody sets. Only bootctl has
        // a deadline.
        Err(CaptureError::Cancelled | CaptureError::TimedOut) => {
            Err(io::Error::other(ReadError::Stopped))
        }
        // A tail policy keeps the end instead.
        Err(CaptureError::TooLarge) => Err(io::Error::other(ReadError::TooMuch)),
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

fn read_capped(path: &Path) -> io::Result<Vec<u8>> {
    let mut content = Vec::new();

    fill_capped(File::open(path)?, &mut content)?;
    Ok(content)
}

/// Appends at most the limit of `source` to `content`. What was read is
/// overwritten when the read fails or runs past the limit.
fn fill_capped(source: impl Read, content: &mut Vec<u8>) -> io::Result<()> {
    let read = source
        .take(MAX_FILE_BYTES.saturating_add(1))
        .read_to_end(content);

    let failure = match read {
        Ok(read) if u64::try_from(read).unwrap_or(u64::MAX) <= MAX_FILE_BYTES => return Ok(()),
        Ok(_) => io::Error::new(io::ErrorKind::InvalidData, ReadError::TooLarge),
        Err(error) => error,
    };

    content.fill(0);
    Err(failure)
}
