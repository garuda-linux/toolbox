//! What a guard took out of the queue. The frontends word it, as nothing
//! else tells the user that a change they queued will not run.

#[cfg(test)]
mod tests;

use core::fmt;

use toolbox_plan::Protection;

use super::RefusalText;
use crate::{ChangeSet, Domain, Summary};

#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use = "nothing else tells the user of it"]
pub struct Rejected {
    /// The id of the change's domain.
    pub domain: &'static str,
    pub key: String,
    pub summary: Summary,
    pub why: Why,
}

/// The text that says why, and what it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Why {
    /// `None` for a rule no window words.
    pub text: Option<&'static str>,
    pub name: String,
    /// The `$why` of a protected package's text.
    pub protection: Option<Protection>,
    /// The `$variables` of the text about a locale other settings use.
    pub variables: Option<String>,
}

impl Why {
    pub fn text(id: &'static str, name: impl Into<String>) -> Self {
        Self {
            text: Some(id),
            name: name.into(),
            protection: None,
            variables: None,
        }
    }

    pub fn of(refusal: impl RefusalText, name: impl Into<String>) -> Self {
        Self {
            text: refusal.text_id(),
            name: name.into(),
            protection: refusal.protection(),
            variables: None,
        }
    }
}

/// For the log. The frontends word [`Why::text`].
impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text.unwrap_or("a rule without a text"))?;
        if !self.name.is_empty() {
            write!(f, " for {}", self.name)?;
        }

        if let Some(protection) = self.protection {
            write!(f, ", protected as {}", protection.into_str())?;
        }

        if let Some(variables) = &self.variables {
            write!(f, ", used by {variables}")?;
        }

        Ok(())
    }
}

/// Takes the change of `item` out of the queue, with a line in the log.
pub(super) fn reject<D>(
    changes: &mut ChangeSet,
    item: &D::Item,
    wish: &D::Wish,
    why: Why,
) -> Rejected
where
    D: Domain,
{
    changes.remove::<D>(item);
    let key = D::key(item).into_owned();
    tracing::warn!("dropped the change {} {key}: {why}", D::ID);

    Rejected {
        domain: D::ID,
        key,
        summary: D::summary(item, wish),
        why,
    }
}

/// Drops every queued change of `D` that `refusal` gives a reason for.
pub(super) fn reject_refused<D>(
    changes: &mut ChangeSet,
    mut refusal: impl FnMut(&D::Item, &D::Wish, &ChangeSet) -> Option<Why>,
) -> Vec<Rejected>
where
    D: Domain,
{
    let mut rejected = Vec::new();

    for (item, wish) in changes.queued::<D>() {
        if let Some(why) = refusal(&item, &wish, changes) {
            rejected.push(reject::<D>(changes, &item, &wish, why));
        }
    }

    rejected
}
