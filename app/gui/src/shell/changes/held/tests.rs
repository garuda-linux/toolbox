use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::{GuardHold, ReadPart, ReadState};

use super::unread;
use crate::command::{
    AppCommand, Command, CommandReceiver, PackagesCommand, UsersCommand, channel,
};
use crate::i18n;
use crate::shell::{Hold, HoldReason};

const UNREAD_LOCKS: HoldReason =
    HoldReason::Guard(GuardHold::Part(ReadPart::Locks, ReadState::Failed));
const WAIT_LOCKS: HoldReason =
    HoldReason::Guard(GuardHold::Part(ReadPart::Locks, ReadState::Waiting));

fn hold(ctx: &egui::Context, reason: HoldReason) -> Hold {
    Hold {
        reason,
        text: i18n::text(ctx, reason.text_id()).into_owned(),
    }
}

fn shown(reason: HoldReason) -> egui_kittest::Harness<'static, CommandReceiver> {
    let (sender, receiver) = channel();
    let mut harness = toolbox_gui_kit::testing::harness(500.0, 200.0).build_ui_state(
        move |ui, _: &mut CommandReceiver| unread(ui, &hold(ui.ctx(), reason), &sender),
        receiver,
    );

    harness.run();
    harness
}

fn read_again(harness: &mut egui_kittest::Harness<'static, CommandReceiver>) -> Vec<Command> {
    harness
        .get_by_role_and_label(Role::Button, "Read Again")
        .click();
    harness.run();
    harness.state().drain().map(|sent| sent.command).collect()
}

#[test]
fn locks_that_could_not_be_read_are_read_again_on_the_button() {
    let mut harness = shown(UNREAD_LOCKS);

    assert!(
        harness
            .query_by_label_contains("could not be read")
            .is_some()
    );

    assert_eq!(
        read_again(&mut harness),
        [Command::from(UsersCommand::Refresh)]
    );
}

#[test]
fn an_aur_list_that_could_not_be_read_is_read_again_on_the_button() {
    let mut harness = shown(HoldReason::Guard(GuardHold::Part(
        ReadPart::Aur,
        ReadState::Failed,
    )));

    assert_eq!(
        read_again(&mut harness),
        [Command::from(PackagesCommand::Refresh)]
    );
}

#[test]
fn a_build_without_its_order_names_it_and_read_again_reads_the_orders() {
    let (sender, receiver) = channel();
    let named = Hold {
        reason: HoldReason::Orders,
        text: "Apply waits for a build order. no-such-package has no build order: it or a package it needs is not in the AUR.".to_owned(),
    };

    let mut harness = toolbox_gui_kit::testing::harness(500.0, 200.0).build_ui_state(
        move |ui, _: &mut CommandReceiver| unread(ui, &named, &sender),
        receiver,
    );

    harness.run();

    assert!(
        harness
            .query_by_label_contains("no-such-package has no build order")
            .is_some()
    );
    assert_eq!(
        read_again(&mut harness),
        [Command::from(PackagesCommand::ReadOrders)]
    );
}

#[test]
fn a_failed_read_of_the_system_reads_it_again_on_the_button() {
    for reason in [
        HoldReason::FirstReadFailed,
        HoldReason::Guard(GuardHold::AccountsUnread),
        HoldReason::Guard(GuardHold::SystemUnread),
    ] {
        let mut harness = shown(reason);

        assert_eq!(
            read_again(&mut harness),
            [Command::from(AppCommand::ReadSystem)],
            "{reason:?}"
        );
    }
}

/// A reason that still waits on its own offers nothing to press.
#[test]
fn a_reason_that_waits_shows_no_button() {
    let harness = shown(WAIT_LOCKS);

    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Read Again")
            .is_none()
    );
}

/// The read the button started holds Apply with a wait reason. The banner
/// stays meanwhile, so the popover keeps its size.
#[test]
fn the_banner_stays_while_the_part_is_read_again() {
    let (sender, receiver) = channel();
    let reason = std::rc::Rc::new(core::cell::Cell::new(UNREAD_LOCKS));
    let shown_reason = std::rc::Rc::clone(&reason);
    let mut harness = toolbox_gui_kit::testing::harness(500.0, 200.0).build_ui_state(
        move |ui, _: &mut CommandReceiver| unread(ui, &hold(ui.ctx(), shown_reason.get()), &sender),
        receiver,
    );

    harness.run();
    let before = harness
        .get_by_role_and_label(Role::Button, "Read Again")
        .rect();

    read_again(&mut harness);

    reason.set(WAIT_LOCKS);
    harness.run();

    let during = harness
        .get_by_role_and_label(Role::Button, "Read Again")
        .rect();

    assert_eq!(during, before);

    assert!(
        harness
            .query_by_label_contains("could not be read")
            .is_some()
    );
}
