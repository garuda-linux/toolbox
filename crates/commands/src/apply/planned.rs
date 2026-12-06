//! The plan as the command line shows it before it runs: a tree of steps,
//! or JSON Lines under `--json`.

#[cfg(test)]
mod tests;

use core::fmt::Write as _;
use std::io::{IsTerminal as _, Write as _};

use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_cli::output::{Glyph, Glyphs, INDENT, Paint, Row};
use toolbox_plan::{Area, Plan};

use super::{events, headline, steps};
use crate::out::{Out, Said, error_object};

/// A step as the plan's tree shows it.
pub struct Branch {
    pub label: &'static str,
    pub area: Area,
    pub lines: Vec<String>,
}

/// `--json` without `--yes` or `--dry-run`: nothing on standard output, the
/// reason on standard error.
pub fn cannot_ask() -> Exit {
    write!(std::io::stderr(), "{}", cannot_ask_object()).ok();
    Exit::NeedsYes
}

/// The refusal of [`cannot_ask`] as the error object a usage error under
/// `--json` is.
pub(super) fn cannot_ask_object() -> String {
    let said = Said::new(
        "--json cannot ask before a change\npass --yes to carry it out, or --dry-run to see the plan",
        None,
    );

    error_object(&said, Exit::NeedsYes)
}

/// Shows the plan. `Some` when the command ends here: a dry run, nothing
/// to do, or a step that would ask with nobody to answer, under `--json`
/// or without a `terminal`.
pub(super) fn planned_out(
    paint: Paint,
    plan: &Plan,
    confirm: Confirm,
    terminal: bool,
    out: &mut Out<'_>,
) -> Option<Exit> {
    let typing = plan
        .steps()
        .iter()
        .any(|step| events::needs_typing(&step.action));

    if confirm.json {
        if typing && !confirm.dry_run {
            crate::out::say_error(
                out,
                "a step asks questions while it runs\nleave out --json and answer them in a terminal",
            );
            return Some(Exit::NeedsYes);
        }

        write!(out, "{}", events::planned(plan));
        if confirm.dry_run {
            return Some(Exit::Success);
        }

        if plan.steps().is_empty() {
            write!(out, "{}", events::done(true));
            return Some(Exit::Success);
        }

        return None;
    }

    if plan.steps().is_empty() {
        writeln!(out, "Nothing to do");
        return Some(Exit::Success);
    }

    write!(out, "{}", tree(paint, plan));
    if confirm.dry_run {
        let hint = paint.hint("run it without --dry-run to carry it out");
        writeln!(out, "\n{hint}");
        return Some(Exit::Success);
    }

    if typing && !terminal {
        crate::out::say_error(
            out,
            "a step asks questions while it runs\nrun it in a terminal and answer them there",
        );
        return Some(Exit::NeedsYes);
    }

    None
}

pub fn planned(paint: Paint, plan: &Plan) -> String {
    let rows: Vec<Row> = plan
        .steps()
        .iter()
        .flat_map(|step| step.action.command_lines().into_iter().enumerate())
        .map(|(part, line)| match part {
            0 => Row::plain([line]),
            _ => Row::plain([format!("{INDENT}{line}")]),
        })
        .collect();

    let summary = steps(plan.steps().len());
    paint.list("Planned", Some(&summary), &[], &rows)
}

fn tree(paint: Paint, plan: &Plan) -> String {
    let branches: Vec<Branch> = plan
        .steps()
        .iter()
        .map(|step| Branch {
            label: step.action.label(),
            area: step.action.area(),
            lines: step.action.command_lines(),
        })
        .collect();

    tree_of(paint, &branches)
}

/// `◆ Plan · 3 steps`, then each step on a branch with its label, its
/// command lines dimmed under it.
pub fn tree_of(paint: Paint, branches: &[Branch]) -> String {
    let mut text = headline(paint, "Plan", &steps(branches.len())) + "\n";

    let last = branches.len().saturating_sub(1);
    for (index, step) in branches.iter().enumerate() {
        let (branch, under) = if index == last {
            (Glyph::LastBranch, " ".to_owned())
        } else {
            (Glyph::Branch, paint.sign(Glyph::Gutter))
        };

        let icon = paint
            .icon(step.area)
            .map_or_else(String::new, |icon| format!("{icon} "));

        writeln!(text, "{} {icon}{}", paint.sign(branch), step.label).ok();
        for line in &step.lines {
            writeln!(text, "{under}  {}", paint.dim(line)).ok();
        }
    }

    text
}

/// The signs of a plan that is `shown` as text, and of its run. Only a
/// plan shown on a terminal asks fontconfig for a Nerd Font, a pipe or a
/// script never waits for it.
pub fn glyphs(shown: bool) -> Glyphs {
    let shown = shown && std::io::stdout().is_terminal();

    Glyphs::choose(
        |key| std::env::var_os(key),
        || shown && toolbox_system::nerd_font_installed(),
    )
}

/// `◇ Run 3 steps? [y/N]`, or `Run it?` for one step.
pub fn question(glyphs: Glyphs, count: usize) -> String {
    let what = match count {
        1 => "it".to_owned(),
        many => steps(many),
    };

    format!("{} Run {what}? [y/N] ", glyphs.sign(Glyph::Question))
}
