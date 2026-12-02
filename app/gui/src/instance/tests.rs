use toolbox_core::features::diagnostics::{Collector, Selection};
use toolbox_instance::activation::{Activation, Token};
use toolbox_instance::bus::Arrivals as _;

use super::{Arrival, Arrivals, Front, Opens};
use crate::command::{self, AppCommand, Command};
use crate::page::PageId;

fn wish(page: &str, action: Option<&str>) -> Activation {
    let mut parameters = vec![page];
    parameters.extend(action);
    Activation::from_action("open-page", &parameters).unwrap()
}

#[test]
fn an_arrival_names_a_known_page_and_its_collector() {
    let arrival = Arrival::of(&wish("diagnostics", Some("inxi")), Front::Behind);

    assert_eq!(
        arrival.opens,
        Opens::Collect(Selection::One(Collector::Inxi))
    );
}

#[test]
fn an_unknown_page_or_action_is_dropped_but_the_window_still_comes() {
    let opens = |page, action| Arrival::of(&wish(page, action), Front::Behind).opens;

    assert_eq!(opens("review", None), Opens::Window);
    assert_eq!(
        opens("diagnostics", Some("rm-rf")),
        Opens::Page(PageId::Diagnostics)
    );
    assert_eq!(
        opens("maintenance", Some("inxi")),
        Opens::Page(PageId::Maintenance),
        "only Diagnostics has actions"
    );
}

#[test]
fn a_token_still_leaves_the_app_to_ask_for_attention() {
    let (sender, receiver) = command::channel();
    let arrivals = Arrivals::new(sender);

    arrivals.arrive(Activation {
        token: Token::new("wayland-token"),
        ..Activation::default()
    });

    let heard: Vec<Command> = receiver.drain().map(|sent| sent.command).collect();
    assert_eq!(
        heard,
        [Command::App(AppCommand::Activated(Arrival {
            opens: Opens::Window,
            front: Front::Behind,
        }))]
    );
}
