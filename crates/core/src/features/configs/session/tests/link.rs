use toolbox_plan::ConfigWrite;

use super::{
    EditWrite, Fetched, NEW, OLD, Session, Work, changed, fetched, in_review, path, text, writable,
};
use crate::features::PlanEnd;

/// The edit of a link is the edit of the file it leads to: what the read
/// named is what the dialog shows, what is written and what is read again.
#[test]
fn the_edit_of_a_link_goes_on_with_the_file_it_leads_to() {
    let real = writable("/etc/modprobe.d/fstab.conf");
    let mut session = Session::default();

    session.start(path()).unwrap();
    session.fetched(Ok(Fetched {
        target: real.clone().into(),
        ..fetched()
    }));
    session.plan_started();
    session.plan_finished(PlanEnd::Succeeded);
    session.compared(Ok(changed(OLD, NEW)));

    let edit = &in_review(&session).edit;

    assert_eq!(edit.path, path().into());
    assert_eq!(edit.target, real.clone().into());
    assert_eq!(
        edit.target.backup(),
        "/var/lib/garuda-toolbox/backups/etc/modprobe.d/fstab.conf"
    );
    assert_eq!(
        session.clone().reread(),
        Some(Work::Reread(real.clone().into(), text(NEW)))
    );
    assert_eq!(
        session.apply(),
        Some(Work::Write(EditWrite::Root(ConfigWrite::new(
            real,
            text(NEW),
            text(OLD).fingerprint(),
        ))))
    );
}
