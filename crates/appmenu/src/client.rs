//! A menu client as Plasma's, for the self-test, which clicks the window's
//! menu by an item's label.

#[cfg(test)]
mod tests;

use zbus::{Connection, Variant};

use crate::Error;
use crate::layout::ROOT;
use crate::server::PATH;
use crate::wire::{CLICKED, Item};

/// dbusmenu's `recursionDepth` for every level below the parent.
const ALL_LEVELS: i32 = -1;

#[zbus::proxy(interface = "com.canonical.dbusmenu")]
trait DbusMenuClient {
    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        property_names: &[&str],
    ) -> zbus::Result<(u32, Item)>;

    fn event(
        &self,
        id: i32,
        event_id: &str,
        data: &Variant<'_>,
        timestamp: u32,
    ) -> zbus::Result<()>;
}

/// Clicks the enabled item labelled `label` in the menu `service` serves.
/// `false` when the menu has no such item.
///
/// # Errors
///
/// When the menu cannot be read or refuses the click.
pub async fn click(connection: &Connection, service: &str, label: &str) -> Result<bool, Error> {
    let menu = DbusMenuClientProxy::new(connection, service, PATH).await?;
    let (_, root) = menu
        .get_layout(ROOT, ALL_LEVELS, &["label", "enabled"])
        .await?;

    let Some(id) = find(&root, label)? else {
        return Ok(false);
    };

    menu.event(id, CLICKED, &Variant::from(0_i32), 0).await?;
    Ok(true)
}

fn find(item: &Item, label: &str) -> Result<Option<i32>, Error> {
    let shown = item
        .properties
        .get("label")
        .and_then(|value| String::try_from(value.try_clone().ok()?).ok())
        .map(|escaped| escaped.replace("__", "_"));

    let enabled = item
        .properties
        .get("enabled")
        .and_then(|value| bool::try_from(value).ok())
        .unwrap_or(true);

    if enabled && shown.as_deref() == Some(label) {
        return Ok(Some(item.id));
    }

    for child in &item.children {
        if let Some(id) = find(&Item::try_from(child.try_clone()?)?, label)? {
            return Ok(Some(id));
        }
    }

    Ok(None)
}
