//! The one reading of `/etc/passwd` and `/etc/group`, so the helper finds
//! every account and group the app lists.

#[cfg(test)]
mod tests;

use core::str::Split;

use crate::lines::entries;

/// One line of `/etc/passwd`, `name:password:uid:gid:comment:home:shell`,
/// its text fields as the file has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasswdEntry<'file> {
    pub name: &'file str,
    pub uid: u32,
    pub gid: u32,
    pub gecos: &'file str,
    pub home: &'file str,
    /// Empty when the line has none, which login reads as `/bin/sh`.
    pub shell: &'file str,
}

/// One line of `/etc/group`, `name:password:gid:members`, its text fields
/// as the file has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupEntry<'file> {
    pub name: &'file str,
    pub gid: u32,
    /// The member names, see [`Self::members`].
    pub member_list: &'file str,
}

impl<'file> PasswdEntry<'file> {
    /// `None` when an id is missing or no number.
    pub fn parse(line: &'file str) -> Option<Self> {
        let (name, uid, mut fields) = name_and_id(line)?;
        let gid = fields.next()?.trim().parse().ok()?;

        Some(Self {
            name,
            uid,
            gid,
            gecos: fields.next().unwrap_or_default(),
            home: fields.next().unwrap_or_default(),
            shell: fields.next().unwrap_or_default().trim(),
        })
    }
}

impl<'file> GroupEntry<'file> {
    /// `None` when the id is missing or no number.
    pub fn parse(line: &'file str) -> Option<Self> {
        let (name, gid, mut fields) = name_and_id(line)?;

        Some(Self {
            name,
            gid,
            member_list: fields.next().unwrap_or_default(),
        })
    }

    /// The names of the comma-separated member list, without blanks
    /// around them or empty ones.
    pub fn members(&self) -> impl Iterator<Item = &'file str> + use<'file> {
        self.member_list
            .split(',')
            .map(str::trim)
            .filter(|member| !member.is_empty())
    }
}

/// Every entry of `file` that parses, in file order.
pub fn passwd_entries(file: &str) -> impl Iterator<Item = PasswdEntry<'_>> {
    entries(file).filter_map(PasswdEntry::parse)
}

/// Every entry of `file` that parses, in file order.
pub fn group_entries(file: &str) -> impl Iterator<Item = GroupEntry<'_>> {
    entries(file).filter_map(GroupEntry::parse)
}

/// Both files start with the name, a password field and the numeric id.
fn name_and_id(line: &str) -> Option<(&str, u32, Split<'_, char>)> {
    let mut fields = line.split(':');
    let name = fields.next()?;
    let id = fields.nth(1)?.trim().parse().ok()?;

    Some((name, id, fields))
}
