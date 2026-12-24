use super::{count_at, lines};

const RULE: &str = "deref-inheritance";

#[test]
fn an_impl_of_deref_is_reported() {
    for text in [
        "impl Deref for Name {}\n",
        "impl<T> core::ops::Deref for Guard<'_, T> {}\n",
    ] {
        assert_eq!(lines(RULE, text), [1], "{text}");
    }
}

#[test]
fn another_trait_an_allowed_impl_and_test_code_pass() {
    for text in [
        "impl DerefMut for Name {}\n",
        "impl AsRef<str> for Name {}\n",
        "impl Name {\nfn deref(&self) {}\n}\n",
        "// toolbox-lint: allow(deref-inheritance) a guard is a pointer to what it guards\nimpl Deref for Guard {}\n",
    ] {
        assert_eq!(lines(RULE, text), [0; 0], "{text}");
    }

    let text = "impl Deref for Name {}\n";
    assert_eq!(count_at(RULE, "crates/x/src/testing.rs", text), 0);
}
