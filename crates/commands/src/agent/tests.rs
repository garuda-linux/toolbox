use toolbox_system::testing::tty_agent::FakeTtyAgents;

use super::Agent;

#[test]
fn a_terminal_gets_one_agent_until_the_command_ends() {
    let agent = Agent::new();
    let agents = FakeTtyAgents::default();

    agent.ensure(&agents, true);
    agent.ensure(&agents, true);
    assert_eq!((agents.started(), agents.stopped()), (1, 0));

    agent.stop();
    assert_eq!(agents.stopped(), 1);
}

#[test]
fn without_a_terminal_no_agent_starts() {
    let agent = Agent::new();
    let agents = FakeTtyAgents::default();

    agent.ensure(&agents, false);

    assert_eq!(agents.started(), 0);
}

#[test]
fn a_refused_agent_is_not_tried_again_and_pkexec_asks_alone() {
    let agent = Agent::new();
    let agents = FakeTtyAgents::refusing("Error registering authentication agent");

    agent.ensure(&agents, true);
    agent.ensure(&agents, true);
    agent.stop();

    assert_eq!((agents.started(), agents.stopped()), (1, 0));
}
