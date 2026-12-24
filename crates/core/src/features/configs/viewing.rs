#[cfg(test)]
mod tests;

use toolbox_plan::ConfigFilePath;
use toolbox_text::OutsideText;

use super::Refusal;
use super::session::Problem;

/// The path is the one the row names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Idle,
    /// The text is being read, maybe behind a password dialog.
    Reading(ConfigFilePath),
    Shown(ConfigFilePath, Viewed),
    Failed(ConfigFilePath, Problem),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Viewed {
    /// Where the text was read: the path, or where its links lead.
    pub path: ConfigFilePath,
    pub content: OutsideText,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Viewing {
    view: View,
    /// The number of the last read asked for. A read that runs on after
    /// its dialog closed must not fill the next one.
    asked: u64,
}

impl Viewing {
    pub const fn view(&self) -> &View {
        &self.view
    }

    /// # Errors
    ///
    /// [`Refusal::Busy`] while a read runs, so a second click asks for no
    /// second password.
    pub fn start(&mut self, path: ConfigFilePath) -> Result<u64, Refusal> {
        if matches!(self.view, View::Reading(_)) {
            return Err(Refusal::Busy);
        }

        self.asked = self.asked.wrapping_add(1);
        self.view = View::Reading(path);
        Ok(self.asked)
    }

    /// An answer for a dialog that closed is not shown.
    pub fn read(&mut self, number: u64, result: Result<Viewed, Problem>) {
        if let View::Reading(path) = &self.view
            && number == self.asked
        {
            let path = path.clone();
            self.view = match result {
                Ok(read) => View::Shown(path, read),
                Err(problem) => View::Failed(path, problem),
            };
        }
    }

    pub fn close(&mut self) {
        self.view = View::Idle;
    }
}
