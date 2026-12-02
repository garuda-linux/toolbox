//! mdBook's `SUMMARY.md`: the order of the pages and the parts that group
//! them, so the book and the app list the pages the same way.

#[cfg(test)]
mod tests;

use pulldown_cmark::{Event, HeadingLevel, Parser, Tag, TagEnd};

/// A group of pages under one part heading. The pages before the first
/// heading form a part without a title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub title: Option<String>,
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    /// The page's file, relative to `docs/src`.
    pub file: String,
}

/// What the text read now belongs to.
enum Reading {
    Nothing,
    Heading(String),
    Link { title: String, file: String },
}

enum Step<'event> {
    Open(Reading),
    Text(&'event str),
    Close,
    Skip,
}

/// The parts of `summary`, in order. The first heading is the summary's
/// own title, every later one starts a part. Nesting is flattened, as the
/// app lists one level.
pub fn parse(summary: &str) -> Vec<Part> {
    let mut parts = vec![Part {
        title: None,
        entries: Vec::new(),
    }];

    let mut titled = false;
    let mut reading = Reading::Nothing;

    for event in Parser::new(summary) {
        match step(&event) {
            Step::Open(opened) => reading = opened,
            Step::Text(text) => {
                if let Reading::Heading(title) | Reading::Link { title, file: _ } = &mut reading {
                    title.push_str(text);
                }
            }
            Step::Close => {
                let read = core::mem::replace(&mut reading, Reading::Nothing);
                close(read, &mut parts, &mut titled);
            }
            Step::Skip => {}
        }
    }

    parts.retain(|part| !part.entries.is_empty());
    parts
}

/// What `event` does to the summary. Only part headings and links name
/// parts and pages.
fn step<'event>(event: &'event Event<'_>) -> Step<'event> {
    if let Event::Start(Tag::Heading {
        level: HeadingLevel::H1,
        id: _,
        classes: _,
        attrs: _,
    }) = event
    {
        return Step::Open(Reading::Heading(String::new()));
    }

    if let Event::Start(Tag::Link {
        dest_url,
        link_type: _,
        title: _,
        id: _,
    }) = event
    {
        let file = dest_url.strip_prefix("./").unwrap_or(dest_url);
        return Step::Open(Reading::Link {
            title: String::new(),
            file: file.to_owned(),
        });
    }

    if let Event::Text(text) | Event::Code(text) = event {
        return Step::Text(text);
    }

    if matches!(
        event,
        Event::End(TagEnd::Heading(HeadingLevel::H1) | TagEnd::Link)
    ) {
        return Step::Close;
    }

    Step::Skip
}

/// A part heading after the summary's title opens a part, a link with a
/// file joins the last one.
fn close(read: Reading, parts: &mut Vec<Part>, titled: &mut bool) {
    match read {
        Reading::Heading(title) => {
            if *titled {
                parts.push(Part {
                    title: Some(title.trim().to_owned()),
                    entries: Vec::new(),
                });
            }

            *titled = true;
        }
        Reading::Link { title, file } => {
            if !file.is_empty()
                && let Some(part) = parts.last_mut()
            {
                part.entries.push(Entry { title, file });
            }
        }
        Reading::Nothing => {}
    }
}
