mod text;

use std::borrow::Cow;

use egui::{Context, Key, Modifiers, Sense, Ui, Vec2, vec2};
pub(super) use text::Mark;
pub use text::repository;
use text::{Width, optional_tag, origin_line, tags, text};
use toolbox_core::features::packages::list::{self, Catalog, Filter, row_state};
use toolbox_gui_kit::widgets::{
    ButtonKind, ListItem, PillButton, RowState, Tone, Wrap, pill_width, push_height, row_height,
    split_row_height, split_row_in, text_block_height, text_block_height_with,
};
use toolbox_gui_kit::{UiExt as _, icons, tokens};
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::packages::IndexEntry;
use toolbox_state::parts::InstalledPackages;

use super::{PackagesPage, remove};
use crate::artwork::Artwork;
use crate::command::PackagesCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::{Initial, package_picture, picture_height, picture_slot};

/// The two small lines under the title of a full-width row: the description
/// and the origin line.
const LINES: u8 = 2;
/// The description under the title of a row beside the details.
const COMPACT_LINES: u8 = 1;
const INSTALLED: &str = "packages-installed";
/// As large as a link row's chevron.
const CHEVRON: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Install,
    Remove,
    TakeBack(Toggle),
}

/// What the shared row, list and detail header need of a repository or
/// an AUR row.
pub(super) trait PackageRow: ListItem + Copy {
    /// The state word of a queued install, which for the AUR is a build.
    const INSTALLS: &'static str;

    /// Whether Install opens a question.
    const ASKS: bool;

    fn package(&self) -> &PackageName;

    fn state(&self, context: &PageContext<'_>) -> list::RowState;

    fn act(&self, page: &mut PackagesPage, context: &PageContext<'_>, act: Act);

    /// What stands between the name and the state word.
    fn marks(&self, ctx: &Context) -> Vec<Mark>;

    fn description(&self) -> &str;

    fn detail_line(&self, ctx: &Context) -> String;

    fn header_line(&self, ctx: &Context) -> String;
}

#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    pub entry: &'a IndexEntry,
    pub catalog: &'a Catalog,
}

impl ListItem for Row<'_> {
    fn key(&self) -> &str {
        self.entry.name.as_str()
    }

    fn name(&self) -> &str {
        self.entry.name.as_str()
    }
}

impl PackageRow for Row<'_> {
    const INSTALLS: &'static str = "common-installs-with-apply";
    const ASKS: bool = false;

    fn package(&self) -> &PackageName {
        &self.entry.name
    }

    fn state(&self, context: &PageContext<'_>) -> list::RowState {
        let state = row_state(&self.entry.name, context.snapshot, context.changes);

        // The index is read on its own, often before the snapshot, and
        // names what is installed too.
        if context.snapshot.part::<InstalledPackages>().is_some() {
            state
        } else {
            list::RowState {
                installed: self.entry.installed.is_some(),
                ..state
            }
        }
    }

    fn act(&self, page: &mut PackagesPage, context: &PageContext<'_>, act: Act) {
        let package = self.entry.name.clone();
        match act {
            Act::Install => context.commands.send(PackagesCommand::Toggle {
                package,
                wish: Toggle::On,
            }),
            Act::Remove => remove::ask(page, package, self.catalog, context.changes),
            Act::TakeBack(wish) => context.commands.send(PackagesCommand::Toggle {
                package,
                wish: wish.flipped(),
            }),
        }
    }

    fn marks(&self, ctx: &Context) -> Vec<Mark> {
        tags(self.entry)
            .map(|id| Mark::tag(i18n::text(ctx, id)))
            .chain(optional_tag(
                ctx,
                self.catalog.optional_for(&self.entry.name),
            ))
            .collect()
    }

    fn description(&self) -> &str {
        &self.entry.description
    }

    fn detail_line(&self, ctx: &Context) -> String {
        origin_line(ctx, self.entry)
    }

    fn header_line(&self, ctx: &Context) -> String {
        let entry = self.entry;
        format!("{} · {}", entry.version, repository(ctx, &entry.origin))
    }
}

/// A full-width row keeps its height with its controls, and the row beside
/// the details has one line less, as its controls are in the details.
pub fn height(ui: &Ui, compact: bool) -> f32 {
    let picture = picture_height(ui, Wrap::OneLine);
    if compact {
        return row_height(ui, text_block_height(ui, COMPACT_LINES).max(picture));
    }

    let button = push_height(ui);
    let widest = [
        "packages-take-back",
        "packages-remove-ask",
        "packages-install",
        "packages-install-ask",
    ]
    .map(|id| pill_width(ui, &i18n::text(ui.ctx(), id)))
    .into_iter()
    .fold(0.0, f32::max);

    split_row_height(
        ui,
        text_block_height_with(ui, LINES, button).max(picture),
        vec2(controls_width(ui, widest), button),
    )
}

/// The button of a full-width row, `button` wide, and the chevron after it.
fn controls_width(ui: &Ui, button: f32) -> f32 {
    button + ui.spacing().item_spacing.x + CHEVRON
}

