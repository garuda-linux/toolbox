//! What the names of a file stand for, read off its `use` items. A glob, a
//! macro and an item another module re-exports are out of reach.

use std::collections::BTreeMap;

use tree_sitter::Node;

use super::Source;

pub struct Imports {
    /// `None` for a name two items bind to different paths.
    paths: BTreeMap<String, Option<String>>,
}

/// One path a `use` item imports.
pub struct Imported<'t> {
    pub at: Node<'t>,
    /// `None` for a glob.
    pub name: Option<String>,
    pub path: String,
}

impl Imports {
    pub fn new(source: &Source<'_>) -> Self {
        let mut imports = Self {
            paths: BTreeMap::new(),
        };

        for item in source.nodes_of_kind("use_declaration") {
            for imported in imported(source, item) {
                if let Some(name) = imported.name {
                    imports.bind(&name, &imported.path);
                }
            }
        }

        imports
    }

    /// The full path of the function `call` names, such as `std::fs::read`
    /// for `fs::read(path)`. A name no `use` item binds stays as written.
    pub fn called_path(&self, source: &Source<'_>, call: Node<'_>) -> Option<String> {
        let mut function = call.child_by_field_name("function")?;
        if function.kind() == "generic_function" {
            function = function.child_by_field_name("function")?;
        }

        if !matches!(function.kind(), "identifier" | "scoped_identifier") {
            return None;
        }

        self.resolve(source.node_text(function))
    }

    /// `path` in full. `None` where two `use` items bind its first name.
    pub fn resolve(&self, path: &str) -> Option<String> {
        if let Some(rooted) = path.strip_prefix("::") {
            return Some(rooted.to_owned());
        }

        let first = path.split("::").next()?;
        let Some(bound) = self.paths.get(first) else {
            return Some(path.to_owned());
        };

        let rest = path.strip_prefix(first)?;
        bound.as_ref().map(|bound| format!("{bound}{rest}"))
    }

    fn bind(&mut self, name: &str, full: &str) {
        let bound = self
            .paths
            .entry(name.to_owned())
            .or_insert_with(|| Some(full.to_owned()));

        if bound.as_deref() != Some(full) {
            *bound = None;
        }
    }
}

/// Every path the `use_declaration` `item` imports.
pub fn imported<'t>(source: &Source<'t>, item: Node<'t>) -> Vec<Imported<'t>> {
    let mut found = Vec::new();
    if let Some(argument) = item.child_by_field_name("argument") {
        collect(source, argument, "", &mut found);
    }

    found
}

fn collect<'t>(source: &Source<'t>, node: Node<'t>, prefix: &str, found: &mut Vec<Imported<'t>>) {
    let text = |name| {
        node.child_by_field_name(name)
            .map_or("", |field| source.node_text(field))
    };

    match node.kind() {
        "use_list" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                collect(source, child, prefix, found);
            }
        }
        "scoped_use_list" => {
            if let Some(list) = node.child_by_field_name("list") {
                collect(source, list, &join(prefix, text("path")), found);
            }
        }
        "use_as_clause" => found.push(Imported {
            at: node,
            name: Some(text("alias").to_owned()),
            path: join(prefix, text("path")),
        }),
        "use_wildcard" => found.push(Imported {
            at: node,
            name: None,
            path: node.named_child(0).map_or_else(
                || prefix.to_owned(),
                |path| join(prefix, source.node_text(path)),
            ),
        }),
        "identifier" | "scoped_identifier" | "self" => {
            let path = join(prefix, source.node_text(node));

            found.push(Imported {
                at: node,
                name: Some(last_segment(&path).to_owned()),
                path,
            });
        }
        _ => {}
    }
}

pub fn last_segment(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or_default()
}

/// `self` in a list is the prefix itself.
fn join(prefix: &str, path: &str) -> String {
    let path = path.trim_start_matches("::");
    match (prefix, path) {
        ("", _) => path.to_owned(),
        (_, "self") => prefix.to_owned(),
        _ => format!("{prefix}::{path}"),
    }
}
