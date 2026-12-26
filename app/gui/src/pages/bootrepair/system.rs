use std::borrow::Cow;

use egui::Ui;
use toolbox_core::features::bootrepair::page::{self, TargetChoice};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{
    ButtonKind, PillButton, Place, Select, Tone, banner, break_before_pill, card, section_intro,
};
use toolbox_plan::RootLayout;
use toolbox_state::bootrepair::{Encryption, Firmware, RepairFacts, System};

use super::dialog::Dialog;
use super::{BootRepairPage, texts};
use crate::i18n;
use crate::pages::setting_row::{Words, row, wide_control};
use crate::pages::{PageContext, Titled, heading};

const LAYOUTS: [RootLayout; 2] = [RootLayout::Subvolume, RootLayout::Plain];

/// What was read, and the installed system the page works on.
#[derive(Clone, Copy, Debug)]
pub struct Found<'a> {
    pub facts: &'a RepairFacts,
    pub system: &'a System,
}

/// Returns the dialog a repair button asks for.
pub fn show(
    ui: &mut Ui,
    context: &PageContext<'_>,
    Found { facts, system }: Found<'_>,
    page: &mut BootRepairPage,
) -> Option<Dialog> {
    installed(ui, Found { facts, system }, page);
    ui.add_space(ui.tokens().sizes.section_gap);
    repair(ui, context, Found { facts, system }, page)
}

fn select_row(
    ui: &mut Ui,
    place: Place,
    Titled { title, detail }: Titled<'_>,
    names: &[&str],
    selected: Option<usize>,
) -> Option<usize> {
    let width = wide_control(ui);
    let mut picked = None;
    let words = Words::new(title).description(detail);
    row(ui, place, &words, width, |ui| {
        let options: Vec<_> = names.iter().map(|&name| (name, None)).collect();
        picked = Select::new(title, &options)
            .selected(selected)
            .width(width)
            .show(ui)
            .value;
    });

    picked
}

fn installed(ui: &mut Ui, Found { facts, system }: Found<'_>, page: &mut BootRepairPage) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    heading(ui, "repair-system");
    card(ui, |ui| {
        root(ui, Found { facts, system }, page);
        let (firmware, firmware_detail) = texts::firmware(&ctx, facts.firmware);
        fact(
            ui,
            &text("repair-firmware"),
            Some(&firmware_detail),
            &firmware,
        );
        let locked =
            (system.encryption == Encryption::Locked).then(|| text("repair-locked-detail"));

        fact(
            ui,
            &text("repair-encryption"),
            locked.as_deref(),
            &texts::encryption(&ctx, system.encryption),
        );

        fact(ui, &text("repair-disk"), None, &texts::disks(system));
        if let Some(chosen) = page::layout(system, page.layout) {
            layout(ui, chosen, page);
        }
    });

    if system.in_use {
        ui.add_space(ui.tokens().sizes.card_gap);
        banner(ui, Tone::Warning, &text("repair-in-use"), &[]);
    }
}

fn fact(ui: &mut Ui, title: &str, detail: Option<&str>, value: &str) {
    let width = wide_control(ui);
    let mut words = Words::new(title);
    if let Some(detail) = detail {
        words = words.description(detail);
    }

    row(ui, Place::Rest, &words, width, |ui| {
        ui.label(value);
    });
}

fn layout(ui: &mut Ui, chosen: RootLayout, page: &mut BootRepairPage) {
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, "repair-layout");
    let detail = i18n::text(&ctx, "repair-layout-detail");
    let names: Vec<Cow<'static, str>> = LAYOUTS
        .iter()
        .map(|each| texts::layout_short(&ctx, *each))
        .collect();

    let options: Vec<&str> = names.iter().map(AsRef::as_ref).collect();
    let current = LAYOUTS.iter().position(|each| *each == chosen);
    if let Some(picked) = select_row(
        ui,
        Place::Rest,
        Titled {
            title: &title,
            detail: &detail,
        },
        &options,
        current,
    )
    .and_then(|index| LAYOUTS.get(index))
    {
        page.layout = Some(*picked);
    }
}

