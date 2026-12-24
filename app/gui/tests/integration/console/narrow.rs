//! The header in a narrow window keeps every control inside the sheet.

use egui::{Key, Modifiers, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_gui::App;

use super::settle::{Gate, SETTLE, wait_for};
use super::{JAVA, app, succeeding_script};
use crate::common::pane;

const ENGLISH: Names = Names {
    language: "en-US",
    sheet: "Console",
    apply: "Apply",
    review: "Review",
    stop: "Stop",
    menu: "Console output actions",
    close: "Hide the Console",
    count: "Applying 1 change",
    failed: "Not all changes were applied",
};

const GERMAN: Names = Names {
    language: "de-DE",
    sheet: "Konsole",
    apply: "Übernehmen",
    review: "Ansehen",
    stop: "Stoppen",
    menu: "Aktionen für die Konsolenausgabe",
    close: "Konsole ausblenden",
    count: "1 Änderung wird übernommen",
    failed: "Nicht alle Änderungen wurden übernommen",
};

/// The control names of a language: the sheet, its buttons, the count and
/// the text the test waits for.
struct Names {
    language: &'static str,
    sheet: &'static str,
    apply: &'static str,
    review: &'static str,
    stop: &'static str,
    menu: &'static str,
    close: &'static str,
    count: &'static str,
    failed: &'static str,
}

/// The controls on show, each inside the sheet and none over another.
fn assert_apart(harness: &Harness<'static, App>, names: &Names, shown: &[&str], case: &str) {
    let sheet = pane(harness, names.sheet).expect("the Console is open");
    let rects: Vec<Rect> = shown
        .iter()
        .map(|name| harness.get_by_label(name).rect())
        .collect();

    for (index, rect) in rects.iter().enumerate() {
        let name = shown[index];
        assert!(
            sheet.expand(0.5).contains_rect(*rect),
            "{case}: {name} at {rect} leaves the sheet {sheet}"
        );
        for (other, beside) in rects.iter().enumerate().skip(index + 1) {
            assert!(
                !rect.shrink(0.5).intersects(*beside),
                "{case}: {name} is over {}",
                shown[other]
            );
        }
    }
}

#[test]
fn a_narrow_header_keeps_every_control_inside() {
    for names in [ENGLISH, GERMAN] {
        for (size, wide_sidebar) in [
            (vec2(640.0, 480.0), true),
            (vec2(480.0, 800.0), false),
            (vec2(480.0, 700.0), true),
            (vec2(360.0, 700.0), false),
        ] {
            let gate = Gate::new();
            let script = format!("{}; {}; exit 126", succeeding_script(), gate.wait());
            let (mut harness, _runtime) = app(script, JAVA);
            let language = names.language.parse().expect("a language");
            toolbox_gui::i18n::set_language(&harness.ctx, &language);
            harness.set_size(size);
            harness.run_steps(SETTLE);
            if wide_sidebar {
                harness.key_press_modifiers(Modifiers::COMMAND, Key::B);
                harness.run_steps(SETTLE);
            }

            let case = format!("{} at {size}, sidebar {wide_sidebar}", names.language);
            harness.get_by_label(names.apply).click();
            wait_for(&mut harness, names.stop);
            let running = [names.stop, names.menu, names.close];
            assert_apart(&harness, &names, &running, &case);
            assert!(
                harness.query_by_label(names.count).is_none(),
                "{case}: the count takes the room of the state"
            );

            gate.open();
            wait_for(&mut harness, names.failed);
            let ended = [names.review, names.apply, names.menu, names.close];
            assert_apart(&harness, &names, &ended, &case);
        }
    }
}
