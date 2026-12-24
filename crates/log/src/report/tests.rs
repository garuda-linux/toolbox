use core::sync::atomic::{AtomicUsize, Ordering};

use super::{report, report_to, warning_line};

static TOLD: AtomicUsize = AtomicUsize::new(0);

fn count(message: &str) {
    TOLD.fetch_add(message.len(), Ordering::SeqCst);
}

#[test]
fn a_log_problem_reads_as_a_warning_of_the_command_line() {
    assert_eq!(
        warning_line("cannot write the log: disk full"),
        "warning: cannot write the log: disk full\n"
    );
}

#[test]
fn a_program_tells_the_logs_problems_in_its_own_form() {
    report_to(count);

    report("full");

    assert_eq!(TOLD.load(Ordering::SeqCst), 4);
}
