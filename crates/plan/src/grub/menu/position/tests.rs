use super::MenuPosition;

#[test]
fn a_position_reads_and_shows_as_grub_default_writes_it() {
    let inner: MenuPosition = "1>2".parse().unwrap();

    assert_eq!(inner, MenuPosition::top(1).inside(2));
    assert_eq!(inner.to_string(), "1>2");
    assert_eq!(serde_json::to_string(&inner).unwrap(), r#""1>2""#);
}

#[test]
fn a_position_without_a_number_in_each_place_is_none() {
    for text in ["", "1>", ">1", "a", "-1"] {
        text.parse::<MenuPosition>().unwrap_err();
        serde_json::from_str::<MenuPosition>(&format!("\"{text}\"")).unwrap_err();
    }
}
