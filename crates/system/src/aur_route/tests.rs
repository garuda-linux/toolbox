use std::io;

use rustix::io::Errno;
use toolbox_exec::RouteProblemError;
use toolbox_state::aur::{AurRoute, RouteKind};

use super::{RouteSource, SystemRoute, probe_route};

struct Answer(Result<(), fn() -> RouteProblemError>);

impl RouteSource for Answer {
    fn route(&self) -> Result<(), RouteProblemError> {
        self.0.map_err(|problem| problem())
    }
}

fn refused_as(problem: fn() -> RouteProblemError) -> RouteKind {
    match probe_route(&Answer(Err(problem))) {
        AurRoute::Refused(kind) => kind,
        AurRoute::Accepted => panic!("the route should be refused"),
    }
}

#[test]
fn an_accepted_route_is_the_accepted_part() {
    assert_eq!(probe_route(&Answer(Ok(()))), AurRoute::Accepted);
}

#[test]
fn each_problem_names_the_kind_a_text_tells_apart() {
    assert_eq!(
        refused_as(|| RouteProblemError::NoAccount(1000)),
        RouteKind::NoAccount
    );
    assert_eq!(
        refused_as(|| RouteProblemError::Home {
            home: "/home/ada".to_owned(),
            error: missing(),
        }),
        RouteKind::Linked
    );
    assert_eq!(
        refused_as(|| RouteProblemError::Folder {
            name: "garuda-toolbox".to_owned(),
            error: missing(),
        }),
        RouteKind::Linked
    );
    assert_eq!(
        refused_as(|| RouteProblemError::Shared("/home/ada/.cache".to_owned())),
        RouteKind::Shared
    );
    assert_eq!(
        refused_as(|| RouteProblemError::Foreign("/home/ada".to_owned())),
        RouteKind::Other
    );
}

#[test]
fn a_folder_that_cannot_be_examined_is_no_link() {
    assert_eq!(
        refused_as(|| RouteProblemError::Home {
            home: "/home/ada".to_owned(),
            error: io::Error::from(io::ErrorKind::PermissionDenied),
        }),
        RouteKind::Other
    );
    assert_eq!(
        refused_as(|| RouteProblemError::Cache(errno(Errno::IO))),
        RouteKind::Other
    );
    assert_eq!(
        refused_as(|| RouteProblemError::Folder {
            name: "aur-built".to_owned(),
            error: errno(Errno::IO),
        }),
        RouteKind::Other
    );
}

#[test]
fn a_link_or_no_folder_on_the_way_is_linked() {
    assert_eq!(
        refused_as(|| RouteProblemError::Cache(errno(Errno::LOOP))),
        RouteKind::Linked
    );
    assert_eq!(
        refused_as(|| RouteProblemError::Folder {
            name: "aur-built".to_owned(),
            error: errno(Errno::NOTDIR),
        }),
        RouteKind::Linked
    );
}

fn errno(errno: Errno) -> io::Error {
    io::Error::from_raw_os_error(errno.raw_os_error())
}

fn missing() -> io::Error {
    errno(Errno::NOENT)
}

/// Fails before any file is read, so the root needs no passwd.
#[test]
fn an_app_run_by_root_has_no_account_on_the_route() {
    let source = SystemRoute {
        root: "/nowhere".into(),
        uid: 0,
    };

    assert!(matches!(
        source.route(),
        Err(RouteProblemError::NoAccount(0))
    ));
}
