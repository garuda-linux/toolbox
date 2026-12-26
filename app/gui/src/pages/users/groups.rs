use std::borrow::Cow;

use egui::Ui;
use toolbox_core::features::users::listing::GroupOrder;
use toolbox_core::features::users::rows::GroupRow;
use toolbox_core::features::users::view::{self, Shown};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::widgets::{
    ButtonKind, ListItem, PillButton, RowHeights, RowList, RowState, Tone, Wrap, pill_width,
    push_height, rich, row_height, split_row, status_dot, status_dot_width, text_block_height_with,
    title_beside, toggle_chips,
};
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;

use super::dialogs::{AddGroup, Dialog, RemoveGroup};
use super::{AccountIds, NothingIds, accounts_ready, nothing, texts};
use crate::command::UserEdit;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::sort_select_on_tab;

pub(super) const ORDERS: [(GroupOrder, &str); 3] = [
    (GroupOrder::Name, "groups-order-name"),
    (GroupOrder::Id, "groups-order-id"),
    (GroupOrder::Members, "groups-order-members"),
];

#[derive(Debug)]
pub struct Item(GroupRow);

/// What a group row's button does.
#[derive(Clone, Copy, Debug)]
enum GroupAction {
    AskRemove,
    UnqueueNew,
    UnqueueRemoval,
}

impl ListItem for Item {
    fn key(&self) -> &str {
        self.0.name.as_str()
    }

    fn name(&self) -> &str {
        self.0.name.as_str()
    }

    fn acts(&self) -> bool {
        false
    }
}

impl GroupAction {
    /// The button's word and the name a screen reader hears.
    const fn text_ids(self) -> (&'static str, &'static str) {
        match self {
            Self::AskRemove => ("groups-remove", "groups-remove-named"),
            Self::UnqueueNew => ("groups-unqueue-new", "groups-unqueue-new-named"),
            Self::UnqueueRemoval => ("groups-unqueue-removal", "groups-unqueue-removal-named"),
        }
    }
}

/// Keyed by the filter and the order besides the search, the system and the queue.
pub type Rows = RowCache<(bool, GroupOrder, Same<Snapshot>, u64), Vec<Item>>;

pub fn show(
    ui: &mut Ui,
    context: &PageContext<'_>,
    shown: &mut Shown,
    cache: &mut Rows,
    dialog: &mut Option<Dialog>,
) {
    let known = view::accounts_known(context.snapshot);
    toolbar(ui, shown, dialog, known);
    if !accounts_ready(ui, context, AccountIds::GROUPS, group_height(ui)) {
        return;
    }

    let rest = (
        shown.own_groups_only,
        shown.group_order,
        Same::of(context.snapshot),
        context.revision,
    );

    let rows = cache.get(&[&shown.group_search], rest, || {
        let _build = tracing::trace_span!("build rows").entered();
        view::groups(context.snapshot, context.changes, shown)
            .into_iter()
            .map(Item)
            .collect()
    });

    if rows.is_empty() {
        let search = &mut shown.group_search;
        let hidden = view::groups_found(context.snapshot, context.changes, search);
        nothing(
            ui,
            NothingIds::GROUPS,
            search,
            &mut shown.own_groups_only,
            hidden,
        );
        return;
    }

    let name = i18n::text(ui.ctx(), "groups-list");
    let heights = RowHeights::Measured {
        estimate: group_height(ui),
    };

    RowList::new("groups-list", &name, heights).show(ui, rows.as_slice(), |ui, item, state| {
        row(ui, context, &item.0, state, dialog);
    });
}

fn toolbar(ui: &mut Ui, shown: &mut Shown, dialog: &mut Option<Dialog>, known: bool) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    ui.horizontal(|ui| {
        let add = ui
            .enabled_ui(known, |ui| {
                PillButton::new(&text("groups-add"), ButtonKind::Primary).show(ui)
            })
            .inner;

        if add.clicked() {
            *dialog = Some(Dialog::AddGroup(AddGroup::default()));
        }

        ui.add_space(ui.tokens().sizes.card_gap);
        let label = text("groups-hide-system");
        let on = shown.own_groups_only;
        let flipped = toggle_chips(ui, "groups-filters", &[((), &*label)], |()| on);
        flipped
            .response
            .on_hover_text(text("groups-hide-system-detail"));
        if flipped.value.is_some() {
            shown.own_groups_only = !on;
        }
    });

    ui.add_space(ui.tokens().sizes.card_gap);
}

