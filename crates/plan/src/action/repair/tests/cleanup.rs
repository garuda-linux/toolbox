use super::every_repair;
use crate::procedure::{Invocation, Program};
use crate::protocol::Leftover;

/// A failed cleanup names what it would have undone, so the Console and
/// the next repair's refusal say where.
#[test]
fn every_unmount_names_its_own_place_as_the_leftover() {
    for action in every_repair() {
        for invocation in action.procedure() {
            if let Invocation::Cleanup {
                command,
                leftover: Leftover::Mounted { place },
                undoes: _,
            } = &invocation
            {
                assert_eq!(command.program(), Program::Umount, "{action:?}");
                assert_eq!(
                    command.arguments().last(),
                    Some(&place.to_string()),
                    "{action:?}"
                );
            }
        }
    }
}

#[test]
fn an_unlock_is_closed_by_the_last_always_step_and_only_then() {
    for action in every_repair() {
        let procedure = action.procedure();
        let opens = procedure
            .iter()
            .filter(|invocation| {
                matches!(invocation, Invocation::Feed { command, input: _ }
                    if command.program() == Program::Cryptsetup)
            })
            .count();

        let closes_last = matches!(procedure.last(), Some(Invocation::Cleanup { command, leftover: Leftover::Open, undoes: _ })
            if command.program() == Program::Cryptsetup
                && command.arguments() == ["close", "garuda-toolbox-repair"]);

        assert_eq!(opens, usize::from(action.needs_secret()), "{action:?}");
        assert_eq!(closes_last, action.needs_secret(), "{action:?}");
    }
}

/// Each cleanup undoes what an earlier part set up: an unmount its own
/// mount, the close the unlock. So a repair that stops early undoes only
/// what it did.
#[test]
fn every_cleanup_undoes_the_part_that_set_it_up() {
    for action in every_repair() {
        let procedure = action.procedure();

        for (at, invocation) in procedure.iter().enumerate() {
            let Invocation::Cleanup {
                command: _,
                leftover,
                undoes,
            } = invocation
            else {
                continue;
            };

            assert!(*undoes < at, "{action:?}");
            let set_up = &procedure[*undoes];
            match leftover {
                Leftover::Mounted { place } => assert!(
                    matches!(set_up, Invocation::Run(command)
                        if command.program() == Program::Mount
                            && command.arguments().last() == Some(&place.to_string())),
                    "{action:?}: {set_up}"
                ),
                Leftover::Open => assert!(
                    matches!(set_up, Invocation::Feed { command, input: _ }
                        if command.program() == Program::Cryptsetup),
                    "{action:?}: {set_up}"
                ),
            }
        }
    }
}
