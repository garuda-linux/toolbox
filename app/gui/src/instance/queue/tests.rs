use toolbox_instance::bus::queue::{Ask, Desk as _, Question, Refusal};

use super::Arrivals;
use crate::command::CommandBus;
use crate::instance::WAITING_ASKS;

#[test]
fn a_question_past_the_bound_is_refused_at_once() {
    let arrivals = Arrivals::new(CommandBus::new().sender);
    let mut waiting = Vec::new();
    for _ in 0..WAITING_ASKS {
        let (ask, answered) = Ask::new(Question::Edit("{}".to_owned()));
        arrivals.ask(ask);
        waiting.push(answered);
    }

    let (ask, mut refused) = Ask::new(Question::Changes);
    arrivals.ask(ask);

    assert_eq!(refused.try_recv(), Ok(Err(Refusal::TooMany)));
    assert!(
        waiting
            .iter_mut()
            .all(|answered| answered.try_recv().is_err())
    );
    assert_eq!(arrivals.questions().len(), WAITING_ASKS);
}

#[test]
fn a_question_waits_for_the_app_in_its_order() {
    let arrivals = Arrivals::new(CommandBus::new().sender);
    let (first, _first_answer) = Ask::new(Question::Changes);
    let (second, _second_answer) = Ask::new(Question::Edit("{}".to_owned()));

    arrivals.ask(first);
    arrivals.ask(second);

    let questions: Vec<Question> = arrivals
        .questions()
        .into_iter()
        .filter_map(Ask::open)
        .map(|(question, _reply)| question)
        .collect();

    assert_eq!(
        questions,
        [Question::Changes, Question::Edit("{}".to_owned())]
    );
    assert!(arrivals.questions().is_empty());
}
