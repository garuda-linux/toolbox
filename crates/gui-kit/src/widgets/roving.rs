//! A group whose items share one Tab stop. Only the stop is focusable, the
//! others only clickable, and the arrow keys, Home and End move the stop
//! and the focus with it. The stop lives in egui's temp data under the
//! group's id, and an item id is derived from the item's index or key, so
//! the group can focus a neighbour it has not drawn yet.

use egui::style::ScrollAnimation;
use egui::{Event, EventFilter, FocusDirection, Id, Key, Modifiers, Popup, Response, Sense, Ui};

use super::focus::pass_focus;
use crate::theme::scroll_clear;

/// Which arrow keys move the stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Axes {
    /// Up and Down, for the rows of a list.
    Vertical,
    /// All four arrows, for a line of chips.
    Both,
}

/// How a group reads its keys and where its stop rests.
#[derive(Clone, Copy, Debug)]
pub(super) struct Setup {
    /// The stop while no item holds the focus. `None` keeps the stop where
    /// the focus left it, and a group without a stop yet starts at the
    /// first item.
    pub rest: Option<usize>,
    pub axes: Axes,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct State {
    stop: usize,
    /// The item to focus once it is drawn as the stop, since an item that
    /// was not focusable this frame cannot take the focus yet.
    pending: Option<usize>,
    /// What held the focus when `pending` was set.
    before: Option<Id>,
}

impl State {
    /// The stop on `index`, which takes the focus once drawn.
    fn moving_to(ui: &Ui, index: usize) -> Self {
        Self {
            stop: index,
            pending: Some(index),
            before: ui.memory(egui::Memory::focused),
        }
    }
}

/// One frame of a group, read before its items are drawn.
#[derive(Clone, Copy, Debug)]
pub(super) struct Roving {
    group: Id,
    axes: Axes,
    stop: usize,
    pending: Option<usize>,
    held: Option<usize>,
    moved: bool,
}

impl Roving {
    /// Reads the group's stop and moves it on this frame's keys. The keys
    /// count only while the stop holds the focus, so a group the focus
    /// left keeps its arrows for the rest of the page.
    pub fn read(
        ui: &Ui,
        group: Id,
        count: usize,
        item: impl Fn(usize) -> Id,
        setup: Setup,
    ) -> Self {
        let kept = ui.data(|data| data.get_temp::<State>(group));
        let stop = kept
            .map_or_else(|| setup.rest.unwrap_or(0), |kept| kept.stop)
            .min(count.saturating_sub(1));

        let focused = ui.memory(egui::Memory::focused);
        let before = kept.and_then(|kept| kept.before);

        // A widget that took the focus since the move was asked for keeps it.
        let pending = kept.and_then(|kept| kept.pending).filter(|&index| {
            index < count
                && (focused.is_none()
                    || focused == before
                    || focus_index(ui, group, count, &item, focused).is_some())
        });

        let on_stop = count > 0 && focused == Some(item(stop));
        let mut state = State {
            stop,
            pending,
            before,
        };

        if pending.is_none() && !on_stop {
            let found = focus_index(ui, group, count, &item, focused);
            state.stop = found.or(setup.rest).unwrap_or(stop);
        }

        let mut held = None;
        let mut moved = false;
        let active = on_stop && !Popup::is_any_open(ui.ctx());
        if active {
            held = Some(stop);
            let target = steps(ui, setup.axes)
                .into_iter()
                .fold(stop, |at, step| step.apply(at, count));

            if target != stop {
                state = State::moving_to(ui, target);
                held = None;
                moved = true;
            }
        }

        ui.data_mut(|data| data.insert_temp(group, state));
        Self {
            group,
            axes: setup.axes,
            stop: state.stop,
            pending: state.pending,
            held,
            moved,
        }
    }

    /// Whether this frame's keys moved the stop, so the item it now names
    /// was reached by the keyboard.
    pub const fn moved(&self) -> bool {
        self.moved
    }

    /// Whether item `index` is the Tab stop, the only focusable item.
    pub(super) const fn is_stop(&self, index: usize) -> bool {
        self.stop == index
    }

    /// The index of the Tab stop.
    pub const fn stop(&self) -> usize {
        self.stop
    }

    /// The stop's index while it holds the focus and no key moved it this
    /// frame, so a key of the frame belongs to that item alone.
    pub const fn held(&self) -> Option<usize> {
        self.held
    }

    /// Moves the stop to `index` and takes the focus there once it is drawn,
    /// as a page asks for a row it reveals.
    pub fn focus(&mut self, ui: &Ui, index: usize) {
        self.stop = index;
        self.pending = Some(index);
        self.held = None;
        let state = State::moving_to(ui, index);
        ui.data_mut(|data| data.insert_temp(self.group, state));
    }

