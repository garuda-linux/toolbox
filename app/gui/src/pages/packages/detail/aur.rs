mod facts;

use std::sync::Arc;

use egui::Ui;
use toolbox_core::features::packages::aur::AurCatalog;
use toolbox_core::features::packages::detail::target;
use toolbox_core::features::packages::graph::dependency_name;
use toolbox_core::features::packages::list::Catalog;
use toolbox_plan::PackageName;
use toolbox_state::aur::AurPackage;
use toolbox_state::packages::Origin;

use super::super::aur::row::AurRow;
use super::super::{PackagesPage, Side};
use super::{below, catalog, gone, group_gap, header_of, loading, stacked_cards};
use crate::packages::Packages;
use crate::pages::PageContext;

pub fn header(
    page: &mut PackagesPage,
    ui: &mut Ui,
    context: &PageContext<'_>,
    package: &PackageName,
) {
    let aur = context.service::<Packages>().aur().known().map(Arc::clone);
    let entry = aur.as_ref().and_then(|aur| aur.entry(package));
    let repo = catalog(context).unwrap_or_default();
    let shown = entry.map(|entry| AurRow { entry, repo: &repo });
    header_of(page, ui, context, package, shown);
}

pub fn body(
    page: &mut PackagesPage,
    ui: &mut Ui,
    context: &PageContext<'_>,
    package: &PackageName,
) {
    let Some(aur) = context.service::<Packages>().aur().known().map(Arc::clone) else {
        loading(ui);
        return;
    };

    let Some(entry) = aur.entry(package) else {
        gone(ui, package);
        return;
    };

    let repo = catalog(context);
    let details = context
        .service::<Packages>()
        .details()
        .filter(|details| details.package == *package);

    let local = details
        .and_then(|details| details.info.known())
        .and_then(Option::as_ref)
        .filter(|info| info.installed.is_some());

    let lookup = |value: &str| lead(repo.as_deref(), &aur, value);
    let unfolded = &mut page.unfolded;
    let opened = stacked_cards(
        ui,
        |ui| facts::show(ui, entry, local),
        |ui| facts::relations(ui, unfolded, entry, &lookup),
    );

    if let Some(next) = opened {
        let side = side_of(repo.as_deref(), &aur, &next);
        page.follow(&next, side, context);
        return;
    }

    if let (Some(info), Some(details)) = (local, details) {
        group_gap(ui);
        below::files(page, ui, context, (details, info));
        group_gap(ui);
        below::history(page, ui, context, details);
    }
}

/// The package a dependency of an AUR package leads to: a repository's
/// or an installed one first, as pacman would pick it, else the AUR's.
fn lead(repo: Option<&Catalog>, aur: &AurCatalog, dependency: &str) -> Option<PackageName> {
    repo.and_then(|repo| target(repo, dependency)).or_else(|| {
        let named = PackageName::new(dependency_name(dependency)).ok()?;
        aur.entry(&named)
            .map(|entry: &AurPackage| entry.name.clone())
    })
}

/// The side `package` opens on: the AUR's when no repository offers it and
/// the AUR has it.
fn side_of(repo: Option<&Catalog>, aur: &AurCatalog, package: &PackageName) -> Side {
    let offered = repo
        .and_then(|repo| repo.entry(package))
        .is_some_and(|entry| matches!(entry.origin, Origin::Repository(_)));

    if !offered && aur.entry(package).is_some() {
        Side::Aur
    } else {
        Side::Repositories
    }
}
