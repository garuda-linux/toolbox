use std::borrow::Cow;

use egui::Ui;
use toolbox_core::domains::LoaderSettingsDomain;
use toolbox_core::features::boot::wanted_loader;
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{Place, Select, segmented, segmented_width};
use toolbox_plan::sdboot::{LoaderKey, LoaderSetting, LoaderSettings, LoaderTimeout, SdBootMenu};
use toolbox_plan::{LoaderDefault, Toggle};

use super::super::menu::{FIRST_SECONDS, TIMEOUT_MAX, seconds_field, timeout_widths};
use super::super::queued;
use crate::command::BootCommand;
use crate::i18n;
use crate::pages::PageContext;
use crate::pages::setting_row::{Switch, Words, row, switch_row, wide_control};

pub fn show(ui: &mut Ui, context: &PageContext<'_>, menu: &SdBootMenu) {
    let settings = wanted_loader(&menu.settings, context.changes);

    default_entry(ui, context, menu, &settings);
    remember(ui, context, &settings);
    timeout(ui, context, &settings);
    switch(ui, context, LoaderKey::Editor, settings.editor);
    switch(ui, context, LoaderKey::AutoEntries, settings.auto_entries);
    switch(ui, context, LoaderKey::AutoFirmware, settings.auto_firmware);
}

fn tag(
    context: &PageContext<'_>,
    ctx: &egui::Context,
    key: LoaderKey,
) -> Option<Cow<'static, str>> {
    queued(
        ctx,
        LoaderSettingsDomain::queued(context.changes, key).is_some(),
    )
}

/// The default entry and remembering the last one both write `default`.
/// A queued `@saved` marks the remember row, any other value the entry.
fn default_tag(
    context: &PageContext<'_>,
    ctx: &egui::Context,
    remember: bool,
) -> Option<Cow<'static, str>> {
    let queued_default = LoaderSettingsDomain::queued(context.changes, LoaderKey::Default);
    let marks = matches!(
        queued_default,
        Some(LoaderSetting::Default(default))
            if (default == Some(LoaderDefault::saved())) == remember
    );

    queued(ctx, marks)
}

fn send(context: &PageContext<'_>, setting: LoaderSetting) {
    context.commands.send(BootCommand::Loader(setting));
}

fn default_entry(
    ui: &mut Ui,
    context: &PageContext<'_>,
    menu: &SdBootMenu,
    settings: &LoaderSettings,
) {
    let ctx = ui.ctx().clone();
    let entries: Vec<_> = menu.choosable().collect();
    let names: Vec<_> = entries
        .iter()
        .map(|entry| (entry.title.as_str(), None))
        .collect();

    let remembered = settings.default.as_ref() == Some(&LoaderDefault::saved());
    let current = settings.default.as_ref().and_then(|default| {
        entries.iter().position(|entry| {
            entry.default_pattern() == *default || entry.id.as_str() == default.as_str()
        })
    });

    let placeholder = match &settings.default {
        None => i18n::text(&ctx, "boot-sdboot-default-first"),
        Some(_) if remembered => i18n::text(&ctx, "boot-default-last"),
        Some(other) => Cow::Owned(other.as_str().to_owned()),
    };

    let title = i18n::text(&ctx, "boot-default");
    let description = i18n::text(&ctx, "boot-default-known");
    let tag = default_tag(context, &ctx, false);
    let words = Words {
        title: &title,
        description: &description,
        note: None,
        queued: tag.as_deref(),
        current: None,
    };

    let width = wide_control(ui);
    row(ui, Place::First, &words, width, |ui| {
        let picked = ui
            .enabled_ui(!remembered && !entries.is_empty(), |ui| {
                Select::new(&title, &names)
                    .selected(current)
                    .placeholder(&placeholder)
                    .width(width)
                    .show(ui)
            })
            .inner;

        if let Some(entry) = picked.value.and_then(|index| entries.get(index)) {
            send(
                context,
                LoaderSetting::Default(Some(entry.default_pattern())),
            );
        }
    });
}

/// Off cannot know the default from before `@saved`, so it goes back to
/// the first entry.
fn remember(ui: &mut Ui, context: &PageContext<'_>, settings: &LoaderSettings) {
    let ctx = ui.ctx().clone();
    let on = settings.default.as_ref() == Some(&LoaderDefault::saved());
    let title = i18n::text(&ctx, "boot-remember");
    let description = i18n::text(&ctx, "boot-remember-detail");
    let tag = default_tag(context, &ctx, true);
    let words = Words {
        title: &title,
        description: &description,
        note: None,
        queued: tag.as_deref(),
        current: None,
    };

    if switch_row(ui, Place::Rest, &words, Switch { on, enabled: true }) {
        send(
            context,
            LoaderSetting::Default((!on).then(LoaderDefault::saved)),
        );
    }
}

