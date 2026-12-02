use super::SectionId;

#[test]
fn a_section_id_is_dashed_lowercase_words() {
    assert_eq!(
        SectionId::new("shell-network").unwrap().as_str(),
        "shell-network"
    );

    for invalid in ["", "Shell", "shell--network", "-shell", "shell network"] {
        assert!(SectionId::new(invalid).is_err(), "{invalid:?}");
    }
}
