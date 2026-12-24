mod asking;

use std::fs::File;

use toolbox_system::testing::tty_agent::FakeTtyAgents;

use super::Agent;

/// Stands in for the terminal, whose modes no test reads.
fn terminal() -> Option<File> {
    File::open("/dev/null").ok()
}

#[test]
fn a_terminal_gets_one_agent_until_the_command_ends() {
    let agent = Agent::new();
    let agents = FakeTtyAgents::default();

    agent.ensure(&agents, terminal).unwrap();
    agent.ensure(&agents, terminal).unwrap();
    assert_eq!((agents.started(), agents.stopped()), (1, 0));

    agent.stop();
    assert_eq!(agents.stopped(), 1);
}

#[test]
fn without_a_terminal_no_agent_starts() {
    let agent = Agent::new();
    let agents = FakeTtyAgents::default();

    agent.ensure(&agents, || None).unwrap();

    assert_eq!(agents.started(), 0);
}

#[test]
fn a_refused_agent_is_not_tried_again_and_every_change_learns_of_it() {
    let agent = Agent::new();
    let agents = FakeTtyAgents::refusing("Error registering authentication agent");

    assert!(agent.ensure(&agents, terminal).is_err());
    assert!(agent.ensure(&agents, terminal).is_err());
    agent.stop();

    assert_eq!((agents.started(), agents.stopped()), (1, 0));
}

/// The terminal is asked only while no agent was tried, not before every
/// pkexec.
#[test]
fn the_terminal_is_asked_once_a_command() {
    let agent = Agent::new();
    let agents = FakeTtyAgents::default();
    let asked = core::cell::Cell::new(0_u8);
    let ask = || {
        asked.set(asked.get() + 1);
        terminal()
    };

    agent.ensure(&agents, ask).unwrap();
    agent.ensure(&agents, ask).unwrap();

    assert_eq!(asked.get(), 1);
}
