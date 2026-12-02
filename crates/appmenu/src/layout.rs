//! The menu as dbusmenu numbers it: the root is 0, then each menu and its
//! entries in order.

#[cfg(test)]
mod tests;

use crate::Error;
use crate::menu::{Entry, Item, Menu, Shortcut, Toggle};

pub const ROOT: i32 = 0;

pub struct Layout<A> {
    nodes: Vec<Node<A>>,
}

pub struct Node<A> {
    pub kind: Kind<A>,
    pub children: Vec<i32>,
    pub props: Props,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Props {
    pub label: Option<String>,
    pub enabled: bool,
    pub toggle: Toggle,
    pub shortcut: Option<Shortcut>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Kind<A> {
    Item(A),
    Separator,
    Submenu,
}

impl<A> Layout<A> {
    pub fn of(menu: Menu<A>) -> Result<Self, Error> {
        let mut layout = Self {
            nodes: vec![Node::parent(None)],
        };

        for submenu in menu.menus {
            let id = layout.push(ROOT, Node::parent(Some(submenu.label)))?;
            for entry in submenu.entries {
                let node = match entry {
                    Entry::Item(item) => Node::item(item),
                    Entry::Separator => Node::separator(),
                };

                layout.push(id, node)?;
            }
        }

        Ok(layout)
    }

    pub fn node(&self, id: i32) -> Option<&Node<A>> {
        self.nodes.get(usize::try_from(id).ok()?)
    }

    pub fn nodes(&self) -> impl Iterator<Item = (i32, &Node<A>)> {
        (0_i32..).zip(&self.nodes)
    }

    /// Whether a client that read `old` only needs the changed properties.
    pub fn same_shape(&self, old: &Self) -> bool {
        self.nodes.len() == old.nodes.len()
            && self
                .nodes
                .iter()
                .zip(&old.nodes)
                .all(|(new, old)| new.same_shape_as(old))
    }

    pub fn changed<'a>(&'a self, old: &'a Self) -> impl Iterator<Item = (i32, &'a Node<A>)> {
        self.nodes()
            .zip(&old.nodes)
            .filter(|((_, new), old)| new.props != old.props)
            .map(|((id, new), _)| (id, new))
    }

    fn push(&mut self, parent: i32, node: Node<A>) -> Result<i32, Error> {
        let id = i32::try_from(self.nodes.len())?;
        self.nodes.push(node);
        if let Some(parent) = usize::try_from(parent)
            .ok()
            .and_then(|index| self.nodes.get_mut(index))
        {
            parent.children.push(id);
        }

        Ok(id)
    }
}

impl<A> Node<A> {
    const fn parent(label: Option<String>) -> Self {
        Self::with(Kind::Submenu, Props::new(label))
    }

    const fn separator() -> Self {
        Self::with(Kind::Separator, Props::new(None))
    }

    fn item(item: Item<A>) -> Self {
        let mut props = Props::new(Some(item.label));
        props.enabled = item.enabled;
        props.toggle = item.toggle;
        props.shortcut = item.shortcut;
        Self::with(Kind::Item(item.action), props)
    }

    const fn with(kind: Kind<A>, props: Props) -> Self {
        Self {
            kind,
            children: Vec::new(),
            props,
        }
    }

    /// What a client keeps between two layouts: the numbering, the kinds and
    /// which properties exist at all.
    fn same_shape_as(&self, old: &Self) -> bool {
        self.children == old.children
            && core::mem::discriminant(&self.kind) == core::mem::discriminant(&old.kind)
            && self.props.toggle.kind() == old.props.toggle.kind()
            && self.props.shortcut.is_some() == old.props.shortcut.is_some()
    }
}

impl Props {
    const fn new(label: Option<String>) -> Self {
        Self {
            label,
            enabled: true,
            toggle: Toggle::None,
            shortcut: None,
        }
    }
}
