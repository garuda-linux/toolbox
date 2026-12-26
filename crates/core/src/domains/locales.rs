//! Locales: which lines of `/etc/locale.gen` are switched on, and the
//! system language in `/etc/locale.conf`. Both go through the root helper
//! as typed file edits, so one password covers them with everything else.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use toolbox_plan::{LocaleEntry, LocaleName, PlannedAction, RootAction, Toggle, same_locale};
use toolbox_state::locales::{CurrentSystemLocale, EnabledLocales};

use super::each;
use crate::SummaryCode;
use crate::domain::{Domain, Single, Stage, Staged, Summary};
use crate::features::{Guard, Guarded};

#[derive(Debug)]
pub struct Locales;

/// After [`Locales`]: the helper refuses a language whose locale is not
/// enabled, and an apply may enable it first.
#[derive(Debug)]
pub struct SystemLocales;

impl Domain for Locales {
    type Item = LocaleEntry;
    type State = EnabledLocales;
    type Wish = Toggle;

    const ID: &'static str = "locales";
    const STAGE: Stage = Stage::LOCALES;
    const CODES: &'static [SummaryCode] = &[SummaryCode::LocaleDisable, SummaryCode::LocaleEnable];
    const GUARDS: Guarded = Guarded::By(&[Guard::Locales]);

    fn is_satisfied(item: &LocaleEntry, wish: &Toggle, state: &EnabledLocales) -> bool {
        super::toggled(item, *wish, &state.0)
    }

    /// One `locale-gen` after all edits: it rebuilds every enabled locale
    /// each time it runs.
    fn plan(changes: &[(&LocaleEntry, &Toggle)]) -> Vec<Staged> {
        changes
            .iter()
            .map(|(entry, wish)| RootAction::SetLocaleEnabled {
                locale: (*entry).clone(),
                enabled: **wish,
            })
            .chain([RootAction::GenerateLocales])
            .map(PlannedAction::Root)
            .map(|action| Staged::at(Self::STAGE, action))
            .collect()
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        Cow::Owned(item.to_string())
    }

    fn summary(item: &LocaleEntry, wish: &Toggle) -> Summary {
        Summary::toggle(
            *wish,
            SummaryCode::LocaleEnable,
            SummaryCode::LocaleDisable,
            item.label(),
        )
    }
}

impl Domain for SystemLocales {
    type Item = Single;
    type State = CurrentSystemLocale;
    type Wish = LocaleName;

    const ID: &'static str = "system-locale";
    const STAGE: Stage = Stage::LOCALES.after(10);
    const CODES: &'static [SummaryCode] = &[SummaryCode::SystemLocale];
    const GUARDS: Guarded = Guarded::By(&[Guard::Locales]);

    fn is_satisfied(_item: &Single, wish: &LocaleName, state: &CurrentSystemLocale) -> bool {
        state
            .0
            .as_ref()
            .is_some_and(|current| same_locale(current, wish))
    }

    fn plan(changes: &[(&Single, &LocaleName)]) -> Vec<Staged> {
        each(Self::STAGE, changes, |_, locale| {
            RootAction::SetSystemLocale {
                locale: locale.clone(),
            }
        })
    }

    fn key(_item: &Single) -> Cow<'_, str> {
        super::single_key::<Self>()
    }

    fn summary(_item: &Single, wish: &LocaleName) -> Summary {
        Summary::of(SummaryCode::SystemLocale, wish.to_string())
    }
}
