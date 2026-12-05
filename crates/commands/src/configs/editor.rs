//! The editor of `configs edit`, and a warning for each `$VISUAL` or
//! `$EDITOR` value it went past, as the fallback would surprise otherwise.

use toolbox_core::features::configs::{PassedOver, choose_editor, passed_over};
use toolbox_plan::Editor;
use toolbox_system::ConfigFileSource;

use crate::out::{OutputSettings, warn};

/// `VISUAL`, then `EDITOR`, then the first known editor installed.
pub fn editor(source: &dyn ConfigFileSource, settings: OutputSettings) -> Option<Editor> {
    let variable = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let (visual, editor) = (variable("VISUAL"), variable("EDITOR"));
    let installed = |candidate| source.installed(candidate);

    let chosen = choose_editor(visual.as_deref(), editor.as_deref(), installed)?;
    for passed in passed_over(visual.as_deref(), editor.as_deref(), installed) {
        warn(settings, &note(&passed, chosen));
    }

    Some(chosen)
}

pub fn note(passed: &PassedOver<'_>, chosen: Editor) -> String {
    let why = if passed.listed {
        "which is not installed"
    } else {
        "which configs edit does not start"
    };

    format!(
        "${} is `{}`, {why}, using {} instead",
        passed.variable,
        toolbox_text::plain(passed.value),
        chosen.names().first().copied().unwrap_or_default()
    )
}
