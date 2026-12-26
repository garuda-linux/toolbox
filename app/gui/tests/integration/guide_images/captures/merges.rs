//! Home's merge dialog, on the captured `pacman.conf` and a copy that
//! turns its colours on.

use std::path::PathBuf;
use std::sync::Arc;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use image::RgbaImage;
use tokio::runtime::Runtime;
use toolbox_gui::{App, DesktopPorts, HomeReaders, PagePorts, Setup, reader};
use toolbox_services::queue::Queue;
use toolbox_system::testing::packages::PACMAN_CONF;

use super::dialog;
use crate::common::window;
use crate::look::look_for;
use crate::system::step_until;

/// The dialog is as tall as the window lets it, and one change needs little.
const LOW: f32 = 520.0;

const TITLE: &str = "Configuration files to merge";

pub(super) fn dialog_of_pacman_conf(theme: Theme) -> RgbaImage {
    let runtime = Runtime::new().unwrap();
    let handle = runtime.handle().clone();
    let look = look_for(&runtime, theme);

    let folder = tempfile::tempdir().unwrap();
    let etc = folder.path().join("root/etc");
    std::fs::create_dir_all(&etc).unwrap();
    let edited = PACMAN_CONF.replacen("\nColor\n", "\n#Color\n", 1);
    std::fs::write(etc.join("pacman.conf"), edited).unwrap();
    std::fs::write(etc.join("pacman.conf.pacnew"), PACMAN_CONF).unwrap();

    let mut status = crate::home::quiet();
    status.merges = Ok(vec![PathBuf::from("/etc/pacman.conf.pacnew")]);
    let status = Arc::new(status);
    let configs = crate::configs::on_folder(&handle, folder.path());

    let mut harness = window(LOW).with_theme(theme).build_eframe(move |cc| {
        let read = move || toolbox_system::Status::clone(&status);
        App::new(
            cc,
            Setup {
                queue: Queue::in_memory(toolbox_core::ChangeSet::default()),
                desktop: DesktopPorts {
                    look,
                    ..DesktopPorts::default()
                },
                home: HomeReaders {
                    status: Some(reader::spawn(
                        &handle,
                        toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
                        "status",
                        read,
                    )),
                    ..HomeReaders::default()
                },
                pages: PagePorts {
                    configs: Some(configs),
                    ..PagePorts::default()
                },
                ..Setup::default()
            },
        )
    });

    step_until(&mut harness, "the card", |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Review…")
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::Button, "Review…")
        .click();
    step_until(&mut harness, "the two files", |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Queue the Merge")
            .is_some()
    });

    dialog(&mut harness, TITLE)
}
