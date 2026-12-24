//! `getter-prefix`: a method named `get_<name>`. The methods of a trait impl
//! and of a zbus interface or proxy have a name somebody else chose.

use tree_sitter::Node;

use crate::finding::Finding;
use crate::source::{Place, Source, ancestors};

pub(super) const RULE: &str = "getter-prefix";

/// The standard library's own names for access by key or to a wrapped value.
const STD_NAMES: [&str; 5] = ["mut", "ref", "unchecked", "unchecked_mut", "key_value"];

pub fn check(source: &Source<'_>, place: &Place<'_>, findings: &mut Vec<Finding>) {
    for kind in ["function_item", "function_signature_item"] {
        for method in source.shipped_nodes(place, kind) {
            let Some(name) = method.child_by_field_name("name") else {
                continue;
            };

            let Some(bare) = source.node_text(name).strip_prefix("get_") else {
                continue;
            };

            let std_name = STD_NAMES.contains(&bare) || bare.starts_with("or_");
            if std_name || !takes_self(method) || name_is_given(source, method) {
                continue;
            }

            findings.push(
                Finding::new(
                    name.start_position(),
                    RULE,
                    format!("The method `get_{bare}` has a `get_` prefix."),
                    "A Rust getter carries the name of what it returns.",
                )
                .fix(format!(
                    "Name it `{bare}`, or by what it does when it is no getter."
                )),
            );
        }
    }
}

fn takes_self(method: Node<'_>) -> bool {
    let Some(parameters) = method.child_by_field_name("parameters") else {
        return false;
    };

    let mut cursor = parameters.walk();
    parameters
        .named_children(&mut cursor)
        .any(|parameter| parameter.kind() == "self_parameter")
}

fn name_is_given<'t>(source: &Source<'t>, method: Node<'t>) -> bool {
    ancestors(method)
        .find(|node| matches!(node.kind(), "impl_item" | "trait_item"))
        .is_some_and(|item| {
            item.child_by_field_name("trait").is_some() || source.attributes(item).any(is_dbus)
        })
}

fn is_dbus(attribute: &str) -> bool {
    [
        "#[zbus::interface",
        "#[interface",
        "#[zbus::proxy",
        "#[proxy",
    ]
    .iter()
    .any(|start| attribute.starts_with(start))
}
