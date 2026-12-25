use super::count_at;

const RULE: &str = "dialog-answers";
const DIALOG: &str = "app/gui/src/app/closing.rs";

#[test]
fn answers_that_share_the_dialogs_room_with_its_body_are_reported() {
    for body in [
        "Modal::new(id, &title).title_bar(&close).show(ctx, |ui| {\nbody(ui);\nconfirm_buttons(ui, no, yes, kind)\n});",
        "let modal = Modal::new(id, &title).title_bar(&close);\nmodal.show(ctx, |ui| run_now_buttons(ui, no, yes, kind, waits));",
        "widgets::Modal::new(id, &title).show(ctx, |ui| widgets::confirm_buttons_iconed(ui, no, yes, None));",
    ] {
        let text = format!("fn f() {{\n{body}\n}}\n");
        assert_eq!(count_at(RULE, DIALOG, &text), 1, "{body}");
    }
}

#[test]
fn answers_below_a_body_that_scrolls_pass() {
    for body in [
        "Modal::new(id, &title).show_answered(ctx, body, |ui| confirm_buttons(ui, no, yes, kind));",
        "Modal::new(id, &title).show(ctx, |ui| {\nbanner(ui);\nabove_answers(ui, body, |ui| confirm_buttons(ui, no, yes, kind)).1\n});",
        "Modal::new(id, &title).show(ctx, |ui| picture(ui));",
        "Window::new(title).show(ctx, |ui| confirm_buttons(ui, no, yes, kind));",
    ] {
        let text = format!("fn f() {{\n{body}\n}}\n");
        assert_eq!(count_at(RULE, DIALOG, &text), 0, "{body}");
    }
}

#[test]
fn only_the_apps_dialogs_count() {
    let text =
        "fn f() { Modal::new(id, &title).show(ctx, |ui| confirm_buttons(ui, no, yes, kind)); }\n";

    for path in [
        "crates/gui-kit/src/widgets/modal.rs",
        "app/gui/src/app/tests/closing.rs",
    ] {
        assert_eq!(count_at(RULE, path, text), 0, "{path}");
    }
}
