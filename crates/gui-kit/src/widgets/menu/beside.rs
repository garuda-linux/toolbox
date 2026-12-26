//! A click beside an open menu or dropdown list only closes it. egui closes
//! a popup on such a click too, but lets it press what lies there. The
//! second click of a double click on an entry presses nothing either, as
//! the first one closed the menu over what lies there.

use egui::{Context, Event, Id, Plugin, PointerButton, Popup, Pos2, RawInput, ViewportId};

/// Takes a press beside the open menu from the input, with its release.
#[derive(Default)]
struct Beside {
    taken: Option<PointerButton>,
    picked: Option<Picked>,
}

/// The last click inside an open menu.
#[derive(Clone, Copy)]
struct Picked {
    time: f64,
    pos: Pos2,
}

impl Picked {
    /// Whether a press at `next` belongs to the same double click.
    fn doubled(self, ctx: &Context, next: Self) -> bool {
        ctx.options(|options| {
            let input = &options.input_options;
            next.time - self.time <= input.max_double_click_delay
                && next.pos.distance(self.pos) <= input.max_click_dist
        })
    }
}

impl Plugin for Beside {
    fn debug_name(&self) -> &'static str {
        "toolbox_gui_kit::menu::beside"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        if input.viewport_id != ViewportId::ROOT {
            return;
        }

        let time = input
            .time
            .unwrap_or_else(|| ctx.input(|before| before.time));

        input.events.retain(|event| {
            let &Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: _,
            } = event
            else {
                return true;
            };

            let here = Picked { time, pos };
            let menu = open_menu(ctx);
            let inside = menu
                .and_then(|menu| ctx.memory(|memory| memory.area_rect(menu)))
                .is_none_or(|area| area.contains(pos));

            if !pressed {
                self.picked = menu.filter(|_| inside).map(|_| here).or(self.picked);

                return self.taken.take_if(|taken| *taken == button).is_none();
            }

            match menu {
                Some(menu) if !inside => Popup::close_id(ctx, menu),
                None if self.picked.is_some_and(|last| last.doubled(ctx, here)) => {
                    self.picked = Some(here);
                }
                Some(_) | None => return true,
            }

            self.taken = Some(button);
            false
        });
    }
}

pub fn install(ctx: &Context) {
    ctx.add_plugin(Beside::default());
}

/// `popup` is a menu or list this frame shows.
pub(in crate::widgets) fn note_open(ctx: &Context, popup: Id) {
    ctx.data_mut(|data| data.insert_temp(open_id(), popup));
}

fn open_menu(ctx: &Context) -> Option<Id> {
    let popup = ctx.data(|data| data.get_temp(open_id()))?;
    Popup::is_id_open(ctx, popup).then_some(popup)
}

fn open_id() -> Id {
    Id::unique("toolbox_gui_kit::menu::open")
}
