use std::sync::Arc;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use parking_lot::Mutex;
use toolbox_gui_kit::testing::sideways_handles;
use toolbox_plan::WebUrl;
use toolbox_privatebin::Paste;
use toolbox_services::share::Upload;
use toolbox_state::diagnostics::{Known, Redacted, redact};

use super::spawn;
use super::view::{Question, ShareView, Subject, ask};
use crate::command::{AppCommand, Command};
use crate::diagnostics::DryRunTransport;
use crate::links::{Opener, install};
use crate::testing::small_window::{
    assert_answers_in_sight, assert_page_keys_scroll, show_smallest_german,
};
use crate::testing::{poll, until};

#[derive(Default)]
struct Opened(Mutex<Vec<String>>);

impl Opener for Opened {
    fn open(&self, url: &str) -> bool {
        self.0.lock().push(url.to_owned());
        true
    }
}

fn redacted(text: &str) -> Arc<Redacted> {
    Arc::new(redact(text, &Known::default()))
}

#[test]
fn a_share_runs_once_at_a_time_and_ends_with_the_link() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let link = spawn(
        runtime.handle(),
        crate::waking::Wake::none(),
        Arc::new(DryRunTransport),
        Known::default(),
    );

    let mut upload = Upload::default();

    assert!(
        !link.share(&mut upload, redacted("")),
        "an empty text went out"
    );
    assert!(link.share(&mut upload, redacted("the output")));
    assert_eq!(upload, Upload::Running);
    assert!(!link.share(&mut upload, redacted("again")));

    until("no link came", || link.take(&mut upload));

    let shared = upload.paste().map(|paste| paste.link.as_str());
    assert!(
        shared
            .is_some_and(|text| text.starts_with("https://bin.garudalinux.org/?dryrun0000000000#")),
        "{upload:?}"
    );
}

/// The upload question over `text`, open while the state holds it.
fn question(text: &str) -> egui_kittest::Harness<'static, Option<Question>> {
    let (commands, _receiver) = crate::command::channel();
    let upload = Upload::default();
    let shown = move |ui: &mut egui::Ui, asking: &mut Option<Question>| {
        let view = ShareView {
            upload: &upload,
            subject: Subject::Report,
            commands: &commands,
            hide: Command::App(AppCommand::ReadSystem),
        };

        ask(ui.ctx(), &view, asking);
    };

    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(900.0, 700.0))
        .with_context_setup(toolbox_gui_kit::install)
        .build_ui_state(shown, Some(Question::Upload(redacted(text))));

    harness.run();
    harness
}

#[test]
fn the_next_question_starts_with_a_blank_search() {
    let mut harness = question("kernel: oops\n");
    harness.get_by_label("Search the text").click();
    harness.run();
    harness.get_by_label("Search the text").type_text("oops");
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    harness.run();
    assert_eq!(*harness.state(), None);

    *harness.state_mut() = Some(Question::Upload(redacted("kernel: oops\n")));
    harness.run();

    let typed = harness.get_by_label("Search the text").value();
    assert_eq!(typed.as_deref().unwrap_or_default(), "");
}

#[test]
fn the_search_marks_and_counts_a_match_in_a_long_text() {
    let lines: Vec<String> = (0_u32..5000).map(|line| format!("line {line}\n")).collect();
    let mut harness = question(&format!("{}the oops at the end\n", lines.concat()));

    harness.get_by_label("Search the text").click();
    harness.run();
    harness.get_by_label("Search the text").type_text("oops");
    harness.run();

    assert!(harness.query_by_label("1 of 1").is_some());
    assert!(
        harness
            .query_by_label_contains("the oops at the end")
            .is_some(),
        "the match was not brought into view"
    );
}

