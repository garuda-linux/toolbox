use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::configs::session::{Fetched, Session};
use toolbox_core::features::configs::viewing::Viewing;
use toolbox_gui_kit::testing::painted_text;
use toolbox_plan::{EditCopy, Editor};

use super::{edited, listed, page, text};
use crate::page_service::Services;
use crate::pages::kernels::KernelsPage;
use crate::testing::{PLAN_RUNNING, PageFixture};

const OUTSIDE: &str = "Not edited here: the link leads out of the system's configuration folders, to a file of a package or a generated one";

#[test]
fn why_a_file_is_not_edited_wraps_instead_of_being_cut() {
    let mut harness = page(listed());
    harness.set_size(egui::vec2(700.0, 900.0));
    harness.run();
    harness.run();

    let status = harness.get_by_label(OUTSIDE).rect();
    let line = harness
        .ctx
        .fonts_mut(|fonts| fonts.row_height(&egui::FontId::proportional(14.0)));

    assert!(
        status.height() > line * 1.5,
        "the reason stays on one cut line: {status:?}"
    );

    assert!(
        status.right() <= 700.0,
        "the reason runs past the window: {status:?}"
    );
}

#[test]
fn a_folder_counts_its_files_as_plain_text_without_a_state_dot() {
    let harness = page(listed());

    // The row is one node for screen readers, so the count is found by
    // what is painted.
    let text = painted_text(&harness, "2 files").expect("the folder's file count");
    let count = text.galley.rect.translate(text.pos.to_vec2());

    let dotted = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Circle(circle)
            if count.expand(8.0).contains(circle.center))
    });

    assert!(!dotted, "the count at {count:?} has a state dot");
}

/// Nothing is applied while a file is only open in the editor, so the other
/// pages name that as what they wait for.
#[test]
fn a_page_that_waits_for_the_editor_says_so() {
    let mut session = Session::default();
    session.start(edited("/etc/default/grub")).unwrap();
    session
        .fetched(Ok(Fetched {
            editor: Editor::Micro,
            copy: EditCopy::new("/run/user/1000/garuda-toolbox/edit/7-a/grub").unwrap(),
            original: text("GRUB_TIMEOUT=5\n"),
            target: edited("/etc/default/grub"),
        }))
        .unwrap();
    session.plan_started();

    let fixture = PageFixture {
        busy: true,
        services: Services {
            configs: listed().with(session, Viewing::default()),
            ..Services::default()
        },
        ..PageFixture::default()
    };

    let mut harness = fixture.harness(KernelsPage::default());
    harness.run();

    assert!(harness.query_by_label(PLAN_RUNNING).is_none());
    assert!(
        harness
            .query_by_label(
                "A configuration file is open in the editor. You can go on once you close the editor."
            )
            .is_some()
    );
}
