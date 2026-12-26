//! Running plan steps: each command in a pseudo-terminal, output streamed
//! as protocol events, answers and cancel taken from the caller. The root
//! helper runs root steps with it, the app runs user steps with it, so both
//! behave the same in the Console.

mod apply;
mod aur;
mod builtin;
mod capture;
mod check;
mod config_file;
mod environment;
mod feed;
mod located;
mod merge;
mod pty_runner;
mod rebuild;
mod repair;
mod report;
mod sdboot;
mod secure;
#[cfg(test)]
mod test_support;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use apply::{
    BuiltinRunner, EventSink, Procedure, RunBuiltin, Runner, apply, apply_gated, step_span,
};
pub use aur::build::remove_installed;
pub use aur::route::{Route, RouteProblemError, home_below, route, route_user_id};
pub use capture::{CaptureError, Captured, Exited, Policy, capture, run_captured};
pub use config_file::{
    ConfigRead, Found, MAX_FOLDER_FILES, ReadError, inspect, read_config_file, read_real,
};
pub use located::{Build, editor as locate_editor, program as locate_program};
pub use merge::is_fetchable;
pub use pty_runner::{Environment, PtyRunner, QueryError, QueryKind, Stops};
pub use repair::{DiskError, PreflightError, preflight};
pub use sdboot::{SdBootError, sdboot_menu};
/// For the helper, which links no crate of the workspace but plan and exec.
pub use toolbox_fs::read_capped_secret;
