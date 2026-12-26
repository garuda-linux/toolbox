//! Each part of the page is a card of setting rows. Every change waits in
//! the queue.

mod kernel;
mod look;
mod menu;
mod sdboot;
#[cfg(test)]
mod tests;

use std::borrow::Cow;

use egui::Ui;
use toolbox_core::features::boot::edit::Edit;
use toolbox_core::features::boot::view::{self, Page, Probed, Readiness};
use toolbox_core::features::boot::{Flag, kernel};
use toolbox_gui_kit::widgets::{Asked, Question, Tone, banner, empty_state, no_banner, question};
use toolbox_gui_kit::{UiExt as _, icons};
use toolbox_plan::{KernelParameter, PackageName, Reason};
use toolbox_services::boot_menu::Menu;
use toolbox_state::boot::{BootLoader, CurrentGrub};
use toolbox_state::probes::{Probe, Read};
use toolbox_system::Host;

use super::header::refresh_header_reading;
use super::rows::{read_again_state, reading_lines, refused_page_banner};
use super::{PageContext, PageView, plan_running};
use crate::boot::{Boot, BootRefusal};
use crate::command::{AppCommand, BootCommand};
use crate::i18n;
use crate::i18n::Arg;
use crate::page::PageId;
use crate::pages::{Titled, heading};
use crate::refused::Shown as _;

/// Placeholder rows while the system is read, as many as the menu card has.
const SKELETON_ROWS: usize = 3;

/// What the proposal row says, one text per state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Proposal {
    Loading,
    Empty,
    SdBootEmpty,
    Remember,
    Same,
    Offer,
}

#[derive(Debug, Default)]
pub struct BootPage {
    entries: menu::EntryRows,
    parameter: String,
    /// The parameter last sent from the field, whose refusal shows under it.
    tried: Option<String>,
    /// `tried` was sent last frame. It stays in the field when it was
    /// refused, so it can be corrected.
    unanswered: bool,
}

impl Proposal {
    const fn text_id(self) -> &'static str {
        match self {
            Self::Loading => "boot-proposal-loading",
            Self::Empty => "boot-proposal-none",
            Self::SdBootEmpty => "boot-proposal-sdboot-none",
            Self::Remember => "boot-proposal-remember",
            Self::Same => "boot-proposal-same",
            Self::Offer => "boot-proposal-offer",
        }
    }
}

impl PageView for BootPage {
    fn header(&mut self, ui: &mut Ui, context: &PageContext<'_>) -> bool {
        let subtitle = if sdboot(context) {
            "page-boot-subtitle-sdboot"
        } else {
            "page-boot-subtitle"
        };

        let reading = context.service::<Boot>().reading();
        let titles = Titled {
            title: "page-boot",
            detail: subtitle,
        };

        if refresh_header_reading(ui, titles, reading, |_| {}) {
            context.commands.send(BootCommand::Refresh);
        }

        true
    }

    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let _ui = tracing::trace_span!("boot ui").entered();
        let ctx = ui.ctx().clone();

        if sdboot(context) {
            self.sdboot(ui, context);
            return;
        }

        self.refusal(ui, context);

        let text = |id: &str| i18n::text(&ctx, id);
        match view::state(context.snapshot, probed(context)) {
            Readiness::Ready => self.ready(ui, context),
            Readiness::Failed => {
                let (title, detail) = (text("boot-failed"), text("boot-failed-detail"));
                if read_again_state(ui, icons::ERROR, &title, &detail) {
                    context.commands.send(BootCommand::Refresh);
                }
            }
            Readiness::Missing => {
                let (title, detail) = (text("boot-missing"), text("boot-missing-detail"));
                _ = empty_state(ui, icons::HELP_ABOUT, &title, &detail);
            }
            Readiness::Loading => {
                reading_lines(ui, SKELETON_ROWS, "boot-loading");
            }
        }
    }
}

