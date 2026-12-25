//! Facts about the machine and the session the app runs in.

#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use toolbox_plan::UserName;

use crate::error::{MissingFactError, ProbeError, SourceError, Subject};
use crate::status::pacman_log::{PACMAN_LOG, PacmanLog, UpdateLogSource as _};
use crate::{accounts, files};

/// Filesystems an ISO mounts as its root, the writable layer over the
/// read-only image.
const LIVE_FILESYSTEMS: [&str; 2] = ["overlay", "aufs"];

const CONTAINER_MARKERS: [&str; 3] = ["run/.containerenv", ".dockerenv", "run/systemd/container"];

/// The environment of the running process, for [`SystemHost::from_process`].
pub type ProcessEnv = fn(&str) -> Option<OsString>;

/// The host facts as one snapshot part. A fact whose probe failed keeps its
/// default here, the probe issue says why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Host {
    /// The account the app runs for.
    pub user: Option<UserName>,
    /// Running from the installation medium, not an installed system.
    pub live_iso: bool,
    /// `XDG_CURRENT_DESKTOP`, most specific first.
    pub desktops: Vec<String>,
    /// The Garuda edition in lower case (`dr460nized`, `gnome`, …). `None`
    /// on other Arch based systems.
    pub edition: Option<String>,
    /// A full system update finished after the last boot.
    pub reboot_pending: bool,
}

pub trait HostSource: Send + Sync {
    /// The user the app runs as: its effective user id, named by
    /// `/etc/passwd`. `USER` survives `sudo -u` and `su` without `-l`, so
    /// the guards would protect the wrong account.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] when the user id is missing from
    /// `passwd` (an account from LDAP or sssd), a failed [`ProbeError`]
    /// when `/proc/self/status` names no user id, or a file read error.
    fn user(&self) -> Result<UserName, ProbeError>;

    /// Whether `/` is the live ISO's overlay. A container runs on an
    /// overlay too, so inside one this is never the live ISO.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without a mount table,
    /// a failed [`ProbeError`] when it lists no root.
    fn is_live_iso(&self) -> Result<bool, ProbeError>;

    /// The current desktops, empty outside a desktop session.
    ///
    /// # Errors
    ///
    /// A failed [`ProbeError`] when the source cannot be read.
    fn desktops(&self) -> Result<Vec<String>, ProbeError>;

    /// The Garuda edition, `None` when the system does not name one.
    ///
    /// # Errors
    ///
    /// A failed [`ProbeError`] when the release file cannot be read.
    fn edition(&self) -> Result<Option<String>, ProbeError>;

    /// Whether a full system update finished after the last boot.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] when the boot time is unknown,
    /// a failed [`ProbeError`] when a source cannot be read.
    fn is_reboot_pending(&self) -> Result<bool, ProbeError>;
}

/// Where [`SystemHost`] reads from. Tests point these into a temporary
/// folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostRoots {
    /// `/`, for pacman's log and the marker files containers leave.
    pub root: PathBuf,
    /// `/proc`, for the mount table, the boot time and the user id.
    pub proc: PathBuf,
    /// `/usr/lib/garuda`, for `garuda-release`.
    pub garuda_lib: PathBuf,
    /// `/etc`, for the name of the user the app runs as.
    pub etc: PathBuf,
}

#[derive(Clone, Debug)]
pub struct SystemHost<F> {
    roots: HostRoots,
    lookup: F,
}

impl HostRoots {
    #[must_use = "the paths are only computed, nothing is read"]
    pub fn system() -> Self {
        Self {
            root: PathBuf::from("/"),
            proc: PathBuf::from("/proc"),
            garuda_lib: PathBuf::from("/usr/lib/garuda"),
            etc: PathBuf::from("/etc"),
        }
    }
}

impl SystemHost<ProcessEnv> {
    #[must_use = "the adapter does nothing until asked"]
    pub fn from_process() -> Self {
        Self::new(HostRoots::system(), |key| std::env::var_os(key))
    }
}

impl<F> SystemHost<F>
where
    F: Fn(&str) -> Option<OsString>,
{
    /// `lookup` answers environment variables, so tests never depend on
    /// the real ones.
    #[must_use = "the adapter does nothing until asked"]
    pub(crate) const fn new(roots: HostRoots, lookup: F) -> Self {
        Self { roots, lookup }
    }

    /// The marks `systemd-detect-virt --container` reads that need no root:
    /// podman and systemd-nspawn set `container`, podman, Docker and a
    /// systemd started in a container leave a file.
    fn in_container(&self) -> Result<bool, ProbeError> {
        if self
            .variable("container")?
            .is_some_and(|name| !name.is_empty())
        {
            return Ok(true);
        }

        Ok(container_marked(&self.roots.root))
    }

    fn variable(&self, key: &str) -> Result<Option<String>, ProbeError> {
        (self.lookup)(key)
            .map(|value| {
                value.into_string().map_err(|raw| {
                    ProbeError::Failed(SourceError::NotUtf8 {
                        what: Subject::Data(key.to_owned()),
                        raw,
                    })
                })
            })
            .transpose()
    }
}

