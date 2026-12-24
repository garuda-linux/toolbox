//! `paints_in_one_colour` reads the text of a file. The pixels tell
//! whether it read a bundled icon right.

use std::collections::BTreeSet;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::Tree;

use super::super::ink::has_text_parts;
use super::super::mask::paints_in_one_colour;
use super::super::svg::options;
use super::super::{ALL, Icon};

/// Pixels along the icon's longer side, so a thin line has whole pixels.
const EDGE: u16 = 256;

/// The colours of the opaque pixels of `icon`.
fn painted(icon: &Icon) -> BTreeSet<[u8; 3]> {
    let tree = Tree::from_data(icon.bundled, &options()).unwrap();
    let size = tree.size();
    let scale = f32::from(EDGE) / size.width().max(size.height());
    let mut pixels = Pixmap::new(EDGE.into(), EDGE.into()).unwrap();
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixels.as_mut(),
    );

    pixels
        .pixels()
        .iter()
        .filter(|pixel| pixel.alpha() == u8::MAX)
        .map(|pixel| [pixel.red(), pixel.green(), pixel.blue()])
        .collect()
}

#[test]
fn a_bundled_colour_icon_counts_as_one_colour_when_its_pixels_are() {
    let read: Vec<_> = ALL
        .iter()
        .filter(|icon| !icon.is_glyph())
        .map(|icon| {
            let text = String::from_utf8_lossy(icon.bundled);

            // One the ink colours is no symbol in a colour of its own.
            let one = painted(icon).len() == 1 && !has_text_parts(&text);
            (icon.uri, paints_in_one_colour(&text), one)
        })
        .collect();

    let wrong: Vec<_> = read.iter().filter(|(_, read, one)| read != one).collect();
    assert!(wrong.is_empty(), "{wrong:?}");

    // Both kinds are bundled, so neither answer passes for every icon.
    assert!(read.iter().any(|(_, one, _)| *one));
    assert!(read.iter().any(|(_, one, _)| !one));
}
