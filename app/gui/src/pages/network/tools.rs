//! The Tools tab: ping and traceroute in the Console, and the hotspot
//! tool.

use egui::{Key, Label, TextEdit, Ui};
use toolbox_core::features::PlanEnd;
use toolbox_core::features::network::{
    HOTSPOT_PACKAGE, PackageState, TRACEROUTE_PACKAGE, package_state,
};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{SMALL, Weight};
use toolbox_gui_kit::widgets::{
    ButtonKind, NumberField, PillButton, Place, SectionHeading, Tone, banner, card, no_banner,
    rich, text_field,
};
use toolbox_plan::{
    Bounded, DEFAULT_HOPS, DEFAULT_PING_TIMEOUT, DEFAULT_PINGS, DEFAULT_TEST_HOST, HopLimit,
    HostName, PingCount, PingTimeout, Toggle,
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
    pings: PingCount,
    timeout: PingTimeout,
    hops: HopLimit,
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
            pings: PingCount::nearest(i64::from(DEFAULT_PINGS)),
            timeout: PingTimeout::nearest(i64::from(DEFAULT_PING_TIMEOUT)),
            hops: HopLimit::nearest(i64::from(DEFAULT_HOPS)),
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
        let ended = self
            .ran
            .filter(|ran| context.plans.finished > ran.after)
            .zip(context.plans.last);

        let Some((ran, last)) = ended else {
            no_banner(ui);
            return;
        };

        let (said, tone) = match (ran.tool, last.end) {
            (Tool::Ping, PlanEnd::Succeeded) => ("network-ping-finished", Tone::Neutral),
            (Tool::Ping, PlanEnd::Failed) => ("network-ping-failed", Tone::Error),
            (Tool::Ping, PlanEnd::Stopped) => ("network-ping-stopped", Tone::Neutral),
            (Tool::Traceroute, PlanEnd::Succeeded) => {
                ("network-traceroute-finished", Tone::Neutral)
            }
            (Tool::Traceroute, PlanEnd::Failed) => ("network-traceroute-failed", Tone::Error),
            (Tool::Traceroute, PlanEnd::Stopped) => ("network-traceroute-stopped", Tone::Neutral),
        };

        let ctx = ui.ctx().clone();
        let show = i18n::text(&ctx, "common-show-console");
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
        let clicked = buttons(ui, |tool| match tool {
            Tool::Ping => ready,
            Tool::Traceroute => ready && !missing,
        });

        if missing {
            ui.add_space(ui.tokens().sizes.card_gap);
            banner(ui, Tone::Neutral, &text("network-traceroute-missing"), &[]);
        } else {
            no_banner(ui);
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
            let problem = (!host_ok).then(|| text("network-host-problem"));
            let name = text("network-host");
            let words = Words::new(&name).note(problem.as_deref());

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

            number(ui, &text("network-pings"), &mut self.pings);
            seconds(
                ui,
                [
                    &text("network-timeout"),
                    &text("network-timeout-name"),
                    &text("network-timeout-unit"),
                ],
                &mut self.timeout,
            );
            number(ui, &text("network-hops"), &mut self.hops);
        });

        entered
    }

    fn ping(&mut self, context: &PageContext<'_>, host: HostName) {
        context.commands.send(NetworkCommand::Ping {
            host,
            count: self.pings,
            timeout: self.timeout,
        });
        self.sent(Tool::Ping, context);
    }

    fn traceroute(&mut self, context: &PageContext<'_>, host: HostName) {
        context.commands.send(NetworkCommand::Traceroute {
            host,
            hops: self.hops,
        });
        self.sent(Tool::Traceroute, context);
    }

    const fn sent(&mut self, tool: Tool, context: &PageContext<'_>) {
        self.ran = Some(Ran {
            tool,
            after: context.plans.finished,
        });
    }
}

/// Run ping and Run traceroute. Returns the tool whose button was clicked.
fn buttons(ui: &mut Ui, can_run: impl Fn(Tool) -> bool) -> Option<Tool> {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    ui.horizontal(|ui| {
        let ping = ui
            .enabled_ui(can_run(Tool::Ping), |ui| {
                PillButton::new(&text("network-ping"), ButtonKind::Soft)
                    .runs_now()
                    .show(ui)
            })
            .inner
            .clicked();

        let trace = ui
            .enabled_ui(can_run(Tool::Traceroute), |ui| {
                PillButton::new(&text("network-traceroute"), ButtonKind::Soft)
                    .runs_now()
                    .show(ui)
            })
            .inner
            .clicked();

        ping.then_some(Tool::Ping)
            .or_else(|| trace.then_some(Tool::Traceroute))
    })
    .inner
}

fn number<const MIN: u32, const MAX: u32>(ui: &mut Ui, title: &str, value: &mut Bounded<MIN, MAX>) {
    let words = Words::new(title);

    row(ui, Place::Rest, &words, NUMBER_WIDTH, |ui| {
        let mut typed = value.get();

        // One width for every number, whatever its digits.
        NumberField::new(title, &mut typed, MIN..=MAX)
            .width(NUMBER_FIELD_WIDTH)
            .show(ui);
        *value = Bounded::nearest(i64::from(typed));
    });
}

/// A number with its unit in the field. A screen reader hears `name`,
/// which says the unit.
fn seconds<const MIN: u32, const MAX: u32>(
    ui: &mut Ui,
    [title, name, unit]: [&str; 3],
    value: &mut Bounded<MIN, MAX>,
) {
    let words = Words::new(title);

    row(ui, Place::Rest, &words, NUMBER_WIDTH, |ui| {
        let mut typed = value.get();
        NumberField::new(name, &mut typed, MIN..=MAX)
            .width(NUMBER_FIELD_WIDTH)
            .unit(unit)
            .id_salt(title)
            .show(ui);
        *value = Bounded::nearest(i64::from(typed));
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
            PillButton::new(&text(button), ButtonKind::Soft).show(ui)
        })
        .inner
        .clicked();

    if clicked {
        let command = match state {
            PackageState::Installed => NetworkCommand::OpenHotspot,
            PackageState::Queued => NetworkCommand::ToggleHotspot { wish: Toggle::Off },
            PackageState::Missing | PackageState::Unknown => {
                NetworkCommand::ToggleHotspot { wish: Toggle::On }
            }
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
    ui.add(Label::new(rich(ui, detail, Weight::Plain, SMALL, secondary)).wrap());
    ui.add_space(ui.tokens().sizes.heading_gap);
}
