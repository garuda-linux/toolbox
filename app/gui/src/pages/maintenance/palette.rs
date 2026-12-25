//! The page's entries in the command palette: every operation, tool and
//! repair, and the settings reset, each with the tab that holds it.

use toolbox_core::ChangeSet;
use toolbox_core::features::maintenance::page::{operations, repairs, tools};

use super::Tab;

/// The text id of each entry's name, of its description, which the search
/// looks at too, and its tab, in the page's order.
pub fn entries() -> Vec<(&'static str, Option<&'static str>, Tab)> {
    let operations = operations(&ChangeSet::default()).into_iter().map(|row| {
        let operation = row.operation;
        (
            operation.text_id(),
            Some(operation.detail_id()),
            Tab::Common,
        )
    });

    let tools = tools(|_| false)
        .into_iter()
        .map(|row| (row.tool.text_id(), None, Tab::Common));

    let repairs = repairs(|_| false).into_iter().map(|row| {
        let repair = row.repair;
        (repair.text_id(), Some(repair.detail_id()), Tab::Repairs)
    });

    let reset = ("maintenance-tab-reset", None, Tab::Reset);

    operations
        .chain(tools)
        .chain(core::iter::once(reset))
        .chain(repairs)
        .collect()
}
