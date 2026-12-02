use super::{Inhibit, inhibit};

/// `block` holds a shutdown back until the lock goes, `delay` would only
/// slow it down.
#[test]
fn an_apply_blocks_shutdown_and_sleep() {
    assert_eq!(
        inhibit("Installing updates"),
        Inhibit {
            what: "shutdown:sleep",
            who: "Garuda Toolbox",
            why: "Installing updates",
            mode: "block",
        }
    );
}
