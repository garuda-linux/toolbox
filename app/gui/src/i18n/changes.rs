#[cfg(test)]
mod tests;

use std::borrow::Cow;

use egui::Context;
use toolbox_core::Summary;
use toolbox_core::features::Why;
pub use toolbox_services::i18n::changes::{sentence_in, why_in};

use super::language;

pub fn sentence(ctx: &Context, summary: &Summary) -> String {
    sentence_in(&language(ctx), summary)
}

pub fn why(ctx: &Context, why: &Why) -> Cow<'static, str> {
    why_in(&language(ctx), why)
}
