//! A page's markdown as blocks the app draws with its own widgets. Only
//! what the guide uses is kept: raw HTML is left out, and a link goes to
//! another page, a heading or the web, never anywhere else.

#[cfg(test)]
mod tests;

mod anchor;
mod blocks;
mod inline;

/// One block of a page, in reading order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading(Heading),
    Paragraph(Vec<Span>),
    List(List),
    Table(Table),
    Code(Code),
    /// A quote, or a note or warning when it starts with `**Note:**` or
    /// `**Warning:**`, which the label of the callout replaces.
    Callout(Callout),
    Image(Image),
    Rule,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    pub level: u8,
    /// The heading's id, as mdBook makes it, unique on the page.
    pub anchor: String,
    pub spans: Vec<Span>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List {
    /// The first number of a numbered list.
    pub start: Option<u64>,
    pub items: Vec<Vec<Block>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub head: Vec<Cell>,
    pub rows: Vec<Vec<Cell>>,
}

pub type Cell = Vec<Span>;

impl List {
    /// The bullet, or for a numbered list the number of the item at `at`.
    pub fn marker(&self, at: usize) -> String {
        self.start.map_or_else(
            || "•".to_owned(),
            |first| {
                let number = u64::try_from(at).map_or(first, |at| first.saturating_add(at));
                format!("{number}.")
            },
        )
    }
}

impl Table {
    fn cells(&self) -> impl Iterator<Item = &Cell> {
        self.head.iter().chain(self.rows.iter().flatten())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    pub language: Option<String>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Callout {
    pub kind: CalloutKind,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalloutKind {
    Note,
    Warning,
    Quote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// The picture's path, relative to `docs/src`.
    pub src: String,
    pub alt: String,
}

/// A run of text in one style.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub style: Style,
    pub link: Option<Link>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub strong: bool,
    pub emphasis: bool,
    pub code: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    /// Another page of the guide, at a heading or its top.
    Page {
        file: String,
        anchor: Option<String>,
    },
    /// A heading of the same page.
    Anchor(String),
    /// An `http` or `https` address, for the browser.
    Web(String),
}

impl Block {
    pub const fn heading(&self) -> Option<&Heading> {
        if let Self::Heading(heading) = self {
            Some(heading)
        } else {
            None
        }
    }

    /// The blocks inside a list or callout, every item's in turn.
    pub(crate) fn children(&self) -> impl Iterator<Item = &Self> {
        let (items, blocks): (&[Vec<Self>], &[Self]) = match self {
            Self::List(list) => (&list.items, &[]),
            Self::Callout(callout) => (&[], &callout.blocks),
            Self::Heading(_)
            | Self::Paragraph(_)
            | Self::Table(_)
            | Self::Code(_)
            | Self::Image(_)
            | Self::Rule => (&[], &[]),
        };

        items.iter().flatten().chain(blocks)
    }

    /// The text runs of a heading, paragraph or every table cell.
    pub(crate) fn spans(&self) -> impl Iterator<Item = &Span> {
        let (spans, table): (&[Span], Option<&Table>) = match self {
            Self::Heading(heading) => (&heading.spans, None),
            Self::Paragraph(spans) => (spans, None),
            Self::Table(table) => (&[], Some(table)),
            Self::List(_) | Self::Code(_) | Self::Callout(_) | Self::Image(_) | Self::Rule => {
                (&[], None)
            }
        };

        spans
            .iter()
            .chain(table.into_iter().flat_map(|table| table.cells().flatten()))
    }

    /// The block's words without styles, for the search.
    pub(crate) fn plain_text(&self) -> String {
        let mut text = String::new();
        self.write_text(&mut text);
        text
    }

    /// Appends the block's words without styles to `out`, one space between
    /// two of its texts.
    pub(crate) fn write_text(&self, out: &mut String) {
        self.write_texts(out, &mut true);
    }

    fn write_texts(&self, out: &mut String, first: &mut bool) {
        let mut text = |buffer: &mut String, words: &mut dyn Iterator<Item = &str>| {
            if !core::mem::replace(first, false) {
                buffer.push(' ');
            }

            buffer.extend(words);
        };

        match self {
            Self::Heading(_) | Self::Paragraph(_) => {
                text(out, &mut self.spans().map(|span| span.text.as_str()));
            }
            Self::Table(table) => {
                for cell in table.cells() {
                    text(out, &mut cell.iter().map(|span| span.text.as_str()));
                }
            }
            Self::List(_) | Self::Callout(_) => {
                for child in self.children() {
                    child.write_texts(out, first);
                }
            }
            Self::Code(code) => text(out, &mut core::iter::once(code.text.as_str())),
            Self::Image(image) => text(out, &mut core::iter::once(image.alt.as_str())),
            Self::Rule => {}
        }
    }
}

pub fn parse(markdown: &str) -> Vec<Block> {
    blocks::parse(markdown)
}