    /// The stop while it holds the focus or takes it this frame.
    pub fn focused(&self) -> Option<usize> {
        (self.held.is_some() || self.pending.is_some()).then_some(self.stop)
    }

    /// [`Self::take`], and the stop for a click on an item that is not the
    /// stop. Call it once per item, after the item's response exists.
    pub fn apply(&self, ui: &Ui, index: usize, item: Id, response: &Response) {
        self.take(ui, index, item, response);
        if response.clicked() && self.kept(ui).stop != index {
            let state = State::moving_to(ui, index);
            ui.data_mut(|data| data.insert_temp(self.group, state));
        }
    }

    /// Items answer in turn, so each one reads the state the last one left.
    fn kept(&self, ui: &Ui) -> State {
        ui.data(|data| data.get_temp::<State>(self.group))
            .unwrap_or(State {
                stop: self.stop,
                pending: self.pending,
                before: None,
            })
    }

    /// Takes the focus for a pending move. Call it once per item, after the
    /// item's response exists.
    pub fn take(&self, ui: &Ui, index: usize, item: Id, response: &Response) {
        let mut state = self.kept(ui);
        if state.pending == Some(index) && state.stop == index {
            pass_focus(ui.ctx(), item);
            scroll_clear(ui, response.rect, ScrollAnimation::none());
            state.pending = None;
            ui.data_mut(|data| data.insert_temp(self.group, state));
        }

        if response.has_focus() {
            // The group keeps the arrows it reads, so egui's own search does
            // not move the focus to a control beside the stop.
            let filter = EventFilter {
                horizontal_arrows: self.axes == Axes::Both,
                vertical_arrows: true,
                ..EventFilter::default()
            };

            ui.memory_mut(|memory| memory.set_focus_lock_filter(item, filter));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Previous,
    Next,
    First,
    Last,
}

impl Step {
    fn apply(self, stop: usize, count: usize) -> usize {
        match self {
            Self::Previous => stop.saturating_sub(1),
            Self::Next => (stop + 1).min(count - 1),
            Self::First => 0,
            Self::Last => count - 1,
        }
    }
}

/// The index of the item that holds the focus, if it is in the group. The
/// stop is the one the focus is on in the usual case, so a search only
/// runs when the items moved under the focus, and its answer is kept for
/// this focus and item count while the item it found still holds the
/// focus, as the items may move again with their count kept.
fn focus_index(
    ui: &Ui,
    group: Id,
    count: usize,
    item: &impl Fn(usize) -> Id,
    focused: Option<Id>,
) -> Option<usize> {
    let focus = focused?;
    let kept_id = group.with("searched");
    let kept = ui.data(|data| data.get_temp::<(Id, usize, Option<usize>)>(kept_id));
    if let Some((was, was_count, index)) = kept
        && was == focus
        && was_count == count
        && index.is_none_or(|index| item(index) == focus)
    {
        return index;
    }

    let index = (0..count).find(|&index| item(index) == focus);
    ui.data_mut(|data| data.insert_temp(kept_id, (focus, count, index)));
    index
}

/// This frame's steps in the order their keys came, consumed so egui's own
/// focus search does not act on the same keys. A frame that took long
/// holds more than one press, and each counts.
pub(super) fn steps(ui: &Ui, axes: Axes) -> Vec<Step> {
    let mut steps = Vec::new();
    ui.input_mut(|input| {
        input.events.retain(|event| {
            let step = step_of(event, axes);
            steps.extend(step);
            step.is_none()
        });
    });

    if steps
        .iter()
        .any(|step| matches!(step, Step::Previous | Step::Next))
    {
        // egui's search for the widget in the arrow's direction would land
        // beside the stop on the same press.
        ui.memory_mut(|memory| memory.move_focus(FocusDirection::None));
    }

    steps
}

fn step_of(event: &Event, axes: Axes) -> Option<Step> {
    let Event::Key {
        key,
        pressed: true,
        modifiers,
        physical_key: _,
        repeat: _,
    } = event
    else {
        return None;
    };

    if !modifiers.matches_logically(Modifiers::NONE) {
        return None;
    }

    match (key, axes) {
        (Key::Home, _) => Some(Step::First),
        (Key::End, _) => Some(Step::Last),
        (Key::ArrowUp, _) | (Key::ArrowLeft, Axes::Both) => Some(Step::Previous),
        (Key::ArrowDown, _) | (Key::ArrowRight, Axes::Both) => Some(Step::Next),
        _ => None,
    }
}

/// The Sense of an item: the stop takes the focus, the others only the
/// click, so Tab reaches one item of the group.
pub(super) fn sense(is_stop: bool) -> Sense {
    if is_stop {
        Sense::click()
    } else {
        Sense::CLICK
    }
}
