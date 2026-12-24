mod rotation;

use super::*;

impl FileLogger {
    fn open(path: PathBuf) -> Self {
        Self::open_retrying(path, RETRY_AFTER)
    }

    fn open_retrying(path: PathBuf, retry_after: Duration) -> Self {
        let mut output = Output::closed();
        output.reopen(&path);

        Self {
            retry_after,
            state: Mutex::new(Phase::File { path, output }),
            quiet: AtomicBool::new(false),
            all: AtomicBool::new(false),
        }
    }

    fn output<T>(&self, read: impl FnOnce(&Output) -> T) -> T {
        match &*self.state.lock() {
            Phase::File { path: _, output } => read(output),
            Phase::Buffering(_) | Phase::StderrOnly => panic!("no file is open"),
        }
    }
}

fn size_of(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |meta| meta.len())
}

fn mode_of(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt as _;

    fs::metadata(path).map_or(0, |meta| meta.permissions().mode() & 0o777)
}

#[test]
fn the_log_file_is_the_owners_alone_to_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state/garuda-toolbox/app.log");

    FileLogger::open(path.clone()).write_line("a line\n");
    assert_eq!(mode_of(&path), 0o600);

    let rotated = dir.path().join("state/garuda-toolbox/app.log.1");

    fs::write(&path, "x".repeat(usize::try_from(MAX_SIZE).unwrap())).unwrap();
    FileLogger::open(path).write_line("rotate\n");

    assert!(rotated.exists());
    assert_eq!(mode_of(&rotated), 0o600);
}

#[test]
fn a_full_file_is_rotated_before_the_next_line() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state/garuda-toolbox/app.log");
    let rotated = dir.path().join("state/garuda-toolbox/app.log.1");
    fs::create_dir_all(path.parent().unwrap()).unwrap();

    // One byte short of the limit, so the size taken from the existing file
    // decides when to rotate.
    let almost_full = usize::try_from(MAX_SIZE - 1).unwrap();
    fs::write(&path, "x".repeat(almost_full)).unwrap();

    let logger = FileLogger::open(path.clone());
    logger.write_line("first\n");
    assert!(
        !rotated.exists(),
        "rotation waits until the limit is reached"
    );
    assert_eq!(size_of(&path), MAX_SIZE + 5);

    logger.write_line("second\n");
    assert_eq!(size_of(&rotated), MAX_SIZE + 5);
    assert_eq!(fs::read_to_string(&path).unwrap(), "second\n");
}

#[test]
fn lines_are_appended_to_an_existing_log() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new/folder/app.log");

    FileLogger::open(path.clone()).write_line("one\n");
    FileLogger::open(path.clone()).write_line("two\n");

    assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\n");
}

#[test]
fn an_unwritable_log_drops_lines_without_failing() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("file");
    fs::write(&blocker, "").unwrap();

    let logger = FileLogger::open(blocker.join("app.log"));
    logger.write_line("lost\n");

    assert_eq!(fs::read_to_string(&blocker).unwrap(), "");
}

#[test]
fn a_log_that_could_not_be_opened_is_tried_again_on_a_later_line() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("state");
    let path = blocker.join("app.log");
    fs::write(&blocker, "").unwrap();

    let logger = FileLogger::open_retrying(path.clone(), Duration::ZERO);
    logger.write_line("lost\n");

    fs::remove_file(&blocker).unwrap();
    logger.write_line("kept\n");
    logger.write_line("too\n");

    assert_eq!(fs::read_to_string(&path).unwrap(), "kept\ntoo\n");
}

#[test]
fn a_failed_open_is_not_tried_again_before_its_pause_is_over() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("state");
    let path = blocker.join("app.log");
    fs::write(&blocker, "").unwrap();

    let logger = FileLogger::open_retrying(path.clone(), Duration::from_secs(3600));

    fs::remove_file(&blocker).unwrap();
    logger.write_line("lost\n");

    assert!(!path.exists(), "the open was tried for every line");
}

#[test]
fn lines_before_the_file_are_buffered_until_it_opens() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("garuda-toolbox/app.log");
    let logger = FileLogger::buffered();

    logger.write_line("early one\n");
    logger.write_line("early two\n");
    assert!(!path.exists(), "the file opened before the claim");

    logger.open_file(&path).unwrap();
    logger.write_line("late\n");

    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "early one\nearly two\nlate\n"
    );
}

/// Without a safe folder no file ever opens, so holding lines for one
/// would only cost memory.
#[test]
fn stderr_only_drops_the_buffer_and_keeps_nothing_after() {
    let logger = FileLogger::buffered();

    logger.write_line("early\n");
    logger.stderr_only();
    logger.write_line("late\n");

    assert!(matches!(*logger.state.lock(), Phase::StderrOnly));
}

#[test]
fn a_full_buffer_keeps_the_latest_lines() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.log");
    let logger = FileLogger::buffered();

    for index in 0..(BUFFERED_LINES + 10) {
        logger.write_line(&format!("line {index}\n"));
    }

    logger.open_file(&path).unwrap();
    let text = fs::read_to_string(&path).unwrap();

    assert!(
        !text.contains("line 0\n"),
        "the oldest line survived a full buffer"
    );
    assert!(text.contains(&format!("line {}\n", BUFFERED_LINES + 9)));
}

