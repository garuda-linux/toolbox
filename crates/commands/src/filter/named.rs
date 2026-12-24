use super::Named;
use crate::boot::ModuleRow;
use crate::configs::FileRow;
use crate::lists::{GroupRow, KernelRow, LocaleRow, ServiceRow, ToggleRow, UserRow};
use crate::locales::PackRow;
use crate::network::DriverLine;
use crate::settings::SettingRow;

impl Named for ServiceRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.name.as_str()].into_iter()
    }
}

impl Named for ToggleRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.id.as_str(), self.name.as_str()].into_iter()
    }
}

impl Named for KernelRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.name.as_str()].into_iter()
    }
}

impl Named for LocaleRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        core::iter::once(self.locale.as_str()).chain(self.name.as_deref())
    }
}

impl Named for UserRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        core::iter::once(self.name.as_str()).chain(self.full_name.as_deref())
    }
}

impl Named for GroupRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.name.as_str()].into_iter()
    }
}

impl Named for ModuleRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.module.as_str()].into_iter()
    }
}

impl Named for FileRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.key.as_str(), self.name.as_str(), self.path.as_str()].into_iter()
    }
}

impl Named for PackRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.package.as_str(), self.program.as_str()].into_iter()
    }
}

impl Named for DriverLine {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.module.as_str()].into_iter()
    }
}

impl Named for SettingRow {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.key.into_str()].into_iter()
    }
}
