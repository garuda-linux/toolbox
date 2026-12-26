//! The Kernels page with a running default kernel: its row shows Running
//! and Default side by side, in English, German and at the smallest window.

use core::sync::atomic::AtomicBool;
use std::sync::Arc;

use egui::Theme;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use tokio::runtime::Runtime;
use toolbox_gui::boot::BootSetup;
use toolbox_gui::{App, PagePorts, Setup};
use toolbox_plan::{GrubMenu, GrubPlatform, GrubState, KernelRelease};
use toolbox_state::boot::CurrentGrub;
use toolbox_state::kernels::RunningKernel;
use toolbox_system::{BootMenuSource, Chosen, FileChooser, MenuRead};

use crate::common::SMALLEST;
use crate::kernels::{kernels_with, package, system};
use crate::system::{shows, step_until};

/// Reads the menu of the Lima capture, as the Boot page would.
struct LimaMenu;

impl BootMenuSource for LimaMenu {
    fn menu(&self, _cancel: &Arc<AtomicBool>) -> MenuRead {
        MenuRead::Known(GrubMenu::for_platform(
            toolbox_plan::testing::grub::LIMA_GRUB_CFG,
            GrubPlatform::Efi,
        ))
    }
}

/// Never asked, the menu of this test asks for no file.
struct NoFile;

impl FileChooser for NoFile {
    fn choose(&self, _title: &str, _filter: &str, _globs: &[&str]) -> Chosen {
        Chosen::Cancelled
    }
}

/// The Lima GRUB menu's default set to the advanced entry of linux-lts.
fn lts_default() -> String {
    let grub = toolbox_plan::testing::grub::LIMA_DEFAULT_GRUB;
    assert!(
        grub.contains("GRUB_DEFAULT=0"),
        "the Lima GRUB file has no GRUB_DEFAULT=0 to replace"
    );
    grub.replacen(
        "GRUB_DEFAULT=0",
        "GRUB_DEFAULT='gnulinux-advanced-cd2fff21-4bb7-40f3-a158-406f545e11e6>gnulinux-linux-lts-advanced-cd2fff21-4bb7-40f3-a158-406f545e11e6'",
        1,
    )
}

/// linux-lts runs and is the default of the GRUB menu, in `language`, whose
/// words for the default and for a built module are `default` and `built`.
fn running_default(
    language: &str,
    default: &'static str,
    built: &'static str,
) -> (Harness<'static, App>, Runtime) {
    let mut system = system(false);
    system.insert(RunningKernel {
        release: KernelRelease::new("6.12.9-1-lts").unwrap(),
        package: Some(package("linux-lts")),
    });
    system.insert(CurrentGrub(GrubState::read(&lts_default())));

    let runtime = Runtime::new().unwrap();
    let setup = Setup {
        system_language: language.parse().unwrap(),
        pages: PagePorts {
            boot: Some(BootSetup {
                runtime: runtime.handle().clone(),
                menu: Arc::new(LimaMenu),
                chooser: Arc::new(NoFile),
            }),
            ..PagePorts::default()
        },
        ..Setup::default()
    };

    let mut harness = kernels_with(system, &runtime, Theme::Dark, setup, built);
    step_until(&mut harness, "the default", shows(default));
    harness.run();
    (harness, runtime)
}

#[test]
fn a_running_default_kernel_shows_running_then_default() {
    let (mut harness, _runtime) =
        running_default("en-US", "Default", "nvidia 550.90.07: installed");

    harness.snapshot("kernels/running_default_dark");
}

#[test]
fn a_running_default_kernel_keeps_both_states_in_german() {
    let (mut harness, _runtime) =
        running_default("de-DE", "Standard", "nvidia 550.90.07: installiert");

    assert!(harness.query_by_label("Läuft").is_some());
    harness.snapshot("kernels/running_default_german");
}

#[test]
fn a_running_default_kernel_keeps_both_states_at_the_smallest_window() {
    let (mut harness, _runtime) =
        running_default("en-US", "Default", "nvidia 550.90.07: installed");

    harness.set_size(egui::vec2(SMALLEST.0, SMALLEST.1));
    harness.run();
    harness.get_by_label("Running").scroll_to_me();
    harness.run();

    harness.snapshot("kernels/running_default_smallest");
}

#[test]
fn a_running_default_kernel_keeps_both_states_in_german_at_the_smallest_window() {
    let (mut harness, _runtime) =
        running_default("de-DE", "Standard", "nvidia 550.90.07: installiert");

    harness.set_size(egui::vec2(SMALLEST.0, SMALLEST.1));
    harness.run();
    harness.get_by_label("Läuft").scroll_to_me();
    harness.run();

    harness.snapshot("kernels/running_default_german_smallest");
}
