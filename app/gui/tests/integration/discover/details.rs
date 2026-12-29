//! The details of an app as the reader sees them, beside the list and
//! alone in a narrow window.

use std::sync::Arc;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use egui_kittest::{Harness, SnapshotResults};
use toolbox_gui::App;
use toolbox_gui::packages::SampleAur;

use super::click_app;
use crate::common::Fixture;
use crate::packages::{launch, narrow};
use crate::system::{settle, step_until};

/// The App Catalog on the captured package index, `title` open.
fn details_of(theme: Theme, language: Option<&str>, title: &str) -> Fixture {
    let (mut harness, runtime) = launch(theme, language, false, Arc::new(SampleAur));
    let page = if language.is_some() {
        "App-Katalog"
    } else {
        "App Catalog"
    };

    harness.get_by_role_and_label(Role::Tab, page).click();
    settle(&mut harness);
    open(&mut harness, title);
    step_until(&mut harness, "the version of the app", |harness| {
        harness.query_by_label("3.2.6-2 · extra").is_some()
    });
    settle(&mut harness);
    Fixture::new(harness, runtime)
}

fn open(harness: &mut Harness<'static, App>, title: &str) {
    click_app(harness, title);
    step_until(harness, "the details", |harness| {
        harness.query_by_label("Website").is_some()
    });
    settle(harness);
}

#[test]
fn snapshots() {
    let mut results = SnapshotResults::new();

    let mut dark = details_of(Theme::Dark, None, "GIMP");
    let harness = dark.harness();
    results.add(harness.try_snapshot("discover/details_installed_dark"));

    open(harness, "Krita");
    results.add(harness.try_snapshot("discover/details_offered_dark"));

    harness
        .get_by_role_and_label(Role::Button, "Install Krita")
        .click();
    settle(harness);
    narrow(harness);
    results.add(harness.try_snapshot("discover/details_queued_narrow"));

    let mut german = details_of(Theme::Light, Some("de-DE"), "GIMP");
    results.add(
        german
            .harness()
            .try_snapshot("discover/details_german_light"),
    );
}
