//! Starting the app at login: a link in the XDG autostart folder to the
//! installed desktop file. The link itself is the setting, so it can never
//! disagree with a saved flag.

#[cfg(test)]
mod tests;

use std::io;
use std::path::PathBuf;

use toolbox_fs::absent_as_none;

/// Runs `garuda-toolbox --autostart`, which opens nothing after a boot into a
/// snapshot. Outside the menu folder, so no launcher lists it.
pub const AUTOSTART_ENTRY: &str = "/usr/share/garuda-toolbox/autostart.desktop";

const LINK_NAME: &str = "garuda-toolbox.desktop";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Autostart {
    folder: PathBuf,
    desktop_file: PathBuf,
}

impl Autostart {
    #[must_use = "an autostart handle does nothing until used"]
    pub const fn new(folder: PathBuf, desktop_file: PathBuf) -> Self {
        Self {
            folder,
            desktop_file,
        }
    }

    /// A link counts even when it dangles: the desktop starts nothing then,
    /// but the user still sees it as on and can turn it off.
    pub fn is_enabled(&self) -> bool {
        self.link().symlink_metadata().is_ok()
    }

    /// # Errors
    ///
    /// When the folder or the link cannot be created, or an existing entry
    /// cannot be removed.
    pub fn enable(&self) -> io::Result<()> {
        std::fs::create_dir_all(&self.folder)?;
        self.remove_link()?;
        std::os::unix::fs::symlink(&self.desktop_file, self.link())?;
        tracing::info!("autostart on: {}", self.link().display());
        Ok(())
    }

    /// # Errors
    ///
    /// When an existing entry cannot be removed.
    pub fn disable(&self) -> io::Result<()> {
        self.remove_link()?;

        tracing::info!("autostart off");
        Ok(())
    }

    /// Moves a link to another file, such as the menu entry setup-assistant
    /// links when it hands over, onto the autostart entry, so the login
    /// start keeps its snapshot check.
    ///
    /// # Errors
    ///
    /// When the link cannot be replaced.
    pub fn follow_moves(&self) -> io::Result<()> {
        if std::fs::read_link(self.link()).is_ok_and(|target| target != self.desktop_file) {
            self.enable()?;
        }

        Ok(())
    }

    fn remove_link(&self) -> io::Result<()> {
        absent_as_none(std::fs::remove_file(self.link())).map(drop)
    }

    fn link(&self) -> PathBuf {
        self.folder.join(LINK_NAME)
    }
}
