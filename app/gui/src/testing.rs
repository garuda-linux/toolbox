//! One page alone in the kittest harness, drawn from fixtures.
//!
//! The page reads a [`PageFixture`] instead of the app's services, and
//! what it sends waits in [`PageFixture::sent`] for the test.

#[cfg(test)]
pub mod captures;
mod ink;
mod painted_icons;
mod rows;
#[cfg(test)]
pub(crate) mod small_window;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use egui::accesskit::Role;
use egui::{CentralPanel, Frame, Rect, Ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
pub use ink::{drawing_top, letters, letters_top};
pub use painted_icons::paints_icon;
pub use rows::{
    assert_rows_hold_their_content, assert_rows_hold_their_parts,
    assert_rows_keep_clear_of_their_lines, assert_text_beside_picture, picture_beside, text_left,
};
use toolbox_config::Settings;
use toolbox_core::ChangeSet;
use toolbox_gui_kit::Loadable;
use toolbox_gui_kit::widgets::{ButtonKind, PageParts, page_layout_shaped};
use toolbox_news::{News, NewsError};
pub use toolbox_services::testing::{FixedClock, PATIENCE, poll, until};
use toolbox_system::{Facts, Status};

use crate::catalogs::Catalogs;
use crate::command::{self, Command, CommandReceiver, CommandSender};
use crate::page::PageId;
use crate::page_service::Services;
use crate::pages::home::{HomeFacts, HomeProblem};
use crate::pages::{PageContext, PageView, Plans};
use crate::programs::Programs;
use crate::settings::{MotionChoice, SettingsView, ThemeChoice};
pub use crate::shell::console_layer;

/// The window a page is drawn in, as the app's own tests use.
const WIDTH: f32 = 1024.0;
const HEIGHT: f32 = 900.0;

pub const PLAN_RUNNING: &str = "Changes are being applied. You can go on once they are done.";
/// The collapsed sidebar's width, its margins included.
pub const COLLAPSED_SIDEBAR: f32 = toolbox_gui_kit::tokens::Sizes::DEFAULT.sidebar_collapsed;
/// Everything a page reads, set by the test. Read and nothing pending
/// unless the test says otherwise.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the fixture mirrors the flags of the page context one by one"
)]
#[derive(Debug)]
pub struct PageFixture {
    pub snapshot: Arc<toolbox_state::Snapshot>,
    pub probed: bool,
    pub snapshot_read: crate::snapshot::SnapshotRead,
    pub changes: ChangeSet,
    /// Raise it with every change to `changes` after the first frame, as
    /// the queue does.
    pub revision: u64,
    pub catalogs: Catalogs,
    pub busy: bool,
    pub console_open: bool,
    /// `None` leaves Home without a status, as without a reader.
    pub status: Option<Loadable<Status, crate::reader::ReadError<core::convert::Infallible>>>,
    /// Raise it with every change to `status` after the first frame, as
    /// the reader does.
    pub status_revision: u64,
    /// `None` leaves Home without its facts, as without a reader.
    pub facts: Option<Loadable<Facts, crate::reader::ReadError<core::convert::Infallible>>>,
    pub news: Option<Loadable<News, crate::reader::ReadError<NewsError>>>,
    pub recent: Vec<PageId>,
    pub setup_finished: bool,
    pub programs: Option<Programs>,
    pub programs_failed: bool,
    pub problem: Option<HomeProblem>,
    pub services: Services,
    pub plans: Plans,
    pub desktops: Vec<String>,
    pub settings: Settings,
    /// On by default, so the blur switch works as on a desktop that blurs.
    pub desktop_blur: bool,
    /// The page sends here, [`PageFixture::sent`] reads it back.
    pub commands: CommandSender,
    pub receiver: CommandReceiver,
}

#[derive(Debug)]
pub struct PageState<P> {
    pub page: P,
    pub fixture: PageFixture,
}

impl Default for PageFixture {
    fn default() -> Self {
        let (commands, receiver) = command::channel();
        Self {
            snapshot: Arc::default(),
            probed: true,
            snapshot_read: crate::snapshot::SnapshotRead::Idle,
            changes: ChangeSet::default(),
            revision: 0,
            catalogs: Catalogs::default(),
            busy: false,
            console_open: false,
            status: None,
            status_revision: 0,
            facts: None,
            news: None,
            recent: Vec::new(),
            setup_finished: false,
            programs: None,
            programs_failed: false,
            problem: None,
            services: Services::default(),
            plans: Plans::default(),
            desktops: Vec::new(),
            settings: Settings::default(),
            desktop_blur: true,
            commands,
            receiver,
        }
    }
}

