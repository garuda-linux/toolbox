//! A first read that fails says so in the status bar and on a page that
//! waits for it, each with Read again, and a later read shows the page.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT as _;
use toolbox_core::ChangeSet;
use toolbox_gui::SystemPorts;

use super::*;

const FAILED: &str = "The system could not be read";

/// The app with `changes` queued, whose first read of the system fails
/// and every later one reads `installed`.
fn failing_first(changes: ChangeSet) -> (Harness<'static, App>, Runtime) {
    let runtime = Runtime::new().unwrap();
    let handle = runtime.handle().clone();
    let harness = window(HEIGHT).build_eframe(move |cc| {
        let reads = AtomicUsize::new(0);
        let probe = move || {
            assert!(
                reads.fetch_add(1, Ordering::SeqCst) > 0,
                "the first read fails"
            );
            (installed(&[]), Vec::new())
        };

        let setup = Setup {
            queue: Queue::restored_in_memory(changes),
            system: SystemPorts {
                snapshot: Some(snapshot::spawn(
                    &handle,
                    toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
                    probe,
                )),
                ..SystemPorts::default()
            },
            ..Setup::default()
        };

        App::new(cc, setup)
    });

    (harness, runtime)
}

#[test]
fn a_failed_first_read_shows_its_failure_and_read_again_shows_the_page() {
    let (mut harness, _runtime) = failing_first(ChangeSet::default());
    step_until(&mut harness, "the failure in the bar", shows(FAILED));

    harness.get_by_role_and_label(Role::Tab, "Kernels").click();
    harness.run();

    assert!(harness.query_by_label("Reading the kernels…").is_none());
    assert_eq!(harness.query_all_by_label(FAILED).count(), 2);
    let again = harness.query_all_by_role_and_label(Role::Button, "Read Again");
    assert_eq!(again.count(), 3, "the header's, the bar's and the page's");

    harness
        .query_all_by_role_and_label(Role::Button, "Read Again")
        .last()
        .unwrap()
        .click();
    step_until(&mut harness, "the page after the read", |harness| {
        harness.query_all_by_label(FAILED).next().is_none()
    });

    assert!(harness.query_by_label("Reading the kernels…").is_none());
}

#[test]
fn apply_waits_on_a_failed_first_read_and_read_again_frees_it() {
    let (mut harness, _runtime) = failing_first(installing(&["firefox"]));
    step_until(&mut harness, "the failure in the bar", shows(FAILED));

    let apply = harness.get_by_label("Apply");
    assert!(apply.accesskit_node().is_disabled());
    assert_eq!(
        apply.accesskit_node().description().as_deref(),
        Some(FAILED)
    );

    let before: Vec<_> = harness
        .query_all_by_role_and_label(Role::Button, "Read Again")
        .map(|button| button.rect())
        .collect();

    harness.get_by_label("Review").click();
    harness.run();
    harness
        .query_all_by_role_and_label(Role::Button, "Read Again")
        .find(|button| !before.contains(&button.rect()))
        .expect("Read Again in the list of changes")
        .click();

    step_until(&mut harness, "Apply after the read", |harness| {
        harness
            .query_by_label("Apply the Change")
            .is_some_and(|button| !button.accesskit_node().is_disabled())
    });
}
