//! The global menu over the session bus, as Plasma clicks it. The app
//! names its menu's bus address once it serves it.

use std::thread;

use crossbeam_channel::Receiver;
use egui::{Context, Id};

use super::SelftestError;

/// Whether an enabled item took the click, or why the click failed.
pub type Answer = Receiver<Result<bool, SelftestError>>;

pub fn announce(ctx: &Context, service: String) {
    ctx.data_mut(|data| data.insert_temp(id(), service));
}

/// Clicks the item labelled `label` on a thread of its own. `None` while
/// the app serves no menu yet.
pub fn click(ctx: &Context, label: &'static str) -> Option<Result<Answer, SelftestError>> {
    let service: String = ctx.data(|data| data.get_temp(id()))?;
    let (sender, answer) = crossbeam_channel::bounded(1);
    let spawned = thread::Builder::new()
        .name("selftest-menu".into())
        .spawn(move || {
            let clicked = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(SelftestError::MenuRuntime)
                .and_then(|runtime| runtime.block_on(clicked(&service, label)));

            drop(sender.send(clicked));
        });

    Some(spawned.map(|_| answer).map_err(SelftestError::MenuThread))
}

async fn clicked(service: &str, label: &str) -> Result<bool, SelftestError> {
    let connection = zbus::Connection::session()
        .await
        .map_err(SelftestError::MenuBus)?;

    toolbox_appmenu::client::click(&connection, service, label)
        .await
        .map_err(SelftestError::MenuClick)
}

fn id() -> Id {
    Id::unique("toolbox_gui::selftest::menu")
}
