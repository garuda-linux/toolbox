//! A command reads and edits the queue of the running window.
//!
//! The texts are JSON the app decodes and checks. This side only bounds them,
//! so the crate needs no queue types and a caller cannot park megabytes in the
//! app.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::io;
use std::sync::Arc;

use tokio::sync::oneshot;
use zbus::Connection;
use zbus::names::BusName;

use super::{BUS_LIMIT, BUS_NAME, OBJECT_PATH};

/// A whole queue fits many times over. A larger edit is refused before it
/// reaches the app, a larger answer before it reaches the caller.
pub(crate) const MAX_QUEUE_TEXT: usize = 256 * 1024;

/// The window answers on its next logic pass, which also runs while it is
/// hidden.
pub(crate) const ANSWER_LIMIT: Duration = Duration::from_secs(5);

#[derive(Debug, PartialEq, Eq)]
pub enum Question {
    Changes,
    /// A queue edit as JSON, queued as the window's pages would.
    Edit(String),
}

/// Why the window did not do what a command asked. Crosses the bus as
/// its code, so the command picks its own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr, strum::EnumString)]
#[strum(serialize_all = "kebab-case")]
pub enum Refusal {
    Busy,
    Invalid,
    TooLarge,
    /// The window's queue of unanswered questions is full, so a flood of
    /// calls cannot pile up in it.
    TooMany,
    /// No answer in time, or the window is closing.
    NoAnswer,
    /// A window of an older version, without the interface.
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answered {
    /// The queue in its saved form, as JSON.
    Changes(String),
    Edited,
}

/// A question whose caller may give up before it is answered.
#[derive(Debug)]
pub struct Ask {
    question: Question,
    reply: Reply,
}

pub type Reply = oneshot::Sender<Result<Answered, Refusal>>;

impl Ask {
    pub fn new(question: Question) -> (Self, oneshot::Receiver<Result<Answered, Refusal>>) {
        let (reply, answered) = oneshot::channel();
        (Self { question, reply }, answered)
    }

    /// `None` once the caller gave up. It told its user that nothing
    /// happened, so nothing may.
    pub fn open(self) -> Option<(Question, Reply)> {
        (!self.reply.is_closed()).then_some((self.question, self.reply))
    }
}

/// The app's side: takes a question on the bus's threads and answers it
/// later from its own.
pub trait Desk: Send + Sync + 'static {
    fn ask(&self, ask: Ask);
}

pub(super) struct Queue {
    pub(super) desk: Arc<dyn Desk>,
    pub(super) limit: Duration,
}

#[zbus::proxy(interface = "org.garudalinux.toolbox.Queue")]
trait QueueClient {
    fn changes(&self) -> zbus::Result<String>;
    fn edit(&self, change: &str) -> zbus::Result<()>;
}

#[derive(Debug)]
pub struct Window {
    queue: QueueClientProxy<'static>,
}

#[zbus::interface(name = "org.garudalinux.toolbox.Queue")]
impl Queue {
    async fn changes(&self) -> zbus::fdo::Result<String> {
        match self.pass(Question::Changes).await? {
            Answered::Changes(text) if text.len() <= MAX_QUEUE_TEXT => Ok(text),
            Answered::Changes(_too_long) => Err(failed(Refusal::TooLarge)),
            Answered::Edited => Err(failed(Refusal::Invalid)),
        }
    }

    /// Queues the edit in `change`, JSON the app checks before it touches
    /// its queue.
    async fn edit(&self, change: String) -> zbus::fdo::Result<()> {
        if change.len() > MAX_QUEUE_TEXT {
            return Err(failed(Refusal::TooLarge));
        }

        match self.pass(Question::Edit(change)).await? {
            Answered::Edited => Ok(()),
            Answered::Changes(_) => Err(failed(Refusal::Invalid)),
        }
    }
}

impl Queue {
    async fn pass(&self, question: Question) -> zbus::fdo::Result<Answered> {
        let (ask, answered) = Ask::new(question);
        self.desk.ask(ask);

        match tokio::time::timeout(self.limit, answered).await {
            Ok(Ok(reply)) => reply.map_err(failed),
            Ok(Err(_)) | Err(_) => Err(failed(Refusal::NoAnswer)),
        }
    }
}

impl Window {
    /// The window that holds the session's name, `None` when no window
    /// runs or there is no session bus to reach one on.
    ///
    /// # Errors
    ///
    /// When the bus cannot say whether the name has an owner, or does not
    /// answer within [`BUS_LIMIT`].
    pub async fn find() -> zbus::Result<Option<Self>> {
        in_time(Self::find_on(Connection::session())).await
    }

    async fn find_on(
        session: impl Future<Output = zbus::Result<Connection>>,
    ) -> zbus::Result<Option<Self>> {
        let Ok(connection) = session.await else {
            return Ok(None);
        };

        let runs = zbus::fdo::DBusProxy::new(&connection)
            .await?
            .name_has_owner(BusName::try_from(BUS_NAME)?)
            .await?;

        if !runs {
            return Ok(None);
        }

        let queue = QueueClientProxy::new(&connection, BUS_NAME, OBJECT_PATH).await?;

        Ok(Some(Self { queue }))
    }

    /// # Errors
    ///
    /// The window's refusal, or [`Refusal::NoAnswer`] for a bus error.
    pub async fn changes(&self) -> Result<String, Refusal> {
        let text = answer(self.queue.changes()).await?;

        if text.len() > MAX_QUEUE_TEXT {
            return Err(Refusal::TooLarge);
        }

        Ok(text)
    }

    /// # Errors
    ///
    /// The window's refusal, or [`Refusal::NoAnswer`] for a bus error.
    pub async fn edit(&self, change: &str) -> Result<(), Refusal> {
        if change.len() > MAX_QUEUE_TEXT {
            return Err(Refusal::TooLarge);
        }

        answer(self.queue.edit(change)).await
    }
}

async fn in_time<T>(call: impl Future<Output = zbus::Result<T>>) -> zbus::Result<T> {
    tokio::time::timeout(BUS_LIMIT, call)
        .await
        .map_err(io::Error::from)?
}

async fn answer<T>(call: impl Future<Output = zbus::Result<T>>) -> Result<T, Refusal> {
    match tokio::time::timeout(ANSWER_LIMIT + BUS_LIMIT, call).await {
        Ok(Ok(reply)) => Ok(reply),
        Ok(Err(error)) => Err(refusal(&error)),
        Err(_elapsed) => Err(Refusal::NoAnswer),
    }
}

fn failed(refusal: Refusal) -> zbus::fdo::Error {
    zbus::fdo::Error::Failed(<&str>::from(refusal).to_owned())
}

fn refusal(error: &zbus::Error) -> Refusal {
    if let zbus::Error::FDO(fdo) = error {
        if let zbus::fdo::Error::Failed(code) = &**fdo {
            return code.parse().unwrap_or(Refusal::Invalid);
        }

        if matches!(
            &**fdo,
            zbus::fdo::Error::UnknownMethod(_)
                | zbus::fdo::Error::UnknownInterface(_)
                | zbus::fdo::Error::UnknownObject(_)
        ) {
            return Refusal::Unsupported;
        }
    }

    if matches!(
        error,
        zbus::Error::SignatureMismatch(..) | zbus::Error::IncorrectType
    ) {
        tracing::warn!("the window's queue came in an unknown shape: {error}");
        return Refusal::Invalid;
    }

    tracing::warn!("the window's queue did not answer: {error}");
    Refusal::NoAnswer
}
