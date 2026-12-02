use core::fmt::Write as _;
use std::borrow::Cow;

use toolbox_cli::output::{Mark, Row};
use toolbox_core::features::boot::view::EntryRow;
use toolbox_core::features::kernels::DkmsState;
use toolbox_plan::KernelRelease;

use super::ModuleRow;
use crate::out::Listing;

pub fn module_listing<'a>(rows: &[&'a ModuleRow]) -> Listing<'a> {
    let mark = |state: DkmsState| match state {
        DkmsState::Built | DkmsState::Installed => Mark::On,
        DkmsState::Broken => Mark::Problem,
        DkmsState::Added => Mark::Off,
    };

    let built = rows
        .iter()
        .filter(|row| mark(row.state) == Mark::On)
        .count();

    let broken = rows
        .iter()
        .filter(|row| row.state == DkmsState::Broken)
        .count();

    let mut summary = format!("{}, {built} built", rows.len());
    if broken > 0 {
        write!(summary, ", {broken} broken").ok();
    }

    Listing {
        title: "DKMS modules",
        summary: Some(summary),
        head: &[],
        rows: rows
            .iter()
            .map(|row| {
                let kernel = row.kernel.as_ref().map_or("", KernelRelease::as_str);
                let cells = [
                    row.module.as_str(),
                    row.version.as_str(),
                    kernel,
                    row.state.into(),
                ];

                Row::new(mark(row.state), cells)
            })
            .collect(),
        hint: (built < rows.len()).then_some(Cow::Borrowed("garuda-toolbox dkms build")),
    }
}

pub fn entry_listing(rows: &[EntryRow]) -> Listing<'_> {
    Listing {
        title: "Boot entries",
        summary: Some(rows.len().to_string()),
        head: &["ENTRY", "TITLE"],
        rows: rows
            .iter()
            .map(|row| Row::new(Mark::Blank, [&row.entry, row.title.as_str()]))
            .collect(),
        hint: (!rows.is_empty())
            .then_some(Cow::Borrowed("garuda-toolbox boot set default <entry>")),
    }
}
