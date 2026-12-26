//! The switches and pickers of the pages with a search of their own, and the
//! app's settings.

use egui::Context;
use toolbox_core::features::search::Needle;
use toolbox_core::features::search::ranked::top;

use super::shell::page_look;
use super::{Part, Pick, Row, Section};
use crate::catalogs::CatalogId;
use crate::command::{Command, Reveal, UiCommand};
use crate::i18n;
use crate::page::PageId;
use crate::pages::toggles::catalog_text;
use crate::pages::{PageContext, settings, tweaks};

struct Setting {
    name: String,
    text: String,
    page: PageId,
    pick: Command,
}

pub fn found(ctx: &Context, context: &PageContext<'_>, needle: &Needle) -> Option<Part> {
    let ranked = tweaks(ctx, context)
        .chain(switches(ctx, context))
        .chain(own(ctx))
        .filter_map(|setting| {
            // "wifi" finds "Wi-Fi backend".
            let text = format!("{} {}", setting.text, setting.name.replace('-', ""));
            let rank = needle.rank_beside(&setting.name, &text)?;
            let row = Row {
                name: setting.name,
                detail: i18n::text(ctx, setting.page.text_id()).into_owned(),
                shortcut: None,
                section: Section::Settings,
                look: page_look(setting.page),
                pick: Pick::Run(setting.pick),
            };

            Some((rank, row))
        });

    top(ranked, usize::MAX).map(Part::here)
}

fn listed(name: String, text: String, page: PageId) -> Setting {
    Setting {
        pick: Reveal::Listed {
            page,
            search: name.clone(),
        }
        .into(),
        name,
        text,
        page,
    }
}

fn worded(ctx: &Context, id: &str) -> (String, String) {
    let text = i18n::text(ctx, &format!("{id}-description"));
    (i18n::text(ctx, id).into_owned(), text.into_owned())
}

/// The pickers and garuda-update's options above System Tweaks' switches.
fn tweaks(ctx: &Context, context: &PageContext<'_>) -> impl Iterator<Item = Setting> {
    tweaks::text_ids(context).map(|id| {
        let (name, text) = worded(ctx, id);
        listed(name, text, PageId::SystemSettings)
    })
}

fn switches(ctx: &Context, context: &PageContext<'_>) -> impl Iterator<Item = Setting> {
    [
        (CatalogId::Settings, PageId::SystemSettings),
        (CatalogId::Components, PageId::Components),
        (CatalogId::Gaming, PageId::Gaming),
    ]
    .into_iter()
    .filter_map(|(id, page)| Some((id, page, context.catalogs.get(id).catalog.as_ref().ok()?)))
    .flat_map(move |(id, page, catalog)| {
        catalog
            .entries()
            .filter(|entry| entry.is_for_desktop(context.desktops))
            .map(move |entry| {
                let described = format!("{}-description", entry.id());
                let name = catalog_text(ctx, id, entry.id().as_str(), entry.title());
                let text = catalog_text(ctx, id, &described, entry.description());
                listed(name, text, page)
            })
    })
}

fn own(ctx: &Context) -> impl Iterator<Item = Setting> {
    settings::TEXT_IDS.iter().map(|id| {
        let (name, text) = worded(ctx, id);
        let pick = if *id == settings::AUR {
            Reveal::AurSetting.into()
        } else {
            UiCommand::Navigate(PageId::Settings).into()
        };

        Setting {
            name,
            text,
            page: PageId::Settings,
            pick,
        }
    })
}
