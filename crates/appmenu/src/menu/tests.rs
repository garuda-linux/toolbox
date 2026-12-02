use super::{Modifier, Shortcut, Toggle};

/// dbusmenu's `toggle-type` and Qt's modifier names, which Plasma reads.
#[test]
fn toggles_and_modifiers_carry_the_names_plasma_reads() {
    assert_eq!(Toggle::None.kind(), None);
    assert_eq!(Toggle::Check(true).kind(), Some("checkmark"));
    assert_eq!(Toggle::Radio(false).kind(), Some("radio"));

    let shortcut = Shortcut {
        modifiers: vec![
            Modifier::Control,
            Modifier::Alt,
            Modifier::Shift,
            Modifier::Super,
        ],
        key: "Q",
    };

    assert_eq!(
        shortcut.chords(),
        [["Control", "Alt", "Shift", "Super", "Q"]]
    );
}
