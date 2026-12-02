use crate::features::configs::session::{Compare, Phase, Stage};

const EDITOR: Stage = Stage::Editor { cancelled: false };

#[test]
fn only_a_starting_or_running_editor_is_editing() {
    let editing: Vec<Phase> = [
        Phase::Idle,
        Phase::Reading,
        Phase::Starting(EDITOR),
        Phase::Running(EDITOR),
        Phase::Starting(Stage::Write),
        Phase::Running(Stage::Write),
        Phase::Comparing(Compare::Reread),
        Phase::Review,
        Phase::Saved,
        Phase::Unchanged,
        Phase::Failed,
    ]
    .into_iter()
    .filter(|phase| phase.is_editing())
    .collect();

    assert_eq!(editing, [Phase::Starting(EDITOR), Phase::Running(EDITOR)]);
}