/// Whether the picked chip lists installed packages only, so their state
/// word would repeat it.
const fn says_installed(filter: Filter) -> bool {
    matches!(
        filter,
        Filter::Explicit | Filter::Installed | Filter::Updates | Filter::Orphans | Filter::Optional
    )
}

pub(super) fn button_text<R>(
    ui: &Ui,
    context: &PageContext<'_>,
    row: &R,
) -> (Cow<'static, str>, Act)
where
    R: PackageRow,
{
    button_of::<R>(ui.ctx(), row.state(context))
}

fn button_of<R>(ctx: &Context, state: list::RowState) -> (Cow<'static, str>, Act)
where
    R: PackageRow,
{
    let (id, act) = match state.queued {
        Some(wish) => ("packages-take-back", Act::TakeBack(wish)),
        None if state.installed => ("packages-remove-ask", Act::Remove),
        None if R::ASKS => ("packages-install-ask", Act::Install),
        None => ("packages-install", Act::Install),
    };

    (i18n::text(ctx, id), act)
}

/// Draws the row. Full width it keeps the install or remove button and the
/// chevron that says it opens. Beside the details it has no button, as the
/// details hold it, and the arrow keys open a row they reach. Returns whether
/// the row asked to open its details.
pub fn show<R>(
    ui: &mut Ui,
    context: &PageContext<'_>,
    page: &mut PackagesPage,
    row: &R,
    state: &RowState,
) -> bool
where
    R: PackageRow,
{
    let standing = row.state(context);
    let enter = state.response.has_focus()
        && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));

    // The installed chips say it of every row already.
    let word =
        word_of::<R>(standing).filter(|(id, _)| !(*id == INSTALLED && says_installed(page.filter)));

    if page.open.is_some() {
        let beside = Width::Beside {
            selected: state.selected,
        };

        text_and_picture(ui, context, row, word, beside);

        return state.toggle || state.keyed || enter;
    }

    let button = button_of::<R>(ui.ctx(), standing);
    let width = controls_width(ui, pill_width(ui, &button.0));
    split_row_in(
        ui,
        state.row,
        width,
        |ui| text_and_picture(ui, context, row, word, Width::Full),
        |ui| {
            if action(ui, context, row, &button.0, ButtonKind::Soft) {
                row.act(page, context, button.1);
            }

            chevron(ui);
        },
    );

    state.toggle || enter
}

fn text_and_picture<R>(
    ui: &mut Ui,
    context: &PageContext<'_>,
    row: &R,
    word: Option<(&'static str, Tone)>,
    width: Width,
) where
    R: PackageRow,
{
    ui.horizontal_top(|ui| {
        let at = picture_slot(ui, Wrap::OneLine);
        ui.vertical(|ui| text(ui, row, word, width));
        picture(ui, context, row, at);
    });
}

fn picture<R>(ui: &Ui, context: &PageContext<'_>, row: &R, at: egui::Rect)
where
    R: PackageRow,
{
    let package = row.package();
    package_picture(
        ui,
        context.service::<Artwork>().pictures(),
        Some(package),
        Initial::named(package),
        at,
    );
}

/// Tells that the row opens the package's page, as a link row's does.
/// The row itself is the target, so the glyph takes no click.
fn chevron(ui: &mut Ui) {
    let ink = tokens::current(ui.ctx()).secondary;
    let (at, _) = ui.allocate_exact_size(Vec2::splat(CHEVRON), Sense::hover());
    let theme = icons::theme_in_use(ui.ctx());
    icons::GO_NEXT
        .image(ui.ctx(), theme.as_deref(), ink)
        .paint_at(ui, at);
}

/// The row's and the detail header's button. Its name carries the
/// package, as several rows show the same button text. It rests until the
/// system is read, as no wish can be judged before.
#[must_use = "the caller holds the page, so it acts on the press"]
pub fn action<R>(
    ui: &mut Ui,
    context: &PageContext<'_>,
    row: &R,
    text: &str,
    kind: ButtonKind,
) -> bool
where
    R: PackageRow,
{
    let name = i18n::text_with(
        ui.ctx(),
        "packages-action-name",
        &[
            ("action", Arg::from(text)),
            ("name", Arg::from(row.package().as_str())),
        ],
    );

    ui.enabled_ui(context.probed && !context.busy, |ui| {
        PillButton::new(text, kind).named(&name).show(ui)
    })
    .inner
    .clicked()
}

/// What waits for Apply, else whether it is installed.
pub(super) fn state_word<R>(context: &PageContext<'_>, row: &R) -> Option<(&'static str, Tone)>
where
    R: PackageRow,
{
    word_of::<R>(row.state(context))
}

const fn word_of<R>(state: list::RowState) -> Option<(&'static str, Tone)>
where
    R: PackageRow,
{
    match state.queued {
        Some(Toggle::On) => Some((R::INSTALLS, Tone::Accent)),
        Some(Toggle::Off) => Some(("common-removes-with-apply", Tone::Accent)),
        None if state.installed => Some((INSTALLED, Tone::Success)),
        None => None,
    }
}
