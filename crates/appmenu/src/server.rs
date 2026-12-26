//! `com.canonical.dbusmenu`, as libdbusmenu and Plasma's menu read it.
//!
//! Any process of the user can call it. An event only hands over the
//! action of an enabled item it names, and the app decides what to do.

#[cfg(test)]
mod tests;

use std::fmt;

use zbus::object_server::{InterfaceRef, SignalEmitter};
use zbus::{Connection, OwnedVariant, fdo};

use crate::Error;
use crate::layout::{Kind, Layout, Node, ROOT};
use crate::menu::Menu;
use crate::wire::{self, Item, Properties};

/// Where the menu is served, as Qt serves its own.
pub const PATH: &str = "/MenuBar";

/// A menu served on a connection. Dropping it leaves the menu served
/// until the connection closes.
pub struct Exported<A> {
    connection: Connection,
    served: InterfaceRef<DbusMenu<A>>,
}

struct DbusMenu<A> {
    /// Raised with every new shape, so a client knows to read it again.
    revision: u32,
    layout: Layout<A>,
    clicks: Box<dyn Fn(A) + Send + Sync>,
}

impl<A> fmt::Debug for Exported<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exported")
            .field("connection", &self.connection)
            .finish_non_exhaustive()
    }
}

impl<A: Clone + Send + Sync + 'static> Exported<A> {
    /// Serves `menu` at [`PATH`] on `connection`. `clicks` runs on the
    /// bus's threads while zbus holds the menu's lock, so it must not wait
    /// on [`Self::update`], which takes that lock to write.
    ///
    /// # Errors
    ///
    /// When the menu is too large to number or the path is taken.
    pub async fn serve(
        connection: Connection,
        menu: Menu<A>,
        clicks: impl Fn(A) + Send + Sync + 'static,
    ) -> Result<Self, Error> {
        let dbusmenu = DbusMenu {
            revision: 1,
            layout: Layout::of(menu)?,
            clicks: Box::new(clicks),
        };

        let object_server = connection.object_server();
        object_server.at(PATH, dbusmenu).await?;
        let served = object_server.interface::<_, DbusMenu<A>>(PATH).await?;

        Ok(Self { connection, served })
    }

    /// Shows `menu` from now on. A client that already read the menu
    /// hears only what changed, or to read it again when its shape did.
    ///
    /// # Errors
    ///
    /// When the menu is too large to number or a signal cannot be sent.
    pub async fn update(&self, menu: Menu<A>) -> Result<(), Error> {
        let new = Layout::of(menu)?;
        let news = {
            let mut served = self.served.get_mut().await;
            let news = if new.same_shape(&served.layout) {
                let updated = new
                    .changed(&served.layout)
                    .map(|(id, node)| Ok((id, wire::properties(node, &[])?)))
                    .collect::<zbus::Result<Vec<_>>>()?;

                News::Properties(updated)
            } else {
                served.revision = served.revision.wrapping_add(1);
                News::Layout(served.revision)
            };

            served.layout = new;
            news
        };

        let emitter = self.served.signal_emitter();
        match news {
            News::Properties(updated) if updated.is_empty() => {}
            News::Properties(updated) => {
                DbusMenu::<A>::items_properties_updated(emitter, updated, Vec::new()).await?;
            }
            News::Layout(revision) => {
                DbusMenu::<A>::layout_updated(emitter, revision, ROOT).await?;
            }
        }

        Ok(())
    }

    pub const fn connection(&self) -> &Connection {
        &self.connection
    }
}

