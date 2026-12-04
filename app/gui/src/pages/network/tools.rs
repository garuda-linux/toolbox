//! The Tools tab: ping and traceroute in the Console, and the hotspot
//! tool.

use std::borrow::Cow;

use egui::{Key, Label, TextEdit, Ui};
use toolbox_core::features::PlanEnd;
use toolbox_core::features::network::{
    HOTSPOT_PACKAGE, PackageState, TRACEROUTE_PACKAGE, package_state,
};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{SMALL, Weight};
use toolbox_gui_kit::widgets::{
    ButtonKind, NumberField, Place, SectionHeading, Tone, banner, card, pill_button, rich,
    run_now_button, text_field,
};
use toolbox_plan::{
    DEFAULT_HOPS, DEFAULT_PING_TIMEOUT, DEFAULT_PINGS, DEFAULT_TEST_HOST, HopLimit, HostName,
    PingCount, PingTimeout,
};

use crate::command::{NetworkCommand, UiCommand};
use crate::i18n;
use crate::pages::PageContext;
use crate::pages::rows::read_again_banner;
use crate::pages::setting_row::{Words, row};

const FIELD_WIDTH: f32 = 240.0;
const NUMBER_WIDTH: f32 = 120.0;
const NUMBER_FIELD_WIDTH: f32 = 72.0;

/// What the tests run with, kept while the page is away.
#[derive(Debug)]
pub(super) struct Form {
    host: String,
    pings: u32,
    timeout: u32,
    hops: u32,
    ran: Option<Ran>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Ping,
    Traceroute,
}

/// The last test sent, and how many plans had ended before it: the next
/// one to end is the test, as the buttons wait while a plan runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ran {
    tool: Tool,
    after: u64,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            host: DEFAULT_TEST_HOST.to_owned(),
            pings: DEFAULT_PINGS,
            timeout: DEFAULT_PING_TIMEOUT,
            hops: DEFAULT_HOPS,
            ran: None,
        }
    }
}

impl Form {
    pub fn show(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        self.tests(ui, context);
        ui.add_space(ui.tokens().sizes.section_gap);
        hotspot(ui, context);
    }

    /// The output stays in the Console, so the card says the test ended
    /// and offers the Console while it is closed.
    fn outcome(&self, ui: &mut Ui, context: &PageContext<'_>) {
        let Some(ran) = self.ran.filter(|ran| context.plans.finished > ran.after) else {
            return;
        };

        let Some(last) = context.plans.last else {
            return;
        };

        let (said, tone) = match (ran.tool, last.end) {
            (Tool::Ping, PlanEnd::Succeeded) => ("network-ping-finished", Tone::Neutral),
            (Tool::Ping, PlanEnd::Failed) => ("network-ping-failed", Tone::Error),
            (Tool::Traceroute, PlanEnd::Succeeded) => {
                ("network-traceroute-finished", Tone::Neutral)
            }
            (Tool::Traceroute, PlanEnd::Failed) => ("network-traceroute-failed", Tone::Error),
        };

        let ctx = ui.ctx().clone();
        let show = i18n::text(&ctx, "network-show-console");
        let offered = [show.as_ref()];
        let actions: &[&str] = if context.console_open { &[] } else { &offered };
        ui.add_space(ui.tokens().sizes.card_gap);
        if banner(ui, tone, &i18n::text(&ctx, said), actions).value == Some(0) {
            context.commands.send(UiCommand::ToggleConsole);
        }
    }

    fn tests(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        let ctx = ui.ctx().clone();
        let text = |id: &str| i18n::text(&ctx, id);
        let title = text("network-tests");
        let detail = text("network-tests-detail");
        heading(ui, &title, &detail);

        let host = HostName::new(self.host.trim()).ok();
        let entered = self.fields(ui, host.is_some());
        ui.add_space(ui.tokens().sizes.card_gap);
        let traceroute = package_state(&TRACEROUTE_PACKAGE, context.snapshot, context.changes);
        let missing = matches!(traceroute, PackageState::Missing | PackageState::Queued);
        let ready = host.is_some() && !context.busy;
        let clicked = buttons(ui, ready, missing);
        if missing {
            ui.add_space(ui.tokens().sizes.card_gap);
            banner(ui, Tone::Neutral, &text("network-traceroute-missing"), &[]);
        }

        self.outcome(ui, context);
        let Some(host) = host.filter(|_| ready) else {
            return;
        };

        match entered.then_some(Tool::Ping).or(clicked) {
            Some(Tool::Ping) => self.ping(context, host),
            Some(Tool::Traceroute) => self.traceroute(context, host),
            None => {}
        }
    }

