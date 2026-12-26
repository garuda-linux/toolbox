use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_cli::confirm::Typed;
use toolbox_cli::output::{Glyphs, Paint, Style};
use toolbox_plan::{
    EditCopy, Editor, PackageName, Plan, PlannedAction, RootAction, ShellPath, TargetList,
    UserAction, UserName,
};

use super::{planned, planned_out, question, tree, unasked_risk};
use crate::out::{Out, OutputSettings};
use crate::testing::{JSON_DRY, JSON_YES};

fn shell_change() -> Plan {
    Plan::new([PlannedAction::Root(RootAction::SetShell {
        user: UserName::new("ada").unwrap(),
        shell: ShellPath::new("/usr/bin/fish").unwrap(),
    })])
}

#[test]
fn each_part_of_a_step_has_its_own_line_under_the_first() {
    assert_eq!(
        planned(Paint::new(Style::Plain), &shell_change()),
        "Planned  (1 step)\n\n  \
         check that ada is an ordinary account (id 1000 to 60000)\n    \
         check that /usr/bin/fish is listed in /etc/shells\n    \
         chsh -s /usr/bin/fish -- ada\n"
    );
}

#[test]
fn a_step_of_one_part_is_one_line() {
    let plan = Plan::new([PlannedAction::Root(RootAction::RefreshKeyring)]);

    let text = planned(Paint::new(Style::Plain), &plan);

    assert_eq!(text.lines().count(), 3, "{text}");
}

#[test]
fn a_review_stays_in_the_printed_plan_under_yes() {
    let bases = TargetList::new([PackageName::new("octopi-git").unwrap()]).unwrap();
    let plan = Plan::new([PlannedAction::User(UserAction::ReviewAur { bases })]);
    let confirm = Confirm {
        yes: true,
        dry_run: false,
        json: false,
    };

    let mut out = Vec::new();

    let exit = planned_out(
        Paint::new(Style::Plain),
        &plan,
        confirm,
        true,
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    assert_eq!(exit, None);
    assert!(String::from_utf8(out).unwrap().contains("octopi-git"));
}

#[test]
fn a_step_that_wants_typing_is_refused_with_nobody_to_type() {
    let plans = [
        Plan::root(RootAction::ChrootInstallation),
        Plan::user(UserAction::InstallAur {
            packages: TargetList::one(PackageName::new("yay-bin").unwrap()),
        }),
        Plan::user(UserAction::EditFile {
            editor: Editor::Micro,
            copy: EditCopy::new("/run/user/1000/garuda-toolbox/edit/7-a/kdeglobals").unwrap(),
        }),
    ];

    let yes = Confirm {
        json: false,
        ..JSON_YES
    };

    for plan in &plans {
        for (confirm, terminal, exit) in [
            (JSON_YES, true, Some(Exit::NeedsYes)),
            (yes, false, Some(Exit::NeedsYes)),
            (yes, true, None),
        ] {
            let mut out = Vec::new();
            let mut out = Out::new(&mut out, OutputSettings::default());

            assert_eq!(
                planned_out(Paint::new(Style::Plain), plan, confirm, terminal, &mut out),
                exit,
                "{plan:?} {confirm:?}"
            );
        }
    }
}

fn three_steps() -> Plan {
    Plan::new([
        PlannedAction::Root(RootAction::RefreshKeyring),
        shell_change().steps()[0].action.clone(),
        PlannedAction::Root(RootAction::GenerateGrubConfig),
    ])
}

#[test]
fn a_change_shows_its_plan_as_a_tree_of_labelled_steps() {
    assert_eq!(
        tree(Paint::new(Style::Plain), &three_steps()),
        "◆ Plan · 3 steps\n\
         ├─ Refresh the keyring\n\
         │  pacman-key --refresh-keys\n\
         ├─ Change a login shell\n\
         │  check that ada is an ordinary account (id 1000 to 60000)\n\
         │  check that /usr/bin/fish is listed in /etc/shells\n\
         │  chsh -s /usr/bin/fish -- ada\n\
         └─ Generate the GRUB menu\n\
         \x20  LANG=<locale.conf> grub-mkconfig -o /boot/grub/grub.cfg\n"
    );
}

#[test]
fn the_tree_dims_its_branches_and_commands_on_a_terminal() {
    let plan = Plan::new([PlannedAction::Root(RootAction::RefreshKeyring)]);

    assert_eq!(
        tree(Paint::new(Style::Color).glyphs(Glyphs::Ascii), &plan),
        "\u{1b}[1m#\u{1b}[0m \u{1b}[1mPlan\u{1b}[0m \u{1b}[2m-\u{1b}[0m \u{1b}[2m1 step\u{1b}[0m\n\
         \u{1b}[2m`-\u{1b}[0m Refresh the keyring\n\
         \x20  \u{1b}[2mpacman-key --refresh-keys\u{1b}[0m\n"
    );
}

#[test]
fn the_question_counts_the_steps() {
    assert_eq!(
        question(Glyphs::Unicode, three_steps().steps().len()),
        "◇ Run 3 steps? [y/N] "
    );
    assert_eq!(
        question(Glyphs::Ascii, shell_change().steps().len()),
        "? Run it? [y/N] "
    );
}

#[test]
fn nerd_glyphs_show_each_step_s_area_icon_before_its_label() {
    let plan = Plan::new([PlannedAction::Root(RootAction::RefreshKeyring)]);

    assert_eq!(
        tree(Paint::new(Style::Plain).glyphs(Glyphs::Nerd), &plan),
        "◆ Plan · 1 step\n\
         └─ \u{f0ad} Refresh the keyring\n\
         \x20  pacman-key --refresh-keys\n"
    );
}

/// A command line wider than the terminal ends in `…` as a step's output
/// does, a pipe keeps it whole.
#[test]
fn a_command_line_wider_than_the_terminal_is_cut() {
    let plan = Plan::new([PlannedAction::Root(RootAction::GenerateGrubConfig)]);

    assert_eq!(
        tree(Paint::new(Style::Plain).width(Some(24)), &plan),
        "◆ Plan · 1 step\n└─ Generate the GRUB menu\n   LANG=<locale.conf> g…\n"
    );
    assert!(
        tree(Paint::new(Style::Plain), &plan).contains("/boot/grub/grub.cfg\n"),
        "no width, no cut"
    );
}

#[test]
fn a_dry_run_names_the_risk_its_question_would() {
    let typed = Typed::removal("alice");
    let dry = Confirm {
        json: false,
        ..JSON_DRY
    };

    assert_eq!(
        unasked_risk(dry, Some(&typed), 1),
        Some("This cannot be undone.")
    );
    assert_eq!(unasked_risk(dry, Some(&typed), 0), None, "nothing to do");
    assert_eq!(unasked_risk(dry, None, 1), None);
    assert_eq!(unasked_risk(JSON_YES, Some(&typed), 1), None);
}
