use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use tokio::runtime::Runtime;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::boot::edit::Edit;
use toolbox_plan::sdboot::SdBootMenu;
use toolbox_plan::{GrubMenu, GrubPlatform, GrubState};
use toolbox_services::boot_menu::Menu;
use toolbox_state::Snapshot;
use toolbox_state::boot::CurrentGrub;
use toolbox_system::testing::file_chooser::FixedChooser;
use toolbox_system::{BootMenuSource, Chosen, FileChooser, MenuRead};

use super::{Boot, BootSetup, FileKind};
use crate::command::AppCommand;
use crate::page::PageId;
use crate::page_service::{Answer, PageService};
use crate::testing::captures::GRUB_CFG;
use crate::testing::until;

/// Counts its reads and answers the menu of [`GRUB_CFG`].
#[derive(Default)]
struct Source(AtomicUsize);

/// Counts its dialogs. Each stays open until `open` is cleared, then the
/// user cancels it.
#[derive(Default)]
struct Held {
    asked: AtomicUsize,
    open: AtomicBool,
}

impl BootMenuSource for Source {
    fn menu(&self, _cancel: &Arc<AtomicBool>) -> MenuRead {
        self.0.fetch_add(1, Ordering::SeqCst);
        MenuRead::Known(GrubMenu::for_platform(GRUB_CFG, GrubPlatform::Efi))
    }
}

impl FileChooser for Held {
    fn choose(&self, _title: &str, _filter: &str, _globs: &[&str]) -> Chosen {
        self.asked.fetch_add(1, Ordering::SeqCst);
        until("the dialog was never closed", || {
            !self.open.load(Ordering::SeqCst)
        });
        Chosen::Cancelled
    }
}

/// Answers a systemd-boot menu.
struct SdBoot;

impl BootMenuSource for SdBoot {
    fn menu(&self, _cancel: &Arc<AtomicBool>) -> MenuRead {
        MenuRead::SdBoot(SdBootMenu::default())
    }
}

fn boot(runtime: &Runtime, source: &Arc<Source>) -> Boot {
    let theme = "/usr/share/grub/themes/garuda/theme.txt".to_owned();
    boot_with(
        runtime,
        Arc::<Source>::clone(source),
        Arc::new(FixedChooser(Chosen::File(theme))),
    )
}

fn boot_with(
    runtime: &Runtime,
    menu: Arc<dyn BootMenuSource>,
    chooser: Arc<dyn FileChooser>,
) -> Boot {
    Boot::new(
        Some(BootSetup {
            runtime: runtime.handle().clone(),
            menu,
            chooser,
        }),
        egui::Context::default(),
    )
}

/// Takes results until `done` holds, and returns the edit of the last
/// picked file. Home is in view, so nothing opens the menu.
fn settle(boot: &mut Boot, done: impl Fn(&Boot, Option<&Edit>) -> bool) -> Option<Edit> {
    let mut picked = None;
    until("the job never ended", || {
        for answer in boot.take(PageId::Home, &Snapshot::default()) {
            if let AppCommand::Answer(Answer::EditBoot(edit)) = answer {
                picked = Some(edit);
            }
        }

        done(boot, picked.as_ref())
    });
    picked
}

#[test]
fn the_menu_is_read_only_once_the_page_opens_on_a_grub_system() {
    let runtime = Runtime::new().unwrap();
    let source = Arc::new(Source::default());
    let mut boot = boot(&runtime, &source);

    boot.open(false);
    assert_eq!(*boot.menu(), Menu::NotAsked);

    boot.open(true);
    assert_eq!(*boot.menu(), Menu::Loading);
    settle(&mut boot, |boot, _| boot.menu().known().is_some());

    boot.open(true);
    assert_eq!(
        source.0.load(Ordering::SeqCst),
        1,
        "opened again, read once"
    );
}