#[test]
fn a_line_logged_while_the_file_opens_never_deadlocks() {
    use std::sync::{Arc, mpsc};
    use std::thread;

    let dir = tempfile::tempdir().unwrap();
    let (done, finished) = mpsc::channel();

    for round in 0..200_u32 {
        let logger = Arc::new(FileLogger::buffered());
        let writer = Arc::clone(&logger);
        let path = dir.path().join(format!("{round}.log"));
        let done = done.clone();

        thread::Builder::new()
            .name(format!("opener-{round}"))
            .spawn(move || {
                let lines = thread::Builder::new()
                    .name(format!("writer-{round}"))
                    .spawn(move || {
                        for _ in 0..50_u32 {
                            writer.write_line("a line\n");
                        }
                    })
                    .unwrap();

                logger.open_file(&path).unwrap();
                lines.join().ok();
                done.send(()).ok();
            })
            .unwrap();
    }

    for _ in 0..200_u32 {
        finished
            .recv_timeout(Duration::from_secs(10))
            .expect("a log call and open_file held each other's lock");
    }
}

#[test]
fn an_unmakable_folder_is_no_sink() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("file");
    fs::write(&blocker, "").unwrap();

    open_append(&blocker.join("app.log")).unwrap_err();
}

#[test]
fn a_failure_streak_is_reported_once() {
    let mut streak = Streak::default();

    assert!(streak.failed(), "the first failure was not reported");
    assert!(
        !streak.failed(),
        "a failure in the same streak was reported"
    );

    streak.recovered();
    assert!(
        streak.failed(),
        "a new streak after a success was not reported"
    );
}

#[test]
fn a_log_that_cannot_open_starts_a_streak_until_a_line_lands() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("state");
    let path = blocker.join("app.log");
    fs::write(&blocker, "").unwrap();

    let logger = FileLogger::open_retrying(path, Duration::ZERO);
    logger.write_line("lost\n");
    assert!(logger.output(|output| output.streak.failing));

    fs::remove_file(&blocker).unwrap();
    logger.write_line("kept\n");
    assert!(!logger.output(|output| output.streak.failing));
}

/// The caller says it, as a command under `--json` says it as JSON.
#[test]
fn a_log_that_cannot_open_at_the_start_is_handed_to_the_caller() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("state");
    let path = blocker.join("app.log");
    fs::write(&blocker, "").unwrap();
    let logger = FileLogger::buffered();

    let problem = logger.open_file(&path).unwrap_err().to_string();

    assert!(
        problem.starts_with(&format!("cannot open the log {}: ", path.display())),
        "{problem}"
    );
    assert!(logger.output(|output| output.streak.failing));
}

#[test]
fn a_line_that_cannot_be_written_starts_a_streak() {
    let file = OpenOptions::new().write(true).open("/dev/full").unwrap();
    let mut output = Output::closed();
    output.sink = Some(file);

    output.write("lost\n");

    assert!(output.streak.failing);
}

#[test]
fn a_quiet_terminal_keeps_the_lines_in_the_file_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.log");
    let logger = FileLogger::open(path.clone());

    assert!(logger.echoes(log::Level::Error));
    logger.quiet_terminal();
    logger.emit(log::Level::Info, "cli", "answer printed");

    assert!(!logger.echoes(log::Level::Error));
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("cli: answer printed"),
        "the line did not reach the file"
    );
}

/// Another program could put a link where the log goes, and the app
/// would then append to the file it points at.
#[test]
fn a_log_path_that_is_a_link_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("elsewhere");
    let path = dir.path().join("app.log");

    fs::write(&target, "").unwrap();
    std::os::unix::fs::symlink(&target, &path).unwrap();

    open_append(&path).unwrap_err();
    assert_eq!(fs::read_to_string(&target).unwrap(), "");
}

/// Opening a pipe to write waits for a reader, and nothing shows before
/// the log is open.
#[test]
fn a_pipe_in_place_of_the_log_is_refused_at_once() {
    use rustix::fs::{CWD, Mode, mkfifoat};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("app.log");
    mkfifoat(CWD, &path, Mode::RUSR | Mode::WUSR).unwrap();

    let refused = || {
        let error = FileLogger::buffered().open_file(&path).unwrap_err();
        error.to_string()
    };

    let said = format!(
        "cannot open the log {}: it is no regular file",
        path.display()
    );

    assert_eq!(refused(), said);

    // A reader lets the open pass, and the lines would go to it.
    let _reader = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();

    assert_eq!(refused(), said);
}

#[test]
fn the_terminal_gets_warnings_and_errors_only() {
    let logger = FileLogger::buffered();

    assert!(logger.echoes(log::Level::Error));
    assert!(logger.echoes(log::Level::Warn));
    assert!(!logger.echoes(log::Level::Info));
}

#[test]
fn a_log_filter_from_the_environment_reaches_the_terminal_whole() {
    let logger = FileLogger::buffered();
    logger.echo_all();

    assert!(logger.echoes(log::Level::Debug));

    logger.quiet_terminal();
    assert!(!logger.echoes(log::Level::Error));
}
