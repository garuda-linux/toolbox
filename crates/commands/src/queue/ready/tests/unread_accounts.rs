//! `queue apply` where the accounts could not be read.

use toolbox_cli::Exit;
use toolbox_core::features::{Guard, Refusal};
use toolbox_state::Snapshot;
use toolbox_state::probes::{FailedProbes, Probe};

use super::super::checked;
use super::{Reads, lock, refused_json, restore};

#[test]
fn unread_accounts_stop_the_run_by_name_without_asking_for_the_locks() {
    let reads = Reads::default();
    let mut system = Snapshot::default();
    system.insert(FailedProbes::new([Probe::Accounts]));

    let refusal = checked(restore(&lock(), &system).unwrap(), &system, &reads).unwrap_err();

    assert_eq!(
        refusal,
        Refusal::GuardsWaiting {
            guard: Guard::Users
        }
    );
    assert_eq!(reads.asked_locks.get(), 0);

    let (exit, said) = refused_json(refusal);
    assert_eq!(exit, Exit::Unavailable);
    assert!(
        said.contains("accounts of this system could not be read"),
        "{said}"
    );
}
