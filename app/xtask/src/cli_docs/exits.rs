//! The exit code table of `docs/src/cli.md`, checked against [`Exit`],
//! as the guide writes it by hand.

#[cfg(test)]
mod tests;

use toolbox_cli::Exit;
use toolbox_plan::VariantArray as _;

pub const GUIDE: &str = "docs/src/cli.md";

const HEADING: &str = "### Exit codes";

/// One line per row of the guide's table that differs from [`Exit`].
pub fn drift(guide: &str) -> Vec<String> {
    let listed = rows(guide);
    let given: Vec<(u8, &str)> = Exit::VARIANTS
        .iter()
        .map(|exit| (exit.code(), exit.reason()))
        .collect();

    let lacking = given
        .iter()
        .filter(|&&(code, reason)| !listed.contains(&(code, reason)))
        .map(|(code, reason)| format!("{GUIDE} lacks exit code {code} `{reason}`"));

    let unknown = listed
        .iter()
        .filter(|row| !given.contains(row))
        .map(|(code, reason)| {
            format!("{GUIDE} lists exit code {code} `{reason}`, which the command line never gives")
        });

    lacking.chain(unknown).collect()
}

/// The code and reason of each row of the table below [`HEADING`]. The
/// header and its rule have no number, so they are left out.
fn rows(guide: &str) -> Vec<(u8, &str)> {
    guide
        .lines()
        .skip_while(|line| line.trim() != HEADING)
        .skip_while(|line| !line.starts_with('|'))
        .take_while(|line| line.starts_with('|'))
        .filter_map(|line| {
            let mut cells = line.split('|').skip(1).map(str::trim);
            let code = cells.next()?.parse().ok()?;
            let reason = cells.next()?.trim_matches('`');
            Some((code, reason))
        })
        .collect()
}
