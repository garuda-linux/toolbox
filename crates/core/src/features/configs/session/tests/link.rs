use toolbox_plan::ConfigWrite;

use super::{
    EditWrite, Fetched, NEW, OLD, Session, Work, changed, fetched, path, shown, text, writable,
};
use crate::features::PlanEnd;

/// The edit of a link is the edit of the file it leads to: what the read
/// named is what the dialog shows, what is written and what is read again.
#[test]
fn the_edit_of_a_link_goes_on_with_the_file_it_leads_to() {
    let real = writable("/etc/modprobe.d/fstab.conf");
    let mut session = Session::default();

    session.start(path()).unwrap();
    assert_eq!(shown(&session).target, "/etc/fstab");
    session.fetched(Ok(Fetched {
        target: real.clone().into(),
        ..fetched()
    }));
    session.plan_started();
    session.plan_finished(PlanEnd::Succeeded);
    session.compared(Ok(changed(OLD, NEW)));

    let view = shown(&session);

    assert_eq!(view.path, "/etc/fstab");
    assert_eq!(view.target, "/etc/modprobe.d/fstab.conf");
    assert_eq!(
        view.backup,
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
