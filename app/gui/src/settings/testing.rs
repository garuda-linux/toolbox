//! A settings store that keeps what the app asked to write, so a test
//! checks what a change saves without a file.

use parking_lot::Mutex;
use toolbox_config::Settings;

use crate::settings::SettingsStore;

#[derive(Debug, Default)]
struct Kept {
    saved: Vec<Settings>,
    autostart: Vec<bool>,
}

#[derive(Debug, Default)]
pub struct KeptSettings(Mutex<Kept>);

impl KeptSettings {
    /// Every settings file the app asked to write, the newest last.
    pub fn saved(&self) -> Vec<Settings> {
        self.0.lock().saved.clone()
    }

    /// Every turn of the autostart link, the newest last.
    pub fn autostart(&self) -> Vec<bool> {
        self.0.lock().autostart.clone()
    }
}

impl SettingsStore for KeptSettings {
    fn save(&self, settings: Settings) {
        self.0.lock().saved.push(settings);
    }

    fn set_autostart(&self, on: bool) {
        self.0.lock().autostart.push(on);
    }
}
