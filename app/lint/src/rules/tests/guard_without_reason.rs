use super::count_at;

const RULE: &str = "guard-without-reason";
const FEATURE: &str = "crates/core/src/features/hblock/recheck.rs";

fn guard(body: &str) -> String {
    format!(
        "pub fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Option<Vec<Rejected>> {{\n{body}\n}}\n"
    )
}

#[test]
fn a_guard_that_leaves_without_its_part_is_reported() {
    for body in [
        "let state = snapshot.part::<HblockState>()?;",
        "snapshot.part::<HblockState>()?;",
        "let state: &HblockState = snapshot.part()?;",
        "let on = snapshot.part::<HblockState>().map(|state| state.0)?;",
        "let state = snapshot.part::<HblockState>();\nlet on = state?.0;",
        "let Some(state) = snapshot.part::<HblockState>() else {\nreturn None;\n};",
        "let Some(state) = snapshot.part::<HblockState>() else {\ntracing::debug!(\"no state\");\nreturn None;\n};",
        "if queued {\nlet state = snapshot.part::<HblockState>()?;\n}",
    ] {
        assert_eq!(count_at(RULE, FEATURE, &guard(body)), 1, "{body}");
    }
}

#[test]
fn a_guard_that_says_why_the_part_is_missing_passes() {
    for body in [
        "let state = snapshot.part::<HblockState>();\nlet state = part_or_why(snapshot, state, &[Probe::Hblock])?;",
        "let Some(state) = snapshot.part::<HblockState>() else {\nreturn Some(Vec::new());\n};",
        "let on = names.iter().find_map(|name| snapshot.part::<HblockState>()?.get(name));",
        "let files = account_files(snapshot)?;",
        "let release = releases.get(kernel)?;",
        "// toolbox-lint: allow(guard-without-reason) The page reads it on demand.\nsnapshot.part::<HblockState>()?;",
    ] {
        assert_eq!(count_at(RULE, FEATURE, &guard(body)), 0, "{body}");
    }
}

#[test]
fn a_function_that_is_no_guard_and_other_folders_pass() {
    let view = "fn current(snapshot: &Snapshot) -> Option<Kernel> {\nsnapshot.part::<RunningKernel>()?\n}\n";
    assert_eq!(count_at(RULE, FEATURE, view), 0);

    let text = guard("snapshot.part::<HblockState>()?;");
    for path in [
        "crates/core/src/saved.rs",
        "crates/services/src/queue.rs",
        "crates/core/src/features/hblock/tests.rs",
    ] {
        assert_eq!(count_at(RULE, path, &text), 0, "{path}");
    }
}

#[test]
fn the_answer_counts_under_a_full_path_and_over_several_lines() {
    let text = "fn recheck(\nsnapshot: &Snapshot,\n) -> Option<\n    Vec<crate::features::Rejected>\n> {\nsnapshot.part::<HblockState>()?;\nNone\n}\n";

    assert_eq!(count_at(RULE, FEATURE, text), 1);
}