impl PageFixture {
    pub fn with_snapshot(snapshot: toolbox_state::Snapshot) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
            ..Self::default()
        }
    }

    pub fn context(&self) -> PageContext<'_> {
        PageContext {
            snapshot: &self.snapshot,
            probed: self.probed,
            snapshot_read: self.snapshot_read,
            changes: &self.changes,
            revision: self.revision,
            catalogs: &self.catalogs,
            busy: self.busy,
            console_open: self.console_open,
            home: HomeFacts {
                status: self.status.as_ref(),
                status_revision: self.status_revision,
                facts: self.facts.as_ref(),
                news: self.news.as_ref(),
                recent: &self.recent,
                setup_finished: self.setup_finished,
                programs: self.programs.as_ref(),
                programs_failed: self.programs_failed,
                problem: self.problem.as_ref(),
            },
            services: &self.services,
            plans: self.plans,
            desktops: &self.desktops,
            version: crate::FIXED_VERSION,
            commands: &self.commands,
            preferences: SettingsView {
                settings: &self.settings,
                autostart: false,
                desktop_blur: self.desktop_blur,
                theme: ThemeChoice::default(),
                motion: MotionChoice::default(),
                desktop: toolbox_gui_kit::Palettes::fallback(),
            },
        }
    }

    pub fn sent(&self) -> Vec<Command> {
        self.receiver.drain().map(|sent| sent.command).collect()
    }

    /// A harness that draws `page`, its header fixed above its scrolling
    /// body, as the app's window does, and nothing else. Run it before the
    /// first query.
    #[must_use = "a harness does nothing until it runs"]
    pub fn harness<P>(self, page: P) -> Harness<'static, PageState<P>>
    where
        P: PageView + 'static,
    {
        let state = PageState {
            page,
            fixture: self,
        };

        toolbox_gui_kit::testing::harness(WIDTH, HEIGHT).build_ui_state(
            move |ui, state: &mut PageState<P>| {
                let context = state.fixture.context();
                let window = toolbox_gui_kit::tokens::current(ui.ctx()).window;

                // The harness leaves a clear margin round the page. The app
                // fills it, and so must a blurred shot of a page alone.
                let screen = ui.ctx().content_rect();
                let back = egui::LayerId::background();
                ui.ctx()
                    .layer_painter(back)
                    .rect_filled(screen, 0.0, window);
                CentralPanel::default()
                    .frame(Frame::new().fill(window))
                    .show(ui, |ui| {
                        let parts = PageParts {
                            header: |shown: &mut P, area: &mut Ui| shown.header(area, &context),
                            body: |shown: &mut P, area: &mut Ui| shown.ui(area, &context),
                            footer: |shown: &mut P, area: &mut Ui| shown.footer(area, &context),
                        };

                        let shape = state.page.shape();
                        page_layout_shaped(ui, "page", &mut state.page, parts, shape);
                    });
            },
            state,
        )
    }
}

/// Draws the page of `fixture` with and without a running plan: while it
/// runs every switch on screen rests and the banner says why, without it
/// a switch takes clicks and no banner shows.
///
/// # Panics
///
/// When the page shows no switch, or the switches or the banner differ
/// from that.
pub fn assert_rows_wait_while_busy<P>(fixture: impl Fn() -> PageFixture, page: impl Fn() -> P)
where
    P: PageView + 'static,
{
    for busy in [true, false] {
        let mut harness = PageFixture { busy, ..fixture() }.harness(page());

        harness.run();

        let disabled: Vec<bool> = harness
            .query_all_by_role(Role::CheckBox)
            .map(|switch| switch.accesskit_node().is_disabled())
            .collect();

        assert!(!disabled.is_empty(), "no switch on screen");
        if busy {
            assert!(
                disabled.iter().all(|resting| *resting),
                "busy: {disabled:?}"
            );
        } else {
            assert!(
                disabled.iter().any(|resting| !resting),
                "idle: {disabled:?}"
            );
        }

        assert_eq!(
            harness.query_by_label(PLAN_RUNNING).is_some(),
            busy,
            "the banner"
        );
    }
}

/// Makes the body text `size` points, as a desktop with a larger font
/// does. Every other size of the type scale follows it.
pub fn body_font(ctx: &egui::Context, size: f32) {
    ctx.all_styles_mut(|style| {
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(size));
    });
}

