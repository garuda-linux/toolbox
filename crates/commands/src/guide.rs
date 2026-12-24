#[cfg(test)]
mod tests;

pub mod terminal;

use core::num::NonZeroUsize;
use std::borrow::Cow;

use serde::Serialize;
use toolbox_cli::Exit;
use toolbox_cli::args::{GuideCommand, GuideShow, ReadList};
use toolbox_cli::output::{Paint, Row, Style, json};
use toolbox_guide::Page;

use crate::change::Refused;
use crate::filter::{self, Named};
use crate::out::{Listing, Out};

/// The width text wraps at when the output is no terminal.
const PIPE_WIDTH: usize = 80;

#[derive(Clone, Debug, Serialize)]
struct GuideRow {
    #[serde(rename = "id")]
    page: String,
    #[serde(rename = "name")]
    title: String,
    part: Option<String>,
}

#[derive(Serialize)]
struct Shown<'a> {
    #[serde(rename = "id")]
    page: &'a str,
    #[serde(rename = "name")]
    title: &'a str,
    part: Option<&'a str>,
    outline: Vec<Heading<'a>>,
    text: String,
}

#[derive(Serialize)]
struct Heading<'a> {
    level: u8,
    anchor: &'a str,
    text: &'a str,
}

impl Named for GuideRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.page.as_str(), self.title.as_str()].into_iter()
    }
}

pub fn command(command: GuideCommand, out: &mut Out<'_>) -> Exit {
    match command {
        GuideCommand::List(list) => self::list(&list, out),
        GuideCommand::Show(args) => show(&args, out),
    }
}

fn list(list: &ReadList, out: &mut Out<'_>) -> Exit {
    let guide = toolbox_guide::embedded();
    let rows: Vec<GuideRow> = guide
        .pages()
        .iter()
        .map(|page| GuideRow {
            page: name_of(page).to_owned(),
            title: page.title.clone(),
            part: guide.part_of(&page.file).map(str::to_owned),
        })
        .collect();

    filter::print_all(list, &rows, out, |rows| Listing {
        title: "Guide",
        summary: Some(rows.len().to_string()),
        head: &["PAGE", "TITLE", "PART"],
        rows: rows
            .iter()
            .map(|row| {
                Row::plain([
                    row.page.as_str(),
                    row.title.as_str(),
                    row.part.as_deref().unwrap_or_default(),
                ])
            })
            .collect(),
        hint: Some(Cow::Borrowed("garuda-toolbox guide show <page>")),
    })
}

fn show(args: &GuideShow, out: &mut Out<'_>) -> Exit {
    let file = format!("{}.md", args.page.as_ref());
    let guide = toolbox_guide::embedded();
    let Some(page) = guide.page(&file) else {
        let text = format!(
            "no page `{}` in the guide, see `guide list`",
            args.page.as_ref()
        );

        let names = guide.pages().iter().map(name_of);
        let refused = Refused::Unknown(text).hinted(args.page.as_ref(), names);
        return refused.say(out);
    };

    let part = guide.part_of(&page.file);
    let paint = out.paint();
    if args.read.json {
        let shown = Shown {
            page: name_of(page),
            title: &page.title,
            part,
            outline: page
                .outline
                .iter()
                .map(|heading| Heading {
                    level: heading.level,
                    anchor: &heading.anchor,
                    text: &heading.text,
                })
                .collect(),
            text: terminal::page(page, part, Paint::new(Style::Plain), PIPE_WIDTH),
        };

        write!(out, "{}", json(&shown));
        return Exit::Success;
    }

    let width = out.columns().map_or(PIPE_WIDTH, NonZeroUsize::get);
    write!(out, "{}", terminal::page(page, part, paint, width));
    Exit::Success
}

/// The page's name on the command line: its file without `.md`.
pub fn name_of(page: &Page) -> &str {
    page.file.strip_suffix(".md").unwrap_or(&page.file)
}
