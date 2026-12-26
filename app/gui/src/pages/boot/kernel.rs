use egui::{Key, Label, TextEdit, Ui};
use toolbox_core::features::boot::edit::Edit;
use toolbox_core::features::boot::view::{self, Page};
use toolbox_core::features::boot::{Flag, kernel};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::widgets::{
    ButtonKind, PillButton, Place, card, card_row, field_note, locked_tag, pill_width, push_height,
    removable_tag, rich, text_field,
};
use toolbox_plan::{Toggle, VariantArray as _};
use toolbox_state::boot::{CmdlineSource, SdBootKernel};

use super::menu::flipped;
use super::{heading, queued, send};
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::setting_row::{Words, row};

const FIELD_WIDTH: f32 = 240.0;

pub fn show(
    ui: &mut Ui,
    context: &PageContext<'_>,
    page: &Page,
    typed: &mut String,
    problem: Option<&str>,
) -> Option<String> {
    let ctx = ui.ctx().clone();
    let sdboot = kernel(context.snapshot);
    heading(ui, "boot-kernel");
    if !page.parameters_editable() {
        let line = view::parameters_line(context.snapshot);
        let id = if sdboot.is_some() {
            "boot-sdboot-parameters-custom"
        } else {
            "boot-parameters-custom"
        };

        let text = i18n::text_with(&ctx, id, &[("line", Arg::from(&line))]);
        card(ui, |ui| {
            card_row(ui, Place::First, |ui| {
                let secondary = ui.tokens().secondary;
                ui.add(Label::new(rich(ui, &text, Weight::Plain, BODY, secondary)).wrap());
            });
        });

        return None;
    }

    card(ui, |ui| {
        let added = parameters(ui, context, page, sdboot, typed, problem);
        let queued_flags = page.flags_queued();
        for &flag in Flag::VARIANTS {
            let on = page.flag(flag);
            let tag = queued(&ctx, queued_flags.contains(&flag));
            let (id, detail) = flag_ids(flag);
            if flipped(ui, id, detail, tag.as_deref(), on) {
                send(context, Edit::Flag(flag, Toggle::from_on(!on)));
            }
        }

        added
    })
    .inner
}

fn parameters(
    ui: &mut Ui,
    context: &PageContext<'_>,
    page: &Page,
    sdboot: Option<&SdBootKernel>,
    typed: &mut String,
    problem: Option<&str>,
) -> Option<String> {
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, "boot-parameters");
    let description = i18n::text(
        &ctx,
        if sdboot.is_some() {
            "boot-sdboot-parameters-detail"
        } else {
            "boot-parameters-detail"
        },
    );

    let note = sdboot
        .filter(|kernel| kernel.cmdline.source == CmdlineSource::Running)
        .map(|_| i18n::text(&ctx, "boot-sdboot-cmdline-running"));

    let tag_text = queued(&ctx, view::parameters_queued(context.changes));
    let words = Words::new(&title)
        .description(&description)
        .note(note.as_deref())
        .queued(tag_text.as_deref());

    let mut added = None;
    row(ui, Place::First, &words, 0.0, |_| {});

    // The tags belong to the words above, so no line parts them.
    card_row(ui, Place::First, |ui| {
        ui.horizontal_wrapped(|ui| chips(ui, context, page));
        ui.add_space(ui.tokens().sizes.card_gap);

        // The line is as tall as the push button, so the field and it share a
        // middle. Its height is read when the line starts, so it is set first.
        let interact = ui.spacing().interact_size.y;
        ui.spacing_mut().interact_size.y = push_height(ui);
        let line = ui.horizontal(|ui| {
            let name = i18n::text(&ctx, "boot-parameter-new");
            let add = i18n::text(&ctx, "boot-parameter-add");
            let room = ui.available_width() - pill_width(ui, &add) - ui.spacing().item_spacing.x;
            let field = text_field(
                ui,
                // A banner above must not move the id that holds
                // the focus Enter gave back.
                TextEdit::singleline(typed)
                    .id_salt("boot-parameter-new")
                    .hint_text(i18n::text(&ctx, "boot-parameter-hint"))
                    .desired_width(FIELD_WIDTH.min(room))
                    .align(egui::Align2::LEFT_CENTER),
            )
            .accessible_name(name);

            let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            if entered {
                // egui drops the focus on Enter, the next parameter goes
                // into the same field.
                // toolbox-lint: allow(raw-focus) A text field shows its cursor.
                field.request_focus();
            }

            let clicked = PillButton::new(&add, ButtonKind::Soft).show(ui).clicked();
            if (entered || clicked) && !typed.trim().is_empty() {
                added = Some(typed.trim().to_owned());
            }

            field
        });

        ui.spacing_mut().interact_size.y = interact;
        field_note(ui, &line.inner, "", problem);
    });

    added
}

fn chips(ui: &mut Ui, context: &PageContext<'_>, page: &Page) {
    let ctx = ui.ctx().clone();
    let items = page.parameter_items();

    if items.is_empty() {
        ui.label(i18n::text(&ctx, "boot-parameters-none"));
    }

    for item in items {
        if !page.removable(item) {
            let kept = i18n::text_with(
                &ctx,
                "boot-parameter-kept",
                &[("parameter", Arg::from(item))],
            );

            kept_tag(ui, item, &kept);
            continue;
        }

        let remove = i18n::text_with(
            &ctx,
            "boot-parameter-remove",
            &[("parameter", Arg::from(item))],
        );

        if removable_tag(ui, item, &remove).clicked() {
            send(context, Edit::RemoveParameter(item.clone()));
        }
    }
}

/// The title and the description of a kernel flag.
const fn flag_ids(flag: Flag) -> (&'static str, &'static str) {
    match flag {
        Flag::Quiet => ("boot-flag-quiet", "boot-flag-quiet-detail"),
        Flag::Splash => ("boot-flag-splash", "boot-flag-splash-detail"),
        Flag::MitigationsOff => (
            "boot-flag-mitigations-off",
            "boot-flag-mitigations-off-detail",
        ),
        Flag::SysRq => ("boot-flag-sysrq", "boot-flag-sysrq-detail"),
    }
}

/// A parameter that stays. Screen readers hear why as its description,
/// the pointer sees it in a tooltip.
fn kept_tag(ui: &mut Ui, item: &str, why: &str) {
    let shown = locked_tag(ui, item);
    let described = why.to_owned();
    ui.ctx()
        .accesskit_node_builder(shown.id, |node| node.set_description(described));
    shown.on_hover_text(why);
}
