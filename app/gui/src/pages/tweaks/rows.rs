mod glyphs;
mod text;

use std::borrow::Cow;

use egui::{Context, Ui};
use strum::VariantArray as _;
use toolbox_core::features::search::Needle;
use toolbox_core::features::toggles::shown::Tally;
use toolbox_core::features::tweaks::view::{Choices, Flip, Pick, flag_id, garuda_update_tally};
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::icons::Icon;
use toolbox_gui_kit::widgets::{
    ListItem, RowHeights, RowList, RowState, Select, dimmed, rich, section_heading, split_row,
    split_row_in,
};
use toolbox_gui_kit::{UiExt as _, tokens};
use toolbox_plan::{DnsProvider, GarudaUpdateFlag, ShellPath, Toggle};
use toolbox_state::probes::Read;
use toolbox_state::settings::GarudaUpdateConfig;

use self::glyphs::flag_glyph;
pub(super) use self::text::matches;
use self::text::{dns_id, lead, wifi_id};
use crate::command::TweakCommand;
use crate::i18n::{self, Arg};
use crate::pages::PageContext;
use crate::pages::rows::{SWITCH_WIDTH, row_switch};
use crate::pages::setting_row::Switch;
use crate::pages::toggles::{estimate, shown_count};

const NARROW_CONTROL: f32 = tokens::Sizes::DEFAULT.setting_control_narrow;

struct Tweak<T> {
    id: Cow<'static, str>,
    title: Cow<'static, str>,
    what: T,
}

impl<T> Tweak<T> {
    fn new(ctx: &Context, id: Cow<'static, str>, what: T) -> Self {
        Self {
            title: i18n::text(ctx, &id),
            id,
            what,
        }
    }
}

impl<T> ListItem for Tweak<T> {
    fn key(&self) -> &str {
        &self.id
    }

    fn name(&self) -> &str {
        &self.title
    }
}

struct Entry {
    name: String,
    detail: Option<String>,
    command: TweakCommand,
}

/// A picker's options and its value.
struct Offer<'a, T> {
    pick: &'a Pick<T>,
    entries: Vec<Entry>,
    /// Shown for a value none of the entries names, "Other" without it.
    other: Option<Cow<'static, str>>,
}

#[derive(Clone, Copy, Debug, strum::VariantArray)]
enum Choice {
    Shell,
    Dns,
    Wifi,
    Hblock,
}

impl Choice {
    /// The text id of the title. The description adds `-description`.
    const fn text_id(self) -> &'static str {
        match self {
            Self::Shell => "tweaks-shell",
            Self::Dns => "tweaks-dns",
            Self::Wifi => "tweaks-wifi",
            Self::Hblock => "tweaks-hblock",
        }
    }
}

