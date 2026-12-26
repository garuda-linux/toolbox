use std::sync::Arc;

use egui::{Context, Theme};
use fluent_templates::LanguageIdentifier;
use toolbox_catalog::SchemeMode;
use toolbox_config::{SettingChange, Settings};
use toolbox_gui_kit::desktop::look::Look;
use toolbox_gui_kit::{Palettes, theme};
use toolbox_plan::UnitScope;

use super::App;
use crate::pages::Pages;
use crate::settings::{MotionChoice, SettingsCommand, SettingsStore, SettingsView, ThemeChoice};
use crate::{i18n, schemes};

#[derive(Debug, Default)]
pub struct PreferencesSetup {
    pub settings: Settings,
    /// The compositor blurs behind the window, see `toolbox_appmenu::backdrop`. The
    /// setting then decides whether the background is translucent.
    pub desktop_blur: bool,
    pub autostart: bool,
    /// `None` keeps every change in memory.
    pub store: Option<Arc<dyn SettingsStore>>,
}

impl PreferencesSetup {
    fn change(&mut self, change: SettingChange) {
        change.apply(&mut self.settings);
        if let Some(store) = &self.store {
            store.save(change);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Desktop {
    theme: Theme,
    motion: Motion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    Full,
    Reduced,
}

impl Desktop {
    pub(super) const fn of(look: &Look) -> Self {
        Self {
            theme: look.theme,
            motion: if look.reduced_motion {
                Motion::Reduced
            } else {
                Motion::Full
            },
        }
    }
}

#[derive(Debug)]
pub(super) struct Preferences {
    pub(super) setup: PreferencesSetup,
    pub(super) system_language: LanguageIdentifier,
    pub(super) desktop: Desktop,
    /// The desktop's palettes, which a picked colour scheme stands in for
    /// and System brings back.
    pub(super) palettes: Palettes,
}

impl Preferences {
    pub const fn new(setup: PreferencesSetup, system_language: LanguageIdentifier) -> Self {
        Self {
            setup,
            system_language,
            desktop: Desktop {
                theme: Theme::Dark,
                motion: Motion::Full,
            },
            palettes: Palettes::fallback(),
        }
    }
}

impl App {
    pub(super) fn run_setting(&mut self, ctx: &Context, command: SettingsCommand) {
        let prefs = &mut self.prefs.setup;
        match command {
            SettingsCommand::Language(code) => {
                prefs.change(SettingChange::Language(code));
                self.apply_language(ctx);
            }
            SettingsCommand::Theme(choice) => {
                self.state.theme = choice;
                self.keep_state();
                self.apply_choices(ctx);
            }
            SettingsCommand::Scheme(mode, id) => {
                prefs.change(match mode {
                    SchemeMode::Dark => SettingChange::DarkScheme(id),
                    SchemeMode::Light => SettingChange::LightScheme(id),
                });
                self.apply_palettes(ctx);
            }
            SettingsCommand::Motion(choice) => {
                self.state.motion = choice;
                self.keep_state();
                self.apply_choices(ctx);
            }
            SettingsCommand::StartAtLogin(on) => {
                prefs.autostart = on.is_on();
                if let Some(store) = &prefs.store {
                    store.set_autostart(on.is_on());
                }
            }
            SettingsCommand::Refresh(interval) => {
                prefs.change(SettingChange::Refresh(interval));
                self.services.home.status_every(interval.period());
            }
            SettingsCommand::UserUnits(user) => {
                prefs.change(SettingChange::UserUnits(user));
                self.pages
                    .open_services_on(UnitScope::from_user(user.is_on()));
            }
            SettingsCommand::CopyReports(on) => prefs.change(SettingChange::CopyReports(on)),
            SettingsCommand::Aur(on) => prefs.change(SettingChange::Aur(on)),
            SettingsCommand::BlurDesktop(on) => {
                prefs.change(SettingChange::BlurDesktop(on));
                theme::set_translucent(ctx, on.is_on() && prefs.desktop_blur);
            }
            SettingsCommand::LogLevel(level) => {
                prefs.change(SettingChange::LogLevel(level));
                toolbox_log::subscriber::set_level(level.into());
            }
        }
    }

    pub(super) fn apply_language(&self, ctx: &Context) {
        let language = i18n::shown(
            self.prefs.setup.settings.general.language.as_ref(),
            &self.prefs.system_language,
        );

        i18n::set_language(ctx, &language);
    }

    pub(super) fn apply_palettes(&self, ctx: &Context) {
        let colours = &self.prefs.setup.settings.colours;
        let palettes = self
            .catalogs
            .colour_schemes
            .as_ref()
            .map_or(self.prefs.palettes, |schemes| {
                schemes::palettes(self.prefs.palettes, schemes, colours)
            });

        theme::apply(ctx, &palettes);
    }

    pub(super) fn apply_choices(&self, ctx: &Context) {
        let desktop = self.prefs.desktop;
        let shown = match self.state.theme {
            ThemeChoice::FollowDesktop => desktop.theme,
            ThemeChoice::Dark => Theme::Dark,
            ThemeChoice::Light => Theme::Light,
        };

        let motion = match self.state.motion {
            MotionChoice::FollowSystem => desktop.motion,
            MotionChoice::Reduced => Motion::Reduced,
            MotionChoice::Full => Motion::Full,
        };

        ctx.set_theme(shown);
        theme::set_reduced_motion(ctx, motion == Motion::Reduced);
    }
}

pub(super) const fn view(
    prefs: &Preferences,
    theme: ThemeChoice,
    motion: MotionChoice,
) -> SettingsView<'_> {
    SettingsView {
        settings: &prefs.setup.settings,
        autostart: prefs.setup.autostart,
        desktop_blur: prefs.setup.desktop_blur,
        theme,
        motion,
        desktop: prefs.palettes,
    }
}

/// The pages, with Services on the scope the settings ask for.
pub(super) fn pages_for(prefs: &Preferences) -> Pages {
    let mut pages = Pages::default();
    pages.open_services_on(UnitScope::from_user(
        prefs.setup.settings.services.show_user_units,
    ));
    pages
}
