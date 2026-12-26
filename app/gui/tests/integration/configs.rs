//! The Config Files page on the self-test's own catalog and files.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use tokio::process::Command as Process;
use tokio::runtime::{Handle, Runtime};
use toolbox_catalog::{ConfigFileCatalog, LoadProblem};
use toolbox_core::ChangeSet;
use toolbox_gui::configs::ConfigsSetup;
use toolbox_gui::{App, DesktopPorts, PagePorts, Setup};
use toolbox_plan::ConfigFilePath;
use toolbox_plan::protocol::Mode;
use toolbox_services::apply::{self, Launcher};
use toolbox_services::queue::Queue;
use toolbox_system::{DryRunEditor, EditFolder, Editing, HelperFetch, SystemConfigFiles};

use crate::common::{TALL, window};
use crate::console::{FakeLauncher, silent_script};
use crate::look::look_for;
use crate::system::{settle, step_until};

/// The fixture the self-test uses too.
const FIXTURE: &str = "../../tests/selftest/configs";

/// Every file of the fixture is readable, so the helper is never asked.
struct NoHelper;

/// A dry run, as anything else starts the editor of this computer.
struct NoEditor(FakeLauncher);

/// The app on Config Files. The runtime and the folder live as long as
/// the harness.
pub struct Fixture {
    harness: Harness<'static, App>,
    _runtime: Runtime,
    _folder: tempfile::TempDir,
}

impl Fixture {
    pub const fn harness(&mut self) -> &mut Harness<'static, App> {
        &mut self.harness
    }
}

impl HelperFetch for NoHelper {
    fn fetch_command(&self, _path: &ConfigFilePath) -> Command {
        Command::new("false")
    }
}

impl Launcher for NoEditor {
    fn command(&self) -> Process {
        self.0.command()
    }

    fn mode(&self) -> Mode {
        Mode::DryRun
    }
}

/// The self-test's Config Files fixture, read only. Nothing is written, so
/// the picture needs no folder of its own.
pub fn read_only(runtime: &Handle) -> ConfigsSetup {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let copies = EditFolder::new(&std::env::temp_dir().join("garuda-toolbox-coverage"));

    setup_for(runtime, &dir, copies)
}

/// The files below `folder`, `/` as its `root` and the home as its `home`.
/// They need no catalog, as only Home's merge dialog reads them.
pub fn on_folder(runtime: &Handle, folder: &Path) -> ConfigsSetup {
    setup_for(runtime, folder, EditFolder::new(&folder.join("copies")))
}

fn setup_for(runtime: &Handle, dir: &Path, copies: EditFolder) -> ConfigsSetup {
    ConfigsSetup {
        runtime: runtime.clone(),
        source: Arc::new(SystemConfigFiles::new(
            dir.join("root"),
            dir.join("home"),
            NoHelper,
        )),
        catalog: ConfigFileCatalog::load(dir).map_err(|error| LoadProblem::from(&error)),
        copies,
        editing: Arc::new(DryRunEditor),
        visual: None,
        editor: None,
        mode: Mode::DryRun,
    }
}

fn copy_fixture(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy_fixture(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

pub fn configs() -> Fixture {
    configs_on(Theme::Dark)
}

pub fn configs_on(theme: Theme) -> Fixture {
    configs_edited_by(theme, Arc::new(DryRunEditor))
}

/// With `editing` in place of the editor, whose step a dry run ends.
pub fn configs_edited_by(theme: Theme, editing: Arc<dyn Editing>) -> Fixture {
    let runtime = Runtime::new().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path().join("configs");
    fs::create_dir_all(dir.join("home")).unwrap();
    copy_fixture(&Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE), &dir);
    fs::write(dir.join("home/.bashrc"), "# ~/.bashrc\n").unwrap();

    let handle = runtime.handle().clone();
    let copies = EditFolder::new(&folder.path().join("copies"));
    let setup = ConfigsSetup {
        editing,
        ..setup_for(&handle, &dir, copies)
    };

    let look = look_for(&runtime, theme);
    let mut harness = window(TALL).with_theme(theme).build_eframe(move |cc| {
        App::new(
            cc,
            Setup {
                queue: Queue::in_memory(ChangeSet::default()),
                apply: Some(apply::spawn(
                    &handle,
                    toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
                    Arc::new(NoEditor(FakeLauncher(silent_script()))),
                )),
                desktop: DesktopPorts {
                    look,
                    ..DesktopPorts::default()
                },
                pages: PagePorts {
                    configs: Some(setup),
                    ..PagePorts::default()
                },
                ..Setup::default()
            },
        )
    });

    harness.run();
    harness
        .get_by_role_and_label(Role::Tab, "Config Files")
        .click();
    step_until(&mut harness, "the list", |harness| {
        harness.query_all_by_label("GRUB default").next().is_some()
    });
    settle(&mut harness);

    Fixture {
        harness,
        _runtime: runtime,
        _folder: folder,
    }
}

/// Opens the first file that is only shown, scrolled into view first.
pub fn view_first_file(harness: &mut Harness<'static, App>) {
    harness
        .query_all_by_label_contains("View, ")
        .next()
        .unwrap()
        .scroll_to_me();
    harness.run();
    harness
        .query_all_by_label_contains("View, ")
        .next()
        .unwrap()
        .click();
    step_until(harness, "the text", |harness| {
        harness.query_all_by_label("Copy All").next().is_some()
    });
}

#[test]
fn the_files_that_exist_show_by_section() {
    let mut fixture = configs();
    let harness = fixture.harness();

    for label in [
        "Bootloader",
        "System",
        "User Environment",
        "Hostname",
        "Bash",
    ] {
        assert!(
            harness.query_all_by_label(label).next().is_some(),
            "{label}"
        );
    }

    assert!(harness.query_all_by_label("Fstab").next().is_some());
}

#[test]
fn a_guarded_file_is_shown_read_only() {
    let mut fixture = configs();
    let harness = fixture.harness();

    view_first_file(harness);

    assert!(
        harness
            .query_all_by_label_contains("The Text of /etc/group")
            .next()
            .is_some()
    );
}
