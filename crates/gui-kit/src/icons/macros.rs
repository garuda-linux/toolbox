//! The `icon!` and `icons!` macros of the icon table in `table.rs`.

/// One icon of the table. A glyph asks the theme for its
/// `-symbolic` file. An action is a monochrome icon Breeze draws in
/// `currentColor`, so KDE shows its plain file in the text colour and the
/// theme's plain file is tinted too. A colour icon keeps its colours. A
/// mark is a colour icon that is always the bundled file.
macro_rules! icon {
    (glyph $name:literal) => {
        $crate::icons::Icon {
            name: $name,
            theme: concat!($name, "-symbolic"),
            bundled: include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/icons/",
                $name,
                ".svg"
            )),
            kind: $crate::icons::Kind::Glyph,
            uri: concat!("bytes://icons/bundled/", $name, "-symbolic.svg"),
        }
    };
    (action $name:literal) => {
        $crate::icons::Icon {
            name: $name,
            theme: $name,
            bundled: include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/icons/",
                $name,
                ".svg"
            )),
            kind: $crate::icons::Kind::Action,
            uri: concat!("bytes://icons/bundled/", $name, ".svg"),
        }
    };
    (colour $name:literal) => {
        $crate::icons::Icon {
            name: $name,
            theme: $name,
            bundled: include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/icons/colour/",
                $name,
                ".svg"
            )),
            kind: $crate::icons::Kind::Colour,
            uri: concat!("bytes://icons/bundled/", $name, ".svg"),
        }
    };
    (mark $name:literal) => {
        $crate::icons::Icon {
            kind: $crate::icons::Kind::Mark,
            ..icon!(colour $name)
        }
    };
}

/// The glyphs as constants, the colour icons in a `colour` module, and
/// `ALL` of them, which the desktop theme is read for.
macro_rules! icons {
    (
        glyphs { $($glyph:ident: $glyph_kind:ident $glyph_name:literal),* $(,)? }
        $(#[$colour_doc:meta])*
        colour { $($colour:ident: $colour_kind:ident $colour_name:literal),* $(,)? }
    ) => {
        $(#[$colour_doc])*
        pub mod colour {
            use $crate::icons::Icon;

            $(pub const $colour: Icon = icon!($colour_kind $colour_name);)*
        }

        $(pub const $glyph: $crate::icons::Icon = icon!($glyph_kind $glyph_name);)*

        pub const ALL: [$crate::icons::Icon; [$($glyph_name,)* $($colour_name,)*].len()] =
            [$($glyph,)* $(colour::$colour,)*];
    };
}
