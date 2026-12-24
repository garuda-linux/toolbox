//! The text ink of a colour icon: its `ColorScheme-Text` parts and its
//! `currentColor` parts take the colour of the place the icon is drawn in,
//! as KDE recolours them.

use egui::load::BytesPoll;
use egui::{Color32, Context, Image};

use super::mask::mask;
use crate::palette::rgb_hex as hex;

/// The class whose colour is the text ink.
const TEXT_CLASS: &str = "ColorScheme-Text";

pub(super) fn has_text_parts(text: &str) -> bool {
    text.contains("currentColor") || text.contains(TEXT_CLASS)
}

/// A colour icon with text parts drawn with `ink` in them. The URI carries
/// the ink, so each colour gets its own texture. The file is rewritten only
/// until egui holds the inked bytes, not in every frame.
pub(super) fn inked_image(ctx: &Context, uri: &str, svg: &[u8], ink: Color32) -> Image<'static> {
    recoloured(ctx, uri, ink, || inked(&String::from_utf8_lossy(svg), ink))
}

/// A file drawn as a glyph in `ink`: a white copy under the tint, so every
/// ink shares its texture.
pub(super) fn masked_image(ctx: &Context, uri: &str, svg: &[u8], ink: Color32) -> Image<'static> {
    recoloured(ctx, uri, Color32::WHITE, || {
        mask(&String::from_utf8_lossy(svg))
    })
    .tint(ink)
}

fn recoloured(
    ctx: &Context,
    uri: &str,
    ink: Color32,
    text: impl FnOnce() -> String,
) -> Image<'static> {
    let stem = uri.strip_suffix(".svg").unwrap_or(uri);
    let inked_uri = format!("{stem}-{}.svg", hex(ink).trim_start_matches('#'));
    if matches!(
        ctx.try_load_bytes(&inked_uri),
        Ok(BytesPoll::Ready {
            size: _,
            bytes: _,
            mime: _
        })
    ) {
        return Image::new(inked_uri);
    }

    Image::from_bytes(inked_uri, text().into_bytes())
}

/// The file's SVG with its text parts set to `ink`: the `ColorScheme-Text`
/// rule's colour and each `currentColor` part without another class. A part
/// of another class (a status icon's coloured body) keeps the colour that
/// class sets.
pub(super) fn inked(text: &str, ink: Color32) -> String {
    let ink_hex = hex(ink);
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (start, _) in text.match_indices('<') {
        let Some(close) = text.get(start..).and_then(|rest| rest.find('>')) else {
            break;
        };

        let end = start + close + 1;

        let (Some(before), Some(tag)) = (text.get(last..start), text.get(start..end)) else {
            break;
        };

        if tag.contains("currentColor") {
            let colour = match class_name(tag) {
                Some(class) if class != TEXT_CLASS => {
                    rule_colour(text, class).unwrap_or(ink_hex.as_str())
                }
                _ => ink_hex.as_str(),
            };

            out.push_str(before);
            out.push_str(&tag.replace("currentColor", colour));
            last = end;
        }
    }

    out.push_str(text.get(last..).unwrap_or_default());
    set_text_rule(out, &ink_hex)
}

/// The first class the element names.
fn class_name(tag: &str) -> Option<&str> {
    tag.split("class=\"").nth(1)?.split('"').next()
}

/// The colour the file's style sets for `class`.
fn rule_colour<'a>(text: &'a str, class: &str) -> Option<&'a str> {
    let rule = text.find(&format!(".{class} {{"))?;
    let body = text.get(rule..)?;
    let value = body.split("color:").nth(1)?.split(';').next()?;

    Some(value.trim())
}

/// Sets the colour of the `ColorScheme-Text` rule to `hex`.
fn set_text_rule(mut svg: String, hex: &str) -> String {
    let Some(rule) = svg.find(&format!(".{TEXT_CLASS} {{")) else {
        return svg;
    };

    let Some(value) = svg
        .get(rule..)
        .and_then(|rest| rest.find("color:"))
        .map(|at| rule + at + "color:".len())
    else {
        return svg;
    };

    let Some(end) = svg
        .get(value..)
        .and_then(|rest| rest.find(';'))
        .map(|at| value + at)
    else {
        return svg;
    };

    svg.replace_range(value..end, &format!(" {hex}"));
    svg
}
