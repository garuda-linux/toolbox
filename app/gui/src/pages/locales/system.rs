//! The system language row: a dropdown of the enabled locales, named by
//! language and territory.

use egui::Ui;
use toolbox_core::ChangeSet;
use toolbox_core::features::locales::view::{
    system_choices, system_queued, system_shown, system_unread,
};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::widgets::{Place, Select, card};
use toolbox_plan::LocaleName;
use toolbox_state::Snapshot;

use crate::command::LocaleCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::Look;
use crate::pages::setting_row::{Words, row, wide_control};

/// The choices of one system and queue, with their names measured once.
pub type Choices = RowCache<(Same<Snapshot>, u64, Look), Choice>;

#[derive(Debug)]
pub struct Choice {
    codes: Vec<LocaleName>,
    names: Vec<String>,
    shown: Option<LocaleName>,
    /// The widest name, the words for no language and the shown code.
    fitting: f32,
}

fn build(
    ui: &Ui,
    snapshot: &Snapshot,
    changes: &ChangeSet,
    ctx: &egui::Context,
    unset: &str,
) -> Choice {
    let (codes, names): (Vec<LocaleName>, Vec<String>) = system_choices(snapshot, changes)
        .into_iter()
        .map(|(code, (language, territory))| {
            let name = choice(
                ctx,
                code.as_str(),
                language.as_deref(),
                territory.as_deref(),
            );

            (code, name)
        })
        .unzip();

    let shown = system_shown(snapshot, changes);
    let measured = names
        .iter()
        .map(String::as_str)
        .chain([unset])
        .chain(shown.as_ref().map(LocaleName::as_str));

    let fitting = Select::fitting_width(ui, measured);

    Choice {
        codes,
        names,
        shown,
        fitting,
    }
}

pub fn show(ui: &mut Ui, context: &PageContext<'_>, cache: &mut Choices) {
    let ctx = ui.ctx().clone();
    let (snapshot, changes) = (context.snapshot, context.changes);
    let unset = if system_unread(snapshot) {
        i18n::text(&ctx, "locales-system-unread")
    } else {
        i18n::text(&ctx, "locales-system-unset")
    };

    let rest = (Same::of(snapshot), context.revision, Look::of(ui));
    let built = cache.get(&[], rest, || build(ui, snapshot, changes, &ctx, &unset));

    let title = i18n::text(&ctx, "locales-system");
    let description = i18n::text(&ctx, "locales-system-detail");
    let queued = system_queued(changes)
        .is_some()
        .then(|| i18n::text(&ctx, "common-changes-with-apply"));

    let words = Words::new(&title)
        .description(&description)
        .queued(queued.as_deref());

    // The whole locale code at a name's end outweighs the 40 % cap.
    let width = built.fitting.max(wide_control(ui));
    let shown = built.shown.as_ref();

    card(ui, |ui| {
        row(ui, Place::First, &words, width, |ui| {
            let options: Vec<_> = built
                .names
                .iter()
                .map(|name| (name.as_str(), None))
                .collect();

            let current = built.codes.iter().position(|code| Some(code) == shown);

            let placeholder = shown.map_or(&*unset, LocaleName::as_str);
            let picked = ui
                .enabled_ui(!built.codes.is_empty() && !context.busy, |ui| {
                    Select::new(&title, &options)
                        .selected(current)
                        .placeholder(placeholder)
                        .width(width.min(ui.available_width()))
                        .show(ui)
                })
                .inner;

            let locale = picked.value.and_then(|index| built.codes.get(index));

            if let Some(locale) = locale {
                context.commands.send(LocaleCommand::System(locale.clone()));
            }
        });
    });
}

pub fn choice(
    ctx: &egui::Context,
    code: &str,
    language: Option<&str>,
    territory: Option<&str>,
) -> String {
    let Some(language) = language else {
        return code.to_owned();
    };

    let mut args = vec![("language", Arg::from(language))];
    let id = territory.map_or("locales-system-choice", |territory| {
        args.push(("territory", Arg::from(territory)));
        "locales-system-choice-territory"
    });

    args.push(("code", Arg::from(code)));
    i18n::text_with(ctx, id, &args).into_owned()
}
