//! The unit lists of the Services and Network pages, from the
//! [`UnitLister`] of `toolbox-system`.
//!
//! Nothing is listed or watched before one of these pages opened. Then
//! [`watch`] asks for a fresh list on every change of the unit set, so
//! the page follows changes made anywhere, in this app or outside it.

mod edits;
#[cfg(test)]
mod tests;
pub mod watch;

use core::time::Duration;
use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::watch as channel;
use toolbox_gui_kit::Loadable;
use toolbox_plan::UnitScope;
use toolbox_state::services::UnitInfo;
use toolbox_system::CallError;
pub use toolbox_system::systemd::{Systemd, UnitList, UnitLister};
use tracing::Instrument as _;
pub(crate) use watch::watch_with;

use crate::reader::fresh;
use crate::spawn::spawn_logged;
use crate::waking::Wake;

/// A unit change comes with a burst of signals (unit, job, files). One
/// list after the burst is enough.
pub const SETTLE: Duration = Duration::from_millis(300);

/// Why a list failed, as [`UnitLists`] keeps it. The page words it, the
/// reason itself goes to the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitsFailure {
    /// No systemd on the bus, or no bus.
    Unavailable,
    Denied,
    Failed,
}

pub type UnitListing = Loadable<Vec<UnitInfo>, UnitsFailure>;

#[derive(Clone, Debug, Default)]
pub struct UnitLists {
    pub system: UnitListing,
    pub user: UnitListing,
}

/// The Services page's service: the last lists and the task that makes
/// them.
#[derive(Debug, Default)]
pub struct Units {
    lists: UnitLists,
    /// `None` in tests that need no lists: nothing is listed.
    handle: Option<UnitsHandle>,
    /// Why a control or a journal did not start. It stays on the page
    /// until dismissed or the next one starts.
    problem: Option<UnitsProblem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitsProblem {
    /// Another plan runs.
    Busy,
}

/// Cloned into the watchers.
#[derive(Clone, Debug)]
pub struct UnitRequests {
    sender: UnboundedSender<Request>,
    /// Whether a page that reads units opened.
    opened: channel::Receiver<bool>,
}

#[derive(Debug)]
pub struct UnitsHandle {
    requests: UnitRequests,
    units: channel::Receiver<UnitLists>,
    opened: channel::Sender<bool>,
}

/// A list asked for. One for a signal waits out the burst for
/// [`SETTLE`], the page's first look and Retry list at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Request {
    scope: UnitScope,
    pace: Pace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pace {
    Settle,
    Now,
}

impl Units {
    pub const fn new(handle: Option<UnitsHandle>) -> Self {
        Self {
            lists: UnitLists {
                system: Loadable::NotLoaded,
                user: Loadable::NotLoaded,
            },
            handle,
            problem: None,
        }
    }

    /// The lists a test hands the page, without a task.
    #[cfg(any(test, feature = "testing"))]
    pub const fn showing(lists: UnitLists) -> Self {
        Self {
            lists,
            handle: None,
            problem: None,
        }
    }

    pub const fn problem(&self) -> Option<UnitsProblem> {
        self.problem
    }

    pub const fn set_problem(&mut self, problem: Option<UnitsProblem>) {
        self.problem = problem;
    }

    pub const fn get(&self, scope: UnitScope) -> &UnitListing {
        self.lists.get(scope)
    }

    pub fn refresh(&self, scope: UnitScope) {
        if let Some(handle) = &self.handle {
            handle.refresh(scope);
        }
    }

    /// A page that shows units opened. The first one lists both scopes
    /// and starts the watchers.
    pub fn open(&self) {
        if let Some(handle) = &self.handle {
            handle.open();
        }
    }

    /// Whether a page opened and a list it asked for has not been taken.
    #[cfg(any(test, feature = "testing"))]
    pub fn awaits(&self) -> bool {
        let opened = self
            .handle
            .as_ref()
            .is_some_and(|handle| *handle.opened.borrow());

        let pending = |list: &UnitListing| {
            matches!(
                list,
                Loadable::NotLoaded | Loadable::Loading { previous: _ }
            )
        };

        opened && (pending(&self.lists.system) || pending(&self.lists.user))
    }
}

impl UnitLists {
    pub const fn get(&self, scope: UnitScope) -> &UnitListing {
        match scope {
            UnitScope::System => &self.system,
            UnitScope::User => &self.user,
        }
    }

    const fn get_mut(&mut self, scope: UnitScope) -> &mut UnitListing {
        match scope {
            UnitScope::System => &mut self.system,
            UnitScope::User => &mut self.user,
        }
    }

