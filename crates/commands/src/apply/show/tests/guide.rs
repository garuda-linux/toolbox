use toolbox_plan::protocol::Mode;

use super::{PLAIN, run_in};

/// The guide quotes how a run and a run of the helper's test mode close.
#[test]
fn the_guide_quotes_each_closing_line() {
    let guide = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/src/cli.md"),
    )
    .unwrap();

    for mode in [Mode::Run, Mode::DryRun] {
        let closing = format!("◆ {} · ", run_in(PLAIN, mode).done);
        assert!(guide.contains(&closing), "{closing}");
    }
}
