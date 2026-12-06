//! "Did you mean": the known name closest to one the system lacks.

#[cfg(test)]
mod tests;

use strsim::osa_distance;

/// Units are often typed without their suffix.
const SERVICE: &str = ".service";

const MAX_EDITS: usize = 3;

/// The name among `candidates` closest to `wanted`, ignoring case and a
/// missing `.service`, when it is close enough to be a typo.
pub fn suggest<'a, I>(wanted: &str, candidates: I) -> Option<&'a str>
where
    I: IntoIterator<Item = &'a str>,
{
    let wanted = wanted.to_lowercase();
    let length = wanted.chars().count();
    let allowed = (length / 4).clamp(1, MAX_EDITS);

    candidates
        .into_iter()
        .map(|candidate| (edits(&wanted, candidate), candidate))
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
/// typo, as one edit.
fn edits(wanted: &str, candidate: &str) -> usize {
    let candidate = candidate.to_lowercase();
    let full = osa_distance(wanted, &candidate);

    match candidate.strip_suffix(SERVICE) {
        Some(stem) if !wanted.ends_with(SERVICE) => full.min(osa_distance(wanted, stem)),
        _ => full,
    }
}
