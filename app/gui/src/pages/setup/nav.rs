//! Where the assistant stands, then Back, the list of every stage and
//! Next, fixed below each stage but the last. On the Summary, Next reviews
//! and applies, or shows the success page when nothing was picked.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use egui::accesskit::Role;
use egui::{Align, Layout, Sense, Ui, WidgetInfo};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{SMALL, Weight};
use toolbox_gui_kit::widgets::{ButtonKind, PillButton, Select, Tone, meter, pill_width, rich};

use super::{SetupPage, Stage};
use crate::command::UiCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::toggles::Steps;

const NARROW_CONTROL: f32 = toolbox_gui_kit::tokens::Sizes::DEFAULT.setting_control_narrow;

/// The keys that change the step, as pressed this frame.
#[derive(Clone, Copy, Debug)]
pub struct StepKeys {
    pub next: bool,
    pub back: bool,
}

pub(super) fn stages(ctx: &egui::Context, steps: &Steps) -> Vec<(Stage, Cow<'static, str>)> {
    let numbered = steps.pairs().enumerate().map(|(index, (id, title))| {
        let number = index + 1;
        let name = i18n::text_with(
            ctx,
            "setup-step-item",
            &[("number", Arg::from(number)), ("title", Arg::from(title))],
        );

        (Stage::Step(id.clone()), name)
    });

    core::iter::once((Stage::Welcome, i18n::text(ctx, "setup-welcome")))
        .chain(numbered)
        .chain(core::iter::once((
            Stage::Summary,
            i18n::text(ctx, "setup-summary"),
        )))
        .collect()
}

pub fn bar(
    ui: &mut Ui,
    context: &PageContext<'_>,
    page: &mut SetupPage,
    stages: &[(Stage, Cow<'static, str>)],
) -> bool {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    let current = stages.iter().position(|(stage, _)| *stage == page.stage);
    let mut moved = false;
    let middle = ui.max_rect().center().x;
    progress(ui, page, stages, current.unwrap_or_default());
    ui.add_space(ui.tokens().sizes.control_gap);
    ui.horizontal(|ui| {
        let back = ui
            .enabled_ui(current.unwrap_or_default() > 0, |ui| {
                PillButton::new(&text("setup-back"), ButtonKind::Soft)
                    .show(ui)
                    .on_hover_text(text("setup-back-key"))
            })
            .inner;

        if back.clicked() {
            moved |= go(page, stages, current, false);
        }

        // The list centred under the page and Next at the right edge, so the
        // list stays put while Next changes its words. They are drawn in
        // this order for Tab.
        let next = text(next_label(ui, context, page));
        let gap = ui.spacing().item_spacing.x;
        let end = ui.max_rect().right() - pill_width(ui, &next) - gap;
        let start = ui.cursor().left();
        let width = NARROW_CONTROL.min((end - start).max(0.0));
        let left = (middle - width / 2.0).min(end - width).max(start);
        ui.add_space(left - start);
        let names: Vec<_> = stages
            .iter()
            .map(|(_, name)| (name.as_ref(), None))
            .collect();

        if let Some((stage, _)) = Select::new(&text("setup-go-to"), &names)
            .selected(current)
            .width(width)
            .show(ui)
            .value
            .and_then(|index| stages.get(index))
        {
            page.stage = stage.clone();
            moved = true;
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let pressed = PillButton::new(&next, ButtonKind::Primary)
                .show(ui)
                .on_hover_text(text("setup-next-key"));

            if pressed.clicked() {
                moved |= forward(ui, context, page, stages, current);
            }
        });
    });

    moved
}

/// The stage's name or "Step N of M" over a thin bar, a progress indicator
/// for screen readers.
fn progress(ui: &mut Ui, page: &SetupPage, stages: &[(Stage, Cow<'static, str>)], at: usize) {
    let ctx = ui.ctx().clone();
    let tokens = ui.tokens();

    // The welcome page stands before the steps, the summary after.
    let steps = stages.len().saturating_sub(2);
    let words = match page.stage {
        Stage::Step(_) => {
            let (number, count) = (at, steps);
            i18n::text_with(
                &ctx,
                "setup-progress",
                &[("number", Arg::from(number)), ("count", Arg::from(count))],
            )
        }
        Stage::Welcome | Stage::Summary | Stage::Success => stages
            .get(at)
            .map(|(_, name)| name.clone())
            .unwrap_or_default(),
    };

    ui.label(rich(ui, &words, Weight::Plain, SMALL, tokens.secondary));
    ui.add_space(tokens.sizes.tight_gap);

    let (value, most) = filled(&page.stage, at, steps);
    let (value, most) = (whole(value), whole(most));
    let share = f32::from(value) / f32::from(most.max(1));
    let bar = meter(ui, Some(share), Tone::Accent);
    let response = ui.interact(bar, ui.scope_id().with("progress"), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, &words));
    ctx.accesskit_node_builder(response.id, |node| {
        node.set_numeric_value(f64::from(value));
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(f64::from(most));
    });
}

/// How many of `steps` the bar fills at stage `at` of the list, so it
/// says what "Step N of M" says and is full from the last step on.
const fn filled(stage: &Stage, at: usize, steps: usize) -> (usize, usize) {
    match stage {
        Stage::Welcome => (0, steps),
        Stage::Step(_) => (if at < steps { at } else { steps }, steps),
        Stage::Summary | Stage::Success => (steps, steps),
    }
}

fn whole(count: usize) -> u16 {
    u16::try_from(count).unwrap_or(u16::MAX)
}

/// Alt+Right and Alt+Left, which the page took from the input.
pub fn keys(
    ui: &Ui,
    context: &PageContext<'_>,
    page: &mut SetupPage,
    stages: &[(Stage, Cow<'static, str>)],
    StepKeys { next, back }: StepKeys,
) {
    let current = stages.iter().position(|(stage, _)| *stage == page.stage);
    match (next, back) {
        (true, _) => {
            forward(ui, context, page, stages, current);
        }
        (false, true) => {
            go(page, stages, current, false);
        }
        (false, false) => {}
    }
}

fn next_label(ui: &Ui, context: &PageContext<'_>, page: &mut SetupPage) -> &'static str {
    match page.stage {
        Stage::Summary => {
            if page.picked(ui, context) {
                "setup-review"
            } else {
                "setup-finish"
            }
        }
        Stage::Welcome | Stage::Step(_) | Stage::Success => "setup-next",
    }
}

fn forward(
    ui: &Ui,
    context: &PageContext<'_>,
    page: &mut SetupPage,
    stages: &[(Stage, Cow<'static, str>)],
    current: Option<usize>,
) -> bool {
    if page.stage != Stage::Summary {
        return go(page, stages, current, true);
    }

    if page.picked(ui, context) {
        // A second review after the apply keeps the first mark, or the
        // apply that already ran would never count.
        page.review_at.get_or_insert(context.plans.finished);

        context.commands.send(UiCommand::ReviewChanges);
    } else {
        // No apply ran, so an earlier one has nothing to say here.
        page.ending = None;
        page.applied = None;
        page.stage = Stage::Success;
    }

    true
}

fn go(
    page: &mut SetupPage,
    stages: &[(Stage, Cow<'static, str>)],
    current: Option<usize>,
    ahead: bool,
) -> bool {
    let at = current.unwrap_or_default();
    let target = if ahead {
        at.checked_add(1)
    } else {
        at.checked_sub(1)
    };

    let Some((stage, _)) = target.and_then(|index| stages.get(index)) else {
        return false;
    };

    page.stage = stage.clone();
    true
}
