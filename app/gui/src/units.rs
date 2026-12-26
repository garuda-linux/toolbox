//! The unit lists of the Services and Network pages, from the
//! [`UnitLister`] of `toolbox-system`.
//!
//! Nothing is listed or watched before one of these pages opened. Then
//! [`watch`] tells every change of the unit set, so the page follows
//! changes made anywhere, in this app or outside it. While another page
//! shows, a change waits, and the return lists what it touched.

mod edits;
pub mod older_file;
#[cfg(test)]
mod tests;
pub mod watch;

use core::time::Duration;
use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::watch as channel;
use toolbox_core::features::services::ControlRefusal;
use toolbox_gui_kit::Loadable;
use toolbox_plan::{UnitName, UnitScope};
use toolbox_state::services::UnitInfo;
use toolbox_system::CallError;
pub use toolbox_system::systemd::{Systemd, UnitList, UnitLister};
use tracing::Instrument as _;
pub(crate) use watch::watch_with;

use self::older_file::{OlderFile, UnitFiles};
use crate::apply::PlanId;
use crate::packages::PackagesRefusal;
use crate::reader::fresh;
use crate::refused::Slot;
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
    /// Why a control or a journal did not start, or a wish was not
    /// queued. It stays on the page until dismissed or the next one goes
    /// through.
    problem: Slot<UnitsProblem>,
    /// The unit the last sent run starts, whose file is asked about once
    /// the run began.
    starting: Option<(UnitScope, UnitName)>,
    /// The palette is open, which looks for services too.
    searched: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnitsProblem {
    /// Another plan runs.
    Busy,
    /// The page's rule refuses a wish, judged as the unit is once the queue
    /// is applied, or a control, judged as the unit is now.
    Refused(ControlRefusal),
    /// A queued change of a package stands against the wish.
    Package(PackagesRefusal),
    /// The last list lacks the unit, so nothing is known to judge a wish by.
    NotListed(UnitName),
}

/// Cloned into the watchers.
#[derive(Clone, Debug)]
pub struct UnitRequests {
    sender: UnboundedSender<Request>,
    view: channel::Receiver<View>,
}

#[derive(Debug)]
pub struct UnitsHandle {
    requests: UnitRequests,
    units: channel::Receiver<UnitLists>,
    view: channel::Sender<View>,
    files: UnitFiles,
}

/// Whether a page that shows units is in view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    /// None opened since the app started.
    NotYet,
    Shown,
    Away,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Request {
    /// A signal of a change, which comes in a burst. The list waits it out
    /// for [`SETTLE`].
    Changed(UnitScope),
    /// Read again and the end of a plan.
    Now(UnitScope),
    /// A page that shows units came into view, and lists what changed since
    /// the last list.
    Look,
}

impl Units {
    pub fn new(handle: Option<UnitsHandle>) -> Self {
        Self {
            handle,
            ..Self::default()
        }
    }

    /// Whether the palette is open, which lists the units on any page.
    pub const fn search(&mut self, open: bool) {
        self.searched = open;
    }

    /// The lists a test hands the page, without a task.
    #[cfg(any(test, feature = "testing"))]
    pub fn showing(lists: UnitLists) -> Self {
        Self {
            lists,
            ..Self::default()
        }
    }

    pub const fn problem(&self) -> Option<&UnitsProblem> {
        self.problem.get()
    }

    pub fn set_problem(&mut self, problem: Option<UnitsProblem>) {
        self.problem.set(problem);
    }

    pub const fn get(&self, scope: UnitScope) -> &UnitListing {
        self.lists.get(scope)
    }

    pub fn refresh(&self, scope: UnitScope) {
        if let Some(handle) = &self.handle {
            handle.refresh(scope);
        }
    }

    /// The page's run began as the plan `run`. For one that starts a unit
    /// this asks whether systemd still uses an older file of it.
    pub fn run_started(&mut self, run: PlanId) {
        if let (Some((scope, unit)), Some(handle)) = (self.starting.take(), &self.handle) {
            handle.files.ask(run, scope, unit);
        }
    }

    /// What [`Self::run_started`] found since the last call.
    pub fn older_file(&self) -> Option<OlderFile> {
        self.handle.as_ref()?.files.older()
    }

