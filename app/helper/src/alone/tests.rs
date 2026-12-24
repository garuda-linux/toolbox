use core::time::Duration;
use std::os::unix::fs::{MetadataExt as _, symlink};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;

use tempfile::TempDir;
use toolbox_exec::{Environment, EventSink, PtyRunner, Runner as _};
use toolbox_plan::protocol::{Answer, Event};

use super::hold;

const SOON: Duration = Duration::from_secs(10);

struct Heard(Sender<Event>);

impl EventSink for Heard {
    fn send(&mut self, event: Event) {
        self.0.send(event).unwrap();
    }
}

fn runner() -> (Sender<Answer>, PtyRunner) {
    let (app, answers) = channel();
    (app, PtyRunner::new(answers, Environment::Clean))
}

/// A second helper at `folder`'s lock, which the first has, once it said
/// that it waits. Gives whether it got the lock and whether it was stopped.
fn second_helper(folder: &TempDir) -> (Sender<Answer>, Receiver<(bool, bool)>) {
    let path = folder.path().join("helper.lock");
    let (app, mut runner) = runner();
    let (heard, events) = channel();
    let (done, ended) = channel();

    thread::Builder::new()
        .name("second-helper".to_owned())
        .spawn(move || {
            let held = hold(&path, &mut runner, &mut Heard(heard));
            done.send((held.is_some(), runner.finish_requested()))
                .unwrap();
        })
        .unwrap();

    assert_eq!(events.recv_timeout(SOON), Ok(Event::OthersRun));
    (app, ended)
}

#[test]
fn a_second_helper_says_that_it_waits_and_goes_on_once_the_first_ends() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("helper.lock");
    let (_app, mut first) = runner();
    let (heard, events) = channel();
    let held = hold(&path, &mut first, &mut Heard(heard)).unwrap();
    assert_eq!(events.try_recv(), Err(TryRecvError::Disconnected));
    assert_eq!(held.metadata().unwrap().mode() & 0o777, 0o600);

    let (_open, ended) = second_helper(&folder);
    drop(held);

    assert_eq!(ended.recv_timeout(SOON), Ok((true, false)));
}

/// `None` is an app that is gone.
#[test]
fn a_helper_that_waits_can_be_stopped() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("helper.lock");
    let (_app, mut first) = runner();
    let _held = hold(&path, &mut first, &mut Heard(channel().0)).unwrap();

    for answer in [Some(Answer::Cancel), Some(Answer::Finish), None] {
        let (app, ended) = second_helper(&folder);
        match answer {
            Some(answer) => app.send(answer).unwrap(),
            None => drop(app),
        }

        assert_eq!(ended.recv_timeout(SOON), Ok((false, true)));
    }
}

#[test]
fn a_link_in_place_of_the_lock_is_not_followed() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("helper.lock");
    let target = folder.path().join("target");
    symlink(&target, &path).unwrap();
    let (_app, mut runner) = runner();

    assert!(hold(&path, &mut runner, &mut Heard(channel().0)).is_none());
    assert!(!runner.finish_requested());
    assert!(!target.exists());
}
