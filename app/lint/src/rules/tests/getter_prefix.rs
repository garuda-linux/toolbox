use super::{count_at, lines};

const RULE: &str = "getter-prefix";

#[test]
fn a_method_with_the_prefix_is_reported() {
    for text in [
        "impl User {\nfn get_name(&self) -> &str {}\n}\n",
        "impl User {\npub const fn get_name(&mut self) -> &str {}\n}\n",
        "trait Named {\nfn get_name(&self) -> &str;\n}\n",
    ] {
        assert_eq!(lines(RULE, text), [2], "{text}");
    }
}

#[test]
fn names_of_the_standard_library_and_functions_without_self_pass() {
    for name in [
        "get",
        "get_mut",
        "get_ref",
        "get_unchecked",
        "get_or_insert_with",
        "getter",
        "name",
    ] {
        let text = format!("impl Names {{\nfn {name}(&self) {{}}\n}}\n");
        assert_eq!(lines(RULE, &text), [0; 0], "{name}");
    }

    let function = "fn get_name(user: &User) -> &str {}\n";
    assert_eq!(lines(RULE, function), [0; 0]);
}

#[test]
fn a_name_from_a_trait_or_a_dbus_interface_passes() {
    for text in [
        "impl Storage for Memory {\nfn get_string(&self) {}\n}\n",
        "#[zbus::interface(name = \"com.canonical.dbusmenu\")]\nimpl<A: Menu> DbusMenu<A> {\nfn get_layout(&self) {}\n}\n",
        "#[zbus::proxy(interface = \"com.canonical.dbusmenu\")]\ntrait DbusMenu {\nfn get_layout(&self);\n}\n",
        "#[proxy(interface = \"com.canonical.dbusmenu\")]\ntrait DbusMenu {\nfn get_layout(&self);\n}\n",
    ] {
        assert_eq!(lines(RULE, text), [0; 0], "{text}");
    }
}

#[test]
fn an_allowed_method_and_test_code_pass() {
    let allowed = "impl User {\n// toolbox-lint: allow(getter-prefix) the name of the HTTP verb\nfn get_page(&self) {}\n}\n";
    assert_eq!(lines(RULE, allowed), [0; 0]);

    let text = "impl User {\nfn get_name(&self) {}\n}\n";
    assert_eq!(count_at(RULE, "crates/x/src/tests/user.rs", text), 0);
}