#[test]
fn a_finished_plan_reads_an_asked_menu_again_once_its_page_is_open() {
    let runtime = Runtime::new().unwrap();
    let source = Arc::new(Source::default());
    let mut boot = boot(&runtime, &source);

    boot.plan_finished(PlanEnd::Succeeded);
    assert_eq!(*boot.menu(), Menu::NotAsked, "never asked, never read");

    boot.open(true);
    settle(&mut boot, |boot, _| boot.menu().known().is_some());
    boot.plan_finished(PlanEnd::Succeeded);
    boot.take(PageId::Home, &Snapshot::default());
    assert!(!boot.reading(), "a read may ask for a password");

    boot.open(true);
    assert!(boot.reading());
    assert!(
        boot.menu().known().is_some(),
        "the old menu shows while the menu is read again"
    );

    settle(&mut boot, |_, _| source.0.load(Ordering::SeqCst) == 2);
}

#[test]
fn a_chosen_file_comes_back_with_its_kind() {
    let runtime = Runtime::new().unwrap();
    let source = Arc::new(Source::default());
    let mut boot = boot(&runtime, &source);

    boot.choose(FileKind::Theme, "Choose a GRUB Theme", "GRUB theme");
    let picked = settle(&mut boot, |_, picked| picked.is_some());

    assert_eq!(
        picked,
        Some(Edit::Theme(Some(
            "/usr/share/grub/themes/garuda/theme.txt".to_owned()
        )))
    );
}

/// A second dialog would drop the first one's answer.
#[test]
fn a_second_choose_waits_until_the_open_dialog_is_answered() {
    let runtime = Runtime::new().unwrap();
    let chooser = Arc::new(Held::default());
    chooser.open.store(true, Ordering::SeqCst);
    let mut boot = boot_with(
        &runtime,
        Arc::new(Source::default()),
        Arc::<Held>::clone(&chooser),
    );

    boot.choose(FileKind::Theme, "Choose a GRUB Theme", "GRUB theme");
    until("the dialog never opened", || {
        chooser.asked.load(Ordering::SeqCst) == 1
    });
    boot.choose(FileKind::Background, "Choose a picture", "Picture");
    chooser.open.store(false, Ordering::SeqCst);
    settle(&mut boot, |boot, _| !boot.choosing());

    boot.choose(FileKind::Background, "Choose a picture", "Picture");
    until("the cancelled dialog blocked the next one", || {
        chooser.asked.load(Ordering::SeqCst) == 2
    });
    settle(&mut boot, |boot, _| !boot.choosing());

    assert_eq!(chooser.asked.load(Ordering::SeqCst), 2);
}

fn answered(chosen: Chosen) -> bool {
    let runtime = Runtime::new().unwrap();
    let mut boot = boot_with(
        &runtime,
        Arc::new(Source::default()),
        Arc::new(FixedChooser(chosen)),
    );

    boot.choose(FileKind::Theme, "Choose a GRUB Theme", "GRUB theme");
    settle(&mut boot, |boot, _| !boot.choosing());
    boot.chooser_failed()
}

/// A dialog that never opened says so, a cancelled one is no failure.
#[test]
fn a_dialog_that_could_not_open_is_told_from_a_cancelled_one() {
    assert_eq!(
        [answered(Chosen::Failed), answered(Chosen::Cancelled)],
        [true, false]
    );
}

#[test]
fn opening_the_kernels_page_reads_the_menu_its_default_comes_from() {
    let runtime = Runtime::new().unwrap();
    let source = Arc::new(Source::default());
    let mut boot = boot(&runtime, &source);
    let mut snapshot = Snapshot::default();
    snapshot.insert(CurrentGrub(GrubState::read("")));

    PageService::take(&mut boot, PageId::Kernels, &snapshot);
    settle(&mut boot, |boot, _| boot.menu().known().is_some());

    assert_eq!(source.0.load(Ordering::SeqCst), 1);
}

/// The answer of a read from before the plan ended lands first.
#[test]
fn settings_read_before_the_plan_ended_stay_unknown_to_the_guards() {
    let runtime = Runtime::new().unwrap();
    let chooser = Arc::new(FixedChooser(Chosen::Cancelled));
    let mut boot = boot_with(&runtime, Arc::new(SdBoot), chooser);
    boot.open(true);
    boot.plan_finished(PlanEnd::Succeeded);

    settle(&mut boot, |boot, _| boot.menu().sdboot().is_some());

    assert!(boot.reading(), "one more read runs");
    assert_eq!(boot.loader(), None);

    settle(&mut boot, |boot, _| !boot.reading());
    assert!(boot.loader().is_some());
}
