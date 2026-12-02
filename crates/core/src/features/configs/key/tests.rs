use toolbox_plan::{ConfigFileName, EntryId};

use super::{ConfigKey, InvalidConfigKey};

fn entry(id: &str) -> EntryId {
    EntryId::new(id).unwrap()
}

#[test]
fn an_entry_key_reads_as_its_id() {
    let key = ConfigKey::entry(entry("grub"));

    assert_eq!(key.to_string(), "grub");
    assert_eq!("grub".parse::<ConfigKey>(), Ok(key));
}

#[test]
fn a_file_key_reads_as_the_id_and_the_name() {
    let key = ConfigKey::file(
        entry("modprobe"),
        ConfigFileName::new("nvidia.conf").unwrap(),
    );

    assert_eq!(key.to_string(), "modprobe/nvidia.conf");
    assert_eq!("modprobe/nvidia.conf".parse::<ConfigKey>(), Ok(key));
}

#[test]
fn a_text_that_names_no_entry_or_file_is_no_key() {
    for text in ["", "a b", "/etc"] {
        assert!(
            matches!(text.parse::<ConfigKey>(), Err(InvalidConfigKey::Entry(_))),
            "{text}"
        );
    }

    for text in ["modprobe/", "modprobe/a/b", "modprobe/.."] {
        assert!(
            matches!(text.parse::<ConfigKey>(), Err(InvalidConfigKey::File(_))),
            "{text}"
        );
    }
}
