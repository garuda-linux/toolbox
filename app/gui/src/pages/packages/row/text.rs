//! The text of a package row: its title with the tags and state, the small
//! lines under it, and the tags that say what kind of package it is.

use std::borrow::Cow;

use egui::{Context, Label, Ui};
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::tokens;
use toolbox_gui_kit::widgets::{
    Tone, Wrap, line, rich, status_dot_on_row, status_dot_width, tag_on_row, tag_width,
    title_beside, title_line,
};
use toolbox_plan::PackageName;
use toolbox_state::packages::{IndexEntry, InstallReason, Origin};

use super::PackageRow;
use crate::i18n;
use crate::i18n::Arg;

/// A tag cut below this shows no word of its text, so it is left out.
const TAG_LEAST: f32 = 48.0;

/// A tag or a state dot after a package's name.
pub struct Mark {
    text: Cow<'static, str>,
    /// The dot's tone, `None` for a tag.
    dot: Option<Tone>,
    hint: Option<Cow<'static, str>>,
}

impl Mark {
    pub(in super::super) const fn tag(text: Cow<'static, str>) -> Self {
        Self {
            text,
            dot: None,
            hint: None,
        }
    }

    pub(in super::super) const fn dot(text: Cow<'static, str>, tone: Tone) -> Self {
        Self {
            text,
            dot: Some(tone),
            hint: None,
        }
    }

    fn width(&self, ui: &Ui) -> f32 {
        match self.dot {
            Some(_) => status_dot_width(ui, &self.text),
            None => tag_width(ui, &self.text),
        }
    }

    fn show(&self, ui: &mut Ui, width: f32, selected: bool) {
        if let Some(tone) = self.dot {
            status_dot_on_row(ui, &self.text, tone, selected);
            return;
        }

        let tag = ui
            .scope(|ui| {
                ui.set_max_width(width);
                tag_on_row(ui, &self.text, selected)
            })
            .inner;

        if let Some(hint) = &self.hint {
            _ = tag.on_hover_text(hint.as_ref());
        }
    }
}

/// How wide a row is drawn. Only one beside the details can be selected.
#[derive(Clone, Copy)]
pub(super) enum Width {
    Full,
    /// Beside the open details.
    Beside {
        selected: bool,
    },
}

/// The marks the title line has room for beside a name `name` wide, each
/// with its width. The states come first, then the name, and a tag is cut or
/// left out.
fn fitted(ui: &Ui, name: f32, marks: Vec<Mark>) -> Vec<(Mark, f32)> {
    let gap = ui.spacing().item_spacing.x;
    let states: f32 = marks
        .iter()
        .filter(|mark| mark.dot.is_some())
        .map(|mark| gap + mark.width(ui))
        .sum();

    let line = ui.available_width();
    let mut room = line - name - states;
    marks
        .into_iter()
        .filter_map(|mark| {
            let whole = mark.width(ui);
            if mark.dot.is_some() {
                return Some((mark, whole));
            }

            let width = whole.min(room - gap);
            if width < TAG_LEAST.min(whole) {
                return None;
            }

            room -= gap + width;
            Some((mark, width))
        })
        .collect()
}

/// A selected row's text takes the selection's own colour, as Darkly draws a
/// selected item. The full-width row adds its origin line under the
/// description.
pub(super) fn text<R>(ui: &mut Ui, row: &R, word: Option<(&'static str, Tone)>, width: Width)
where
    R: PackageRow,
{
    let selected = matches!(width, Width::Beside { selected: true });
    let ctx = ui.ctx().clone();
    let tokens = tokens::current(&ctx);
    let (name, secondary) = if selected {
        (tokens.selection_text, tokens.selection_text)
    } else {
        (tokens.text, tokens.secondary)
    };

    title_line(ui, Wrap::OneLine, |ui| {
        let package = row.package().as_str();
        let title = rich(ui, package, Weight::SemiBold, BODY, name);
        let whole = line(ui, package, Weight::SemiBold, BODY, name).size().x;
        let mut marks = row.marks(&ctx);
        marks.extend(word.map(|(id, tone)| Mark::dot(i18n::text(&ctx, id), tone)));

        let marks = fitted(ui, whole, marks);
        let gap = ui.spacing().item_spacing.x;
        let beside = marks.iter().map(|(_, taken)| gap + taken).sum();
        title_beside(ui, title, beside);
        for (mark, room) in marks {
            mark.show(ui, room, selected);
        }
    });

    // The small lines stack as one block, as the row's height counts them.
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let detail = row.detail_line(&ctx);
        let lines: &[&str] = match width {
            Width::Full => &[row.description(), detail.as_str()],
            Width::Beside { selected: _ } => &[row.description()],
        };

        for line in lines {
            let small = rich(ui, line, Weight::Plain, SMALL, secondary);
            ui.add(Label::new(small).truncate());
        }
    });
}

/// "extra · 3.0-1 · 12.3 MiB", the installed version for an installed
/// package.
pub(super) fn origin_line(ctx: &Context, entry: &IndexEntry) -> String {
    let version = entry
        .installed
        .as_ref()
        .map_or(entry.version.as_str(), |installed| {
            installed.version.as_str()
        });

    [
        repository(ctx, &entry.origin),
        version.to_owned(),
        i18n::size(ctx, entry.size),
    ]
    .join(" · ")
}

/// The tags beside the name: pulled in as a dependency, not from a
/// repository.
pub fn tags(entry: &IndexEntry) -> impl Iterator<Item = &'static str> {
    let dependency = entry
        .installed
        .as_ref()
        .is_some_and(|installed| installed.reason == InstallReason::Dependency);

    let foreign = entry.origin == Origin::Foreign;

    [
        dependency.then_some("packages-tag-dependency"),
        foreign.then_some("packages-tag-foreign"),
    ]
    .into_iter()
    .flatten()
}

pub fn repository(ctx: &Context, origin: &Origin) -> String {
    match origin {
        Origin::Repository(repo) => repo.clone(),
        Origin::Foreign => i18n::text(ctx, "packages-no-repository").into_owned(),
        Origin::Unread => i18n::text(ctx, "packages-repository-unread").into_owned(),
    }
}

/// The version and where it comes from, under the name in the details.
pub fn version_line(ctx: &Context, entry: &IndexEntry) -> String {
    format!("{} · {}", entry.version, repository(ctx, &entry.origin))
}

pub(super) fn optional_tag(ctx: &Context, by: &[PackageName]) -> Option<Mark> {
    let (first, others) = by.split_first()?;
    let id = if others.is_empty() {
        "packages-tag-optional-for"
    } else {
        "packages-tag-optional-for-more"
    };

    let args = [
        ("first", Arg::from(first.as_str())),
        ("more", Arg::from(others.len())),
    ];

    let hint = (!others.is_empty()).then(|| {
        let names = toolbox_text::joined(by);

        i18n::text_with(
            ctx,
            "packages-tag-optional-for-all",
            &[("names", Arg::from(&names))],
        )
    });

    Some(Mark {
        hint,
        ..Mark::tag(i18n::text_with(ctx, id, &args))
    })
}
