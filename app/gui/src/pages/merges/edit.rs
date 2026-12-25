//! The merged text, edited by hand, for what no pick of whole changes
//! gives. A text equal to either file queues that file.

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Id, Key, Modifiers, TextEdit, Ui};
use toolbox_core::features::merges::{choice, edited};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::theme::shows_new_subject;
use toolbox_gui_kit::widgets::{
    ButtonKind, Tone, banner, focus_as_keyboard, no_banner, pass_focus, pill_button, pill_width,
    right_buttons, text_box_at,
};
use toolbox_plan::{ConfigText, InvalidConfigTextError, MergeCopy, Resolution};
use toolbox_system::MergePair;

use super::MergeDialog;
use super::detail::names;
use crate::command::HomeCommand;
use crate::i18n;
use crate::pages::PageContext;

/// The text's least height in a window too low for it.
const LEAST_TEXT: f32 = 64.0;

/// A text edited by hand. It lasts until it is queued or the dialog closes.
#[derive(Debug)]
pub(super) struct Edit {
    start: String,
    text: String,
    /// Back closes the editor and keeps a changed text.
    open: bool,
    /// The height below the text in the last pass, as the banner and its
    /// lines come and go.
    footer: f32,
    /// The text got another height, so the caret has to come back into view.
    resized: bool,
    /// The text takes the focus once it shows.
    focused: bool,
}

enum Answer {
    Back,
    Queue(Resolution),
}

impl Edit {
    pub fn new(start: String) -> Self {
        Self {
            text: start.clone(),
            start,
            open: true,
            footer: 0.0,
            resized: false,
            focused: false,
        }
    }

    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// The text shows again and takes the focus.
    pub const fn reopen(&mut self) {
        self.open = true;
        self.focused = true;
    }

    pub fn is_changed(&self) -> bool {
        self.text != self.start
    }
}

pub(super) fn show(
    ui: &mut Ui,
    dialog: &mut MergeDialog,
    context: &PageContext<'_>,
    pair: &MergePair,
) {
    let (Ok(copied), Ok(current)) = (&pair.copied, &pair.current) else {
        return;
    };

    let Some(edit) = dialog.edits.get_mut(&pair.copy) else {
        return;
    };

    names(ui, &pair.copy);
    ui.add_space(ui.tokens().sizes.control_gap);

    let start = current
        .as_ref()
        .map_or(0, |current| first_change(&edit.text, current.as_str()));

    let room = (ui.available_height() - edit.footer).max(LEAST_TEXT);
    let left = ui
        .scope(|ui| {
            ui.set_max_height(room);
            merged_box(ui, &pair.copy, edit, (room, start))
        })
        .inner;

    let current = current.as_ref().map(ConfigText::as_str);
    let resolution = edited(&edit.text, current.unwrap_or_default(), copied.as_str());
    let shown = ui.scope(|ui| footer(ui, resolution, left));

    let taken = shown.response.rect.height() + ui.spacing().item_spacing.y;
    if (taken - edit.footer).abs() > 0.5 {
        edit.footer = taken;
        edit.resized = true;
        ui.ctx()
            .request_discard("the room below the merged text changed");
    }

    match shown.inner {
        Some(Answer::Back) if edit.is_changed() => edit.open = false,
        Some(Answer::Back) => _ = dialog.edits.remove(&pair.copy),
        Some(Answer::Queue(queued)) => {
            context.commands.send(HomeCommand::Merge {
                copy: pair.copy.clone(),
                choice: Some(choice(queued, copied.as_str())),
            });
            dialog.edits.remove(&pair.copy);
            dialog.queued(&pair.copy, true);
        }
        None => {}
    }
}

/// Why the text is refused, and the buttons under it. The first one takes
/// the focus when a key `left` the text.
fn footer(
    ui: &mut Ui,
    resolution: Result<Resolution, InvalidConfigTextError>,
    left: bool,
) -> Option<Answer> {
    let ctx = ui.ctx().clone();
    ui.add_space(ui.tokens().sizes.control_gap);

    if resolution.is_err() {
        let refused = i18n::text(&ctx, "home-merges-edit-invalid");
        banner(ui, Tone::Error, &refused, &[]);
    } else {
        no_banner(ui);
    }

    let back = i18n::text(&ctx, "home-merges-edit-back");
    let queue = i18n::text(&ctx, "home-merges-edit-queue");
    let widths = [pill_width(ui, &back), pill_width(ui, &queue)];
    right_buttons(ui, &widths, |ui| {
        let back = pill_button(ui, &back, ButtonKind::Soft);
        if left {
            focus_as_keyboard(&ctx, back.id);
        }

        let queued = ui
            .enabled_ui(resolution.is_ok(), |ui| {
                pill_button(ui, &queue, ButtonKind::Primary)
            })
            .inner
            .clicked();

        if back.clicked() {
            return Some(Answer::Back);
        }

        resolution.ok().filter(|_| queued).map(Answer::Queue)
    })
}

/// Where the first line starts that `text` does not share with `current`,
/// counted in characters, 0 for the same texts.
fn first_change(text: &str, current: &str) -> usize {
    let mut lines = current.split_inclusive('\n');
    let shared: usize = text
        .split_inclusive('\n')
        .take_while(|line| lines.next() == Some(line))
        .map(|line| line.chars().count())
        .sum();

    if text == current { 0 } else { shared }
}

/// The box of the merged text. Its scroll place and caret are kept under
/// one id, so another copy starts at its first change with the caret there.
/// Returns whether Shift+Tab left the text, where Tab writes one.
fn merged_box(
    ui: &mut Ui,
    copy: &MergeCopy,
    edit: &mut Edit,
    (height, start): (f32, usize),
) -> bool {
    let name = i18n::text(ui.ctx(), "home-merges-edit-name");
    let salt = "toolbox_gui::home::merges::edit";
    let text_id = ui.make_persistent_id((salt, "text"));
    let fresh = shows_new_subject(ui, salt, copy.as_str());
    if fresh {
        let mut state = TextEditState::default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::one(CCursor::new(start))));
        state.store(ui.ctx(), text_id);
    }

    let resized = core::mem::take(&mut edit.resized);
    let shown = if fresh {
        Some(start)
    } else if resized {
        caret(ui, text_id)
    } else {
        None
    };

    if edit.focused {
        // Under the question that just closed no text can hold the focus.
        if ui.memory(|memory| memory.allows_interaction(ui.layer_id())) {
            edit.focused = false;
            pass_focus(ui.ctx(), text_id);
        } else {
            ui.ctx().request_repaint();
        }
    }

    let left = ui.memory(|memory| memory.has_focus(text_id))
        && ui.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::Tab));

    let text = TextEdit::multiline(&mut edit.text)
        .id(text_id)
        .code_editor()
        .desired_width(f32::INFINITY);

    text_box_at(ui, (salt, &name), text, height, shown);
    left
}

/// Where the user types in the text `id`, counted in characters.
fn caret(ui: &Ui, id: Id) -> Option<usize> {
    if !ui.memory(|memory| memory.has_focus(id)) {
        return None;
    }

    let range = TextEditState::load(ui.ctx(), id)?.cursor.char_range()?;
    Some(range.primary.index.0)
}