fn repair(
    ui: &mut Ui,
    context: &PageContext<'_>,
    Found { facts, system }: Found<'_>,
    page: &mut BootRepairPage,
) -> Option<Dialog> {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    let title = text("repair-work");
    section_intro(ui, &title, &text("repair-asks-first"));

    let choices = page::targets(facts);
    let target = page::target(facts, page.target.as_ref(), Some(system));
    if choices.is_empty() {
        let id = match facts.firmware {
            Firmware::Uefi => "repair-no-esp",
            Firmware::Bios => "repair-no-disk",
        };

        banner(ui, Tone::Warning, &text(id), &[]);
    } else {
        card(ui, |ui| {
            targets(ui, facts.firmware, &choices, target.as_ref(), page);
        });
    }

    ui.add_space(ui.tokens().sizes.card_gap);

    let free = !system.in_use && !context.busy;
    let mut dialog = None;
    ui.horizontal_wrapped(|ui| {
        let reinstall = ui
            .enabled_ui(free && target.is_some(), |ui| {
                PillButton::new(&text("repair-reinstall"), ButtonKind::Primary).show(ui)
            })
            .inner;

        if reinstall.clicked() {
            dialog = Some(Dialog::new(
                system,
                target.map(|choice| choice.target),
                page.layout,
            ));
        }

        let build = text("repair-regenerate");
        break_before_pill(ui, &build);
        let regenerate = ui
            .enabled_ui(free, |ui| {
                PillButton::new(&build, ButtonKind::Soft).show(ui)
            })
            .inner;

        if regenerate.clicked() {
            dialog = Some(Dialog::new(system, None, page.layout));
        }
    });

    dialog
}

fn targets(
    ui: &mut Ui,
    firmware: Firmware,
    choices: &[TargetChoice],
    current: Option<&TargetChoice>,
    page: &mut BootRepairPage,
) {
    let ctx = ui.ctx().clone();
    let (title, detail) = match firmware {
        Firmware::Uefi => ("repair-esp", "repair-esp-detail"),
        Firmware::Bios => ("repair-target-disk", "repair-target-disk-detail"),
    };

    let title = i18n::text(&ctx, title);
    let detail = i18n::text(&ctx, detail);
    let lines: Vec<String> = choices
        .iter()
        .map(|choice| texts::target_line(ui.ctx(), choice))
        .collect();

    let names: Vec<&str> = lines.iter().map(String::as_str).collect();
    let selected = current.and_then(|current| choices.iter().position(|each| each == current));
    if let Some(picked) = select_row(
        ui,
        Place::First,
        Titled {
            title: &title,
            detail: &detail,
        },
        &names,
        selected,
    )
    .and_then(|index| choices.get(index))
    {
        page.target = Some(picked.target.clone());
    }
}

/// Another system has its own usual target and layout.
fn root(ui: &mut Ui, Found { facts, system }: Found<'_>, page: &mut BootRepairPage) {
    let ctx = ui.ctx().clone();
    let systems = &facts.inventory.systems;
    let lines: Vec<String> = systems
        .iter()
        .map(|each| texts::system_line(ui.ctx(), each))
        .collect();

    let names: Vec<&str> = lines.iter().map(String::as_str).collect();
    let current = systems.iter().position(|each| each.root == system.root);

    let title = i18n::text(&ctx, "repair-root");
    let detail = i18n::text(&ctx, "repair-root-detail");
    if let Some(index) = select_row(
        ui,
        Place::First,
        Titled {
            title: &title,
            detail: &detail,
        },
        &names,
        current,
    ) && let Some(picked) = systems.get(index)
    {
        page.system = Some(picked.root.clone());
        page.target = None;
        page.layout = None;
    }
}
