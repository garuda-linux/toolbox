//! The editor `$VISUAL` or `$EDITOR` picks from the closed list, and the
//! values it went past.

use toolbox_plan::Editor;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassedOver<'value> {
    pub variable: &'static str,
    pub value: &'value str,
    /// One of the editors the page starts, just not installed.
    pub listed: bool,
}
/// The editor for the copy: what `$VISUAL` names, else what `$EDITOR`
/// names, else the first fallback, each only when it is `installed`. The
/// variables only pick from the closed list, their text is never run.
pub fn choose_editor<F>(visual: Option<&str>, editor: Option<&str>, installed: F) -> Option<Editor>
where
    F: Fn(Editor) -> bool,
{
    [visual, editor]
        .into_iter()
        .flatten()
        .filter_map(Editor::from_variable)
        .chain(Editor::FALLBACKS)
        .find(|candidate| installed(*candidate))
}

/// The `$VISUAL` and `$EDITOR` values [`choose_editor`] went past before
/// the editor it chose, so the command line can say why.
pub fn passed_over<'value, F>(
    visual: Option<&'value str>,
    editor: Option<&'value str>,
    installed: F,
) -> Vec<PassedOver<'value>>
where
    F: Fn(Editor) -> bool,
{
    let mut passed = Vec::new();

    for (variable, value) in [("VISUAL", visual), ("EDITOR", editor)] {
        let Some(value) = value else { continue };
        match Editor::from_variable(value) {
            Some(asked) if installed(asked) => break,
            asked => passed.push(PassedOver {
                variable,
                value,
                listed: asked.is_some(),
            }),
        }
    }

    passed
}
