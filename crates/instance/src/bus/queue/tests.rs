use core::time::Duration;
use std::io::ErrorKind;
use std::sync::Arc;

use parking_lot::Mutex;

use super::{
    ANSWER_LIMIT, Answered, Ask, Desk, MAX_QUEUE_TEXT, Question, Queue, Refusal, Window, in_time,
    refusal,
};

/// Answers every question as told, keeps the questions, or keeps the
/// answer channel and never answers.
struct Clerk {
    answer: Option<Result<Answered, Refusal>>,
    asked: Mutex<Vec<Question>>,
    pending: Mutex<Vec<Ask>>,
}

impl Clerk {
    fn answering(answer: Option<Result<Answered, Refusal>>) -> Arc<Self> {
        Arc::new(Self {
            answer,
            asked: Mutex::new(Vec::new()),
            pending: Mutex::new(Vec::new()),
        })
    }
}

impl Desk for Clerk {
    fn ask(&self, ask: Ask) {
        match self.answer.clone() {
            Some(answer) => {
                self.asked.lock().push(ask.question);
                ask.answer.send(answer).ok();
            }
            None => self.pending.lock().push(ask),
        }
    }
}

fn queue(clerk: &Arc<Clerk>) -> Queue {
    Queue {
        desk: desk(clerk),
        limit: ANSWER_LIMIT,
    }
}

fn desk(clerk: &Arc<Clerk>) -> Arc<dyn Desk> {
    Arc::<Clerk>::clone(clerk)
}

fn code(error: zbus::fdo::Error) -> String {
    let zbus::fdo::Error::Failed(code) = error else {
        panic!("not a refusal: {error}");
    };

    code
}

#[tokio::test]
async fn the_window_answers_with_its_queue() {
    let clerk = Clerk::answering(Some(Ok(Answered::Changes("{\"version\":5}".to_owned()))));

    assert_eq!(queue(&clerk).changes().await.unwrap(), "{\"version\":5}");
    assert_eq!(*clerk.asked.lock(), [Question::Changes]);
}

#[tokio::test]
async fn an_edit_reaches_the_window_as_sent() {
    let clerk = Clerk::answering(Some(Ok(Answered::Edited)));

    queue(&clerk).edit("{\"add\":[]}".to_owned()).await.unwrap();

    assert_eq!(
        *clerk.asked.lock(),
        [Question::Edit("{\"add\":[]}".to_owned())]
    );
}

#[tokio::test]
async fn the_window_s_refusal_crosses_as_its_code() {
    let clerk = Clerk::answering(Some(Err(Refusal::Busy)));

    let error = queue(&clerk).edit("{}".to_owned()).await.unwrap_err();

    assert_eq!(code(error), "busy");
}

#[tokio::test]
async fn an_answer_to_another_question_is_invalid() {
    let edited = Clerk::answering(Some(Ok(Answered::Edited)));
    let told = Clerk::answering(Some(Ok(Answered::Changes("{}".to_owned()))));

    let changes = queue(&edited).changes().await.unwrap_err();
    let edit = queue(&told).edit("{}".to_owned()).await.unwrap_err();

    assert_eq!(code(changes), "invalid");
    assert_eq!(code(edit), "invalid");
}

#[tokio::test]
async fn a_queue_too_large_for_the_bus_is_refused() {
    let clerk = Clerk::answering(Some(Ok(Answered::Changes("x".repeat(MAX_QUEUE_TEXT + 1)))));

    let error = queue(&clerk).changes().await.unwrap_err();

    assert_eq!(code(error), "too-large");
}

#[tokio::test]
async fn a_full_window_refuses_at_once_as_too_many() {
    let clerk = Clerk::answering(Some(Err(Refusal::TooMany)));

    let error = queue(&clerk).edit("{}".to_owned()).await.unwrap_err();

    assert_eq!(code(error), "too-many");
}

#[tokio::test]
async fn a_text_too_large_never_reaches_the_window() {
    let clerk = Clerk::answering(Some(Ok(Answered::Edited)));

    let error = queue(&clerk)
        .edit("x".repeat(MAX_QUEUE_TEXT + 1))
        .await
        .unwrap_err();

    assert_eq!(code(error), "too-large");
    assert!(clerk.asked.lock().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_window_that_does_not_answer_is_no_answer() {
    let clerk = Clerk::answering(None);
    let silent = Queue {
        desk: desk(&clerk),
        limit: Duration::from_secs(1),
    };

    let error = silent.changes().await.unwrap_err();

    assert_eq!(code(error), "no-answer");
    assert_eq!(clerk.pending.lock().len(), 1);
}

#[tokio::test]
async fn a_closing_window_is_no_answer() {
    struct Gone;
    impl Desk for Gone {
        fn ask(&self, ask: Ask) {
            drop(ask);
        }
    }

    let gone = Queue {
        desk: Arc::new(Gone),
        limit: ANSWER_LIMIT,
    };

    assert_eq!(code(gone.changes().await.unwrap_err()), "no-answer");
}

#[test]
fn every_refusal_keeps_its_wire_code() {
    for (refusal, code) in [
        (Refusal::Busy, "busy"),
        (Refusal::Invalid, "invalid"),
        (Refusal::TooLarge, "too-large"),
        (Refusal::TooMany, "too-many"),
        (Refusal::NoAnswer, "no-answer"),
        (Refusal::Unsupported, "unsupported"),
    ] {
        assert_eq!(<&str>::from(refusal), code);
        assert_eq!(code.parse(), Ok(refusal));
    }

    "format-disk".parse::<Refusal>().unwrap_err();
}

#[test]
fn an_older_window_without_the_interface_is_unsupported() {
    let missing = zbus::Error::FDO(Box::new(zbus::fdo::Error::UnknownInterface(
        "org.garudalinux.toolbox.Queue".to_owned(),
    )));

    let busy = zbus::Error::FDO(Box::new(zbus::fdo::Error::Failed("busy".to_owned())));

    assert_eq!(refusal(&missing), Refusal::Unsupported);
    assert_eq!(refusal(&busy), Refusal::Busy);
    assert_eq!(refusal(&zbus::Error::InvalidReply), Refusal::NoAnswer);
}

#[test]
fn a_reply_of_the_wrong_shape_is_invalid() {
    assert_eq!(refusal(&zbus::Error::IncorrectType), Refusal::Invalid);
}

/// No window would let the command write the queue file under a window
/// that is only out of reach.
#[tokio::test(start_paused = true)]
async fn a_bus_that_does_not_answer_is_an_error_not_a_missing_window() {
    let silent = Window::find_on(core::future::pending());

    let error = in_time(silent).await.unwrap_err();

    assert!(matches!(
        error,
        zbus::Error::InputOutput(io) if io.kind() == ErrorKind::TimedOut
    ));
}
