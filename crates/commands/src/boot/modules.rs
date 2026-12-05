//! `dkms list`: what dkms says, and the builds it lacks for an installed
//! kernel with headers, as the Kernels page shows them.

use core::fmt::Write as _;
use std::borrow::Cow;

use serde::Serialize;
use toolbox_cli::output::{Mark, Row};
use toolbox_core::features::kernels::view::{BootMenus, Listing as Kernels};
use toolbox_plan::{DkmsModuleName, DkmsVersion, KernelRelease};
use toolbox_state::Snapshot;
use toolbox_state::kernels::{DkmsEntry, DkmsState};

use crate::out::Listing;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ModuleRow {
    #[serde(rename = "id")]
    pub module: DkmsModuleName,
    pub version: DkmsVersion,
    /// `null` in JSON for a module built for no kernel.
    pub kernel: Option<KernelRelease>,
    pub state: DkmsRowState,
}

/// dkms's own word, or `missing` for a kernel dkms does not name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, strum::IntoStaticStr)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum DkmsRowState {
    Added,
    Built,
    Installed,
    Broken,
    Missing,
}

impl From<DkmsState> for DkmsRowState {
    fn from(state: DkmsState) -> Self {
        match state {
            DkmsState::Added => Self::Added,
            DkmsState::Built => Self::Built,
            DkmsState::Installed => Self::Installed,
            DkmsState::Broken => Self::Broken,
        }
    }
}

/// Each missing build stands under the last line of its module.
pub fn modules(entries: &[DkmsEntry], snapshot: &Snapshot) -> Vec<ModuleRow> {
    let mut rows: Vec<ModuleRow> = entries
        .iter()
        .map(|entry| ModuleRow {
            module: entry.module.clone(),
            version: entry.version.clone(),
            kernel: entry.kernel.clone(),
            state: entry.state.into(),
        })
        .collect();

    let missing = Kernels::of(snapshot, BootMenus::default())
        .map(|kernels| kernels.missing(entries))
        .unwrap_or_default();

    for build in missing {
        let after = rows
            .iter()
            .rposition(|row| row.module == build.module)
            .map_or(rows.len(), |last| last + 1);

        let row = ModuleRow {
            module: build.module,
            version: build.version,
            kernel: Some(build.kernel),
            state: DkmsRowState::Missing,
        };

        rows.insert(after, row);
    }

    rows
}

pub fn module_listing<'a>(rows: &[&'a ModuleRow]) -> Listing<'a> {
    let mark = |state: DkmsRowState| match state {
        DkmsRowState::Built | DkmsRowState::Installed => Mark::On,
        DkmsRowState::Broken => Mark::Problem,
        DkmsRowState::Added | DkmsRowState::Missing => Mark::Off,
    };

    let count = |state: DkmsRowState| rows.iter().filter(|row| row.state == state).count();
    let built = rows
        .iter()
        .filter(|row| mark(row.state) == Mark::On)
        .count();

    let mut summary = format!("{}, {built} built", rows.len());
    for state in [DkmsRowState::Broken, DkmsRowState::Missing] {
        let many = count(state);
        if many > 0 {
            let word: &str = state.into();
            write!(summary, ", {many} {word}").ok();
        }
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