/// Another upload ended while the question about the first was open.
#[test]
fn the_question_deletes_the_paste_it_was_asked_about() {
    let (commands, receiver) = crate::command::channel();
    let paste = |id: &str| {
        let link = format!("https://bin.garudalinux.org/?{id}#key");
        let delete_link = format!("https://bin.garudalinux.org/?pasteid={id}&deletetoken=t");

        Upload::Done(Paste {
            link: WebUrl::new(link).unwrap(),
            delete_link: WebUrl::new(delete_link).unwrap(),
        })
    };

    let shown = move |ui: &mut egui::Ui, (upload, asking): &mut (Upload, Option<Question>)| {
        let view = ShareView {
            upload,
            subject: Subject::Report,
            commands: &commands,
            hide: Command::App(AppCommand::ReadSystem),
        };

        super::view::row(ui, &view, asking);
        ask(ui.ctx(), &view, asking);
    };

    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(700.0, 500.0))
        .with_context_setup(toolbox_gui_kit::install)
        .build_ui_state(shown, (paste("first"), None));

    let opened = Arc::new(Opened::default());
    let fake: Arc<dyn Opener> = Arc::<Opened>::clone(&opened);
    install(&harness.ctx, fake);

    harness.get_by_label("More link actions").click();
    harness.run();
    harness.get_by_label("Delete Now…").click();
    harness.run();
    harness.state_mut().0 = paste("second");
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Delete")
        .click();
    harness.run();

    let seen = poll("no page was opened", || opened.0.lock().first().cloned());

    assert_eq!(
        seen,
        "https://bin.garudalinux.org/?pasteid=first&deletetoken=t"
    );
    assert!(
        receiver.is_empty(),
        "the link of the second paste was hidden"
    );
}

#[test]
fn the_link_menu_comes_after_hide() {
    let (commands, _receiver) = crate::command::channel();
    let upload = Upload::Done(Paste {
        link: WebUrl::from_static("https://bin.garudalinux.org/?abc#key"),
        delete_link: WebUrl::from_static("https://bin.garudalinux.org/?pasteid=abc&deletetoken=t"),
    });

    let shown = move |ui: &mut egui::Ui| {
        let view = ShareView {
            upload: &upload,
            subject: Subject::Report,
            commands: &commands,
            hide: Command::App(AppCommand::ReadSystem),
        };

        super::view::row(ui, &view, &mut None);
    };

    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(700.0, 100.0))
        .with_context_setup(toolbox_gui_kit::install)
        .build_ui(shown);

    harness.run();

    let hide = harness
        .get_by_role_and_label(Role::Button, "Dismiss")
        .rect();

    let menu = harness.get_by_label("More link actions").rect();
    assert!(
        menu.left() > hide.right(),
        "the menu at {menu:?} is not after Dismiss at {hide:?}"
    );

    let copy = harness
        .get_by_role_and_label(Role::Button, "Copy Link")
        .rect();

    let link = harness
        .query_all_by_label_contains("https://bin.garudalinux.org/?")
        .next()
        .expect("the link is shown")
        .rect();

    assert!(link.right() <= copy.left(), "{link:?} runs into {copy:?}");
}

#[test]
fn a_long_text_leaves_its_scroll_bar_free_at_every_width() {
    let line = format!("kernel: {}\n", "x".repeat(400));
    let mut harness = question(&line.repeat(100));

    for width in (600_u16..=660).step_by(3).map(f32::from) {
        harness.set_size(egui::vec2(width, 700.0));
        harness.run();

        assert_eq!(sideways_handles(&harness), [], "{width} px");
    }
}

#[test]
fn the_answers_of_an_upload_stay_in_the_smallest_window() {
    for times in [1.0, 1.5, 2.0] {
        let mut harness = question(&"line\n".repeat(300));

        show_smallest_german(&mut harness, times);

        assert_answers_in_sight(&harness, &["share-upload-confirm", "common-cancel"]);
    }
}

/// With a large font the box of the text starts below the words.
#[test]
fn a_search_brings_the_match_into_the_smallest_window() {
    let mut harness = question(&format!("{}the oops at the end\n", "line\n".repeat(300)));
    show_smallest_german(&mut harness, 1.5);

    harness.get_by_label("Text durchsuchen").click();
    harness.run();
    harness.get_by_label("Text durchsuchen").type_text("oops");
    harness.run();

    let found = harness.get_by_label_contains("the oops").rect();
    let answer = harness.get_by_label("Hochladen").rect();
    assert!(found.bottom() < answer.top(), "{found:?}");
}

#[test]
fn the_page_keys_scroll_the_text_of_an_upload() {
    let lines: Vec<String> = (100_u8..200).map(|line| format!("line {line}\n")).collect();
    for times in [1.0, 1.5, 2.0] {
        let mut harness = question(&lines.concat());
        show_smallest_german(&mut harness, times);
        let ends = ["line 100", "line 199"];
        assert_page_keys_scroll(&mut harness, "share-upload-confirm", ends);
    }
}
