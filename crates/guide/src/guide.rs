//! The guide as the app shows it: the pages in the summary's order, each
//! with its blocks and headings, and the search over them.

#[cfg(test)]
mod tests;

use core::ops::Range;

use crate::markdown::{self, Block};
use crate::search::{self, Hit, Index};
use crate::summary;

#[derive(Debug)]
pub struct Guide {
    parts: Vec<GuidePart>,
    pages: Vec<Page>,
    index: Index,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuidePart {
    pub title: Option<String>,
    /// The part's pages, as positions in [`Guide::pages`].
    pub pages: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// The file under `docs/src`, which also names the page in links.
    pub file: String,
    pub title: String,
    pub blocks: Vec<Block>,
    /// The headings below the page's title, for "On this page".
    pub outline: Vec<Outline>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outline {
    pub level: u8,
    pub anchor: String,
    pub text: String,
}

impl Guide {
    /// The guide of `summary` and the pages in `sources` as file and
    /// markdown. A file the summary does not name is left out, and so is a
    /// name without its file.
    pub fn new(summary: &str, sources: &[(&str, &str)]) -> Self {
        let mut parts = Vec::new();
        let mut pages = Vec::new();

        for part in summary::parse(summary) {
            let first = pages.len();
            for entry in part.entries {
                let Some((_, source)) = sources.iter().find(|(file, _)| *file == entry.file) else {
                    continue;
                };

                pages.push(page(entry, source));
            }

            parts.push(GuidePart {
                title: part.title,
                pages: first..pages.len(),
            });
        }

        let index = Index::new(&pages);
        Self {
            parts,
            pages,
            index,
        }
    }

    pub fn parts(&self) -> &[GuidePart] {
        &self.parts
    }

    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    pub fn part_of(&self, file: &str) -> Option<&str> {
        let at = self.position(file)?;
        self.parts
            .iter()
            .find(|part| part.pages.contains(&at))?
            .title
            .as_deref()
    }

    /// The files the summary names without a page in `sources`.
    #[cfg(test)]
    pub fn missing(summary: &str, sources: &[(&str, &str)]) -> Vec<String> {
        summary::parse(summary)
            .into_iter()
            .flat_map(|part| part.entries)
            .map(|entry| entry.file)
            .filter(|file| !sources.iter().any(|(name, _)| *name == file.as_str()))
            .collect()
    }

    pub fn page(&self, file: &str) -> Option<&Page> {
        self.pages.iter().find(|page| page.file == file)
    }

    pub fn previous(&self, file: &str) -> Option<&Page> {
        let before = self.position(file)?.checked_sub(1)?;
        self.pages.get(before)
    }

    pub fn next(&self, file: &str) -> Option<&Page> {
        self.pages.get(self.position(file)? + 1)
    }

    /// The sections that hold every word of `query`, page titles first,
    /// then headings, then the text, each in reading order.
    pub fn search(&self, query: &str) -> Vec<Hit<'_>> {
        search::find(&self.index, &self.pages, query)
    }

    fn position(&self, file: &str) -> Option<usize> {
        self.pages.iter().position(|page| page.file == file)
    }
}

fn page(entry: summary::Entry, source: &str) -> Page {
    let blocks = markdown::parse(source);
    let outline = blocks
        .iter()
        .filter_map(|block| {
            let heading = block.heading().filter(|heading| heading.level > 1)?;
            Some(Outline {
                level: heading.level,
                anchor: heading.anchor.clone(),
                text: block.plain_text(),
            })
        })
        .collect();

    Page {
        file: entry.file,
        title: entry.title,
        blocks,
        outline,
    }
}
