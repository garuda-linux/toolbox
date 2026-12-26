//! Without a text the palette lists every page and command. With one each
//! source shows its best rows, and the section with the best row comes first.

mod apps;
mod files;
mod packages;
mod settings;
mod shell;

use std::borrow::Cow;
use std::rc::Rc;
use std::sync::Arc;

use egui::Context;
use fluent_templates::LanguageIdentifier;
use toolbox_core::features::search::Needle;
use toolbox_core::features::search::ranked::{Rank, Ranked, by_best};
use toolbox_gui_kit::icons::Icon;
use toolbox_plan::PackageName;
use toolbox_state::Snapshot;
use toolbox_state::services::UnitInfo;

pub use self::packages::reading;
use crate::appmenu::MenuState;
use crate::command::Command;
use crate::i18n;
use crate::i18n::Arg;
use crate::page::PageId;
use crate::page_ui::listed;
use crate::pages::{PageContext, QueueShown};

const CAP: usize = 5;

/// In the order sections take when their best rows fit alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Pages,
    Commands,
    Settings,
    Maintenance,
    Services,
    Configs,
    Guide,
    Apps,
    Packages,
    Aur,
}

#[derive(Clone, Debug)]
pub enum Look {
    Glyph(Icon),
    /// The picture of the app's package, or a letter tile whose colour
    /// `hue` picks, as on Discover.
    App {
        package: Option<PackageName>,
        hue: String,
    },
}

#[derive(Debug)]
pub struct Row {
    pub name: String,
    pub detail: String,
    /// The shortcut as the platform writes it, drawn as keycaps.
    pub shortcut: Option<String>,
    pub section: Section,
    pub look: Look,
    pub pick: Pick,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Run(Command),
    Expand(Section),
}

#[derive(Debug)]
enum Rest {
    /// The section ranked only its best few.
    Page(PageId, Command),
    Here,
}

pub struct Part {
    ranked: Ranked<Row>,
    rest: Rest,
}

/// What the found rows depend on, so the palette finds them again only
/// when one of these changes and not on every frame it is open.
#[derive(Debug)]
pub struct Asked {
    query: String,
    revision: u64,
    language: LanguageIdentifier,
    /// Held, so a new snapshot is told from the last by identity.
    snapshot: Arc<Snapshot>,
    boot_repair: bool,
    queue_shown: QueueShown,
    packages: packages::Lists,
    units: Option<Arc<Vec<UnitInfo>>>,
    expanded: Vec<Section>,
}

impl Asked {
    fn of(ctx: &Context, context: &PageContext<'_>, query: &str, expanded: &[Section]) -> Self {
        Self {
            query: query.to_owned(),
            expanded: expanded.to_vec(),
            revision: context.revision,
            language: i18n::language(ctx),
            snapshot: Arc::clone(context.snapshot),
            boot_repair: listed(ctx, PageId::BootRepair),
            queue_shown: queue_shown(ctx),
            packages: packages::lists(context),
            units: files::units(context).cloned(),
        }
    }

    /// Compares with what the frame has, so an open palette copies no text
    /// or list for a frame that changed nothing.
    fn unchanged(
        &self,
        ctx: &Context,
        context: &PageContext<'_>,
        query: &str,
        expanded: &[Section],
    ) -> bool {
        self.query == query
            && self.expanded == expanded
            && self.revision == context.revision
            && Arc::ptr_eq(&self.snapshot, context.snapshot)
            && self.boot_repair == listed(ctx, PageId::BootRepair)
            && self.queue_shown == queue_shown(ctx)
            && packages::unchanged(&self.packages, context)
            && same(self.units.as_ref(), files::units(context))
            && self.language == i18n::language(ctx)
    }
}

impl Section {
    pub fn label(self, ctx: &Context) -> Cow<'static, str> {
        let id = match self {
            Self::Pages => "palette-group-pages",
            Self::Commands => "palette-group-commands",
            Self::Settings => PageId::Settings.text_id(),
            Self::Services => PageId::Services.text_id(),
            Self::Configs => PageId::Configs.text_id(),
            Self::Maintenance => PageId::Maintenance.text_id(),
            Self::Guide => PageId::Guide.text_id(),
            Self::Apps => "palette-group-apps",
            Self::Packages => "palette-group-packages",
            Self::Aur => "palette-group-aur",
        };

        i18n::text(ctx, id)
    }
}