impl BootPage {
    fn ready(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        plan_running(ui, context);

        let page = Page::read(context.snapshot, context.changes);

        vm_banner(ui, context, page.flag(Flag::Splash));
        proposal(ui, context, &page);
        ui.enabled_ui(!context.busy, |ui| {
            menu::show(ui, context, &page, &mut self.entries);
            ui.add_space(ui.tokens().sizes.section_gap);
            self.kernel(ui, context, &page);
            ui.add_space(ui.tokens().sizes.section_gap);
            look::show(ui, context, &page);
        });
    }

    fn sdboot(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let gap = ui.tokens().sizes.section_gap;

        self.refusal(ui, context);
        plan_running(ui, context);

        let page = Page::read(context.snapshot, context.changes);
        let splash = page.flag(Flag::Splash);

        vm_banner(ui, context, splash);
        sdboot::proposal(ui, context);
        ui.enabled_ui(!context.busy, |ui| {
            sdboot::menu_card(ui, context);
            ui.add_space(gap);

            if kernel(context.snapshot).is_some() {
                self.kernel(ui, context, &page);
            } else {
                sdboot::no_cmdline_card(ui);
            }

            if splash {
                ui.add_space(gap);
                look::plymouth_card(ui, context);
            }
        });
    }

    /// The kernel card, which clears a typed parameter once it was taken.
    fn kernel(&mut self, ui: &mut Ui, context: &PageContext<'_>, page: &Page) {
        if core::mem::take(&mut self.unanswered)
            && let Some(tried) = &self.tried
        {
            let refused = context
                .service::<Boot>()
                .refusal()
                .is_some_and(|refusal| refusal.subject == *tried);

            if !refused && self.parameter.trim() == tried {
                self.parameter.clear();
            }
        }

        let problem = self
            .refused_parameter(context)
            .filter(|refused| refused.subject == self.parameter.trim())
            .map(|refused| parameter_problem(ui.ctx(), refused));

        if let Some(added) =
            kernel::show(ui, context, page, &mut self.parameter, problem.as_deref())
        {
            self.tried = Some(added.clone());
            self.unanswered = true;

            send(
                context,
                Edit::AddParameter {
                    text: added,
                    confirmed: false,
                },
            );
        }
    }

    /// The refusal of the parameter sent from the field, except the one that
    /// asks, which its question shows.
    fn refused_parameter<'a>(&self, context: &'a PageContext<'_>) -> Option<&'a BootRefusal> {
        let refused = context.service::<Boot>().refusal()?;
        (Some(&refused.subject) == self.tried.as_ref() && !refused.refusal.needs_confirm())
            .then_some(refused)
    }

    /// The refusal frame took `unanswered` already, so a confirmed risky
    /// parameter clears the field here.
    fn refusal(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let under_field = self.refused_parameter(context).is_some();
        if refusal(ui, context, under_field) {
            self.parameter.clear();
        }
    }
}

/// The splash works in a limited way in a virtual machine.
fn vm_banner(ui: &mut Ui, context: &PageContext<'_>, splash: bool) {
    if view::virtual_machine(context.snapshot) && splash {
        banner(ui, Tone::Neutral, &i18n::text(ui.ctx(), "boot-vm"), &[]);
        ui.add_space(ui.tokens().sizes.card_gap);
    } else {
        no_banner(ui);
    }
}

/// Why the last edit was not queued, until dismissed. One shown
/// `under_field` stands there alone. Returns whether a risky parameter was
/// confirmed and sent again.
fn refusal(ui: &mut Ui, context: &PageContext<'_>, under_field: bool) -> bool {
    let refused = context.service::<Boot>().refusal();
    let asked = refused.filter(|refused| refused.refusal.needs_confirm());
    let shown = refused.filter(|_| asked.is_none() && !under_field);
    refused_page_banner(ui, context, shown, Tone::Error, PageId::Boot);

    asked.is_some_and(|parameter| risky(ui.ctx(), context, &parameter.subject))
}

/// Why the parameter in the field was refused. A long one is not repeated,
/// the note names what fits instead.
fn parameter_problem(ctx: &egui::Context, refused: &BootRefusal) -> Cow<'static, str> {
    let broken = KernelParameter::new(refused.subject.as_str()).map_err(|error| error.reason());
    match broken {
        Err(Reason::TooLong { max }) => {
            i18n::text_with(ctx, "boot-parameter-too-long", &[("max", Arg::from(max))])
        }
        Ok(_) | Err(_) => refused.text(ctx),
    }
}

