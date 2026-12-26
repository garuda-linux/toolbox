//! The program a step's span is named after.

use toolbox_plan::procedure::Invocation;

pub(super) fn program_name<B>(procedure: &[Invocation<B>]) -> &'static str {
    procedure
        .first()
        .map_or("nothing", |invocation| match invocation {
            Invocation::Always(command)
            | Invocation::Cleanup {
                command,
                leftover: _,
                undoes: _,
            }
            | Invocation::Run(command)
            | Invocation::WatchStart(command)
            | Invocation::RunRegardless(command)
            | Invocation::RunAccepting {
                command,
                accepted: _,
            }
            | Invocation::RunUnlessPrinted {
                command,
                failure: _,
            }
            | Invocation::RunWithTargetsFrom {
                query: _,
                run: command,
            }
            | Invocation::RunWithOrphansFrom {
                query: _,
                run: command,
            }
            | Invocation::RunWithUnmetFrom {
                test: _,
                run: command,
            }
            | Invocation::RunUnlessItRemovesProtected {
                preview: _,
                run: command,
            }
            | Invocation::DownloadBeforeRemoval {
                preview: _,
                run: command,
            }
            | Invocation::Feed { command, input: _ } => command.program().name(),
            Invocation::Builtin(_) => "builtin",
        })
}
