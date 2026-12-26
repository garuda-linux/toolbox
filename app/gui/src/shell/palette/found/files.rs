//! The files of the Config Files page and the system's services.

use std::sync::Arc;

use egui::Context;
use toolbox_catalog::ConfigSection;
use toolbox_core::features::search::Needle;
use toolbox_core::features::search::ranked::{Rank, top};
use toolbox_plan::{ConfigEntryLocation, UnitScope};
use toolbox_state::services::UnitInfo;

use super::shell::page_look;
use super::{CAP, Part, Pick, Row, Section};
use crate::command::Reveal;
use crate::configs::Configs;
use crate::page::PageId;
use crate::pages::{PageContext, configs};
use crate::units::Units;

pub fn units<'a>(context: &'a PageContext<'_>) -> Option<&'a Arc<Vec<UnitInfo>>> {
    context.service::<Units>().get(UnitScope::System).latest()
}

pub fn services(context: &PageContext<'_>, needle: &Needle, query: &str) -> Option<Part> {
    let ranked = units(context)?.iter().filter_map(|unit| {
        let name = unit.name.as_str();
        let stem = name.strip_suffix(".service").unwrap_or(name);
        let rank = needle
            .rank(stem)
            .or_else(|| needle.rank(name))
            .or_else(|| needle.finds(unit).then_some(Rank::InText))?;

        Some((rank, unit))
    });

    let best = top(ranked, CAP)?.map(|unit| Row {
        name: unit.name.to_string(),
        detail: unit.description.to_string(),
        shortcut: None,
        section: Section::Services,
        look: page_look(PageId::Services),
        pick: Pick::Run(
            Reveal::Listed {
                page: PageId::Services,
                search: unit.name.to_string(),
            }
            .into(),
        ),
    });

    let all = Reveal::Listed {
        page: PageId::Services,
        search: query.trim().to_owned(),
    };

    Some(Part::capped(best, PageId::Services, all.into()))
}

pub fn config_files(ctx: &Context, context: &PageContext<'_>, needle: &Needle) -> Option<Part> {
    let catalog = context.service::<Configs>().catalog().as_ref().ok()?;
    let ranked = catalog
        .sections()
        .iter()
        .flat_map(ConfigSection::entries)
        .filter_map(|entry| {
            let name = configs::entry_name(ctx, entry);
            let path = match entry.location() {
                ConfigEntryLocation::Home(path) => format!("~/{path}"),
                ConfigEntryLocation::Root(path) => path.to_string(),
            };

            let rank = needle.rank_beside(&name, &path)?;
            let row = Row {
                pick: Pick::Run(
                    Reveal::Listed {
                        page: PageId::Configs,
                        search: name.clone(),
                    }
                    .into(),
                ),
                name,
                detail: path,
                shortcut: None,
                section: Section::Configs,
                look: page_look(PageId::Configs),
            };

            Some((rank, row))
        });

    top(ranked, usize::MAX).map(Part::here)
}
