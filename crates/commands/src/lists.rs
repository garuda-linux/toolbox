//! The `list` commands' rows: what the pages show, as plain values for a
//! table or `--json`. Read from the same snapshot, catalogs and core
//! functions as the pages, so both always agree.

#[cfg(test)]
mod tests;

pub mod listing;

use serde::Serialize;
use toolbox_catalog::{SectionId, ToggleCatalog};
use toolbox_cli::args::TogglePage;
use toolbox_core::ChangeSet;
use toolbox_core::features::discover::Apps;
use toolbox_core::features::kernels::kernels_of;
use toolbox_core::features::kernels::view::{BootMenus, DefaultKernel, Listing};
use toolbox_core::features::locales::all_rows;
use toolbox_core::features::toggles::shown::sections;
use toolbox_core::features::toggles::{is_offered, state};
use toolbox_core::features::users::accounts;
use toolbox_plan::{
    EntryId, GroupName, HomeDirectory, LocaleName, PEOPLE, PackageName, ShellPath, Toggle,
    UnitName, UserName,
};
use toolbox_services::page::PageId;
use toolbox_state::Snapshot;
use toolbox_state::services::{ActiveState, FileState, UnitInfo};
use toolbox_text::OutsideText;

#[derive(Clone, Debug, Serialize)]
pub struct ServiceRow {
    #[serde(rename = "id")]
    pub name: UnitName,
    /// systemd's `ActiveState`, written as `active` or `failed`.
    #[serde(serialize_with = "as_str")]
    pub active: ActiveState,
    /// systemd's `SubState`, such as `running` or `exited`.
    #[serde(rename = "sub_state")]
    pub state: String,
    pub at_boot: bool,
    /// systemd's `UnitFileState`, written as `enabled`, `disabled` or `masked`.
    #[serde(serialize_with = "as_str")]
    pub file_state: FileState,
    /// `None` when neither systemd nor the unit file names one.
    pub description: Option<OutsideText>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ToggleRow {
    pub page: &'static str,
    #[serde(serialize_with = "serialize_section")]
    pub section: SectionId,
    pub id: EntryId,
    pub name: String,
    /// `None` when the system part was not read. JSON has it as `on`:
    /// true, false, or null for unknown.
    #[serde(
        rename = "on",
        serialize_with = "toolbox_plan::option_as_bool::serialize"
    )]
    pub state: Option<Toggle>,
    /// Whether it can be switched now: its requirement holds.
    pub available: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct KernelRow {
    #[serde(rename = "id")]
    pub name: PackageName,
    pub version: String,
    pub installed: bool,
    pub running: bool,
    /// Whether the boot menu starts it first. `None` while the menu is not
    /// read, so the answer never names a default it does not know.
    pub default: Option<bool>,
    pub headers: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct LocaleRow {
    #[serde(rename = "id")]
    pub locale: LocaleName,
    pub charset: String,
    pub name: Option<String>,
    pub enabled: bool,
    pub system: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct UserRow {
    #[serde(rename = "id")]
    pub name: UserName,
    pub uid: u32,
    /// `None` for an account without one.
    #[serde(rename = "name")]
    pub full_name: Option<OutsideText>,
    #[serde(serialize_with = "toolbox_text::serialize_text")]
    pub home: Result<HomeDirectory, OutsideText>,
    #[serde(serialize_with = "toolbox_text::serialize_text")]
    pub shell: Result<ShellPath, OutsideText>,
}

#[derive(Clone, Debug, Serialize)]
pub struct GroupRow {
    #[serde(rename = "id")]
    pub name: GroupName,
    pub gid: u32,
    pub members: Vec<UserName>,
    pub system: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// The people's accounts and root.
    People,
    All,
}

impl ToggleRow {
    /// `on`, `off`, or `unknown` when the system part was not read.
    pub fn label(&self) -> &'static str {
        self.state.map_or("unknown", Into::into)
    }
}

/// The units as the page lists them, without the templates.
pub fn services(units: Vec<UnitInfo>) -> Vec<ServiceRow> {
    let mut rows: Vec<ServiceRow> = units
        .into_iter()
        .filter(|unit| !unit.name.is_template())
        .map(|unit| ServiceRow {
            name: unit.name,
            active: unit.active,
            state: unit.sub_state,
            at_boot: matches!(unit.file_state, FileState::Enabled),
            file_state: unit.file_state,
            description: Some(unit.description).filter(|text| !text.as_str().is_empty()),
        })
        .collect();

    rows.sort_by(|left, right| left.name.cmp(&right.name));
    rows
}

/// The entries each page offers on this system and desktop, in page order.
pub fn toggles(
    pages: &[(TogglePage, &ToggleCatalog)],
    snapshot: &Snapshot,
    desktops: &[String],
) -> Vec<ToggleRow> {
    let changes = ChangeSet::default();

    pages
        .iter()
        .flat_map(|(page, catalog)| {
            sections(catalog, snapshot, &changes, desktops)
                .into_iter()
                .flat_map(move |section| {
                    section.entries.into_iter().map(move |entry| ToggleRow {
                        page: page_id(*page),
                        section: section.section.id().clone(),
                        id: entry.entry.id().clone(),
                        name: entry.entry.title().to_owned(),
                        state: entry.state.system,
                        available: entry.state.available,
                    })
                })
        })
        .collect()
}

/// The apps the system offers, of one category or all.
pub fn apps(apps: &Apps, category: Option<&str>, snapshot: &Snapshot) -> Vec<ToggleRow> {
    let changes = ChangeSet::default();

    apps.all()
        .filter(|hit| category.is_none_or(|id| hit.category.id().as_str() == id))
        .filter(|hit| is_offered(hit.entry, snapshot, &changes))
        .map(|hit| {
            let entry = state(hit.catalog, hit.entry, snapshot, &changes);
            ToggleRow {
                page: "apps",
                section: hit.category.id().clone(),
                id: hit.entry.id().clone(),
                name: hit.entry.title().to_owned(),
                state: entry.system,
                available: entry.available,
            }
        })
        .collect()
}

/// `None` without the kernel packages: pacman's databases were not read.
pub fn kernels(snapshot: &Snapshot, menus: BootMenus<'_>) -> Option<Vec<KernelRow>> {
    let (listed, booted) = kernels_of(snapshot)?;
    let listing = Listing::of(snapshot, menus)?;
    let default = listing.default_kernel();

    Some(
        listed
            .into_iter()
            .map(|kernel| KernelRow {
                running: booted.as_ref() == Some(&kernel.name),
                default: match default {
                    DefaultKernel::Unread => None,
                    DefaultKernel::NoKernel => Some(false),
                    DefaultKernel::Kernel(name) => Some(name == &kernel.name),
                },
                installed: kernel.installed.is_some(),
                version: kernel.installed.unwrap_or(kernel.version),
                name: kernel.name,
                headers: kernel.headers_installed,
            })
            .collect(),
    )
}

/// The enabled locales, then the others, each by code. The page sorts by
/// the language's name, which the listing does not show.
pub fn locales(snapshot: &Snapshot) -> Vec<LocaleRow> {
    let mut rows = all_rows(snapshot, &ChangeSet::default());
    rows.sort_by_cached_key(|row| {
        let locale = row.entry.locale.as_str();
        let code = locale.split_once('.').map_or(locale, |(code, _)| code);

        (!row.enabled, code.to_lowercase())
    });

    rows.into_iter()
        .map(|row| LocaleRow {
            locale: row.entry.locale,
            charset: row.entry.charset.to_string(),
            name: row.name.map(|name| {
                if name.territory.is_empty() {
                    name.language
                } else {
                    format!("{} ({})", name.language, name.territory)
                }
            }),
            enabled: row.enabled,
            system: row.system,
        })
        .collect()
}

/// `None` without the accounts.
pub fn users(snapshot: &Snapshot) -> Option<Vec<UserRow>> {
    let found = accounts(snapshot).ok()?;

    let mut rows: Vec<UserRow> = found
        .users
        .iter()
        .map(|user| UserRow {
            name: user.name.clone(),
            uid: user.uid,
            full_name: Some(toolbox_text::plain(user.full_name())).filter(|name| !name.is_empty()),
            home: user.home.clone(),
            shell: user.shell.clone(),
        })
        .collect();

    rows.sort_by_key(|row| row.uid);
    Some(rows)
}

/// The accounts `shown` names, and how many system accounts stayed out.
pub fn people(rows: Vec<UserRow>, shown: Shown) -> (Vec<UserRow>, usize) {
    if shown == Shown::All {
        return (rows, 0);
    }

    let total = rows.len();
    let kept: Vec<UserRow> = rows
        .into_iter()
        .filter(|row| row.uid == 0 || PEOPLE.contains(&row.uid))
        .collect();

    let hidden = total - kept.len();
    (kept, hidden)
}

/// `None` without the accounts.
pub fn groups(snapshot: &Snapshot) -> Option<Vec<GroupRow>> {
    let found = accounts(snapshot).ok()?;

    let mut rows: Vec<GroupRow> = found
        .groups
        .iter()
        .map(|group| GroupRow {
            name: group.name.clone(),
            gid: group.gid,
            members: group.members.iter().cloned().collect(),
            system: group.is_system(),
        })
        .collect();

    rows.sort_by_key(|row| row.gid);
    Some(rows)
}

/// The page's id, as the window's `--page` takes it.
fn page_id(page: TogglePage) -> &'static str {
    match page {
        TogglePage::Components => PageId::Components,
        TogglePage::Tweaks => PageId::SystemSettings,
        TogglePage::Gaming => PageId::Gaming,
        TogglePage::Setup => PageId::Setup,
    }
    .slug()
}

/// A state as its strum string, which the page's code and the JSON share.
pub fn as_str<T, S>(value: &T, serializer: S) -> Result<S::Ok, S::Error>
where
    T: Copy + Into<&'static str>,
    S: serde::Serializer,
{
    serializer.serialize_str((*value).into())
}

fn serialize_section<S>(section: &SectionId, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_str(section.as_str())
}
