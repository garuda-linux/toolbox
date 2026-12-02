//! A settings store that keeps what the app asked to write, so a test
//! checks what a change saves without a file.

use parking_lot::Mutex;
use toolbox_config::SettingChange;

use crate::settings::SettingsStore;

#[derive(Debug, Default)]
struct Kept {
    saved: Vec<SettingChange>,
    autostart: Vec<bool>,
}

#[derive(Debug, Default)]
pub struct KeptSettings(Mutex<Kept>);

impl KeptSettings {
    /// Every change the app asked to write, the newest last.
    pub fn saved(&self) -> Vec<SettingChange> {
        self.0.lock().saved.clone()
    }

    /// Every turn of the autostart link, the newest last.
    pub fn autostart(&self) -> Vec<bool> {
        self.0.lock().autostart.clone()
    }
}

impl SettingsStore for KeptSettings {
    fn save(&self, change: SettingChange) {
        self.0.lock().saved.push(change);
    }

    fn set_autostart(&self, on: bool) {
        self.0.lock().autostart.push(on);
    }
}
