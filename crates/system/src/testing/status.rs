use crate::Status;

/// `pacdiff -o` as root in the Lima VM.
pub const PACDIFF_O: &str = include_str!("../status/pacdiff/fixtures/lima/pacdiff-o.stdout");

/// Every check answered, and nothing is left to do.
pub const fn quiet() -> Status {
    Status {
        updates: Ok(Vec::new()),
        aur_updates: Ok(Vec::new()),
        merges: Ok(Vec::new()),
        last_update: Ok(None),
        health: Ok(Vec::new()),
    }
}
