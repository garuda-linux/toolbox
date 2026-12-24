use toolbox_plan::ConfigFilePath;

use super::super::session::{Problem, ProblemCode};
use super::{View, Viewed, Viewing};
use crate::features::configs::Refusal;

fn path(text: &str) -> ConfigFilePath {
    ConfigFilePath::new(text).unwrap()
}

fn text(path_text: &str, content: &str) -> Viewed {
    Viewed {
        path: path(path_text),
        content: toolbox_text::OutsideText::keep_lines(content),
    }
}

#[test]
fn a_read_shows_the_text_with_where_it_was_read() {
    let mut viewing = Viewing::default();
    assert_eq!(viewing.view(), &View::Idle);

    let number = viewing.start(path("/etc/passwd")).unwrap();
    assert_eq!(viewing.view(), &View::Reading(path("/etc/passwd")));

    let read = text("/etc/real/passwd", "root:x:0:0::/root:/bin/bash\n");
    viewing.read(number, Ok(read.clone()));
    assert_eq!(viewing.view(), &View::Shown(path("/etc/passwd"), read));

    viewing.close();
    assert_eq!(viewing.view(), &View::Idle);
}

#[test]
fn a_refused_read_says_why() {
    let mut viewing = Viewing::default();
    let number = viewing.start(path("/etc/sudoers")).unwrap();
    let refused = Problem::of(ProblemCode::Dismissed);

    viewing.read(number, Err(refused.clone()));

    assert_eq!(viewing.view(), &View::Failed(path("/etc/sudoers"), refused));
}

#[test]
fn a_second_view_waits_for_the_first_read() {
    let mut viewing = Viewing::default();

    viewing.start(path("/etc/passwd")).unwrap();
    assert_eq!(viewing.start(path("/etc/group")), Err(Refusal::Busy));
    assert_eq!(viewing.view(), &View::Reading(path("/etc/passwd")));
}

/// The dialog closed while the helper still read: its late answer must
/// not show in the next dialog, of another file.
#[test]
fn a_late_answer_lands_in_no_other_view() {
    let mut viewing = Viewing::default();
    let first = viewing.start(path("/etc/passwd")).unwrap();

    viewing.close();

    let second = viewing.start(path("/etc/group")).unwrap();
    let group = text("/etc/group", "wheel:x:998:\n");

    viewing.read(
        first,
        Ok(text("/etc/passwd", "root:x:0:0::/root:/bin/bash\n")),
    );
    assert_eq!(viewing.view(), &View::Reading(path("/etc/group")));

    viewing.read(second, Ok(group.clone()));
    assert_eq!(
        viewing.view(),
        &View::Shown(path("/etc/group"), group.clone())
    );

    viewing.close();
    viewing.read(second, Ok(group));
    assert_eq!(viewing.view(), &View::Idle);
}
