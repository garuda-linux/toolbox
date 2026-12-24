//! What the start reads before the window: the settings file, the
//! autostart check and the log's profiler.

use std::path::PathBuf;
use std::sync::Arc;

use toolbox_cli::args::Window;
use toolbox_config::{AUTOSTART_ENTRY, Autostart, Paths, Settings};
use toolbox_gui::PreferencesSetup;
use toolbox_gui::pages::home::HomeProblem;
use toolbox_gui::settings::FileStore;
use toolbox_log::subscriber;
use toolbox_state::boot::booted_from_snapshot;
use tracing::level_filters::LevelFilter;

/// Transparent from the start, since the translucent background over a
/// blurred desktop needs an alpha surface when the window is created. Opaque
/// fills keep it opaque otherwise.
pub fn native_options(app_id: &str) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(app_id)
            .with_transparent(true)
            .with_inner_size([1400.0, 960.0])
            .with_min_inner_size(toolbox_gui::zoom::SMALLEST_WINDOW),
        renderer: eframe::Renderer::Wgpu,
        persist_window: true,
        ..Default::default()
    }
}

/// What the look of the app takes from the created window.
pub fn follow_window(cc: &eframe::CreationContext<'_>, prefs: &mut PreferencesSetup) {
    desktop_blur(cc, prefs);
    follow_adapter(cc);
}

/// Asks the compositor for blur behind the window. The setting decides
/// whether the background is translucent with it, so the setting can change
/// later without asking again.
fn desktop_blur(cc: &eframe::CreationContext<'_>, prefs: &mut PreferencesSetup) {
    let available = toolbox_appmenu::backdrop::install(cc).translucent();
    prefs.desktop_blur = available;
    toolbox_gui_kit::theme::set_translucent(
        &cc.egui_ctx,
        available && prefs.settings.window.blur_desktop,
    );
}

/// Keeps spinners still where no graphics card draws the window, as in a
/// virtual machine.
fn follow_adapter(cc: &eframe::CreationContext<'_>) {
    let by_cpu = cc
        .wgpu_render_state
        .as_ref()
        .is_some_and(|state| state.adapter.get_info().device_type == eframe::wgpu::DeviceType::Cpu);

    toolbox_gui_kit::motion::set_drawn_by_cpu(&cc.egui_ctx, by_cpu);
}

/// The settings, with the log detail they ask for. A broken file still gives
/// the defaults, which Home names, and the log says what was wrong.
pub fn load_settings(paths: &Paths) -> (Settings, Option<HomeProblem>) {
    let loaded = Settings::load(&paths.settings_file());

    subscriber::set_level(LevelFilter::from(loaded.settings.general.log_level));

    let problem = loaded.problem.map(|problem| {
        tracing::warn!("{problem}");
        HomeProblem::SettingsBroken(paths.settings_file())
    });

    (loaded.settings, problem)
}

/// The Settings page's start: the file's settings, the autostart link,
/// and both written back on a thread of their own.
pub fn preferences(paths: &Paths, settings: Settings, ctx: &egui::Context) -> PreferencesSetup {
    let autostart = Autostart::new(paths.autostart_dir(), PathBuf::from(AUTOSTART_ENTRY));
    if let Err(error) = autostart.follow_moves() {
        tracing::warn!("could not move the autostart link: {error}");
    }

    let enabled = autostart.is_enabled();
    let store = FileStore::new(
        paths.settings_file(),
        paths.window_state_file(),
        autostart,
        ctx.clone(),
    );

    PreferencesSetup {
        desktop_blur: false,
        settings,
        autostart: enabled,
        store: Some(Arc::new(store)),
    }
}

/// A boot into a Btrfs snapshot is for a rescue, so the login start opens
/// no window then.
pub fn skips_autostart(window: &Window) -> bool {
    let skips = window.autostart
        && std::fs::read_to_string("/proc/cmdline")
            .is_ok_and(|cmdline| booted_from_snapshot(&cmdline));

    if skips {
        tracing::info!("no start at login after a boot into a snapshot");
    }

    skips
}

/// Tracy's layer in a profiling build.
#[cfg(feature = "profiling")]
#[expect(
    clippy::unnecessary_wraps,
    reason = "a build without the feature has no layer"
)]
pub fn profiler() -> Option<subscriber::Profiler> {
    Some(toolbox_gui::profiling::layer())
}

#[cfg(not(feature = "profiling"))]
pub const fn profiler() -> Option<subscriber::Profiler> {
    None
}
