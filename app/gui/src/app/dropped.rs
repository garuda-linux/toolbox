//! The notes about changes that left the queue without a run.

use toolbox_gui_kit::toasts;
use toolbox_services::queue::Dropped;

use super::App;
use crate::i18n::{self, Arg};

impl App {
    /// Settles the queue with the newest finding and says what cannot run
    /// any more.
    pub(super) fn meet_queue(&mut self, ctx: &egui::Context) {
        for dropped in self.queue.meet(&self.seen) {
            match dropped {
                Dropped::Home(user) => self.services.users.look_for_home(user),
                Dropped::Rejected(rejected) => {
                    let change = i18n::changes::sentence(ctx, &rejected.summary);
                    let why = i18n::changes::why(ctx, &rejected.why);
                    let args = [
                        ("change", Arg::from(change.as_str())),
                        ("why", Arg::from(why.as_ref())),
                    ];

                    let text = i18n::text_with(ctx, "toast-change-rejected", &args);
                    self.toasts.add(toasts::Kind::Error, text);
                }
                Dropped::GarudaUpdate => {
                    let text = i18n::text(ctx, "changes-update-with-pacman");
                    self.toasts.add(toasts::Kind::Info, text);
                }
            }
        }
    }

    pub(super) fn tell_gone_users(&mut self, ctx: &egui::Context) {
        for gone in self.services.users.gone_users() {
            let id = if gone.home_stays {
                "toast-user-gone-home-stays"
            } else {
                "toast-user-gone"
            };

            let user = [("user", Arg::from(gone.user.as_str()))];
            let text = i18n::text_with(ctx, id, &user);
            self.toasts.add(toasts::Kind::Error, text);
        }
    }
}
