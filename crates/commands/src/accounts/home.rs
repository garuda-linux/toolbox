use std::path::Path;

use toolbox_cli::args::EditUser;

/// The sentence for a new home folder that is missing although no files
/// move to it.
pub fn home_note(args: &EditUser) -> Option<String> {
    let home = args.home.as_ref().filter(|_| !args.move_files)?;

    is_missing(Path::new(home.as_str())).then(|| {
        format!(
            "no file is moved, so {home} must exist already, or {} has no home folder at the next login",
            args.user
        )
    })
}

/// `true` too when a look at `folder` is not allowed, as inside the closed
/// home folder of another user. The note only says what must hold, so it is
/// right there as well.
pub(super) fn is_missing(folder: &Path) -> bool {
    !std::fs::metadata(folder).is_ok_and(|found| found.is_dir())
}
