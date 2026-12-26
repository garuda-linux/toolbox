use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::watch::Receiver;
use toolbox_gui::catalogs::Catalogs;
use toolbox_gui::desktop::DesktopLook;
use toolbox_gui::desktop::files::DesktopFiles;
use toolbox_gui::desktop::follow::{self, CatalogApps};
use toolbox_gui::desktop::icon_files::{Indexed, SystemIcons, app_index};
use toolbox_gui_kit::desktop::family::Family;
use toolbox_system::SystemLookPortal;

/// The look the desktop sets, and the app pictures' lookup, which the
/// catalogs' apps and the rows that ask as they show share.
pub fn look(
    handle: &Handle,
    ctx: &egui::Context,
    family: Family,
    catalogs: &Catalogs,
) -> (Receiver<DesktopLook>, Arc<Indexed<SystemIcons>>) {
    let files = DesktopFiles::from_process();
    let pictures = app_index(files.icon_folders());
    let look = follow::spawn(
        handle,
        ctx.clone(),
        family,
        files,
        Arc::new(SystemLookPortal::default()),
        CatalogApps {
            names: catalogs.app_icon_names().into(),
            pictures: Arc::clone(&pictures),
        },
    );

    (look, pictures)
}
