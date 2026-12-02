use super::{EntryId, MAX_ENTRY_ID_BYTES, MAX_QUEUE_SELECTOR_BYTES, QueueSelector};

#[test]
fn an_entry_id_takes_the_marks_of_unit_and_package_names() {
    for id in [
        "pipewire-support",
        "getty@tty1.service",
        "gtk+",
        "lib32_mesa:x",
    ] {
        assert_eq!(
            id.parse::<EntryId>().map(|id| id.to_string()),
            Ok(id.to_owned())
        );
    }

    EntryId::try_from("a".repeat(MAX_ENTRY_ID_BYTES)).unwrap();
}

#[test]
fn an_entry_id_refuses_spaces_shell_characters_and_overlong_text() {
    for id in [
        String::new(),
        "two words".to_owned(),
        "a;b".to_owned(),
        "$(id)".to_owned(),
        "ü".to_owned(),
        "a".repeat(MAX_ENTRY_ID_BYTES + 1),
    ] {
        EntryId::new(id).unwrap_err();
    }

    assert_eq!(
        EntryId::new("a b").unwrap_err().to_string(),
        "`a b` is no id: letters, digits and - _ . @ : +, at most 128"
    );
}

#[test]
fn a_queue_selector_takes_numbers_and_names() {
    for selector in ["3", "firefox", "bluetooth.service", "Ren\u{e9} Lovelace"] {
        assert_eq!(
            selector
                .parse::<QueueSelector>()
                .map(|selector| selector.to_string()),
            Ok(selector.to_owned())
        );
    }

    QueueSelector::try_from("a".repeat(MAX_QUEUE_SELECTOR_BYTES)).unwrap();
}

#[test]
fn a_queue_selector_refuses_control_characters_and_overlong_text() {
    for selector in [
        String::new(),
        "a\nb".to_owned(),
        "\u{1b}[2J".to_owned(),
        "a".repeat(MAX_QUEUE_SELECTOR_BYTES + 1),
    ] {
        QueueSelector::new(selector).unwrap_err();
    }
}
