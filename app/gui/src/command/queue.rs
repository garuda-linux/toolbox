use super::UiCommand;
use crate::pages::QueueShown;

impl UiCommand {
    /// Whether the command does anything on a page that shows this much of
    /// the queue while no review is open. What acts on the queue needs its
    /// footer, and a review its list.
    pub const fn works_with(self, queue: QueueShown) -> bool {
        match self {
            Self::Apply | Self::ClearChanges => queue.shows(false),
            Self::ReviewChanges => queue.shows(true),
            Self::Navigate(_)
            | Self::ToggleSidebar
            | Self::ToggleConsole
            | Self::OpenPalette
            | Self::FocusSearch
            | Self::Help
            | Self::ReportBug
            | Self::ZoomIn
            | Self::ZoomOut
            | Self::ZoomReset
            | Self::Quit => true,
        }
    }
}
