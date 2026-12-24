use core::mem::discriminant;
use std::borrow::Cow;

use egui::Ui;
use toolbox_core::domains::LoaderSettingsDomain;
use toolbox_core::features::boot::wanted_loader;
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{Place, Select, segmented, segmented_width};
use toolbox_plan::sdboot::{LoaderKey, LoaderSetting, LoaderSettings, LoaderTimeout, SdBootMenu};
use toolbox_plan::{LoaderDefault, Toggle};

use super::super::menu::{FIRST_SECONDS, TIMEOUT_MAX, flipped, seconds_field, timeout_widths};
use super::super::queued;
use crate::command::BootCommand;
use crate::i18n;
use crate::pages::PageContext;
use crate::pages::setting_row::{Words, row, wide_control};

const EDITOR: ThreeWay = ThreeWay {
    key: LoaderKey::Editor,
    title: "boot-sdboot-editor",
    detail: "boot-sdboot-editor-detail",
    setting: LoaderSetting::Editor,
};
const AUTO_ENTRIES: ThreeWay = ThreeWay {
    key: LoaderKey::AutoEntries,
    title: "boot-sdboot-auto-entries",
    detail: "boot-sdboot-auto-entries-detail",
    setting: LoaderSetting::AutoEntries,
};
const AUTO_FIRMWARE: ThreeWay = ThreeWay {
    key: LoaderKey::AutoFirmware,
    title: "boot-sdboot-auto-firmware",
    detail: "boot-sdboot-auto-firmware-detail",
    setting: LoaderSetting::AutoFirmware,
};

/// What tells one [`three_way`] row from the others.
struct ThreeWay {
    /// Finds the queued change of the row.
    key: LoaderKey,
    title: &'static str,
    detail: &'static str,
    setting: fn(Option<Toggle>) -> LoaderSetting,
}

pub fn show(ui: &mut Ui, context: &PageContext<'_>, menu: &SdBootMenu) {
    let settings = wanted_loader(&menu.settings, context.changes);

    default_entry(ui, context, menu, &settings);
    remember(ui, context, &settings);
    timeout(ui, context, &settings);
    three_way(ui, context, &EDITOR, settings.editor);
    three_way(ui, context, &AUTO_ENTRIES, settings.auto_entries);
    three_way(ui, context, &AUTO_FIRMWARE, settings.auto_firmware);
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
            if default.as_ref().is_some_and(LoaderDefault::is_saved) == remember
    );

    queued(ctx, marks)
}

fn send(context: &PageContext<'_>, setting: LoaderSetting) {
    context.commands.send(BootCommand::Loader(setting));
}

fn remembered(settings: &LoaderSettings) -> bool {
    settings
        .default
        .as_ref()
        .is_some_and(LoaderDefault::is_saved)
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

    let remembered = remembered(settings);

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
    let words = Words::new(&title)
        .description(&description)
        .queued(tag.as_deref());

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
    let on = remembered(settings);
    let tag = default_tag(context, &ctx, true);
    let detail = "boot-remember-detail";
    if flipped(ui, "boot-remember", detail, tag.as_deref(), on) {
        send(
            context,
            LoaderSetting::Default((!on).then(LoaderDefault::saved)),
        );
    }
}

fn timeout(ui: &mut Ui, context: &PageContext<'_>, settings: &LoaderSettings) {
    let ctx = ui.ctx().clone();
    let modes = [
        (None, i18n::text(&ctx, "boot-sdboot-unset")),
        (
            Some(LoaderTimeout::Seconds(FIRST_SECONDS)),
            i18n::text(&ctx, "boot-sdboot-timeout-seconds"),
        ),
        (
            Some(LoaderTimeout::MenuForce),
            i18n::text(&ctx, "boot-sdboot-timeout-menu-force"),
        ),
        (
            Some(LoaderTimeout::MenuHidden),
            i18n::text(&ctx, "boot-sdboot-timeout-menu-hidden"),
        ),
    ];

    let names: Vec<_> = modes.iter().map(|(_, name)| (&**name, None)).collect();

    // Any number of seconds is the one mode.
    let kind = |timeout: Option<LoaderTimeout>| timeout.map(|timeout| discriminant(&timeout));
    let mode = modes
        .iter()
        .position(|(timeout, _)| kind(*timeout) == kind(settings.timeout));

    let in_seconds = matches!(settings.timeout, Some(LoaderTimeout::Seconds(_)));
    let title = i18n::text(&ctx, "boot-timeout");
    let description = i18n::text(&ctx, "boot-sdboot-timeout-detail");
    let tag = tag(context, &ctx, LoaderKey::Timeout);
    let words = Words::new(&title)
        .description(&description)
        .queued(tag.as_deref());

    let (reserved, width) = timeout_widths(ui, in_seconds);
    row(ui, Place::Rest, &words, reserved, |ui| {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let picked = Select::new(&title, &names)
                .selected(mode)
                .placeholder(&i18n::text(&ctx, "boot-sdboot-timeout-menu-disabled"))
                .width(width)
                .show(ui)
                .value
                .filter(|index| Some(*index) != mode);

            let wanted = match picked.and_then(|index| modes.get(index)) {
                Some((timeout, _)) => Some(*timeout),
                None => seconds(ui, &ctx, settings.timeout).map(Some),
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
    seconds_field(ui, ctx, &mut value).then_some(LoaderTimeout::Seconds(value))
}

/// Three ways, as systemd-boot's own default differs between versions
/// and the page cannot know it. Segments show all three at once, where
/// four dropdowns read alike until opened.
fn three_way(ui: &mut Ui, context: &PageContext<'_>, of: &ThreeWay, value: Option<Toggle>) {
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, of.title);
    let description = i18n::text(&ctx, of.detail);
    let default = i18n::text(&ctx, "boot-sdboot-segment-default");
    let on = i18n::text(&ctx, "boot-sdboot-on");
    let off = i18n::text(&ctx, "boot-sdboot-off");
    let options = [
        (None, &*default),
        (Some(Toggle::On), &*on),
        (Some(Toggle::Off), &*off),
    ];

    let width = segmented_width(ui, &options);
    let tag = tag(context, &ctx, of.key);
    let words = Words::new(&title)
        .description(&description)
        .queued(tag.as_deref());

    row(ui, Place::Rest, &words, width, |ui| {
        let picked = segmented(ui, &title, &title, &options, value).value;

        if let Some(wanted) = picked.filter(|wanted| *wanted != value) {
            send(context, (of.setting)(wanted));
        }
    });
}
