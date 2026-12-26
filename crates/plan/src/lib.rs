//! What the app may ask the system to do, and the wire format to the root
//! helper. Everything here is plain data with validation and no I/O, so the
//! helper can link it without pulling in the rest of the app.

#[macro_use]
mod validated;

mod account;
mod action;
mod aur;
mod bounded;
mod component;
mod config_file;
mod dkms;
mod editor;
mod garuda_update;
mod grub;
pub mod lines;
mod locale;
mod merge;
mod mirrorlist;
mod name;
mod network;
mod page_name;
mod plan;
pub mod procedure;
mod protected;
pub mod protocol;
mod repair;
mod scheme;
pub mod sdboot;
mod secret;
mod selector;
mod settings;
mod shell;
mod shown;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod toggle;
mod user_config;
mod web_url;

pub use account::{
    AccountId, AccountKind, AccountLock, AccountMark, Caller, FullName, GroupEntry, GroupMark,
    HomeChange, HomeDirectory, HomeFiles, HomeFolder, InvalidFullNameError,
    InvalidHomeDirectoryError, InvalidNewUserError, InvalidUserIdError, LAST_USER_ID, NewHome,
    NewUser, NewUserParts, PEOPLE, PasswdEntry, SHADOW, ShadowLocks, UserId, UserRemoval,
    group_entries, passwd_entries,
};
pub use action::{
    Area, Asks, EmptyTargetListError, Fetched, Initramfs, LoaderRefusalError, Questions,
    RemoteAction, RootAction, TargetList, UnitOperation, UnitScope, Upgrader, UserAction,
    boot_loader_steps,
};
pub use aur::{AUR_BUILT, AUR_CLONE, AUR_STORE, InstallReason, MAKEPKG_ARGS};
pub use bounded::{Bounded, OutOfRangeError};
pub use component::InvalidPathShapeError;
pub use config_file::{
    CONFIG_ROOTS, ConfigEntryLocation, ConfigFileName, ConfigFilePath, ConfigText, ConfigWrite,
    FetchAnswer, FetchRefusal, Fingerprint, HomeWrite, InvalidConfigFileNameError,
    InvalidConfigFilePathError, InvalidConfigTextError, MAX_CONFIG_BYTES, NotWritableError,
    WRITABLE_CONFIG_FILES, WRITABLE_CONFIG_FOLDERS, WritableConfigPath, home_backup,
};
pub use dkms::DkmsBuild;
pub use editor::{EDIT_FOLDER, EditCopy, Editor, InvalidEditCopyError};
pub use garuda_update::{GARUDA_UPDATE_CONFIG, GarudaUpdateFlag};
pub use grub::{
    DefaultEntry, EFI_FIRMWARE, GRUB_CONFIG, GRUB_DEFAULTS, GRUB_DEFAULTS_BACKUP, GrubKey,
    GrubMenu, GrubPlatform, GrubSetting, GrubSettings, GrubState, GrubTimeout,
    InvalidGrubSettingsError, InvalidKernelParametersError, KernelParameters, MenuEntry,
    MenuPosition, ParametersChange, ParametersChangeError, ReplacedValue,
};
pub use locale::{
    LOCALE_CONF, LOCALE_GEN, LocaleCategories, LocaleCategory, LocaleEntry, category_locales,
    is_builtin_locale, same_locale, set_system_lang, system_lang,
};
pub use merge::{
    COPY_SUFFIXES, CopyKind, InvalidMergeCopyError, MergeChoice, MergeCopy, MergeResolve,
    PACKAGE_FILES, PACMAN_LOCAL, Resolution, SNAPPER_ROOT_CONFIG, UnfitChoiceError,
    installed_package, lists_backup, snapshot as merge_snapshot,
};
pub use mirrorlist::{InvalidMirrorlistError, Mirrorlist, SAMPLE_MIRRORS};
pub use name::{
    ADMIN_GROUPS, BootloaderId, BuildRun, Charset, DiskDevice, DkmsModuleName, DkmsVersion,
    GroupName, GrubPicture, GrubThemeFile, HostName, InvalidNameError, KernelModule,
    KernelParameter, KernelRelease, KnownBootloaderId, KnownPackage, LoaderDefault, LoaderEntryId,
    LocaleName, MenuEntryId, Name, NameKind, PackageName, PartitionDevice, PlymouthTheme, Reason,
    Rule, UnitName, UserName, VolumeDevice,
};
pub use network::{
    DEFAULT_HOPS, DEFAULT_PING_TIMEOUT, DEFAULT_PINGS, DEFAULT_TEST_HOST, DriverKind, HopLimit,
    InvalidMacAddressError, MODPROBE_BLACKLIST, MacAddress, PingCount, PingTimeout,
    blacklist_entry, blacklisted_modules, set_blacklisted,
};
pub use page_name::{ActionName, InvalidPageNameError, PageName};
pub use plan::{Plan, PlannedAction, Segment, Step, StepId};
pub use protected::{Protection, protection};
pub use repair::{
    ESP_FOLDER, InstalledLoader, InstalledSystem, LUKS, REPAIR_ROOT, ROOT_SUBVOLUME, RepairMount,
    RepairNeed, RepairRoot, RepairWork, RootLayout, is_esp,
};
pub use scheme::{InvalidRgbError, InvalidSchemeIdError, Rgb, SchemeId};
pub use secret::{
    InvalidPasswordError, InvalidSecretLineError, MAX_PASSWORD_BYTES, Password, SecretInput,
    parse_secret_line,
};
pub use selector::{EntryId, InvalidEntryIdError, InvalidQueueSelectorError, QueueSelector};
pub use settings::{
    DNS_CONFIG, DnsProvider, NETWORKMANAGER_CONF_D, OLD_WIFI_BACKEND_CONFIG, WIFI_BACKEND_CONFIG,
    WifiBackend,
};
pub use shell::{InvalidShellPathError, ShellPath};
pub use shown::{Shown, ShownChar};
/// The trait behind `VARIANTS` of the closed sets here, for the crates that
/// list them without linking strum themselves.
pub use strum::VariantArray;
pub use toggle::{Toggle, as_bool, option_as_bool};
pub use user_config::{
    ConfigReload, ConfigWord, EditError, HomePath, InvalidConfigWordError, InvalidHomePathError,
    Rewrite, UserConfigEdit, ini,
};
pub use web_url::{InvalidWebUrlError, WebUrl};
