use std::sync::Arc;

use egui::{Color32, ImageSource};

use super::super::ink::{has_text_parts, inked};
use super::super::mask::paints_in_one_colour;
use super::super::theme::Ink;
use super::super::{ThemeIcons, colour};
use super::{TWO_COLOURS, colours, fresh, uri_of};

const PLAIN: &str =
    r##"<svg xmlns="http://www.w3.org/2000/svg"><path fill="#27ae60" d="M0 0h1v1H0z"/></svg>"##;

#[test]
fn the_ink_takes_the_text_class_and_current_colour_and_keeps_other_classes() {
    let red = Color32::RED;

    let inked = inked(TWO_COLOURS, red);

    assert!(
        inked.contains(".ColorScheme-Text { color: #ff0000; }"),
        "{inked}"
    );
    assert!(inked.contains(r#"style="fill:#ff0000"#), "{inked}");
    assert!(inked.contains(r##"fill="#27ae60""##), "{inked}");
    assert!(!inked.contains("currentColor"), "{inked}");
}

#[test]
fn a_file_with_no_text_part_has_none() {
    assert!(!has_text_parts(PLAIN));
    assert!(has_text_parts(TWO_COLOURS));
}

#[test]
fn a_colour_theme_file_without_a_text_part_keeps_its_colours() {
    let mut theme = ThemeIcons::new("Tela-circle-dark");
    theme.insert(colour::COMPUTER, Arc::from(PLAIN.as_bytes()));

    assert_eq!(
        theme.files[colour::COMPUTER.theme_name()].ink,
        Ink::OneColour
    );

    let image = colour::COMPUTER.image(&fresh(), Some(&theme), Color32::RED);
    assert!(uri_of(&image).ends_with("/computer.svg"));
}

#[test]
fn only_a_file_in_one_fixed_colour_becomes_a_symbol_on_a_marked_entry() {
    for (shapes, one) in [
        (r##"<path fill="#27ae60" d="M0 0h1v1H0z"/>"##, true),
        (
            r#"<path style="fill:#27ae60;stroke:none" d="M0 0h1v1H0z"/>"#,
            true,
        ),
        (
            r##"<path fill="#FFF" d="M0 0h1v1H0z"/><path fill="#ffffff" d="M1 1h1v1H1z"/>"##,
            true,
        ),
        (
            r##"<path fill="#27ae60" d="M0 0h1v1H0z"/><path fill="white" d="M1 1h1v1H1z"/>"##,
            false,
        ),
        // The second shape names no colour and paints black.
        (
            r##"<path fill="#27ae60" d="M0 0h1v1H0z"/><path d="M1 1h1v1H1z"/>"##,
            false,
        ),
        // A colour the mask cannot whiten.
        (r#"<path fill="red" d="M0 0h1v1H0z"/>"#, false),
        (r#"<path d="M0 0h1v1H0z"/>"#, false),
        (
            r#"<path style="fill:currentColor" d="M0 0h1v1H0z"/>"#,
            false,
        ),
        (
            r##"<linearGradient id="a"><stop stop-color="#fff"/><stop offset="1" stop-color="#000"/></linearGradient><path style="fill:url(#a)" d="M0 0h1v1H0z"/>"##,
            false,
        ),
    ] {
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg">{shapes}</svg>"#);
        assert_eq!(paints_in_one_colour(&svg), one, "{svg}");
    }

    let mut theme = ThemeIcons::new("Tela-circle-dark");
    theme.insert(colour::COMPUTER, Arc::from(PLAIN.as_bytes()));
    let marked = colour::COMPUTER.marked_image(&fresh(), Some(&theme), Color32::RED);

    assert!(uri_of(&marked).ends_with("/computer-ffffff.svg"));
}

#[test]
fn a_bundled_colour_icon_knows_once_whether_it_has_text_parts() {
    assert!(colour::COMPUTER.has_text_parts());
    assert!(!colour::SYSTEM_SOFTWARE_INSTALL.has_text_parts());
}

#[test]
fn a_current_colour_part_of_another_class_keeps_that_class_colour() {
    let highlight = r#"<svg><style>.ColorScheme-Highlight { color:#5294e2; }</style><path class="ColorScheme-Highlight" style="fill:currentColor" d="M0 0h1v1H0z"/></svg>"#;

    let inked = inked(highlight, Color32::RED);

    assert_eq!(colours(&inked), ["5294e2", "5294e2"], "{inked}");
}

#[test]
fn a_status_part_takes_the_colour_its_class_sets_in_a_theme() {
    let status = r#"<svg><style>.ColorScheme-NeutralText { color: #f67400; }</style><path class="ColorScheme-NeutralText" fill="currentColor"/></svg>"#;
    let inked = inked(status, Color32::RED);

    assert!(inked.contains(r##"fill="#f67400"/>"##), "{inked}");
}

#[test]
fn the_same_colour_icon_in_two_inks_has_two_uris() {
    let red = colour::COMPUTER.image(&fresh(), None, Color32::RED);
    let blue = colour::COMPUTER.image(&fresh(), None, Color32::BLUE);

    assert_ne!(uri_of(&red), uri_of(&blue));
    assert!(uri_of(&red).ends_with("ff0000.svg"), "{}", uri_of(&red));
}

#[test]
fn an_icon_egui_already_holds_in_its_ink_is_not_rewritten_again() {
    let ctx = fresh();
    let first = colour::COMPUTER.image(&ctx, None, Color32::RED);
    let ImageSource::Bytes { uri, bytes } = first.source(&ctx) else {
        panic!("the first frame hands egui the inked bytes");
    };

    // What egui does with the bytes when it loads the first image.
    ctx.include_bytes(uri.clone(), bytes);
    let again = colour::COMPUTER.image(&ctx, None, Color32::RED);

    assert!(
        matches!(again.source(&ctx), ImageSource::Uri(held) if held == uri),
        "{:?}",
        uri_of(&again)
    );
}