/// The question before a parameter that opens a root shell at boot or
/// switches a security layer off. Returns whether it was confirmed.
fn risky(ctx: &egui::Context, context: &PageContext<'_>, value: &str) -> bool {
    let title = i18n::text_with(ctx, "boot-risky-title", &[("value", Arg::from(value))]);
    let body = i18n::text(ctx, "boot-risky-body");
    let close = i18n::text(ctx, "dialog-close");
    let cancel = i18n::text(ctx, "common-cancel");
    let confirm = i18n::text(ctx, "boot-risky-confirm");
    let texts = Question {
        icon: Some(icons::DIALOG_OK),
        ..Question::danger(&title, &close, &body, &cancel, &confirm)
    };

    let asked = question(ctx, egui::Id::unique("toolbox_gui::boot::risky"), texts);

    match asked {
        Asked::Confirmed => send(
            context,
            Edit::AddParameter {
                text: value.to_owned(),
                confirmed: true,
            },
        ),
        Asked::Dismissed => context
            .commands
            .send(AppCommand::DismissRefusal(PageId::Boot)),
        Asked::Open => {}
    }

    asked.is_confirmed()
}

/// A kernel the Kernels page proposed as the default, until answered.
fn proposal(ui: &mut Ui, context: &PageContext<'_>, page: &Page) {
    let Some(kernel) = context.service::<Boot>().proposal() else {
        no_banner(ui);
        return;
    };

    let menu = context.service::<Boot>().menu();
    let entry = menu.kernel_entry(kernel);
    let current = page.entry_value(menu.known());
    let state = if matches!(menu, Menu::NotAsked | Menu::Loading) {
        Proposal::Loading
    } else if entry.is_none() {
        Proposal::Empty
    } else if page.remember() {
        Proposal::Remember
    } else if entry == current {
        Proposal::Same
    } else {
        Proposal::Offer
    };

    note(ui, context, kernel, state, || {
        if let Some(entry) = entry {
            send(context, Edit::Default(entry.to_owned()));
        }
    });
}

pub(super) fn note(
    ui: &mut Ui,
    context: &PageContext<'_>,
    kernel: &PackageName,
    state: Proposal,
    queue: impl FnOnce(),
) {
    let ctx = ui.ctx().clone();
    let text = i18n::text_with(
        &ctx,
        state.text_id(),
        &[("kernel", Arg::from(kernel.as_str()))],
    );

    let offer = state == Proposal::Offer;
    let queue_text = i18n::text(&ctx, "boot-proposal-queue");
    let close_text = i18n::text(
        &ctx,
        if offer {
            "boot-proposal-keep"
        } else {
            "boot-proposal-close"
        },
    );

    let actions: &[&str] = if offer {
        &[&*queue_text, &*close_text]
    } else {
        &[&*close_text]
    };

    match banner(ui, Tone::Accent, &text, actions).value {
        Some(0) if offer => {
            queue();

            context.commands.send(BootCommand::DropProposal);
        }
        Some(_) => context.commands.send(BootCommand::DropProposal),
        None => {}
    }

    ui.add_space(ui.tokens().sizes.card_gap);
}

fn probed(context: &PageContext<'_>) -> Probed {
    let grub = context.snapshot.part::<CurrentGrub>();

    Probed {
        grub_failed: Read::of(context.snapshot, grub, &[Probe::Grub]) == Read::Failed,
        read: context.snapshot.part::<Host>().is_some(),
    }
}

fn send(context: &PageContext<'_>, change: Edit) {
    context.commands.send(BootCommand::Edit(change));
}

fn queued(ctx: &egui::Context, queued: bool) -> Option<Cow<'static, str>> {
    queued.then(|| i18n::text(ctx, "common-changes-with-apply"))
}

fn sdboot(context: &PageContext<'_>) -> bool {
    BootLoader::is_sdboot(context.snapshot)
}