impl Part {
    /// Every hit, shown capped until expanded.
    const fn here(ranked: Ranked<Row>) -> Self {
        Self {
            ranked,
            rest: Rest::Here,
        }
    }

    const fn capped(ranked: Ranked<Row>, page: PageId, command: Command) -> Self {
        Self {
            ranked,
            rest: Rest::Page(page, command),
        }
    }

    fn section(&self) -> Option<Section> {
        self.ranked.hits.first().map(|row| row.section)
    }

    fn rows(self, ctx: &Context, expanded: &[Section]) -> Vec<Row> {
        let Some(section) = self.section() else {
            return Vec::new();
        };

        let Self { ranked, rest } = self;
        let total = ranked.total;
        let (cap, more) = match rest {
            Rest::Here if expanded.contains(&section) => (total, None),
            Rest::Here => {
                let text =
                    i18n::text_with(ctx, "palette-show-all-here", &[("count", Arg::from(total))]);

                let look = ranked.hits.first().map(|row| row.look.clone());

                (
                    CAP,
                    look.map(|look| (text.into_owned(), look, Pick::Expand(section))),
                )
            }
            Rest::Page(page, command) => {
                let shown = i18n::text(ctx, page.text_id());
                let args = [
                    ("count", Arg::from(total)),
                    ("page", Arg::from(shown.as_ref())),
                ];

                let text = i18n::text_with(ctx, "palette-show-all", &args);

                (
                    CAP,
                    Some((
                        text.into_owned(),
                        shell::page_look(page),
                        Pick::Run(command),
                    )),
                )
            }
        };

        let shown = cap.min(ranked.hits.len());
        let last = more
            .filter(|_| total > shown)
            .map(|(name, look, pick)| Row {
                name,
                detail: String::new(),
                shortcut: None,
                section,
                look,
                pick,
            });

        ranked.hits.into_iter().take(cap).chain(last).collect()
    }
}

/// Whether `kept` still is the list `now`, compared without reading them.
fn same<T>(kept: Option<&Arc<T>>, now: Option<&Arc<T>>) -> bool {
    match (kept, now) {
        (Some(kept), Some(now)) => Arc::ptr_eq(kept, now),
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// What the open page shows of the queue, as the menus read it.
fn queue_shown(ctx: &Context) -> QueueShown {
    MenuState::kept(ctx).map_or(QueueShown::Always, |state| state.queue_shown)
}

/// Kept in `found` while nothing the rows depend on differs.
pub fn cached(
    found: &mut Option<(Asked, Rc<[Row]>)>,
    ctx: &Context,
    context: &PageContext<'_>,
    query: &str,
    expanded: &[Section],
) -> Rc<[Row]> {
    if let Some((before, rows)) = found.as_ref()
        && before.unchanged(ctx, context, query, expanded)
    {
        return Rc::clone(rows);
    }

    let rows: Rc<[Row]> = matches(ctx, context, query, expanded).into();
    *found = Some((Asked::of(ctx, context, query, expanded), Rc::clone(&rows)));
    rows
}

fn best_of(parts: &[Part], section: Section) -> Option<Rank> {
    parts
        .iter()
        .find(|part| part.section() == Some(section))
        .map(|part| part.ranked.best)
}

fn matches(
    ctx: &Context,
    context: &PageContext<'_>,
    query: &str,
    expanded: &[Section],
) -> Vec<Row> {
    let needle = Needle::new(query);
    if needle.is_empty() {
        return shell::all(ctx, context);
    }

    let [pages, commands] = shell::found(ctx, context, &needle);
    let [repositories, aur] = packages::found(ctx, context, &needle, query);
    let mut parts: Vec<Part> = [
        pages,
        commands,
        settings::found(ctx, context, &needle),
        shell::maintenance(ctx, &needle),
        files::services(context, &needle, query),
        files::config_files(ctx, context, &needle),
        shell::guide(ctx, &needle),
        apps::found(ctx, context, &needle, query),
        repositories,
        aur,
    ]
    .into_iter()
    .flatten()
    .collect();

    // A package of the AUR never comes before the repositories' ones.
    let packages = best_of(&parts, Section::Packages);
    by_best(&mut parts, |part| match part.section() {
        Some(Section::Aur) => packages.map_or(part.ranked.best, |best| best.max(part.ranked.best)),
        _ => part.ranked.best,
    });

    parts
        .into_iter()
        .flat_map(|part| part.rows(ctx, expanded))
        .collect()
}
