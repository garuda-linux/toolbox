mod instances;
mod parity;

use core::sync::atomic::{AtomicUsize, Ordering};
use std::collections::BTreeSet;
use std::sync::Arc;

use toolbox_aur::{Answer, AurError, AurSource, Cache, Transport};
use toolbox_cli::args::{Confirm, PackageArgs, PackageInstall};
use toolbox_core::ChangeSet;
use toolbox_core::domains::AurPackages;
use toolbox_core::features::maintenance::Program;
use toolbox_https::{ClientError, Clock, RequestError, Validators};
use toolbox_plan::sdboot::SdBootMenu;
use toolbox_plan::{FetchRefusal, GrubMenu, MergeCopy, PackageName, Toggle, UnitScope};
use toolbox_services::catalogs::Catalogs;
use toolbox_state::Snapshot;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_state::aur::{AurIndex, AurRoute, RouteKind};
use toolbox_state::kernels::DkmsEntry;
use toolbox_state::parts::{InstalledPackages, SyncPackages};
use toolbox_state::services::UnitInfo;
use toolbox_system::systemd::UnitList;
use toolbox_system::{ConfigReadError, MergePair, ProbeError};

use super::{Sources, SystemReads, build};
use crate::change::Refused;
use crate::queue::add::Queueable;
use crate::testing::aur_package;

#[derive(Default)]
struct Copy {
    reads: AtomicUsize,
}

impl AurSource for Copy {
    fn index(&self) -> Result<AurIndex, AurError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Ok(AurIndex {
            packages: ["paru-bin", "yay-bin"].map(aur_package).to_vec(),
            downloaded: jiff::Timestamp::UNIX_EPOCH,
            stale: false,
        })
    }
}

#[derive(Default)]
struct Offline {
    requests: AtomicUsize,
}

impl Transport for Offline {
    fn get(&self, _url: &str, _validators: &Validators) -> Result<Answer, RequestError> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        Err(RequestError::NoAnswer(Arc::new(ClientError::Io(
            std::io::Error::other("offline"),
        ))))
    }
}

struct Fixed;

impl Clock for Fixed {
    fn now(&self) -> jiff::Timestamp {
        jiff::Timestamp::constant(1_736_467_200, 0)
    }
}

/// The running system from memory: its units, its DKMS modules, its
/// systemd-boot menu, the files of its copies pacman left and
/// garuda-update installed.
#[derive(Default)]
struct FakeSystem {
    units: Vec<UnitInfo>,
    dkms: Vec<DkmsEntry>,
    menu: Option<SdBootMenu>,
    merges: Vec<MergePair>,
}

impl SystemReads for FakeSystem {
    fn desktops(&self) -> Vec<String> {
        vec!["KDE".to_owned()]
    }

    fn units(&self, _scope: UnitScope) -> UnitList {
        Ok(Arc::new(self.units.clone()))
    }

    fn dkms(&self) -> Result<Vec<DkmsEntry>, ProbeError> {
        Ok(self.dkms.clone())
    }

    fn garuda_update(&self) -> Program {
        Program::Found
    }

    fn group_packages(&self, name: &PackageName) -> BTreeSet<PackageName> {
        let member = (name.as_str() == "ipa-fonts").then_some("otf-ipafont");

        member.map(self::name).into_iter().collect()
    }

    /// A copy it holds no files of is gone, as is its file.
    fn merge_pair(&self, copy: &MergeCopy) -> MergePair {
        self.merges
            .iter()
            .find(|pair| pair.copy == *copy)
            .cloned()
            .unwrap_or_else(|| MergePair {
                copy: copy.clone(),
                copied: Err(ConfigReadError::Refused(FetchRefusal::Missing)),
                current: Ok(None),
            })
    }

    fn boot_menu(&self) -> Option<SdBootMenu> {
        self.menu.clone()
    }

    fn grub_menu(&self) -> Option<GrubMenu> {
        None
    }

    fn locks(&self) -> Option<AccountLockFlags> {
        None
    }
}

fn name(text: &str) -> PackageName {
    PackageName::new(text).unwrap()
}

fn args(names: &[&str]) -> PackageInstall {
    PackageInstall {
        packages: names.iter().map(|text| name(text)).collect(),
        aur: true,
        confirm: Confirm::default(),
    }
}

fn system() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(BTreeSet::new()));
    snapshot.insert(AurRoute::Refused(RouteKind::Linked));
    snapshot
}

fn add(names: &[&str], aur: &dyn AurSource, changes: &mut ChangeSet) -> Result<(), Refused> {
    let args = args(names);
    let catalogs = Catalogs::default();
    let sources = Sources {
        catalogs: &catalogs,
        system: &FakeSystem::default(),
        aur,
    };

    build(&Queueable::Install(&args), &sources, &system(), changes)
}

#[test]
fn queue_add_reads_the_aur_copy_once_for_every_name() {
    let copy = Copy::default();
    let mut changes = ChangeSet::default();

    add(&["yay-bin", "paru-bin"], &copy, &mut changes).unwrap();

    assert_eq!(copy.reads.load(Ordering::SeqCst), 1);
    assert_eq!(changes.queued_iter::<AurPackages>().count(), 2);
}

#[test]
fn queue_add_refuses_a_name_the_aur_copy_lacks() {
    let copy = Copy::default();
    let mut changes = ChangeSet::default();

    let refused = add(&["yay-bin", "not-in-aur"], &copy, &mut changes).unwrap_err();

    assert!(matches!(refused, Refused::Unknown(_)), "{refused:?}");
    assert!(changes.is_empty(), "queued part of a refused change");
}

fn built(change: &Queueable<'_>, snapshot: &Snapshot) -> Result<(), Refused> {
    let sources = Sources {
        catalogs: &Catalogs::default(),
        system: &FakeSystem::default(),
        aur: &Copy::default(),
    };

    build(change, &sources, snapshot, &mut ChangeSet::default())
}

#[test]
fn queue_add_names_the_packages_of_a_group() {
    let args = PackageInstall {
        aur: false,
        ..args(&["ipa-fonts"])
    };

    let mut snapshot = system();
    snapshot.insert(SyncPackages::default());
    let refused = built(&Queueable::Install(&args), &snapshot);

    assert!(
        matches!(&refused, Err(Refused::Unknown(message)) if message.contains("`otf-ipafont`")),
        "{refused:?}"
    );
}

#[test]
fn queue_add_takes_no_group_to_remove() {
    let args = PackageArgs {
        packages: vec![name("ipa-fonts")],
        confirm: Confirm::default(),
    };

    let mut snapshot = system();
    snapshot.insert(InstalledPackages([name("otf-ipafont")].into()));
    let refused = built(&Queueable::Package(&args, Toggle::Off), &snapshot);

    assert!(
        matches!(&refused, Err(Refused::Unknown(message)) if message.contains("is a group")),
        "{refused:?}"
    );
}

#[test]
fn queue_adds_within_a_day_download_at_most_once() {
    let folder = tempfile::tempdir().unwrap();
    let offline = Arc::new(Offline::default());
    let cache = Cache::new(
        folder.path().to_path_buf(),
        Arc::<Offline>::clone(&offline),
        Arc::new(Fixed),
    );

    for _ in 0..3_u8 {
        let mut changes = ChangeSet::default();
        let refused = add(&["yay-bin"], &cache, &mut changes).unwrap_err();
        assert!(matches!(refused, Refused::Unavailable(_)), "{refused:?}");
    }

    assert_eq!(offline.requests.load(Ordering::SeqCst), 1);
}