fn group_height(ui: &Ui) -> f32 {
    row_height(ui, text_block_height_with(ui, 1, push_height(ui)))
}

/// The widest button a row can have, so the text ends at one line down the
/// list.
fn controls_width(ui: &Ui) -> f32 {
    [
        GroupAction::AskRemove,
        GroupAction::UnqueueNew,
        GroupAction::UnqueueRemoval,
    ]
    .map(|action| pill_width(ui, &i18n::text(ui.ctx(), action.text_ids().0)))
    .into_iter()
    .fold(0.0, f32::max)
}

fn row(
    ui: &mut Ui,
    context: &PageContext<'_>,
    group: &GroupRow,
    state: &RowState,
    dialog: &mut Option<Dialog>,
) {
    let ctx = ui.ctx().clone();
    let tokens = ui.tokens();
    let text = |id: &str| i18n::text(&ctx, id);
    split_row(
        ui,
        controls_width(ui),
        |ui| {
            toolbox_gui_kit::widgets::title_line(ui, Wrap::OneLine, |ui| {
                let title = rich(ui, group.name.as_str(), Weight::SemiBold, BODY, tokens.text);
                let tag = match group.queued {
                    Some(Toggle::On) => Some(("groups-tag-new", Tone::Accent)),
                    Some(Toggle::Off) => Some(("groups-tag-removed", Tone::Accent)),
                    None if group.system => Some(("groups-tag-system", Tone::Neutral)),
                    None => None,
                };

                let tag = tag.map(|(id, tone)| (text(id), tone));
                let gap = ui.spacing().item_spacing.x;
                let beside = tag
                    .as_ref()
                    .map_or(0.0, |(tag, _)| gap + status_dot_width(ui, tag));

                title_beside(ui, title, beside);
                if let Some((tag, tone)) = tag {
                    status_dot(ui, &tag, tone);
                }
            });

            let detail = detail(&ctx, group);
            super::detail_line(ui, &detail);
        },
        |ui| button(ui, context, group, state, dialog),
    );
}

fn detail(ctx: &egui::Context, group: &GroupRow) -> Cow<'static, str> {
    let Some(gid) = group.gid else {
        return i18n::text(ctx, "groups-detail-new");
    };
    if group.members.is_empty() {
        return i18n::text_with(ctx, "groups-detail-empty", &[("gid", Arg::from(gid))]);
    }

    let members = texts::list(ctx, group.members.iter().map(toolbox_plan::Name::as_str));
    i18n::text_with(
        ctx,
        "groups-detail",
        &[("gid", Arg::from(gid)), ("members", Arg::from(&members))],
    )
}

/// Remove, or take the queued change back. A system group and an
/// account's primary group have none, as the removal would be refused. `Space`
/// on the focused row presses it, a click beside it does not.
fn button(
    ui: &mut Ui,
    context: &PageContext<'_>,
    group: &GroupRow,
    state: &RowState,
    dialog: &mut Option<Dialog>,
) {
    let ctx = ui.ctx().clone();
    let action = match group.queued {
        Some(Toggle::On) => GroupAction::UnqueueNew,
        Some(Toggle::Off) => GroupAction::UnqueueRemoval,
        None if group.system || group.primary => return,
        None => GroupAction::AskRemove,
    };

    // Every row shows the same words, so the column stays straight and
    // each button names its group for a screen reader.
    let (id, named_id) = action.text_ids();
    let label = i18n::text(&ctx, id);
    let name = i18n::text_with(&ctx, named_id, &[("group", Arg::from(group.name.as_str()))]);

    let clicked = PillButton::new(&label, ButtonKind::Soft)
        .named(&name)
        .show(ui)
        .clicked();

    if !clicked && !state.pressed() {
        return;
    }

    match action {
        GroupAction::AskRemove => {
            *dialog = Some(Dialog::RemoveGroup(RemoveGroup(group.name.clone())));
        }
        GroupAction::UnqueueNew => {
            context
                .commands
                .send(UserEdit::RemoveGroup(group.name.clone()));
        }
        GroupAction::UnqueueRemoval => {
            context
                .commands
                .send(UserEdit::AddGroup(group.name.clone()));
        }
    }
}

pub fn sort(ui: &mut Ui, shown: &mut Shown) {
    let beside = super::list::ORDERS.map(|(_, text)| text);
    sort_select_on_tab(ui, "groups-sort", &ORDERS, &beside, &mut shown.group_order);
}
