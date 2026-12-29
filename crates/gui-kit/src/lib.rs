//! The design system of the egui app, in the role Rerun's `re_ui` has
//! for its viewer: the desktop's [`Palette`] per theme (or the Catppuccin
//! fallback) becomes [`tokens::Tokens`], and [`theme::apply`] turns those
//! into egui's style. Pages use the widgets from here, never raw colours.

// wgpu's types nest deep enough that proving the live blur's state `Send`
// runs past the default limit.
#![recursion_limit = "256"]

pub mod code;
pub mod desktop;
pub mod fonts;
pub mod frost;
pub mod icons;
mod jxl;
pub mod loadable;
pub mod motion;
pub mod oklch;
pub mod palette;
pub mod row_cache;
mod slow_frames;
pub mod terminal_colors;
pub mod terminal_view;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod theme;
pub mod toasts;
pub mod tokens;
mod tooltip;
pub mod ui_ext;
pub mod widgets;

use core::num::NonZeroUsize;

use egui::Context;
pub use loadable::Loadable;
pub use palette::{Palette, Palettes};
pub use ui_ext::UiExt;

/// A dialog that fills the window takes one pass to measure answers of
/// another height and one to measure itself, before it can be centred.
const PASSES: NonZeroUsize = NonZeroUsize::MIN.saturating_add(2);

/// The fallback look: bundled fonts at the default size and the Catppuccin
/// palettes. The desktop's look replaces parts of it later.
pub fn install(ctx: &Context) {
    jxl::register();
    image_loaders(ctx);
    if !ctx.is_loader_installed(icons::ThemeLoader::ID) {
        ctx.add_image_loader(std::sync::Arc::new(icons::ThemeLoader::default()));
    }

    ctx.options_mut(|options| options.max_passes = PASSES);
    slow_frames::install(ctx);
    tooltip::install(ctx);
    widgets::install_menus(ctx);
    widgets::install_focus(ctx);
    widgets::install_held(ctx);
    ctx.set_fonts(fonts::definitions(&fonts::UiFaces::default(), None));
    fonts::apply_sizes(ctx, None, None);
    theme::apply(ctx, &Palettes::fallback());
}

/// The loaders of `egui_extras`, with [`icons::svg::SvgLoader`] in place of its
/// SVG loader, which would read the files an SVG names.
fn image_loaders(ctx: &Context) {
    use std::sync::Arc;

    use egui_extras::loaders::file_loader::FileLoader;
    use egui_extras::loaders::image_loader::ImageCrateLoader;

    if !ctx.is_loader_installed(FileLoader::ID) {
        ctx.add_bytes_loader(Arc::new(FileLoader::default()));
    }

    if !ctx.is_loader_installed(ImageCrateLoader::ID) {
        ctx.add_image_loader(Arc::new(ImageCrateLoader::default()));
    }

    if !ctx.is_loader_installed(icons::svg::SvgLoader::ID) {
        ctx.add_image_loader(Arc::new(icons::svg::SvgLoader::default()));
    }
}
