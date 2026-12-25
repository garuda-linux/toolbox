use super::count_at;

const RULE: &str = "lost-read-error";
const PROBE: &str = "crates/system/src/kernels.rs";

fn in_function(body: &str) -> String {
    format!(
        "use std::fs;\nuse toolbox_fs::{{absent_as_none, read_whole}};\nuse crate::files;\nfn f() {{\n{body}\n}}\n"
    )
}

#[test]
fn a_read_whose_failure_goes_nowhere_is_reported() {
    for body in [
        "let text = fs::read_to_string(path).ok()?;",
        "let text = files::read(&path).map(|text| parse(&text)).unwrap_or_default();",
        "let stat = rustix::fs::statat(&dir, name, flags).ok();",
        "let size = entry.metadata().ok();",
        "let opened = fs::File::open(path);\nlet file = opened.ok();",
        "let head = toolbox_exec::secure::read_regular(&dir, name, limit).ok();",
        "let Ok(entries) = fs::read_dir(folder) else {\nreturn Vec::new();\n};",
        "if let Ok(text) = fs::read_to_string(path) {\nuse_it(text);\n}",
        "if ready && let Ok(text) = fs::read_to_string(path) {\nuse_it(text);\n}",
        "match fs::read(path) {\nOk(bytes) => bytes,\nErr(_) => Vec::new(),\n}",
        "match fs::read(path) {\nOk(bytes) => bytes,\nErr(_gone) => Vec::new(),\n}",
        "let text = read_whole(path, 10).ok();",
        "let text = absent_as_none(fs::read(path)).ok().flatten();",
        "let text = absent_as_none(fs::read(path)).unwrap_or_default();",
        "match fs::read(path) {\nOk(bytes) => bytes,\nErr(..) => Vec::new(),\n}",
    ] {
        assert_eq!(count_at(RULE, PROBE, &in_function(body)), 1, "{body}");
    }
}

#[test]
fn a_failure_that_is_logged_or_passed_on_passes() {
    for body in [
        "let text = fs::read_to_string(path)?;",
        "let text = absent_as_none(fs::read_to_string(path))?.unwrap_or_default();",
        "let text = files::read_optional(&path)?.unwrap_or_default();",
        "let text = fs::read(path).inspect_err(|error| tracing::warn!(\"{error}\")).ok();",
        "let text = fs::read(path).map_err(|error| tracing::debug!(\"{error}\")).ok();",
        "let Ok(entries) = fs::read_dir(folder) else {\nreturn Err(ProbeError::Unavailable);\n};",
        "let Ok(entries) = fs::read_dir(folder) else {\ntracing::warn!(\"no folder\");\nreturn;\n};",
        "if let Ok(text) = fs::read_to_string(path) {\nuse_it(text);\n} else {\ncount();\n}",
        "match fs::read(path) {\nOk(bytes) => bytes,\nErr(_) => return Err(Unreadable),\n}",
        "match fs::read(path) {\nOk(bytes) => bytes,\nErr(error) => tell(error),\n}",
        "let text = files::present(path, fs::read_to_string(path)).unwrap_or_default();",
        "let Ok(text) = fs::read_to_string(path) else {\nreturn failure(step, sink, \"cannot read it\");\n};",
    ] {
        assert_eq!(count_at(RULE, PROBE, &in_function(body)), 0, "{body}");
    }
}

#[test]
fn a_value_that_does_not_parse_is_no_lost_read() {
    for body in [
        "let id = text.parse::<u32>().ok();",
        "let name = PackageName::new(name).ok();",
        "let name = entry.file_name().into_string().ok();",
        "let id = fs::read_to_string(path)?.parse::<u32>().ok();",
        "let Ok(name) = entry.to_str() else {\nreturn;\n};",
        "fs::remove_file(path).ok();",
    ] {
        assert_eq!(count_at(RULE, PROBE, &in_function(body)), 0, "{body}");
    }
}

#[test]
fn the_crates_that_read_the_system_count_and_tests_do_not() {
    let text = in_function("let text = fs::read_to_string(path).ok();");

    for (path, count) in [
        ("crates/exec/src/merge.rs", 1),
        ("crates/cache/src/lib.rs", 1),
        ("app/helper/src/read.rs", 1),
        ("crates/services/src/queue.rs", 0),
        ("crates/system/src/kernels/tests.rs", 0),
        ("crates/exec/src/test_support.rs", 0),
    ] {
        assert_eq!(count_at(RULE, path, &text), count, "{path}");
    }
}