/// The text ids of the rows' titles. garuda-update's options come only with
/// its configuration, as on the page.
pub fn text_ids(context: &PageContext<'_>) -> impl Iterator<Item = &'static str> {
    let flags = context
        .snapshot
        .part::<GarudaUpdateConfig>()
        .map_or(&[][..], |_| GarudaUpdateFlag::VARIANTS);

    Choice::VARIANTS
        .iter()
        .map(|choice| choice.text_id())
        .chain(flags.iter().map(|flag| flag_id(*flag)))
}

/// As tall as the catalog rows on the same page.
fn heights(ui: &Ui) -> RowHeights {
    RowHeights::Measured {
        estimate: estimate(ui),
    }
}

/// The pickers whose probe failed, for the banner of what could not be
/// read. A queued wish shows what will be, as a catalog row's does.
pub fn unread(choices: &Choices) -> usize {
    [
        (choices.shell.read, choices.shell.queued),
        (choices.dns.read, choices.dns.queued),
        (choices.wifi.read, choices.wifi.queued),
    ]
    .into_iter()
    .filter(|&(read, queued)| read == Read::Failed && !queued)
    .count()
}

fn section_title(ui: &mut Ui, title: &str, (tally, read): (Tally, bool)) {
    let count = shown_count(ui.ctx(), tally, read).unwrap_or_default();
    section_heading(ui, title, &count);
    ui.add_space(ui.tokens().sizes.heading_gap);
}

pub(super) fn shell_network(
    ui: &mut Ui,
    context: &PageContext<'_>,
    choices: &Choices,
    query: &Needle,
) -> bool {
    let ctx = ui.ctx().clone();
    let matching: Vec<Tweak<Choice>> = Choice::VARIANTS
        .iter()
        .filter(|choice| matches(&ctx, choice.text_id(), query))
        .map(|choice| Tweak::new(&ctx, choice.text_id().into(), *choice))
        .collect();

    if matching.is_empty() {
        return false;
    }

    let title = i18n::text(&ctx, "tweaks-shell-network");
    section_heading(ui, &title, "");
    ui.add_space(ui.tokens().sizes.heading_gap);
    let _rows = tracing::trace_span!("rows").entered();
    RowList::new(super::SHELL_NETWORK, &title, heights(ui)).show(
        ui,
        &matching,
        |ui, tweak, state| {
            let choice = tweak.what;
            let row = (choice.glyph(), choice.text_id(), query);
            match choice {
                Choice::Shell => pick_row(ui, context, row, &shells(&choices.shell)),
                Choice::Dns => pick_row(ui, context, row, &dns_offer(&ctx, choices)),
                Choice::Wifi => {
                    let offer = named(&choices.wifi, |wifi| {
                        let name = i18n::text(&ctx, wifi_id(*wifi));
                        (name.into_owned(), TweakCommand::Wifi(*wifi))
                    });

                    pick_row(ui, context, row, &offer);
                }
                Choice::Hblock => {
                    flip_row(
                        ui,
                        context,
                        (choice.glyph(), choice.text_id(), state, query),
                        choices.hblock,
                        TweakCommand::Hblock,
                    );
                }
            }
        },
    );
    ui.add_space(ui.tokens().sizes.section_gap);

    true
}

/// Returns whether a row matched `query`. Without the configuration
/// there is no section.
pub fn garuda_update(
    ui: &mut Ui,
    context: &PageContext<'_>,
    choices: &Choices,
    query: &Needle,
) -> bool {
    let ctx = ui.ctx().clone();
    let Some(flags) = &choices.flags else {
        return false;
    };

    let matching: Vec<Tweak<(GarudaUpdateFlag, Flip)>> = flags
        .iter()
        .map(|what| (flag_id(what.0), what))
        .filter(|(id, _)| matches(&ctx, id, query))
        .map(|(id, what)| Tweak::new(&ctx, id.into(), *what))
        .collect();

    if matching.is_empty() {
        return false;
    }

    let title = i18n::text(&ctx, "tweaks-garuda-update");
    let tally = garuda_update_tally(flags, |id| matches(&ctx, id, query));
    section_title(ui, &title, tally);
    let _rows = tracing::trace_span!("rows").entered();
    RowList::new(super::GARUDA_UPDATE, &title, heights(ui)).show(
        ui,
        &matching,
        |ui, tweak, state| {
            let (flag, flip) = tweak.what;
            let row = (flag_glyph(flag), tweak.id.as_ref(), state, query);
            flip_row(ui, context, row, flip, |wish| {
                TweakCommand::Flag(flag, wish)
            });
        },
    );
    ui.add_space(ui.tokens().sizes.section_gap);

    true
}

fn shells(pick: &Pick<ShellPath>) -> Offer<'_, ShellPath> {
    let entries = ShellPath::names(&pick.options)
        .into_iter()
        .zip(&pick.options)
        .map(|(name, shell)| Entry {
            name,
            detail: Some(shell.as_str().to_owned()),
            command: TweakCommand::Shell(shell.clone()),
        })
        .collect();

    Offer {
        pick,
        entries,
        other: None,
    }
}

