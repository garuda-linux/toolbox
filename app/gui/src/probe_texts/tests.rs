use core::time::Duration;
use std::ffi::OsString;
use std::io;
use std::os::unix::process::ExitStatusExt as _;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::sync::Arc;

use toolbox_plan::{InvalidNameError, NameKind, PackageName, Reason};
use toolbox_state::aur::order::parse_order;
use toolbox_state::bootrepair::parse_lsblk;
use toolbox_system::{
    CallError, MissingFactError, ProbeError, SourceError, Stop, Subject, ValueError,
};

use super::failure;
use crate::i18n::set_language;

fn subjects_of_every_kind() -> Vec<Subject> {
    vec![
        Subject::LocalDatabase,
        Subject::Disks,
        Subject::RunningKernel,
        Subject::RouteList,
        Subject::BuildOrder {
            package: PackageName::new("paru").unwrap(),
        },
    ]
}

/// The failures of a program the app ran.
fn program_samples() -> Vec<ProbeError> {
    vec![
        ProbeError::Failed(SourceError::Command {
            command_line: "pacman -Q".to_owned(),
            status: ExitStatus::from_raw(256),
            stderr: "error: nothing".to_owned(),
        }),
        ProbeError::Failed(SourceError::TimedOut {
            command_line: "pacman".to_owned(),
            after: Duration::from_secs(300),
        }),
        ProbeError::Failed(SourceError::Stopped {
            command_line: "pacman".to_owned(),
            why: Stop::Cancelled,
        }),
        ProbeError::Failed(SourceError::Stopped {
            command_line: "pacman".to_owned(),
            why: Stop::TooLarge,
        }),
        ProbeError::Failed(SourceError::UnreadableOutput {
            command_line: "checkupdates --nocolor".to_owned(),
            line: "==> ERROR: Cannot fetch updates".to_owned(),
        }),
    ]
}

fn samples() -> Vec<ProbeError> {
    let listing = parse_lsblk("not a listing").expect_err("a broken listing");
    let order = parse_order("REPO").expect_err("a cut order line");

    vec![
        ProbeError::Failed(SourceError::Invalid {
            what: Subject::Data("/proc/mounts".to_owned()),
            error: ValueError::from(listing),
        }),
        ProbeError::Failed(SourceError::Invalid {
            what: Subject::Data("paru".to_owned()),
            error: ValueError::from(order),
        }),
        ProbeError::Failed(SourceError::Invalid {
            what: Subject::Data("kernel".to_owned()),
            error: ValueError::Name(InvalidNameError::new(
                NameKind::KernelRelease,
                "a b",
                Reason::InvalidCharacter(' '),
            )),
        }),
        ProbeError::Failed(SourceError::NotUtf8 {
            what: Subject::Data("the name".to_owned()),
            raw: OsString::from("x"),
        }),
        ProbeError::Failed(SourceError::Missing(MissingFactError::UserId {
            path: PathBuf::from("/proc/self/status"),
        })),
        ProbeError::Failed(SourceError::Missing(MissingFactError::Root {
            path: PathBuf::from("/proc/mounts"),
        })),
        ProbeError::Failed(SourceError::Missing(MissingFactError::Entries {
            path: PathBuf::from("/etc/passwd"),
        })),
        ProbeError::Failed(SourceError::Missing(MissingFactError::UpdateAhead {
            path: PathBuf::from("/var/log/pacman.log"),
        })),
        ProbeError::Failed(SourceError::Missing(MissingFactError::BootTime)),
        ProbeError::Failed(SourceError::Missing(MissingFactError::KernelRelease)),
        ProbeError::Failed(SourceError::NotAFile {
            path: PathBuf::from("/etc"),
        }),
        ProbeError::Failed(SourceError::NulInPath {
            path: PathBuf::from("/data/x"),
        }),
        ProbeError::Failed(SourceError::UnreadRepositories {
            names: "core, extra".to_owned(),
        }),
        ProbeError::Failed(SourceError::Bus {
            what: Subject::Data("org.freedesktop.systemd1".to_owned()),
            error: CallError::Denied,
        }),
        ProbeError::Failed(SourceError::Panicked),
        ProbeError::fake("/etc/x"),
    ]
}

fn names_of_every_kind() -> Vec<NameKind> {
    vec![
        NameKind::Package,
        NameKind::Unit,
        NameKind::User,
        NameKind::Group,
        NameKind::Locale,
        NameKind::KernelModule,
        NameKind::Charset,
        NameKind::DkmsModule,
        NameKind::DkmsVersion,
        NameKind::KernelRelease,
        NameKind::Host,
        NameKind::KernelParameter,
        NameKind::PlymouthTheme,
        NameKind::MenuEntry,
        NameKind::GrubPicture,
        NameKind::GrubTheme,
        NameKind::Disk,
        NameKind::Partition,
        NameKind::Volume,
        NameKind::Mapper,
        NameKind::BootloaderId,
        NameKind::LoaderEntry,
        NameKind::LoaderDefault,
        NameKind::BuildRun,
    ]
}

