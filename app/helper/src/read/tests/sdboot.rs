//! The one program a password-less read runs: bootctl's list, of which
//! only the default entry's id is answered.

use toolbox_plan::protocol::{ProgramAnswer, ReadKind};

use super::{program, ran};

/// The one program a password-less read runs: bootctl, with its fixed
/// argument and no input, in a clean environment.
#[test]
fn sdboot_default_runs_bootctl_list_as_its_only_program() {
    let dir = tempfile::tempdir().unwrap();
    program(
        dir.path(),
        "usr/bin/bootctl",
        r#"read -r line && exit 3
[ "$*|$SYSTEMD_COLORS" = "list --json=short|" ] || exit 4
echo 'a warning' >&2
echo '[{"id":"garuda.conf","isDefault":true,"options":"root=UUID=1 quiet"},{"id":"other.conf","options":"rw"}]'"#,
    );

    assert_eq!(
        ran(dir.path(), ReadKind::SdBootDefault),
        ProgramAnswer::Ran {
            output: r#"[{"id":"garuda.conf","isDefault":true}]"#.to_owned(),
            errors: String::new(),
            code: Some(0_i32),
            truncated: false,
        }
    );
}
