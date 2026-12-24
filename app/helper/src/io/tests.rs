use core::sync::atomic::{AtomicU64, Ordering};
use core::time::Duration;
use std::io::{self, BufRead, Cursor, Read};
use std::sync::Arc;

use toolbox_plan::protocol::{Answer, MAX_LINE_BYTES, Mode, Request, RequestError, encode};
use toolbox_plan::{InvalidPasswordError, MAX_PASSWORD_BYTES, RootAction, Step, StepId};

use super::{ANSWER_QUEUE, read_request, spawn_answer_reader};

const SECRET: &str = "correct horse battery staple";

/// Stdin that tells the test how far the reader got.
struct Watched {
    input: Cursor<String>,
    consumed: Arc<AtomicU64>,
}

impl Read for Watched {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.input.read(buf)?;
        self.consumed.store(self.input.position(), Ordering::SeqCst);
        Ok(read)
    }
}

impl BufRead for Watched {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.input.fill_buf()
    }

    fn consume(&mut self, amount: usize) {
        self.input.consume(amount);
        self.consumed.store(self.input.position(), Ordering::SeqCst);
    }
}

fn request_line() -> String {
    let request = Request::new(
        Mode::DryRun,
        vec![Step {
            id: StepId::new(1),
            action: RootAction::RefreshKeyring,
        }],
    );

    encode(&request).unwrap()
}

#[test]
fn the_first_line_is_the_request() {
    let mut input = Cursor::new(format!("{}{{\"type\":\"cancel\"}}\n", request_line()));

    let request = read_request(&mut input).unwrap();

    assert_eq!(request.mode, Mode::DryRun);
}

#[test]
fn an_empty_stdin_is_rejected() {
    let error = read_request(&mut Cursor::new("")).unwrap_err();

    assert!(matches!(error, RequestError::Empty), "{error}");
}

#[test]
fn an_overlong_request_is_rejected_without_parsing() {
    let line = format!("{}\n", "x".repeat(MAX_LINE_BYTES + 10));

    let error = read_request(&mut Cursor::new(line)).unwrap_err();

    let RequestError::Read(cause) = error else {
        panic!("{error:?}");
    };

    assert_eq!(cause.kind(), io::ErrorKind::InvalidData);
}

#[test]
fn answers_after_the_request_arrive_in_order_and_garbage_is_skipped() {
    let mut input = Cursor::new(format!(
        "{}{}not json\n{}",
        request_line(),
        encode(&Answer::Input {
            data: "y\n".to_owned()
        })
        .unwrap(),
        encode(&Answer::Cancel).unwrap(),
    ));

    read_request(&mut input).unwrap();

    let answers = spawn_answer_reader(input, |_| {});

    let timeout = Duration::from_secs(5);
    assert_eq!(
        answers.recv_timeout(timeout).unwrap(),
        Answer::Input {
            data: "y\n".to_owned()
        }
    );
    assert_eq!(answers.recv_timeout(timeout).unwrap(), Answer::Cancel);
    answers.recv_timeout(timeout).unwrap_err();
}

/// A cancel padded with spaces to a line of `length` bytes, its newline
/// included.
fn padded_cancel(length: usize) -> String {
    let cancel = r#"{"type":"cancel"}"#;

    format!("{cancel}{}\n", " ".repeat(length - cancel.len() - 1))
}

#[test]
fn an_answer_line_of_the_longest_length_is_read() {
    let input = Cursor::new(padded_cancel(Answer::MAX_LINE_BYTES));

    let answers = spawn_answer_reader(input, |_| {});

    assert_eq!(
        answers.recv_timeout(Duration::from_secs(5)),
        Ok(Answer::Cancel)
    );
}

#[test]
fn an_answer_line_one_byte_too_long_is_skipped() {
    let input = format!(
        "{}{}",
        padded_cancel(Answer::MAX_LINE_BYTES + 1),
        encode(&Answer::Finish).unwrap()
    );

    let answers = spawn_answer_reader(Cursor::new(input), |_| {});
    let timeout = Duration::from_secs(5);
    assert_eq!(answers.recv_timeout(timeout), Ok(Answer::Finish));
    answers.recv_timeout(timeout).unwrap_err();
}

#[test]
fn an_overlong_answer_is_skipped_and_its_tail_is_never_an_answer() {
    let overlong = format!(
        "{}{}",
        "x".repeat(Answer::MAX_LINE_BYTES),
        encode(&Answer::Cancel).unwrap()
    );

    let input = Cursor::new(format!("{overlong}{}", encode(&Answer::Finish).unwrap()));

    let answers = spawn_answer_reader(input, |_| {});
    let timeout = Duration::from_secs(5);
    assert_eq!(answers.recv_timeout(timeout), Ok(Answer::Finish));
    answers.recv_timeout(timeout).unwrap_err();
}

