//! "Did you mean": the known name closest to one the system lacks.

#[cfg(test)]
mod tests;

use strsim::osa_distance;

/// Units are often typed without their suffix.
const SERVICE: &str = ".service";

/// What follows the last dot is a suffix, a unit's type or a locale's
/// charset, which buys a name no more edits.
const SUFFIX: char = '.';

const MAX_EDITS: usize = 3;

/// The name among `candidates` closest to `wanted`, ignoring case and a
/// missing `.service`, when it is close enough to be a typo. How close
/// counts by the name without its suffix.
fn suggest<'a, I>(wanted: &str, candidates: I) -> Option<&'a str>
where
    I: IntoIterator<Item = &'a str>,
{
    let wanted = wanted.to_lowercase();
    let stem = wanted.strip_suffix(SERVICE).unwrap_or(&wanted);
    let length = wanted
        .rsplit_once(SUFFIX)
        .map_or(wanted.as_str(), |(name, _suffix)| name)
        .chars()
        .count();

    let allowed = (length / 3).clamp(1, MAX_EDITS);

    candidates
        .into_iter()
        .map(|candidate| (edits(&wanted, stem, candidate), candidate))
        .filter(|(edits, _)| *edits <= allowed && *edits < length)
        .min_by_key(|(edits, _)| *edits)
        .map(|(_, candidate)| candidate)
}

pub fn did_you_mean<'a, I>(wanted: &str, candidates: I) -> Option<String>
where
    I: IntoIterator<Item = &'a str>,
{
    suggest(wanted, candidates)
        .filter(|found| *found != wanted)
        .map(|found| format!("did you mean `{found}`?"))
}

/// Optimal string alignment counts two swapped neighbours, the commonest
/// typo, as one edit. A unit is also compared without `.service`, on both
/// sides, as the threshold is the stem's.
fn edits(wanted: &str, stem: &str, candidate: &str) -> usize {
    let candidate = candidate.to_lowercase();
    let full = osa_distance(wanted, &candidate);

    candidate
        .strip_suffix(SERVICE)
        .map_or(full, |candidate_stem| {
            full.min(osa_distance(stem, candidate_stem))
        })
}