impl<F> HostSource for SystemHost<F>
where
    F: Fn(&str) -> Option<OsString> + Send + Sync,
{
    fn user(&self) -> Result<UserName, ProbeError> {
        let path = self.roots.proc.join("self/status");
        let uid = effective_uid(&files::read(&path)?)
            .ok_or(SourceError::Missing(MissingFactError::UserId { path }))?;

        let passwd = files::read(&self.roots.etc.join("passwd"))?;

        accounts::name_of(&passwd, uid).ok_or(ProbeError::Unavailable)
    }

    fn is_live_iso(&self) -> Result<bool, ProbeError> {
        let path = self.roots.proc.join("self/mounts");
        let mounts = files::read(&path)?;

        let live =
            root_is_live(&mounts).ok_or(SourceError::Missing(MissingFactError::Root { path }))?;

        Ok(live && !self.in_container()?)
    }

    fn desktops(&self) -> Result<Vec<String>, ProbeError> {
        Ok(self
            .variable("XDG_CURRENT_DESKTOP")?
            .map(|value| parse_desktops(&value))
            .unwrap_or_default())
    }

    fn edition(&self) -> Result<Option<String>, ProbeError> {
        let release = files::read_optional(&self.roots.garuda_lib.join("garuda-release"))?;

        Ok(release.as_deref().and_then(parse_edition))
    }

    /// Garuda's stamp `/var/lib/garuda/last_update` is no help: its hook
    /// also touches it after the install of one package while the synced
    /// databases know of no update. Without a log nothing waits, and an
    /// update in the future would ask for a restart until its day comes.
    fn is_reboot_pending(&self) -> Result<bool, ProbeError> {
        let log = PacmanLog::new(self.roots.root.join(PACMAN_LOG));
        let updated = match log.last_update() {
            Err(
                ProbeError::Unavailable
                | ProbeError::Failed(SourceError::Missing(MissingFactError::UpdateAhead { path: _ })),
            ) => None,
            read => read?,
        };

        let Some(updated) = updated else {
            return Ok(false);
        };

        let stat = files::read(&self.roots.proc.join("stat"))?;
        let booted = boot_time(&stat)?;

        Ok(updated > booted)
    }
}

impl toolbox_state::Part for Host {}

/// Whether a container's manager left its file below `root`.
pub fn container_marked(root: &Path) -> bool {
    CONTAINER_MARKERS
        .iter()
        // toolbox-lint: allow(exists-hides-failure) Everybody may enter `/` and `/run`, so only a missing marker fails.
        .any(|marker| root.join(marker).exists())
}

/// The second field of `Uid:` in `/proc/<pid>/status`: real, effective,
/// saved and file system user id follow each other.
fn effective_uid(status: &str) -> Option<u32> {
    status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

/// Whether the root filesystem in a `/proc/self/mounts` table is a live
/// overlay. A later mount on `/` hides the earlier ones, so the last wins.
fn root_is_live(mounts: &str) -> Option<bool> {
    mounts
        .lines()
        .rev()
        .find_map(|line| {
            let mut fields = line.split_whitespace();
            let mount_point = fields.nth(1)?;
            let filesystem = fields.next()?;

            (mount_point == "/").then_some(filesystem)
        })
        .map(|filesystem| LIVE_FILESYSTEMS.contains(&filesystem))
}

/// `EDITION=` from `garuda-release`. Releases write it quoted or not and
/// in any case, so it is unquoted and lowered for comparison.
fn parse_edition(release: &str) -> Option<String> {
    release.lines().find_map(|line| {
        let value = line.trim().strip_prefix("EDITION=")?;
        let value = value.trim().trim_matches(['"', '\'']).to_lowercase();

        (!value.is_empty()).then_some(value)
    })
}

/// Seconds since the epoch at boot, from the `btime` line of `/proc/stat`.
fn parse_boot_time(stat: &str) -> Option<u64> {
    stat.lines()
        .find_map(|line| line.strip_prefix("btime ")?.trim().parse().ok())
}

pub fn boot_time(stat: &str) -> Result<Timestamp, ProbeError> {
    parse_boot_time(stat)
        .and_then(|seconds| Timestamp::from_second(i64::try_from(seconds).ok()?).ok())
        .ok_or(ProbeError::Failed(SourceError::Missing(
            MissingFactError::BootTime,
        )))
}

fn parse_desktops(value: &str) -> Vec<String> {
    value
        .split(':')
        .filter(|desktop| !desktop.is_empty())
        .map(str::to_owned)
        .collect()
}