    pub fn finish(&mut self, scope: UnitScope, list: UnitList) {
        let units = self.get_mut(scope);
        match list {
            Ok(list) => units.set_loaded(list),
            Err(error) => units.fail(failure(scope, &error)),
        }
    }
}

impl UnitRequests {
    /// For a signal, which comes in a burst.
    pub fn refresh(&self, scope: UnitScope) {
        self.send(Request {
            scope,
            pace: Pace::Settle,
        });
    }

    /// Returns once a page that reads units opened.
    pub async fn opened(&self) {
        let mut opened = self.opened.clone();
        let closed = opened.wait_for(|open| *open).await.is_err();
        if closed {
            // The app ends, and no page opens anymore.
            core::future::pending::<()>().await;
        }
    }

    fn now(&self, scope: UnitScope) {
        self.send(Request {
            scope,
            pace: Pace::Now,
        });
    }

    fn send(&self, request: Request) {
        if self.sender.send(request).is_err() {
            tracing::debug!("the units service is gone");
        }
    }
}

impl UnitsHandle {
    /// Retry and the end of a plan. Before a page opened nothing shows
    /// the lists, so nothing is read.
    pub fn refresh(&self, scope: UnitScope) {
        if *self.opened.borrow() {
            self.requests.now(scope);
        }
    }

    pub fn open(&self) {
        if self
            .opened
            .send_if_modified(|open| !core::mem::replace(open, true))
        {
            self.requests.now(UnitScope::System);
            self.requests.now(UnitScope::User);
        }
    }

    pub fn requests(&self) -> UnitRequests {
        self.requests.clone()
    }

    pub fn changed(&mut self) -> Option<UnitLists> {
        fresh(&mut self.units)
    }
}

/// Starts the service, which lists once [`UnitsHandle::open`] was called.
/// A signal's request waits `settle`, and the requests within it become
/// one list per scope.
#[must_use = "the handle is the only way to the service"]
pub fn spawn(
    runtime: &Handle,
    wake: Wake,
    lister: Arc<dyn UnitLister>,
    settle: Duration,
) -> UnitsHandle {
    let (sender, receiver) = unbounded_channel();
    let (lists, units) = channel::channel(UnitLists::default());
    let (opened, watched) = channel::channel(false);
    let handle = UnitsHandle {
        requests: UnitRequests {
            sender,
            opened: watched,
        },
        units,
        opened,
    };

    spawn_logged(
        runtime,
        "unit lists",
        serve(receiver, lister, lists, wake, settle),
    );
    handle
}

async fn serve(
    mut requests: UnboundedReceiver<Request>,
    lister: Arc<dyn UnitLister>,
    outlet: channel::Sender<UnitLists>,
    wake: Wake,
    settle: Duration,
) {
    let mut batch = Vec::new();
    while requests.recv_many(&mut batch, usize::MAX).await > 0 {
        // What came while the first request settled joins the same lists.
        if batch
            .first()
            .is_some_and(|first| first.pace == Pace::Settle)
        {
            tokio::time::sleep(settle).await;
            if !requests.is_empty() {
                requests.recv_many(&mut batch, usize::MAX).await;
            }
        }

        let mut scopes = Vec::new();
        for request in core::mem::take(&mut batch) {
            if !scopes.contains(&request.scope) {
                scopes.push(request.scope);
            }
        }

        outlet.send_modify(|units| {
            for scope in &scopes {
                units.get_mut(*scope).start_loading();
            }
        });
        wake.wake();

        let read = |scope: UnitScope| {
            let (lister, outlet, wake) = (&lister, &outlet, &wake);
            async move {
                let span = tracing::debug_span!("read", what = "units", scope = scope.into_str());
                let list = lister.list(scope).instrument(span).await;

                outlet.send_modify(|units| units.finish(scope, list));
                wake.wake();
            }
        };

        let mut reads = scopes.into_iter().map(read);
        match (reads.next(), reads.next()) {
            (Some(first), Some(second)) => {
                futures_lite::future::zip(first, second).await;
            }
            (Some(only), None) => only.await,
            (None, _) => {}
        }
    }
}

/// The page words only the kind of failure, so the reason goes to the
/// log.
fn failure(scope: UnitScope, error: &CallError) -> UnitsFailure {
    match error {
        CallError::Unavailable => UnitsFailure::Unavailable,
        CallError::Denied => UnitsFailure::Denied,
        CallError::TimedOut { after: _ }
        | CallError::Failed {
            name: _,
            description: _,
        }
        | CallError::Bus { error: _ }
        | CallError::Unexpected { error: _ } => {
            let reason = error.reason().unwrap_or_default();
            tracing::warn!("listing the {} units: {reason}", scope.into_str());
            UnitsFailure::Failed
        }
    }
}
