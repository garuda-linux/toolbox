use core::sync::atomic::{AtomicUsize, Ordering};
use std::path::Path;
use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use parking_lot::Mutex;
use toolbox_gui_kit::toasts::{self, Toasts};

use super::{Opener, install, logged_errors, open, open_file};
use crate::testing::{poll, until};

const FAILED: &str = "The link did not open.";

#[derive(Default)]
struct Recording(Mutex<Option<String>>);

struct Fake {
    works: bool,
    opened: Arc<AtomicUsize>,
}

impl Opener for Fake {
    fn open(&self, _url: &str) -> bool {
        self.opened.fetch_add(1, Ordering::SeqCst);
        self.works
    }
}

impl Opener for Recording {
    fn open(&self, url: &str) -> bool {
        *self.0.lock() = Some(url.to_owned());
        true
    }
}

fn window(works: bool, url: &'static str) -> (Harness<'static, Toasts>, Arc<AtomicUsize>) {
    let opened = Arc::new(AtomicUsize::new(0));
    let fake = Fake {
        works,
        opened: Arc::clone(&opened),
    };

    let harness = toolbox_gui_kit::testing::harness(600.0, 300.0).build_ui_state(
        |ui, toasts: &mut Toasts| {
            let texts = toasts::Texts {
                name: "Notification",
            };

            toasts.show(ui.ctx(), ui.max_rect(), texts);
        },
        Toasts::default(),
    );

    install(&harness.ctx, Arc::new(fake));
    open(&harness.ctx, url);
    (harness, opened)
}

fn wait_for_note(harness: &mut Harness<'static, Toasts>) {
    until("no note was raised", || {
        harness.step();
        harness.query_by_label(FAILED).is_some()
    });
}

#[test]
fn a_link_that_does_not_open_raises_a_note() {
    let (mut harness, opened) = window(false, "https://garudalinux.org");

    wait_for_note(&mut harness);
    assert_eq!(opened.load(Ordering::SeqCst), 1);
}

#[test]
fn a_link_that_opens_raises_nothing() {
    let (mut harness, opened) = window(true, "https://garudalinux.org");

    until("the link did not open", || {
        opened.load(Ordering::SeqCst) > 0
    });

    assert_eq!(opened.load(Ordering::SeqCst), 1);
    harness.run_steps(5);
    assert!(harness.query_by_label(FAILED).is_none());
}

#[test]
fn only_web_links_reach_the_opener() {
    let (mut harness, opened) = window(true, "--help");

    wait_for_note(&mut harness);
    assert_eq!(opened.load(Ordering::SeqCst), 0);
}

#[test]
fn a_file_opens_as_a_file_link() {
    let recording = Arc::new(Recording::default());
    let ctx = egui::Context::default();
    install(&ctx, Arc::<Recording>::clone(&recording));

    open_file(&ctx, Path::new("/home/ada/my notes.txt"));

    let opened = poll("the file did not open", || recording.0.lock().clone());
    assert_eq!(opened, "file:///home/ada/my%20notes.txt");
}

#[test]
fn a_link_with_a_key_keeps_its_errors_out_of_the_log() {
    let link = "https://bin.garudalinux.org/?abc123#SecretKey";
    let errors = format!("gio: {link}: Operation not supported\n");

    assert_eq!(logged_errors(link, &errors), None);
}

#[test]
fn the_link_in_the_errors_of_a_plain_link_is_named_by_a_mark() {
    let link = "https://garudalinux.org/about";
    let errors = format!("gio: {link}: no handler\nretry {link}\n");

    assert_eq!(
        logged_errors(link, &errors).as_deref(),
        Some("gio: <url>: no handler\nretry <url>")
    );
}
