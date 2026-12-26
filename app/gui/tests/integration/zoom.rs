use std::collections::BTreeMap;
use std::sync::Arc;

use eframe::Storage as _;
use egui::{Key, ViewportCommand, ViewportId};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_gui::command::{self, CommandBus, UiCommand};
use toolbox_gui::settings::testing::KeptSettings;
use toolbox_gui::{App, PreferencesSetup, SessionPorts, Setup, StartState};

use crate::common::{HEIGHT, focus_terminal, launch, launch_running, press_ctrl as press, window};

#[derive(Default)]
struct Stored(BTreeMap<String, String>);

impl eframe::Storage for Stored {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

fn zoom(harness: &Harness<'_, App>) -> f32 {
    harness.ctx.zoom_factor()
}

fn near(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-4
}

#[test]
fn ctrl_plus_and_minus_zoom_in_tenths_and_ctrl_0_resets() {
    let mut harness = launch(Setup::default());

    press(&mut harness, Key::Plus);
    assert!(near(zoom(&harness), 1.1), "{}", zoom(&harness));

    press(&mut harness, Key::Equals);
    assert!(near(zoom(&harness), 1.2), "Ctrl and = without Shift");

    press(&mut harness, Key::Minus);
    assert!(near(zoom(&harness), 1.1));

    press(&mut harness, Key::Num0);
    assert!(near(zoom(&harness), 1.0));
}

/// The pages are laid out for the smallest window in points, so it grows
/// in pixels with the zoom.
#[test]
fn a_zoom_keeps_the_smallest_window_in_points() {
    let (sender, receiver) = command::channel();
    let mut harness = launch(Setup {
        session: SessionPorts {
            commands: Some(CommandBus {
                sender: sender.clone(),
                receiver,
            }),
            ..SessionPorts::default()
        },
        ..Setup::default()
    });

    // A key press would take one frame per event, and the harness keeps
    // the output of the last frame only.
    sender.send(UiCommand::ZoomIn);
    harness.step();
    harness.step();

    let commands = &harness.output().viewport_output[&ViewportId::ROOT].commands;
    let kept = ViewportCommand::MinInnerSize(toolbox_gui::zoom::SMALLEST_WINDOW);
    assert!(commands.contains(&kept), "{commands:?}");
}

/// The app that kept its state in `store`.
fn kept_in(store: &Arc<KeptSettings>) -> Setup {
    Setup {
        preferences: PreferencesSetup {
            store: Some(Arc::<KeptSettings>::clone(store)),
            ..PreferencesSetup::default()
        },
        ..Setup::default()
    }
}

#[test]
fn the_zoom_survives_a_save_and_a_new_start() {
    let store = Arc::new(KeptSettings::default());
    let mut harness = launch(kept_in(&store));
    press(&mut harness, Key::Plus);
    press(&mut harness, Key::Plus);

    eframe::App::save(harness.state_mut(), &mut Stored::default());
    let state = store.states().pop();

    let mut restarted = window(HEIGHT).build_eframe(move |cc| {
        App::new(
            cc,
            Setup {
                start: StartState {
                    state,
                    ..StartState::default()
                },
                ..Setup::default()
            },
        )
    });

    restarted.run();

    assert!(near(zoom(&restarted), 1.2), "{}", zoom(&restarted));
}

/// 1024 points hold the sidebar, 150 % of them do not.
#[test]
fn a_sidebar_the_zoom_folded_unfolds_after_a_restart_too() {
    let store = Arc::new(KeptSettings::default());
    let mut harness = launch(kept_in(&store));
    for _ in 0..5_u8 {
        press(&mut harness, Key::Plus);
    }

    assert!(harness.query_by_label("Expand sidebar").is_some());
    eframe::App::save(harness.state_mut(), &mut Stored::default());
    let mut restarted = launch(Setup {
        start: StartState {
            state: store.states().pop(),
            ..StartState::default()
        },
        ..Setup::default()
    });

    press(&mut restarted, Key::Num0);
    restarted.run();

    assert!(restarted.query_by_label("Collapse sidebar").is_some());
}

/// Before `state.json` the state was a key of eframe's `app.ron`. A start
/// without the file takes it once, and the first save moves it.
#[test]
fn a_start_without_the_state_file_takes_the_old_key_once() {
    let mut stored = Stored::default();
    stored.set_string(eframe::APP_KEY, "(zoom:1.2,console_open:true)".to_owned());
    let old: &'static Stored = Box::leak(Box::new(Stored(stored.0.clone())));
    let store = Arc::new(KeptSettings::default());
    let setup = kept_in(&store);

    let mut harness = window(HEIGHT).build_eframe(move |cc| {
        cc.storage = Some(old);
        App::new(cc, setup)
    });

    harness.run();
    assert!(near(zoom(&harness), 1.2), "{}", zoom(&harness));

    eframe::App::save(harness.state_mut(), &mut stored);
    assert_eq!(stored.get_string(eframe::APP_KEY), None);
    let state = store.states().pop().unwrap();
    assert!(
        near(state.zoom.factor(), 1.2) && !state.console_open,
        "{state:?}"
    );
}

#[test]
fn a_focused_terminal_keeps_the_zoom_keys() {
    let (mut harness, _reports) = launch_running();
    press(&mut harness, Key::Plus);
    focus_terminal(&mut harness);

    for key in [Key::Plus, Key::Equals, Key::Minus, Key::Num0] {
        press(&mut harness, key);

        assert!(near(zoom(&harness), 1.1), "{key:?}");
    }
}

#[test]
fn a_zoom_is_kept_before_the_window_ends() {
    let store = Arc::new(KeptSettings::default());
    let mut harness = launch(kept_in(&store));

    press(&mut harness, Key::Plus);

    assert!(near(store.states().pop().unwrap().zoom.factor(), 1.1));
}
