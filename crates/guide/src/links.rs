//! The links between the guide's pages. Each page and heading a link
//! names must exist, so a reader never lands on nothing. The tests and
//! `cargo xtask guide-links` both read this check.

use crate::{Block, Guide, Link, Page};

/// One line per link that finds no page or heading. Empty when every
/// link does.
pub fn broken_links(guide: &Guide) -> Vec<String> {
    let mut broken = Vec::new();

    for page in guide.pages() {
        for block in all_blocks(page) {
            for link in block.spans().filter_map(|span| span.link.as_ref()) {
                if !found(guide, page, link) {
                    broken.push(format!("{}: {link:?}", page.file));
                }
            }
        }
    }

    broken
}

fn found(guide: &Guide, page: &Page, link: &Link) -> bool {
    match link {
        Link::Page { file, anchor } => guide.page(file).is_some_and(|target| {
            anchor
                .as_ref()
                .is_none_or(|anchor| has_anchor(target, anchor))
        }),
        Link::Anchor(anchor) => has_anchor(page, anchor),
        Link::Web(_) => true,
    }
}

/// Every block of `page`, its children included, in reading order.
pub(crate) fn all_blocks(page: &Page) -> impl Iterator<Item = &Block> {
    let mut waiting: Vec<&Block> = page.blocks.iter().rev().collect();
    core::iter::from_fn(move || {
        let block = waiting.pop()?;
        let children = waiting.len();
        waiting.extend(block.children());
        if let Some(children) = waiting.get_mut(children..) {
            children.reverse();
        }

        Some(block)
    })
}

fn has_anchor(page: &Page, anchor: &str) -> bool {
    page.blocks
        .iter()
        .filter_map(Block::heading)
        .any(|heading| heading.anchor == anchor)
}
