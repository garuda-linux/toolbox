//! The repositories' packages and, while the AUR is on, the AUR's.

use std::sync::Arc;

use egui::Context;
use toolbox_core::features::packages::aur::AurCatalog;
use toolbox_core::features::packages::list::Catalog;
use toolbox_core::features::search::Needle;
use toolbox_core::features::search::ranked::top;
use toolbox_plan::PackageName;
use toolbox_state::parts::InstalledPackages;

use super::{CAP, Look, Part, Pick, Row, Section};
use crate::command::Reveal;
use crate::i18n;
use crate::packages::Packages;
use crate::page::PageId;
use crate::pages::PageContext;
use crate::pages::packages::{Side, repository};
use crate::read::Read;

/// Kept so the palette finds its rows again once a read lands.
pub(super) type Lists = (Option<Arc<Catalog>>, Option<Arc<AurCatalog>>);

type Current<'a> = (Option<&'a Arc<Catalog>>, Option<&'a Arc<AurCatalog>>);

fn current<'a>(context: &'a PageContext<'_>) -> Current<'a> {
    let service = context.service::<Packages>();
    let aur = context.shows_aur().then(|| service.aur().known()).flatten();
    (service.index().known(), aur)
}

pub fn lists(context: &PageContext<'_>) -> Lists {
    let (index, aur) = current(context);
    (index.cloned(), aur.cloned())
}

/// Whether `kept` still holds the lists `context` shows, compared without
/// taking them.
pub fn unchanged(kept: &Lists, context: &PageContext<'_>) -> bool {
    fn same<T>(kept: Option<&Arc<T>>, now: Option<&Arc<T>>) -> bool {
        match (kept, now) {
            (Some(kept), Some(now)) => Arc::ptr_eq(kept, now),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        }
    }

    let (index, aur) = current(context);
    same(kept.0.as_ref(), index) && same(kept.1.as_ref(), aur)
}

/// Whether a list the palette looks in is still being read, so nothing
/// found is no answer yet.
pub fn reading(context: &PageContext<'_>) -> bool {
    const fn waits<T>(read: &Read<T>) -> bool {
        matches!(read, Read::NotAsked | Read::Loading)
    }

    let service = context.service::<Packages>();
    waits(service.index()) || (context.shows_aur() && waits(service.aur()))
}

pub fn found(
    ctx: &Context,
    context: &PageContext<'_>,
    needle: &Needle,
    query: &str,
) -> [Option<Part>; 2] {
    let (index, aur) = lists(context);
    let installed = context.snapshot.part::<InstalledPackages>();
    let detail = |source: String, name: &PackageName| {
        if installed.is_some_and(|installed| installed.0.contains(name)) {
            format!("{source} · {}", i18n::text(ctx, "packages-installed"))
        } else {
            source
        }
    };

    let repositories = index.and_then(|catalog| {
        let best = top(catalog.ranked(needle), CAP)?.map(|entry| {
            let shown = detail(repository(ctx, &entry.origin), &entry.name);
            row(&entry.name, shown, Side::Repositories)
        });

        let all = Reveal::Packages {
            search: query.trim().to_owned(),
            side: Side::Repositories,
        };

        Some(Part::capped(best, PageId::Packages, all.into()))
    });

    let from_aur = aur.and_then(|catalog| {
        let entries = catalog.entries();
        let found = catalog
            .ranked(needle)
            .filter_map(|(rank, place)| Some((rank, &entries.get(place)?.name)));

        let best = top(found, CAP)?.map(|name| {
            let shown = detail(i18n::text(ctx, "packages-tag-aur").into_owned(), name);
            row(name, shown, Side::Aur)
        });

        let all = Reveal::Packages {
            search: query.trim().to_owned(),
            side: Side::Aur,
        };

        Some(Part::capped(best, PageId::Packages, all.into()))
    });

    [repositories, from_aur]
}

fn row(name: &PackageName, detail: String, side: Side) -> Row {
    Row {
        name: name.as_str().to_owned(),
        detail,
        shortcut: None,
        section: match side {
            Side::Repositories => Section::Packages,
            Side::Aur => Section::Aur,
        },
        look: Look::App {
            package: Some(name.clone()),
            hue: name.as_str().to_owned(),
        },
        pick: Pick::Run(
            Reveal::Package {
                name: name.clone(),
                side,
            }
            .into(),
        ),
    }
}