    /// Whether a page shows units and a list it asked for has not been
    /// taken.
    #[cfg(any(test, feature = "testing"))]
    pub fn awaits(&self) -> bool {
        let shown = self
            .handle
            .as_ref()
            .is_some_and(|handle| *handle.view.borrow() == View::Shown);

        let pending = |list: &UnitListing| {
            matches!(
                list,
                Loadable::NotLoaded | Loadable::Loading { previous: _ }
            )
        };

        shown && (pending(&self.lists.system) || pending(&self.lists.user))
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

    /// Takes the list in. The pages show no template, only its instances
    /// start.
    pub fn finish(&mut self, scope: UnitScope, list: UnitList) {
        let units = self.get_mut(scope);
        match list {
            Ok(list) => {
                let mut shown = Arc::unwrap_or_clone(list);
                shown.retain(|unit| !unit.name.is_template());
                units.set_loaded(Arc::new(shown));
            }
            Err(error) => units.fail(failure(scope, &error)),
        }
    }
}

impl UnitRequests {
    /// For a signal, which comes in a burst.
    pub fn refresh(&self, scope: UnitScope) {
        self.send(Request::Changed(scope));
    }

    /// Returns once a page that reads units opened.
    pub async fn opened(&self) {
        let mut view = self.view.clone();
        let closed = view.wait_for(|view| *view != View::NotYet).await.is_err();
        if closed {
            // The app ends, and no page opens anymore.
            core::future::pending::<()>().await;
        }
    }

    fn send(&self, request: Request) {
        if self.sender.send(request).is_err() {
            tracing::debug!("the units service is gone");
        }
    }
}

impl UnitsHandle {
    /// Read again and the end of a plan. Without a page that shows the
    /// lists, the next one reads.
    pub fn refresh(&self, scope: UnitScope) {
        self.requests.send(Request::Now(scope));
    }

    /// Told each frame whether the page in view shows units.
    pub fn show(&self, shown: bool) {
        let changed = self.view.send_if_modified(|view| {
            let next = match (shown, *view) {
                (true, _) => View::Shown,
                (false, View::NotYet) => View::NotYet,
                (false, View::Shown | View::Away) => View::Away,
            };

            core::mem::replace(view, next) != next
        });

        if changed && shown {
            self.requests.send(Request::Look);
        }
    }

    pub fn requests(&self) -> UnitRequests {
        self.requests.clone()
    }

    pub fn changed(&mut self) -> Option<UnitLists> {
        fresh(&mut self.units)
    }
}

/// Starts the service, which lists while [`UnitsHandle::show`] says that a
/// page shows units. A signal's request waits `settle`, and the requests
/// within it become one list per scope.
#[must_use = "the handle is the only way to the service"]
pub fn spawn(
    runtime: &Handle,
    wake: Wake,
    lister: Arc<dyn UnitLister>,
    settle: Duration,
) -> UnitsHandle {
    // toolbox-lint: allow(unbounded-channel) The frame and the signal watchers send, and the service takes all that waits before each list.
    let (sender, receiver) = unbounded_channel();
    let (lists, units) = channel::channel(UnitLists::default());
    let (view, watched) = channel::channel(View::NotYet);
    let handle = UnitsHandle {
        requests: UnitRequests {
            sender,
            view: watched.clone(),
        },
        units,
        view,
        files: UnitFiles::new(runtime.clone(), wake.clone(), Arc::clone(&lister)),
    };

    spawn_logged(
        runtime,
        "unit lists",
        serve((receiver, watched), lister, lists, wake, settle),
    );
    handle
}

async fn serve(
    (mut requests, view): (UnboundedReceiver<Request>, channel::Receiver<View>),
    lister: Arc<dyn UnitLister>,
    outlet: channel::Sender<UnitLists>,
    wake: Wake,
    settle: Duration,
) {
    let mut stale = vec![UnitScope::System, UnitScope::User];
    let mut batch = Vec::new();
    while requests.recv_many(&mut batch, usize::MAX).await > 0 {
        // What came while the first request settled joins the same lists.
        if matches!(batch.first(), Some(Request::Changed(_))) {
            tokio::time::sleep(settle).await;
            if !requests.is_empty() {
                requests.recv_many(&mut batch, usize::MAX).await;
            }
        }

        for request in core::mem::take(&mut batch) {
            if let Request::Changed(scope) | Request::Now(scope) = request
                && !stale.contains(&scope)
            {
                stale.push(scope);
            }
        }

        if stale.is_empty() || *view.borrow() != View::Shown {
            continue;
        }

        let scopes = core::mem::take(&mut stale);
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