enum News {
    Properties(Vec<(i32, Properties)>),
    Layout(u32),
}

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl<A: Clone + Send + Sync + 'static> DbusMenu<A> {
    #[zbus(signal)]
    async fn items_properties_updated(
        emitter: &SignalEmitter<'_>,
        updated_props: Vec<(i32, Properties)>,
        removed_props: Vec<(i32, Vec<String>)>,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn layout_updated(
        emitter: &SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;

    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands the arguments of a method over owned"
    )]
    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        property_names: Vec<String>,
    ) -> fdo::Result<(u32, Item)> {
        let node = known(&self.layout, parent_id)?;
        let item = wire::item(
            &self.layout,
            parent_id,
            node,
            recursion_depth,
            &property_names,
        )?;

        Ok((self.revision, item))
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands the arguments of a method over owned"
    )]
    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        property_names: Vec<String>,
    ) -> fdo::Result<Vec<(i32, Properties)>> {
        let asked: Vec<i32> = if ids.is_empty() {
            self.layout.nodes().map(|(id, _)| id).collect()
        } else {
            ids
        };

        let mut found = Vec::new();
        for id in asked {
            if let Some(node) = self.layout.node(id) {
                found.push((id, wire::properties(node, &property_names)?));
            }
        }

        Ok(found)
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands the arguments of a method over owned"
    )]
    fn get_property(&self, id: i32, name: String) -> fdo::Result<OwnedVariant> {
        let node = known(&self.layout, id)?;
        wire::properties(node, core::slice::from_ref(&name))?
            .remove(&name)
            .ok_or_else(|| fdo::Error::InvalidArgs(format!("item {id} has no property {name}")))
    }

    #[expect(
        clippy::needless_pass_by_value,
        unused_variables,
        reason = "the specification's arguments, which zbus hands over owned and the menu needs no data or time of"
    )]
    fn event(
        &self,
        id: i32,
        event_id: String,
        data: OwnedVariant,
        timestamp: u32,
    ) -> fdo::Result<()> {
        if let Some(action) = clicked(known(&self.layout, id)?, &event_id) {
            (self.clicks)(action);
        }

        Ok(())
    }

    /// The ids it did not know. An error when it knew none of them.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands the arguments of a method over owned"
    )]
    fn event_group(&self, events: Vec<(i32, String, OwnedVariant, u32)>) -> fdo::Result<Vec<i32>> {
        let mut missing = Vec::new();
        let mut actions = Vec::new();
        for (id, event_id, _, _) in &events {
            match self.layout.node(*id) {
                Some(node) => actions.extend(clicked(node, event_id)),
                None => missing.push(*id),
            }
        }

        if !events.is_empty() && missing.len() == events.len() {
            return Err(fdo::Error::InvalidArgs(
                "no item of the group exists".into(),
            ));
        }

        for action in actions {
            (self.clicks)(action);
        }

        Ok(missing)
    }

    /// The menu is always up to date, so nothing needs a new layout.
    fn about_to_show(&self, id: i32) -> fdo::Result<bool> {
        known(&self.layout, id).map(|_| false)
    }

    fn about_to_show_group(&self, ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        let missing = ids
            .into_iter()
            .filter(|id| self.layout.node(*id).is_none())
            .collect();

        (Vec::new(), missing)
    }

    #[expect(
        clippy::unused_self,
        reason = "the specification's property, constant here"
    )]
    #[zbus(property)]
    const fn version(&self) -> u32 {
        3
    }

    #[expect(
        clippy::unused_self,
        reason = "the specification's property, constant here"
    )]
    #[zbus(property)]
    fn text_direction(&self) -> String {
        "ltr".into()
    }

    #[expect(
        clippy::unused_self,
        reason = "the specification's property, constant here"
    )]
    #[zbus(property)]
    fn status(&self) -> String {
        "normal".into()
    }

    #[expect(
        clippy::unused_self,
        reason = "the specification's property, constant here"
    )]
    #[zbus(property)]
    const fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }
}

fn known<A>(layout: &Layout<A>, id: i32) -> fdo::Result<&Node<A>> {
    layout
        .node(id)
        .ok_or_else(|| fdo::Error::InvalidArgs(format!("no item {id}")))
}

/// The action a click on `node` runs: none for a menu, a separator or a
/// disabled item.
fn clicked<A>(node: &Node<A>, event_id: &str) -> Option<A>
where
    A: Clone,
{
    match &node.kind {
        Kind::Item(action) if event_id == wire::CLICKED && node.props.enabled => {
            Some(action.clone())
        }
        Kind::Item(_) | Kind::Separator | Kind::Submenu => None,
    }
}