fn named<T>(pick: &Pick<T>, entry: impl Fn(&T) -> (String, TweakCommand)) -> Offer<'_, T> {
    let entries = pick
        .options
        .iter()
        .map(|option| {
            let (name, command) = entry(option);
            Entry {
                name,
                detail: None,
                command,
            }
        })
        .collect();

    Offer {
        pick,
        entries,
        other: None,
    }
}

/// The providers, and a custom server the system has in place of
/// "Other", since it is none of them.
fn dns_offer<'a>(ctx: &Context, choices: &'a Choices) -> Offer<'a, DnsProvider> {
    let other = choices.custom_dns.map(|address| {
        let address = address.to_string();
        i18n::text_with(
            ctx,
            "tweaks-dns-custom",
            &[("address", Arg::from(&address))],
        )
    });

    Offer {
        other,
        ..named(&choices.dns, |dns| {
            let name = i18n::text(ctx, dns_id(*dns));
            (name.into_owned(), TweakCommand::Dns(*dns))
        })
    }
}

fn pick_row<T>(
    ui: &mut Ui,
    context: &PageContext<'_>,
    (glyph, id, query): (Icon, &str, &Needle),
    Offer {
        pick,
        entries,
        other,
    }: &Offer<'_, T>,
) {
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, id);
    let names: Vec<_> = entries
        .iter()
        .map(|entry| (entry.name.as_str(), None))
        .collect();

    let detail = pick
        .shown
        .and_then(|index| entries.get(index))
        .and_then(|entry| entry.detail.as_deref());

    // Before the first probe the value is only not read yet, which a
    // toggle row's switch says with the same words.
    let placeholder = match pick.read {
        Read::Known => other
            .clone()
            .unwrap_or_else(|| i18n::text(&ctx, "tweaks-other")),
        Read::Failed => i18n::text(&ctx, "tweaks-unread"),
        Read::Absent => i18n::text(&ctx, "tweaks-unavailable"),
        Read::NotYet => i18n::text(&ctx, "tweaks-not-read"),
    };

    let known = pick.read == Read::Known;
    let queued = pick.queued.then_some("common-changes-with-apply");
    dimmed(ui, context.busy, |ui| {
        split_row(
            ui,
            NARROW_CONTROL,
            |ui| lead(ui, (glyph, !known), (id, query), queued),
            |ui| {
                // Nothing to pick from is no control, so it reads as a
                // fact rather than a dropdown that never opens.
                if pick.read == Read::Absent {
                    let secondary = ui.tokens().secondary;
                    ui.label(rich(ui, &placeholder, Weight::Plain, BODY, secondary));
                    return;
                }

                let picked = ui
                    .enabled_ui(known && !context.busy, |ui| {
                        Select::new(&title, &names)
                            .selected(pick.shown)
                            .placeholder(&placeholder)
                            .detail(detail)
                            .width(NARROW_CONTROL)
                            .show(ui)
                    })
                    .inner;

                if let Some(entry) = picked.value.and_then(|index| entries.get(index)) {
                    context.commands.send(entry.command.clone());
                }
            },
        );
    });
}

/// Space flips the switch.
fn flip_row(
    ui: &mut Ui,
    context: &PageContext<'_>,
    (glyph, id, state, query): (Icon, &str, &RowState, &Needle),
    flip: Flip,
    command: impl Fn(Toggle) -> TweakCommand,
) {
    let title = i18n::text(ui.ctx(), id);
    let tag = flip.queued().then_some(if flip.on() {
        "toggles-turns-on"
    } else {
        "toggles-turns-off"
    });

    dimmed(ui, context.busy, |ui| {
        split_row_in(
            ui,
            state.row,
            SWITCH_WIDTH,
            |ui| lead(ui, (glyph, !flip.known()), (id, query), tag),
            |ui| {
                let toggle = Switch {
                    on: flip.on(),
                    enabled: flip.known() && !context.busy,
                };

                if row_switch(ui, state, toggle, &title) {
                    context.commands.send(command(Toggle::from_on(!flip.on())));
                }
            },
        );
    });
}
