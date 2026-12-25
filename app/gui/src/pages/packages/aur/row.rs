//! One AUR package: its picture, its name with the AUR tag, an out of
//! date mark and its state, one line of its description, its version and
//! votes, and Install or Remove.

use egui::Context;
use toolbox_core::features::packages::aur::{may_build, row_state};
use toolbox_core::features::packages::list::{Catalog, RowState};
use toolbox_core::features::packages::queue::Refusal;
use toolbox_gui_kit::widgets::{ListItem, Tone};
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::aur::AurPackage;

use super::super::row::{Act, Mark, PackageRow};
use super::super::{PackagesPage, remove};
use crate::command::PackagesCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;

/// One shown package of the AUR's copy, with the repositories' index for
/// what a removal takes along.
#[derive(Clone, Copy, Debug)]
pub struct AurRow<'a> {
    pub entry: &'a AurPackage,
    pub repo: &'a Catalog,
}

impl ListItem for AurRow<'_> {
    fn key(&self) -> &str {
        self.entry.name.as_str()
    }

    fn name(&self) -> &str {
        self.entry.name.as_str()
    }
}

impl PackageRow for AurRow<'_> {
    const INSTALLS: &'static str = "packages-aur-builds";
    const ASKS: bool = true;

    fn package(&self) -> &PackageName {
        &self.entry.name
    }

    fn state(&self, context: &PageContext<'_>) -> RowState {
        row_state(&self.entry.name, context.snapshot, context.changes)
    }

    /// Install asks first, as a build runs a script from the AUR. One that
    /// is refused is sent at once, which tells why. What is unread can be
    /// read by the answer. Remove asks as for any installed package.
    fn act(&self, page: &mut PackagesPage, context: &PageContext<'_>, act: Act) {
        let package = self.entry.name.clone();
        match act {
            Act::Install => {
                let refused = may_build(&package, context.snapshot, context.changes)
                    .is_err_and(|refused| refused.refusal != Refusal::Unread);

                if refused {
                    context.commands.send(PackagesCommand::ToggleAur {
                        package,
                        wish: Toggle::On,
                    });
                } else {
                    page.installing = Some(package);
                }
            }
            Act::Remove => remove::ask(page, package, self.repo, context.changes),
            Act::TakeBack(wish) => context.commands.send(PackagesCommand::ToggleAur {
                package,
                wish: wish.flipped(),
            }),
        }
    }

    fn marks(&self, ctx: &Context) -> Vec<Mark> {
        let aur = Mark::tag(i18n::text(ctx, "packages-tag-aur"));
        let old = self
            .entry
            .out_of_date
            .is_some()
            .then(|| Mark::dot(i18n::text(ctx, "packages-aur-out-of-date"), Tone::Warning));

        core::iter::once(aur).chain(old).collect()
    }

    fn description(&self) -> &str {
        &self.entry.description
    }

    fn detail_line(&self, ctx: &Context) -> String {
        version_line(ctx, self.entry)
    }

    fn header_line(&self, ctx: &Context) -> String {
        let aur = i18n::text(ctx, "packages-tag-aur");
        format!("{aur} · {}", version_line(ctx, self.entry))
    }
}

/// "1.0-1 · 42 votes". The tag beside the name says where it comes from.
fn version_line(ctx: &Context, entry: &AurPackage) -> String {
    let votes = i18n::text_with(
        ctx,
        "packages-aur-votes",
        &[("count", Arg::from(entry.votes))],
    );

    format!("{} · {votes}", entry.version)
}
