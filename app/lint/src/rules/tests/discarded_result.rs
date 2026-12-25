use super::count_at;

const RULE: &str = "discarded-result";
const SHIPPED: &str = "crates/system/src/tty_agent.rs";

#[test]
fn a_statement_that_drops_a_failure_is_reported() {
    for statement in [
        "thread.join().ok();",
        "std::fs::remove_file(path).ok();",
        "child.kill().ok();",
        "file.write_all(bytes).ok();",
        "registration(context).ok();",
    ] {
        let text = format!("fn f() {{ {statement} }}\n");
        assert_eq!(count_at(RULE, SHIPPED, &text), 1, "{statement}");
    }
}

#[test]
fn a_failure_that_says_nothing_passes() {
    for statement in [
        "sender.send(value).ok();",
        "signal.try_send(()).ok();",
        "std::io::stderr().write_all(line.as_bytes()).ok();",
        "std::io::stdout().flush().ok();",
        "out.write_all(CLEAR.as_bytes()).ok();",
        "out.flush().ok();",
        "tty.flush().ok();",
        "stopped.recv().ok();",
        "stopped.recv_timeout(WAIT).ok();",
        "FIRST.set(value).ok();",
        "write!(io::stderr(), \"stopped\").ok();",
        "writeln!(text, \"stopped\").ok();",
    ] {
        let text = format!("fn f() {{ {statement} }}\n");
        assert_eq!(count_at(RULE, SHIPPED, &text), 0, "{statement}");
    }
}

#[test]
fn a_result_that_is_used_or_logged_passes() {
    for statement in [
        "let id = text.parse::<u32>().ok();",
        "remove().inspect_err(|error| tracing::warn!(\"{error}\")).ok();",
        "remove()?;",
    ] {
        let text = format!("fn f() {{ {statement} }}\n");
        assert_eq!(count_at(RULE, SHIPPED, &text), 0, "{statement}");
    }
}
