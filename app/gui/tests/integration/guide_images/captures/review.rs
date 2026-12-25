//! The question before an edited configuration file is saved.

use std::sync::Arc;

use egui::Theme;
use egui_kittest::kittest::Queryable as _;
use image::RgbaImage;
use toolbox_plan::{EditCopy, Editor};
use toolbox_system::{EditFolder, EditFolderError, Editing};

use super::dialog;
use crate::system::step_until;

const TITLE: &str = "Save the Changes to /etc/default/grub?";

/// Sets another menu timeout, as a user would in the editor.
#[derive(Debug)]
struct LongerTimeout;

impl Editing for LongerTimeout {
    fn editor(&self, chosen: Option<Editor>) -> Option<Editor> {
        chosen.or(Some(Editor::Micro))
    }

    fn after_edit(&self, _copies: &EditFolder, copy: &EditCopy) -> Result<(), EditFolderError> {
        let text = std::fs::read_to_string(copy.as_str()).expect("the copy is there");
        let edited = text.replacen("GRUB_TIMEOUT=5", "GRUB_TIMEOUT=10", 1);
        assert_ne!(text, edited, "the file has no timeout to change");
        std::fs::write(copy.as_str(), edited).expect("the copy is writable");
        Ok(())
    }
}

pub(super) fn of_a_longer_timeout(theme: Theme) -> RgbaImage {
    let mut fixture = crate::configs::configs_edited_by(theme, Arc::new(LongerTimeout));
    let harness = fixture.harness();
    harness.get_by_label("Edit, GRUB default").click();
    step_until(harness, "the review", |harness| {
        harness.query_all_by_label(TITLE).next().is_some()
    });

    dialog(harness, TITLE)
}
