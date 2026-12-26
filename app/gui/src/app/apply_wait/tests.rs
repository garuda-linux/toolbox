use toolbox_core::features::services::Answer;
use toolbox_services::aur_orders::Ask;

use super::{ApplyWait, Focus};

const CLICKED: u64 = 4;
const EDITED: u64 = 5;

fn orders() -> ApplyWait {
    ApplyWait::Orders { revision: CLICKED }
}

#[test]
fn a_fresh_read_sends_the_plan_and_ends_the_wait() {
    let mut wait = orders();

    assert!(wait.landed(Some(Ask::Every), CLICKED, EDITED));
    assert_eq!(wait, ApplyWait::None);
}

/// Apply was clicked while a read for a waiting build ran. Its own read
/// comes after that one, whose orders changed the queue.
#[test]
fn a_read_from_before_the_click_keeps_the_apply_waiting() {
    let mut wait = orders();

    assert!(!wait.landed(Some(Ask::Waiting), CLICKED, EDITED));
    assert_eq!(wait, ApplyWait::Orders { revision: EDITED });
    assert!(wait.landed(Some(Ask::Every), EDITED, EDITED));
}

#[test]
fn a_failed_read_or_an_edit_drops_the_apply() {
    let edited = [
        (None, CLICKED),
        (Some(Ask::Every), EDITED),
        (Some(Ask::Waiting), EDITED),
    ];

    for (read, queue) in edited {
        let mut wait = orders();

        assert!(!wait.landed(read, queue, queue), "{read:?} at {queue}");
        assert_eq!(wait, ApplyWait::None, "{read:?} at {queue}");
    }
}

#[test]
fn a_read_nobody_waits_for_sends_nothing() {
    let file = ApplyWait::File {
        revision: CLICKED,
        focus: Focus::Taken,
        answer: Answer::Missing,
    };

    for before in [ApplyWait::None, file] {
        let mut wait = before;

        assert!(!wait.landed(Some(Ask::Every), CLICKED, CLICKED));
        assert_eq!(wait, before);
    }
}

#[test]
fn the_plan_held_for_the_file_keeps_its_answer_and_goes_with_an_edit() {
    for (focus, answer) in [
        (Focus::Taken, Answer::Missing),
        (Focus::Left, Answer::Given),
    ] {
        let held = ApplyWait::File {
            revision: CLICKED,
            focus,
            answer,
        };

        let mut wait = held;
        assert_eq!(wait.file_again(CLICKED), Some((focus, answer)));
        assert_eq!(wait, ApplyWait::None);

        wait = held;
        assert_eq!(wait.file_again(EDITED), None);
        assert_eq!(wait, ApplyWait::None);
    }
}

#[test]
fn a_question_stays_open_until_the_queue_is_another_one() {
    let mut wait = ApplyWait::Question {
        revision: CLICKED,
        focus: Focus::Taken,
    };

    assert_eq!(wait.question(CLICKED), Some(Focus::Taken));
    assert_eq!(wait.question(CLICKED), Some(Focus::Taken));
    assert_eq!(wait.question(EDITED), None);
    assert_eq!(wait, ApplyWait::None);
}

#[test]
fn the_wait_for_orders_is_not_the_files() {
    let mut wait = orders();

    assert_eq!(wait.file_again(CLICKED), None);
    assert!(wait.for_orders());
}