/// What `measure` gives in a frame of the fallback look with the body
/// text `size` points in a wide window, such as a page's row height.
pub fn measured(size: f32, measure: fn(&Ui) -> f32) -> f32 {
    let mut harness = toolbox_gui_kit::testing::harness(1000.0, 200.0)
        .build_ui_state(move |ui, height: &mut f32| *height = measure(ui), 0.0);

    body_font(&harness.ctx, size);
    harness.run();
    *harness.state()
}

/// Where the node of `role` that `label` names is drawn.
///
/// # Panics
///
/// When no such node shows.
pub fn rect_of<S>(harness: &Harness<'_, S>, role: Role, label: &str) -> Rect {
    harness.get_by_role_and_label(role, label).rect()
}

/// The Read again of a failure, below the header's own. The header's
/// alone would send the same command, so a page without the second one
/// fails here.
///
/// # Panics
///
/// When not exactly two Read again buttons show.
#[expect(clippy::expect_used, reason = "the length was asserted just before")]
pub fn lowest_read_again<'tree, S>(harness: &'tree Harness<'_, S>) -> egui_kittest::Node<'tree> {
    let mut buttons: Vec<_> = harness
        .query_all_by_role_and_label(Role::Button, "Read Again")
        .collect();

    assert_eq!(
        buttons.len(),
        2,
        "the header's Read again and the failure's"
    );
    buttons.sort_by(|one, other| one.rect().top().total_cmp(&other.rect().top()));
    buttons.pop().expect("two buttons")
}

/// What a click on the failure's Read again of `page` sends, see
/// [`lowest_read_again`].
pub fn failure_read_again_sends<P>(fixture: PageFixture, page: P) -> Vec<Command>
where
    P: PageView + 'static,
{
    let mut harness = fixture.harness(page);
    harness.run();
    lowest_read_again(&harness).click();
    harness.run();
    harness.state().fixture.sent()
}

/// Checks the page header of `title` with purpose `subtitle`.
///
/// `control` and `search` (when given) sit beside the title on the toolbar
/// row, not stacked under it. The search is at the row's right end, after
/// the title. The purpose heads the body, under the row.
///
/// # Panics
///
/// When a node is missing or out of place.
pub fn assert_header<S>(
    harness: &Harness<'_, S>,
    (title, subtitle): (&str, &str),
    control: Option<Rect>,
    search: Option<Rect>,
) {
    let title = harness.get_by_role_and_label(Role::Heading, title).rect();
    let subtitle = harness.get_by_role_and_label(Role::Label, subtitle).rect();
    let row_bottom =
        title.center().y + toolbox_gui_kit::tokens::Sizes::DEFAULT.toolbar_height / 2.0;

    if let Some(control) = control {
        assert!(
            control.top() < row_bottom,
            "the header control at {control:?} is stacked under the title {title:?}"
        );
    }

    if let Some(search) = search {
        assert!(
            search.left() >= title.right(),
            "the search at {search:?} is over the title {title:?}"
        );
        assert!(
            (search.center().y - title.center().y).abs() < 1.0,
            "the search at {search:?} is not on the title's row {title:?}"
        );
    }

    assert!(
        subtitle.top() >= row_bottom,
        "the purpose {subtitle:?} is in the toolbar row"
    );
}

/// How strongly the button `label` calls for a click, read from the fill
/// under its middle.
///
/// # Panics
///
/// When no single button is named `label` or nothing is drawn under it.
pub fn button_kind<S>(harness: &Harness<'_, S>, label: &str) -> ButtonKind {
    kind_at(harness, rect_of(harness, Role::Button, label).center())
}

/// How strongly the button drawn at `at` calls for a click, read from the
/// fill there. Danger draws as Soft (KDE has no red button), so it reads
/// as Soft here.
pub fn kind_at<S>(harness: &Harness<'_, S>, at: egui::Pos2) -> ButtonKind {
    let fill = toolbox_gui_kit::testing::fill_under(harness, at);
    let tokens = toolbox_gui_kit::tokens::current(&harness.ctx);
    if fill == Some(tokens.accent_tint) {
        ButtonKind::Accent
    } else if fill == Some(tokens.default_button) {
        ButtonKind::Primary
    } else if fill == Some(tokens.input) {
        ButtonKind::Soft
    } else {
        ButtonKind::Ghost
    }
}
