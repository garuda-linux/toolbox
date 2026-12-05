use std::borrow::Cow;

use toolbox_cli::output::{Mark, Row};
use toolbox_core::features::boot::view::EntryRow;

use crate::out::Listing;

pub fn entry_listing(rows: &[EntryRow]) -> Listing<'_> {
    Listing {
        title: "Boot entries",
        summary: Some(rows.len().to_string()),
        head: &["ENTRY", "TITLE"],
        rows: rows
            .iter()
            .map(|row| Row::new(Mark::Blank, [row.entry.as_str(), row.title.as_str()]))
            .collect(),
        hint: (!rows.is_empty())
            .then_some(Cow::Borrowed("garuda-toolbox boot set default <entry>")),
    }
}