/// A text the bundle lacks shows its id, so no sample may show one.
#[test]
fn every_probe_failure_has_its_text_in_each_language() {
    for language in ["en-US", "de-DE"] {
        let ctx = egui::Context::default();
        set_language(&ctx, &language.parse().unwrap());

        for error in samples().into_iter().chain(program_samples()) {
            let text = failure(&ctx, &error).expect("a failure has a text");

            assert!(
                !text.contains("probe-cause-") && !text.contains("name-"),
                "{language}: {text}"
            );
        }
    }
}

#[test]
fn every_name_kind_has_its_text_in_each_language() {
    for language in ["en-US", "de-DE"] {
        let ctx = egui::Context::default();
        set_language(&ctx, &language.parse().unwrap());

        for kind in names_of_every_kind() {
            let error = ProbeError::Failed(SourceError::Invalid {
                what: Subject::Data("a value".to_owned()),
                error: ValueError::Name(InvalidNameError::new(kind, "a b", Reason::Empty)),
            });

            let text = failure(&ctx, &error).expect("a failure has a text");

            assert!(!text.contains("name-"), "{language} {kind:?}: {text}");
        }
    }
}

#[test]
fn a_command_failure_reads_in_german() {
    let ctx = egui::Context::default();
    set_language(&ctx, &"de-DE".parse().unwrap());
    let error = ProbeError::Failed(SourceError::Command {
        command_line: "pacman -Q".to_owned(),
        status: ExitStatus::from_raw(256),
        stderr: "error: nothing".to_owned(),
    });

    assert_eq!(
        failure(&ctx, &error).as_deref(),
        Some("pacman -Q wurde mit Exitcode 1 beendet: error: nothing")
    );
}

#[test]
fn an_unavailable_source_has_no_failure_text() {
    let ctx = egui::Context::default();

    assert_eq!(failure(&ctx, &ProbeError::Unavailable), None);
}

#[test]
fn every_subject_phrase_has_its_text_in_each_language() {
    for language in ["en-US", "de-DE"] {
        let ctx = egui::Context::default();
        set_language(&ctx, &language.parse().unwrap());

        for subject in subjects_of_every_kind() {
            let error = ProbeError::Failed(SourceError::Io {
                what: subject.clone(),
                error: Arc::new(io::Error::other("x")),
            });

            let text = failure(&ctx, &error).expect("a failure has a text");

            assert!(
                !text.contains("probe-subject-"),
                "{language} {subject}: {text}"
            );
        }
    }
}

#[test]
fn a_subject_phrase_reads_in_german() {
    let ctx = egui::Context::default();
    set_language(&ctx, &"de-DE".parse().unwrap());
    let error = ProbeError::Failed(SourceError::Io {
        what: Subject::BuildOrder {
            package: PackageName::new("paru").unwrap(),
        },
        error: Arc::new(io::Error::other("kaputt")),
    });

    assert_eq!(
        failure(&ctx, &error).as_deref(),
        Some("die Build-Reihenfolge von paru: kaputt")
    );
}

#[test]
fn a_subject_phrase_reads_in_english() {
    let ctx = egui::Context::default();
    let error = ProbeError::Failed(SourceError::Io {
        what: Subject::RunningKernel,
        error: Arc::new(io::Error::other("kaputt")),
    });

    assert_eq!(
        failure(&ctx, &error).as_deref(),
        Some("the running kernel: kaputt")
    );
}

/// What a command printed is outside text: an escape sequence or a
/// direction mark in it would repaint or reorder the tooltip.
#[test]
fn hidden_characters_of_outside_text_stay_out_of_the_failure_text() {
    let ctx = egui::Context::default();
    let error = ProbeError::Failed(SourceError::Command {
        command_line: "pacman -Q".to_owned(),
        status: ExitStatus::from_raw(256_i32),
        stderr: "error: \u{1b}[2Jnothing\u{202e}".to_owned(),
    });

    let shown = failure(&ctx, &error).unwrap();

    assert!(!shown.contains('\u{1b}'), "{shown:?}");
    assert!(!shown.contains('\u{202e}'), "{shown:?}");
    assert!(shown.contains("nothing"));
}

/// The character alone says no rule: "must not start with `1`" of a name
/// that may not start with any digit.
#[test]
fn a_wrong_start_is_worded_as_the_command_line_words_it() {
    let ctx = egui::Context::default();
    set_language(&ctx, &"en-US".parse().unwrap());

    for kind in names_of_every_kind() {
        let invalid = InvalidNameError::new(kind, "%", Reason::InvalidStart('%'));
        let said = invalid.to_string();
        let (_, rule) = said.split_once("`%`: ").expect("the value, then the rule");
        let error = ProbeError::Failed(SourceError::Invalid {
            what: Subject::Data("a list".to_owned()),
            error: ValueError::Name(invalid),
        });

        let text = failure(&ctx, &error).expect("a failure has a text");
        assert!(text.contains(rule), "{kind:?}: {text}");
    }
}
