use egui::accesskit::Role;
use egui::{Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use crate::i18n;
use crate::zoom::SMALLEST_WINDOW;

/// The window's margin beside a dialog and the dialog's own padding, less
/// a rounding.
const BESIDE: f32 = 31.0;

/// Shows `harness` in German in the smallest window, its texts `times` as
/// large, as a desktop with a larger font does.
pub fn show_smallest_german<S>(harness: &mut Harness<'_, S>, times: f32) {
    i18n::set_language(&harness.ctx, &"de-DE".parse().unwrap());
    harness.ctx.all_styles_mut(|style| {
        for font in style.text_styles.values_mut() {
            font.size *= times;
        }
    });

    harness.set_size(SMALLEST_WINDOW);
    harness.run();
}

/// Checks that the window shows all of each dialog button, by the ids of
/// their texts, inside the widest dialog there is room for.
pub fn assert_answers_in_sight<S>(harness: &Harness<'_, S>, ids: &[&str]) {
    let window = harness.ctx.content_rect().shrink2(vec2(BESIDE, 0.0));
    for id in ids {
        let name = i18n::text(&harness.ctx, id);
        let answer = harness
            .query_all_by_role_and_label(Role::Button, &name)
            .last()
            .unwrap()
            .rect();

        assert!(window.contains_rect(answer), "{name}: {answer:?}");
    }
}

/// Whether all of `label` shows in the dialog between its title and the
/// button `answer`, by the id of its text.
pub fn shows_above<S>(harness: &Harness<'_, S>, answer: &str, label: &str) -> bool {
    let dialog = harness.query_all_by_role(Role::Dialog).last().unwrap();
    let title = dialog.query_all_by_role(Role::Heading).last().unwrap();
    let answer = i18n::text(&harness.ctx, answer);
    let answer = dialog.query_all_by_label(&answer).last().unwrap().rect();
    let body = title.rect().bottom()..=answer.top();

    dialog.query_all_by_label_contains(label).any(|node| {
        let line = node.rect();
        body.contains(&line.top()) && body.contains(&line.bottom())
    })
}

/// Checks that the page keys bring the line `last` of the dialog above
/// `answer` into sight, and `first` back.
pub fn assert_page_keys_scroll<S>(
    harness: &mut Harness<'_, S>,
    answer: &str,
    [first, last]: [&str; 2],
) {
    // The words around a list of its own scroll before it does.
    for (key, line, most) in [
        (Key::End, last, 2_u8),
        (Key::Home, first, 2),
        (Key::PageDown, last, 100),
        (Key::PageUp, first, 100),
    ] {
        let reached = (0..most).any(|_| {
            harness.key_press(key);
            harness.run();
            shows_above(harness, answer, line)
        });

        assert!(reached, "{key:?} does not show {line}");
    }
}
