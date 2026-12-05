use toolbox_plan::Editor;

use super::super::{PassedOver, passed_over};

fn only(wanted: &'static [Editor]) -> impl Fn(Editor) -> bool {
    move |editor| wanted.contains(&editor)
}

#[test]
fn a_variable_outside_the_list_is_passed_over() {
    assert_eq!(
        passed_over(None, Some("code --wait"), |_| true),
        [PassedOver {
            variable: "EDITOR",
            value: "code --wait",
            listed: false,
        }]
    );
}

#[test]
fn a_listed_editor_that_is_not_installed_is_passed_over() {
    assert_eq!(
        passed_over(None, Some("vi"), only(&[Editor::Vim, Editor::Micro])),
        [PassedOver {
            variable: "EDITOR",
            value: "vi",
            listed: true,
        }]
    );
}

#[test]
fn only_the_variables_before_the_chosen_editor_are_passed_over() {
    assert_eq!(
        passed_over(Some("kate"), Some("nano"), |_| true),
        [PassedOver {
            variable: "VISUAL",
            value: "kate",
            listed: false,
        }]
    );
    assert_eq!(passed_over(Some("nvim"), Some("kate"), |_| true), []);
    assert_eq!(passed_over(None, None, |_| true), []);
}
