//! Full-text search over the guide. Each section, from one heading to the
//! next, is one place to find. The text is lowered once when the guide is
//! built, so a search lowers only the query.

use crate::guide::Page;

const MAX_HITS: usize = 50;

/// How many characters of the text show before the first word found.
const BEFORE: usize = 40;
/// How many characters a snippet holds at most.
const SNIPPET: usize = 140;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit<'guide> {
    pub page: &'guide Page,
    /// `None` for the top of the page.
    pub section: Option<SectionHeading<'guide>>,
    pub snippet: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionHeading<'guide> {
    pub text: &'guide str,
    pub anchor: &'guide str,
}

/// Where every term of a search shows, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Title,
    Heading,
    /// Each term somewhere in the section, the title and heading included.
    Anywhere,
}

#[derive(Debug)]
pub struct Index {
    sections: Vec<Section>,
}

#[derive(Debug)]
struct Section {
    page: usize,
    /// The anchor and words of the heading, `None` for the top of a page.
    heading: Option<(String, String)>,
    text: String,
    /// The page title for the top of a page, else empty, lowered.
    title_lower: String,
    heading_lower: String,
    text_lower: String,
}

impl Index {
    pub fn new(pages: &[Page]) -> Self {
        let mut sections = Vec::new();
        for (at, page) in pages.iter().enumerate() {
            let mut current = Section::top(at, &page.title);

            // Whether a block wrote into the section yet, as a block without
            // words still takes its space.
            let mut started = false;
            for block in &page.blocks {
                match block.heading() {
                    Some(heading) if heading.level == 1 => {}
                    Some(heading) => {
                        let next = Section::under(at, &heading.anchor, &block.plain_text());
                        sections.push(core::mem::replace(&mut current, next).lowered());
                        started = false;
                    }
                    None => {
                        if core::mem::replace(&mut started, true) {
                            current.text.push(' ');
                        }

                        block.write_text(&mut current.text);
                    }
                }
            }

            sections.push(current.lowered());
        }

        Self { sections }
    }
}

impl Section {
    fn top(page: usize, title: &str) -> Self {
        Self {
            page,
            heading: None,
            text: String::new(),
            title_lower: title.to_lowercase(),
            heading_lower: String::new(),
            text_lower: String::new(),
        }
    }

    fn under(page: usize, anchor: &str, heading: &str) -> Self {
        Self {
            heading_lower: heading.to_lowercase(),
            heading: Some((anchor.to_owned(), heading.to_owned())),
            ..Self::top(page, "")
        }
    }

    fn lowered(mut self) -> Self {
        self.text_lower = self.text.to_lowercase();
        self
    }

    /// `None` when a term is missing.
    fn rank(&self, terms: &[String]) -> Option<Rank> {
        let all = |text: &str| terms.iter().all(|term| text.contains(term.as_str()));
        if !self.title_lower.is_empty() && all(&self.title_lower) {
            return Some(Rank::Title);
        }

        if all(&self.heading_lower) {
            return Some(Rank::Heading);
        }

        terms
            .iter()
            .all(|term| {
                self.title_lower.contains(term.as_str())
                    || self.heading_lower.contains(term.as_str())
                    || self.text_lower.contains(term.as_str())
            })
            .then_some(Rank::Anywhere)
    }

    /// Up to [`SNIPPET`] characters of the text, from a little before the
    /// first term found.
    fn snippet(&self, terms: &[String]) -> String {
        // Lowering keeps the byte places of ASCII text only. Other text
        // shows from its start.
        let found = terms
            .iter()
            .filter_map(|term| self.text_lower.find(term.as_str()))
            .min()
            .filter(|_| self.text_lower.len() == self.text.len())
            .unwrap_or(0);

        let chars_before = self
            .text
            .char_indices()
            .take_while(|(at, _)| *at < found)
            .count();

        let skip = chars_before.saturating_sub(BEFORE);
        let total = self.text.chars().count();

        let piece: String = self.text.chars().skip(skip).take(SNIPPET).collect();

        let mut snippet = String::new();
        if skip > 0 {
            snippet.push('…');
        }

        snippet.push_str(piece.trim());
        if skip + SNIPPET < total {
            snippet.push('…');
        }

        snippet
    }
}

pub fn find<'guide>(index: &'guide Index, pages: &'guide [Page], query: &str) -> Vec<Hit<'guide>> {
    let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if terms.is_empty() {
        return Vec::new();
    }

    let mut ranked: Vec<(Rank, usize, &Section)> = index
        .sections
        .iter()
        .enumerate()
        .filter_map(|(order, section)| Some((section.rank(&terms)?, order, section)))
        .collect();

    ranked.sort_by_key(|&(rank, order, _)| (rank, order));

    ranked
        .into_iter()
        .take(MAX_HITS)
        .filter_map(|(_, _, section)| {
            let page = pages.get(section.page)?;
            Some(Hit {
                page,
                section: section
                    .heading
                    .as_ref()
                    .map(|(anchor, text)| SectionHeading { text, anchor }),
                snippet: section.snippet(&terms),
            })
        })
        .collect()
}
