use super::{count_at, lines};

const RULE: &str = "bounds-on-type";

#[test]
fn a_bound_on_a_struct_or_enum_is_reported() {
    for text in [
        "struct List<T: Clone> { items: Vec<T> }\n",
        "struct List<T: 'static + core::fmt::Debug>(Vec<T>);\n",
        "enum Slot<T> where T: PartialEq { Full(T), Empty }\n",
        "struct List<T>(Vec<T>) where T: Default;\n",
        "struct Saved<T: Deserialize<'static>> { value: T }\n",
        "struct Saved<T: for<'de> serde::Deserialize<'de>> { value: T }\n",
    ] {
        assert_eq!(lines(RULE, text), [1], "{text}");
    }
}

#[test]
fn bounds_the_type_needs_and_bounds_elsewhere_pass() {
    for text in [
        "struct List<T: Iterator> { next: Option<T::Item> }\n",
        "struct List<'a, T: 'a> { items: &'a [T] }\n",
        "struct Shown { text: Box<dyn Display> }\n",
        "impl<T: Clone> List<T> {}\n",
        "fn show<T>(value: T) where T: Display {}\n",
        "trait Port: Debug {}\n",
        "// toolbox-lint: allow(bounds-on-type) the field's type asks for it\nstruct Saved<T: Serialize> { value: Json<T> }\n",
    ] {
        assert_eq!(lines(RULE, text), [0; 0], "{text}");
    }

    let text = "struct Fake<T: Clone> { answer: T }\n";
    assert_eq!(count_at(RULE, "crates/x/src/testing.rs", text), 0);
}
