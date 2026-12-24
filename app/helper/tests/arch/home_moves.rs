//! Moves of a home folder that usermod cannot finish. It writes the new
//! path into `/etc/passwd` first, so each one ends with the old home in the
//! entry and every file in place.

use core::error::Error;
use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;

use toolbox_plan::protocol::Outcome;

use super::apply;
use super::common::TestResult;
use super::homes::{HOMES, fresh_homes, home_of, refused};
use super::users::{forget, new_user};

#[test]
#[ignore = "needs the Arch container"]
fn a_move_below_a_missing_folder_or_of_a_missing_home_changes_nothing() -> TestResult {
    let name = "toolbox-test-user-lost";
    forget(&[name], &[]);
    fresh_homes()?;
    assert_eq!(apply(vec![new_user(name, &[])?])?, [Outcome::Succeeded]);
    let old = format!("/home/{name}");

    let below = refused(name, "missing/deep")?;
    assert!(below.contains("/missing does not exist"), "{below}");
    assert_eq!(home_of(name)?, old);

    fs::remove_dir_all(&old)?;

    let gone = refused(name, "fresh")?;
    assert!(gone.contains("no files to move"), "{gone}");
    assert_eq!(home_of(name)?, old);

    forget(&[name], &[]);
    fs::remove_dir_all(HOMES).ok();
    Ok(())
}

/// `/dev/shm` is the one other file system every container has. The check
/// refuses a file it can count. A sparse file takes no room where it lies,
/// so it passes, and usermod then writes every zero of it.
#[test]
#[ignore = "needs the Arch container"]
fn a_copy_the_disk_has_no_room_for_is_refused_or_gives_the_old_home_back() -> TestResult {
    let name = "toolbox-test-user-full";
    let shared = Path::new("/dev/shm");
    let mode = fs::metadata(shared)?.permissions();
    forget(&[name], &[]);
    fresh_homes()?;
    assert_eq!(apply(vec![new_user(name, &[])?])?, [Outcome::Succeeded]);

    let old = Path::new("/home").join(name);
    let size = 2 * available(shared)?;
    fs::write(old.join("note.txt"), "kept\n")?;
    fs::write(old.join("large"), vec![7; usize::try_from(size)?])?;
    fs::File::create(old.join("sparse"))?.set_len(size)?;
    symlink(shared, Path::new(HOMES).join("small"))?;

    // The helper refuses a folder everyone may write.
    fs::set_permissions(shared, fs::Permissions::from_mode(0o755))?;
    let too_large = refused(name, "small/new");
    let entry = home_of(name);
    fs::remove_file(old.join("large"))?;
    let said = refused(name, "small/new");
    fs::set_permissions(shared, mode)?;

    let too_large = too_large?;
    assert!(
        too_large.contains("free, so they are not moved"),
        "{too_large}"
    );
    assert_eq!(entry?, format!("/home/{name}"));

    let said = said?;

    assert!(said.contains("cannot rename directory"), "{said}");
    assert!(
        said.contains(&format!("the home folder /home/{name} again")),
        "{said}"
    );
    assert_eq!(home_of(name)?, format!("/home/{name}"));
    assert_eq!(fs::read_to_string(old.join("note.txt"))?, "kept\n");
    assert_eq!(fs::metadata(old.join("sparse"))?.len(), size);

    fs::remove_dir_all(shared.join("new")).ok();
    forget(&[name], &[]);
    fs::remove_dir_all(HOMES).ok();
    Ok(())
}

fn available(folder: &Path) -> Result<u64, Box<dyn Error>> {
    let output = std::process::Command::new("df")
        .args(["--output=avail", "-B1"])
        .arg(folder)
        .output()?;

    let text = String::from_utf8(output.stdout)?;
    Ok(text.lines().nth(1).ok_or("no free space")?.trim().parse()?)
}
