use egui::{Color32, ImageSource};

use super::super::colour;
use super::super::ink::inked;
use super::{TWO_COLOURS, colours, fresh, uri_of};

#[test]
fn the_ink_takes_the_text_class_and_current_colour_and_keeps_other_classes() {
    let red = Color32::RED;

    let inked = inked(TWO_COLOURS, red).unwrap();

    assert!(
        inked.contains(".ColorScheme-Text { color: #ff0000; }"),
        "{inked}"
    );
    assert!(inked.contains(r#"style="fill:#ff0000"#), "{inked}");
    assert!(inked.contains(r##"fill="#27ae60""##), "{inked}");
    assert!(!inked.contains("currentColor"), "{inked}");
}

#[test]
fn a_file_with_no_text_part_is_not_rewritten() {
    let plain = r##"<svg><path fill="#27ae60" d="M0 0h1v1H0z"/></svg>"##;

    assert_eq!(inked(plain, Color32::RED), None);
}

#[test]
fn a_current_colour_part_of_another_class_keeps_that_class_colour() {
    let highlight = r#"<svg><style>.ColorScheme-Highlight { color:#5294e2; }</style><path class="ColorScheme-Highlight" style="fill:currentColor" d="M0 0h1v1H0z"/></svg>"#;

    let inked = inked(highlight, Color32::RED).unwrap();

    assert_eq!(colours(&inked), ["5294e2", "5294e2"], "{inked}");
}

#[test]
fn a_status_part_takes_the_colour_its_class_sets_in_a_theme() {
    let status = r#"<svg><style>.ColorScheme-NeutralText { color: #f67400; }</style><path class="ColorScheme-NeutralText" fill="currentColor"/></svg>"#;
    let inked = inked(status, Color32::RED).unwrap();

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