#[test]
fn a_non_utf8_answer_is_skipped() {
    let mut bytes = b"\xff\xfe\n".to_vec();
    bytes.extend_from_slice(encode(&Answer::Finish).unwrap().as_bytes());

    let answers = spawn_answer_reader(Cursor::new(bytes), |_| {});

    assert_eq!(
        answers.recv_timeout(Duration::from_secs(5)),
        Ok(Answer::Finish)
    );
}

fn password_request(mode: Mode) -> Request {
    Request::new(
        mode,
        vec![
            Step {
                id: StepId::new(1),
                action: RootAction::RefreshKeyring,
            },
            Step {
                id: StepId::new(2),
                action: RootAction::SetPassword {
                    user: toolbox_plan::UserName::new("ada").unwrap(),
                    password: None,
                },
            },
        ],
    )
}

fn secret_of(request: &Request) -> Option<toolbox_plan::Password> {
    request
        .steps
        .iter()
        .find_map(|step| step.action.secret().cloned())
}

#[test]
fn the_secret_line_after_the_request_fills_its_step() {
    let mut request = password_request(Mode::Run);
    let mut input = Cursor::new(format!("secret 2 {SECRET}\n{{\"type\":\"cancel\"}}\n"));

    super::read_secrets(&mut input, &mut request).unwrap();

    assert_eq!(
        secret_of(&request),
        Some(toolbox_plan::Password::new(SECRET.to_owned()).unwrap())
    );

    // The answers behind the secret are still there for the runner.
    let answers = spawn_answer_reader(input, |_| {});

    assert_eq!(
        answers.recv_timeout(Duration::from_secs(5)),
        Ok(Answer::Cancel)
    );
}

/// A secret longer than any secret line may be.
fn overlong() -> String {
    "x".repeat(MAX_PASSWORD_BYTES + super::SECRET_LINE_OVERHEAD + 1)
}

#[test]
fn a_missing_wrong_or_misplaced_secret_line_rejects_without_quoting_it() {
    for lines in [
        String::new(),
        format!("secret 1 {SECRET}\n"),
        format!("secret 2 {SECRET}"),
        format!("{{\"type\":\"input\",\"data\":\"{SECRET}\"}}\n"),
        format!("secret 2 {}\n", overlong()),
    ] {
        let mut request = password_request(Mode::Run);
        let error = super::read_secrets(&mut Cursor::new(lines), &mut request).unwrap_err();

        assert!(
            matches!(error, RequestError::MissingSecret(step) if step == StepId::new(2)),
            "{error}"
        );
        assert_eq!(secret_of(&request), None);
    }
}

#[test]
fn a_secret_that_breaks_a_rule_is_rejected_with_the_rule_not_the_text() {
    let too_long = "x".repeat(MAX_PASSWORD_BYTES + 1);

    for (secret, why) in [
        (
            format!("{SECRET}\u{7}"),
            InvalidPasswordError::ControlCharacter,
        ),
        (
            too_long,
            InvalidPasswordError::TooLong {
                max: MAX_PASSWORD_BYTES,
            },
        ),
    ] {
        let mut request = password_request(Mode::Run);
        let line = format!("secret 2 {secret}\n");
        let error = super::read_secrets(&mut Cursor::new(line), &mut request).unwrap_err();

        assert!(
            matches!(
                &error,
                RequestError::InvalidSecret { step, why: refused }
                    if *step == StepId::new(2) && *refused == why
            ),
            "{error}"
        );
        assert!(!error.to_string().contains(SECRET));
    }
}

#[test]
fn an_overlong_secret_line_leaves_nothing_for_the_next_read() {
    let overlong = format!("secret 2 {}\n", overlong());
    let next = format!("secret 2 {SECRET}\n");
    let mut input = Cursor::new(format!("{overlong}{next}"));

    assert!(super::read_secret_line(&mut input).is_none());

    let line = super::read_secret_line(&mut input).unwrap();
    assert_eq!(line, next.as_bytes());
}

#[test]
fn a_dry_run_reads_no_secret_line() {
    let mut request = password_request(Mode::DryRun);
    let mut input = Cursor::new("{\"type\":\"cancel\"}\n".to_owned());

    super::read_secrets(&mut input, &mut request).unwrap();

    assert_eq!(secret_of(&request), None);
    assert_eq!(input.position(), 0);
}

/// A runner that takes no answers holds the reader back instead of
/// letting the queue grow, and nothing queued is lost.
#[test]
fn a_full_answer_queue_holds_the_reader_back_and_drops_nothing() {
    let sent = ANSWER_QUEUE * 2;
    let all = encode(&Answer::Cancel).unwrap().repeat(sent);
    let total = u64::try_from(all.len()).unwrap();
    let consumed = Arc::new(AtomicU64::new(0));

    let answers = spawn_answer_reader(
        Watched {
            input: Cursor::new(all),
            consumed: Arc::clone(&consumed),
        },
        |_| {},
    );

    std::thread::sleep(Duration::from_millis(300));

    assert!(
        consumed.load(Ordering::SeqCst) < total,
        "the reader read past a full queue"
    );
    assert_eq!(answers.iter().count(), sent);
}