fn timeout(ui: &mut Ui, context: &PageContext<'_>, settings: &LoaderSettings) {
    let ctx = ui.ctx().clone();
    let modes = [
        i18n::text(&ctx, "boot-sdboot-unset"),
        i18n::text(&ctx, "boot-sdboot-timeout-seconds"),
        i18n::text(&ctx, "boot-sdboot-timeout-menu-force"),
        i18n::text(&ctx, "boot-sdboot-timeout-menu-hidden"),
    ];

    let names: Vec<_> = modes.iter().map(|name| (&**name, None)).collect();
    let mode = match settings.timeout {
        None => Some(0),
        Some(LoaderTimeout::Seconds(_)) => Some(1),
        Some(LoaderTimeout::MenuForce) => Some(2),
        Some(LoaderTimeout::MenuHidden) => Some(3),
        Some(LoaderTimeout::MenuDisabled) => None,
    };

    let title = i18n::text(&ctx, "boot-timeout");
    let description = i18n::text(&ctx, "boot-sdboot-timeout-detail");
    let tag = tag(context, &ctx, LoaderKey::Timeout);
    let words = Words {
        title: &title,
        description: &description,
        note: None,
        queued: tag.as_deref(),
        current: None,
    };

    let (reserved, width) = timeout_widths(ui, mode == Some(1));
    row(ui, Place::Rest, &words, reserved, |ui| {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let picked = Select::new(&title, &names)
                .selected(mode)
                .placeholder(&i18n::text(&ctx, "boot-sdboot-timeout-menu-disabled"))
                .width(width)
                .show(ui)
                .value;

            let wanted = match picked {
                Some(0) => Some(None),
                Some(1) => Some(Some(LoaderTimeout::Seconds(FIRST_SECONDS))),
                Some(2) => Some(Some(LoaderTimeout::MenuForce)),
                Some(3) => Some(Some(LoaderTimeout::MenuHidden)),
                Some(_) | None => seconds(ui, &ctx, settings.timeout).map(Some),
            };

            if let Some(timeout) = wanted.filter(|timeout| *timeout != settings.timeout) {
                send(context, LoaderSetting::Timeout(timeout));
            }
        });
    });
}

fn seconds(
    ui: &mut Ui,
    ctx: &egui::Context,
    timeout: Option<LoaderTimeout>,
) -> Option<LoaderTimeout> {
    let Some(LoaderTimeout::Seconds(now)) = timeout else {
        return None;
    };

    let mut value = now.min(TIMEOUT_MAX);
    seconds_field(ui, ctx, &mut value);

    Some(LoaderTimeout::Seconds(value))
}

/// Three ways, as systemd-boot's own default differs between versions
/// and the page cannot know it. Segments show all three at once, where
/// four dropdowns read alike until opened.
fn switch(ui: &mut Ui, context: &PageContext<'_>, key: LoaderKey, value: Option<Toggle>) {
    let ctx = ui.ctx().clone();
    let (id, detail) = match key {
        LoaderKey::Editor => ("boot-sdboot-editor", "boot-sdboot-editor-detail"),
        LoaderKey::AutoEntries => (
            "boot-sdboot-auto-entries",
            "boot-sdboot-auto-entries-detail",
        ),
        LoaderKey::AutoFirmware => (
            "boot-sdboot-auto-firmware",
            "boot-sdboot-auto-firmware-detail",
        ),
        LoaderKey::Timeout | LoaderKey::Default => return,
    };

    let title = i18n::text(&ctx, id);
    let description = i18n::text(&ctx, detail);
    let default = i18n::text(&ctx, "boot-sdboot-segment-default");
    let on = i18n::text(&ctx, "boot-sdboot-on");
    let off = i18n::text(&ctx, "boot-sdboot-off");
    let options = [
        (None, &*default),
        (Some(Toggle::On), &*on),
        (Some(Toggle::Off), &*off),
    ];

    let names = [&*default, &*on, &*off];
    let width = segmented_width(ui, &names);
    let tag = tag(context, &ctx, key);
    let words = Words {
        title: &title,
        description: &description,
        note: None,
        queued: tag.as_deref(),
        current: None,
    };

    row(ui, Place::Rest, &words, width, |ui| {
        let picked = segmented(ui, &title, &title, &options, value).value;

        if let Some(wanted) = picked.filter(|wanted| *wanted != value) {
            let setting = match key {
                LoaderKey::Editor => LoaderSetting::Editor(wanted),
                LoaderKey::AutoEntries => LoaderSetting::AutoEntries(wanted),
                LoaderKey::AutoFirmware => LoaderSetting::AutoFirmware(wanted),
                LoaderKey::Timeout | LoaderKey::Default => return,
            };

            send(context, setting);
        }
    });
}
