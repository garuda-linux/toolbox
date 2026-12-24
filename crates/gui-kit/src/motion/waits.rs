//! Which waits move. egui draws the whole window for each step of a spinner,
//! so one turns only where somebody waits for it.

use core::time::Duration;

use egui::{Context, Id, Ui};

/// Seconds a read may take before one that nobody asked for shows. Most
/// that a busy system starts of its own end sooner.
const UNSEEN: f64 = 0.5;

/// A read in progress, as the button that shows it saw it.
#[derive(Clone, Copy)]
struct Seen {
    frame: u64,
    since: f64,
}

/// The user asked for a read just now, so the one that runs or starts next
/// shows at once.
pub fn read_asked(ctx: &Context) {
    let now = ctx.input(|input| input.time);
    ctx.data_mut(|data| data.insert_temp(asked_id(), now));
}

/// Whether the read the control `id` shows in this frame is worth a spinner:
/// the user asked for it, or it lasts. Asks for the frame that changes the
/// answer.
pub fn read_shows(ui: &Ui, id: Id) -> bool {
    let ctx = ui.ctx();
    let frame = ctx.cumulative_frame_nr();
    let now = ctx.input(|input| input.time);
    let id = id.with("toolbox_gui_kit::motion::waits::seen");
    let since = ctx
        .data(|data| data.get_temp::<Seen>(id))
        .filter(|seen| seen.frame + 1 >= frame)
        .map_or(now, |seen| seen.since);

    ctx.data_mut(|data| data.insert_temp(id, Seen { frame, since }));
    let asked = ctx
        .data(|data| data.get_temp::<f64>(asked_id()))
        .is_some_and(|at| since - at <= UNSEEN);

    let unseen = since + UNSEEN - now;
    if asked || unseen <= 0.0_f64 {
        return true;
    }

    if ctx.input(super::window_in_sight) {
        ctx.request_repaint_after(Duration::from_secs_f64(unseen));
    }

    false
}

/// Whether the processor draws the window, as in a virtual machine without
/// a graphics card. Dots, spinners and skeletons stand still then, as a
/// moving one takes a third of a core.
pub fn set_drawn_by_cpu(ctx: &Context, by_cpu: bool) {
    ctx.data_mut(|data| data.insert_temp(by_cpu_id(), by_cpu));
}

pub fn drawn_by_cpu(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp(by_cpu_id())).unwrap_or(false)
}

fn asked_id() -> Id {
    Id::unique("toolbox_gui_kit::motion::waits::asked")
}

fn by_cpu_id() -> Id {
    Id::unique("toolbox_gui_kit::motion::waits::by_cpu")
}
