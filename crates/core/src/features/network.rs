//! The Network page: what its status shows, the driver list and the plans its
//! buttons start.
//!
//! Blacklisting ([`crate::domains::ModuleBlacklist`]) and the packages the
//! buttons need queue. Loading and unloading a module, starting a service, ping
//! and traceroute are plans that run at once in the Console.

mod drivers;
mod status;
#[cfg(test)]
mod tests;
mod tools;

pub(crate) use drivers::recheck_blacklist;
pub use drivers::{
    BlacklistAction, DriverDetail, DriverFilter, DriverRow, DriverState, Refusal, SwitchRefusal,
    driver_kind, driver_rows, plan_load, plan_switch, plan_unload, queue_blacklist,
    set_blacklisted, switches_drivers, visible,
};
pub use status::{
    NetworkUnit, ServiceRow, ServiceState, flight_mode, plan_start, radio_summary, service_rows,
};
pub use tools::{
    HOTSPOT_PACKAGE, HOTSPOT_PROGRAM, PCIUTILS_PACKAGE, PackageState, TRACEROUTE_PACKAGE,
    package_state, plan_ping, plan_traceroute,
};
