use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, DkmsBuild};
use toolbox_core::testing::features::kernels::{dkms, system};

use super::super::build;

/// `linux-zen` is known but not installed, as `kernels headers` of it.
#[test]
fn a_build_for_a_kernel_that_is_not_installed_is_unknown() {
    let args = DkmsBuild {
        kernel: Some("linux-zen".parse().unwrap()),
        confirm: Confirm::default(),
    };

    let refused = build(&args, &dkms(), &system()).unwrap_err();

    assert_eq!(refused.exit(), Exit::Unavailable);
    assert_eq!(
        refused.message(),
        "linux-zen is not installed, see `kernels list`"
    );
}