    /// The host and the numbers. Returns whether Enter was pressed in the
    /// host field.
    fn fields(&mut self, ui: &mut Ui, host_ok: bool) -> bool {
        let ctx = ui.ctx().clone();
        let text = |id: &str| i18n::text(&ctx, id);
        let mut entered = false;
        card(ui, |ui| {
            let problem = if host_ok {
                Cow::Borrowed("")
            } else {
                text("network-host-problem")
            };

            let name = text("network-host");
            let words = Words {
                current: None,
                title: &name,
                description: "",
                note: (!host_ok).then_some(&*problem),
                queued: None,
            };

            row(ui, Place::First, &words, FIELD_WIDTH, |ui| {
                let field = text_field(
                    ui,
                    TextEdit::singleline(&mut self.host)
                        .desired_width(FIELD_WIDTH)
                        .align(egui::Align2::LEFT_CENTER),
                )
                .accessible_name(name.clone());

                entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            });

            number(ui, &text("network-pings"), &mut self.pings, PingCount::MAX);
            seconds(
                ui,
                [
                    &text("network-timeout"),
                    &text("network-timeout-name"),
                    &text("network-timeout-unit"),
                ],
                &mut self.timeout,
                PingTimeout::MAX,
            );
            number(ui, &text("network-hops"), &mut self.hops, HopLimit::MAX);
        });

        entered
    }

    fn ping(&mut self, context: &PageContext<'_>, host: HostName) {
        let (Ok(count), Ok(timeout)) = (
            PingCount::new(i64::from(self.pings)),
            PingTimeout::new(i64::from(self.timeout)),
        ) else {
            return;
        };

        context.commands.send(NetworkCommand::Ping {
            host,
            count,
            timeout,
        });
        self.sent(Tool::Ping, context);
    }

    fn traceroute(&mut self, context: &PageContext<'_>, host: HostName) {
        if let Ok(hops) = HopLimit::new(i64::from(self.hops)) {
            context
                .commands
                .send(NetworkCommand::Traceroute { host, hops });
            self.sent(Tool::Traceroute, context);
        }
    }

    const fn sent(&mut self, tool: Tool, context: &PageContext<'_>) {
        self.ran = Some(Ran {
            tool,
            after: context.plans.finished,
        });
    }
}

/// Run ping and Run traceroute. Returns the tool whose button was clicked.
fn buttons(ui: &mut Ui, ready: bool, missing: bool) -> Option<Tool> {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    ui.horizontal(|ui| {
        let ping = ui
            .enabled_ui(ready, |ui| {
                run_now_button(ui, &text("network-ping"), ButtonKind::Soft)
            })
            .inner
            .clicked();

        let trace = ui
            .enabled_ui(ready && !missing, |ui| {
                run_now_button(ui, &text("network-traceroute"), ButtonKind::Soft)
            })
            .inner
            .clicked();

        ping.then_some(Tool::Ping)
            .or_else(|| trace.then_some(Tool::Traceroute))
    })
    .inner
}

/// A whole number from 1 to `max`.
fn number(ui: &mut Ui, title: &str, value: &mut u32, max: u32) {
    let words = Words {
        current: None,
        title,
        description: "",
        note: None,
        queued: None,
    };

    row(ui, Place::Rest, &words, NUMBER_WIDTH, |ui| {
        // One width for every number, whatever its digits.
        NumberField::new(title, value, 1..=max)
            .width(NUMBER_FIELD_WIDTH)
            .show(ui);
    });
}

/// A whole number from 1 to `max` with its unit in the field. A screen
/// reader hears `name`, which says the unit.
fn seconds(ui: &mut Ui, [title, name, unit]: [&str; 3], value: &mut u32, max: u32) {
    let words = Words {
        current: None,
        title,
        description: "",
        note: None,
        queued: None,
    };

    row(ui, Place::Rest, &words, NUMBER_WIDTH, |ui| {
        NumberField::new(name, value, 1..=max)
            .width(NUMBER_FIELD_WIDTH)
            .unit(unit)
            .id_salt(title)
            .show(ui);
    });
}

fn hotspot(ui: &mut Ui, context: &PageContext<'_>) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    let state = package_state(&HOTSPOT_PACKAGE, context.snapshot, context.changes);
    let detail = if state == PackageState::Installed {
        text("network-hotspot-detail")
    } else {
        text("network-hotspot-queued-detail")
    };

    let title = text("network-hotspot");
    heading(ui, &title, &detail);

    let button = match state {
        PackageState::Installed => "network-hotspot-open",
        PackageState::Queued => "network-hotspot-unqueue",
        PackageState::Missing | PackageState::Unknown => "network-hotspot-queue",
    };

    let clicked = ui
        .enabled_ui(state != PackageState::Unknown, |ui| {
            pill_button(ui, &text(button), ButtonKind::Soft)
        })
        .inner
        .clicked();

    if clicked {
        let command = if state == PackageState::Installed {
            NetworkCommand::OpenHotspot
        } else {
            NetworkCommand::ToggleHotspot
        };

        context.commands.send(command);
    }

    if state == PackageState::Unknown {
        ui.add_space(ui.tokens().sizes.card_gap);
        let unknown = text("network-hotspot-unknown");
        if read_again_banner(ui, Tone::Warning, &unknown, true) {
            context.commands.send(NetworkCommand::Refresh);
        }
    }
}

/// A section heading with its detail wrapped below, as it can be long.
fn heading(ui: &mut Ui, title: &str, detail: &str) {
    SectionHeading::new(title).show(ui);
    let secondary = ui.tokens().secondary;
    ui.add(Label::new(rich(ui, detail, Weight::Regular, SMALL, secondary)).wrap());
    ui.add_space(ui.tokens().sizes.heading_gap);
}
