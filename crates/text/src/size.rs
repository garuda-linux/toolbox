use strum::VariantArray as _;

/// Bytes in the next unit up.
const UNIT_STEP: u128 = 1024;

/// The binary units a size is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
pub enum Unit {
    #[strum(serialize = "B")]
    Bytes,
    KiB,
    MiB,
    GiB,
    TiB,
    PiB,
}

/// `bytes` in the largest unit that fits, with one decimal from KiB on:
/// `200.0 GiB`.
pub fn size(bytes: u64) -> String {
    let (number, unit) = size_parts(bytes);
    format!("{number} {}", <&str>::from(unit))
}

/// The number and the unit of [`size`], for a text that writes the
/// decimal mark of its language.
pub fn size_parts(bytes: u64) -> (String, Unit) {
    let bytes = u128::from(bytes);
    let mut unit = 0;
    let mut divisor: u128 = 1;
    while bytes >= divisor * UNIT_STEP && unit + 1 < Unit::VARIANTS.len() {
        divisor *= UNIT_STEP;
        unit += 1;
    }

    if unit == 0 {
        return (bytes.to_string(), Unit::Bytes);
    }

    let mut tenths = rounded_tenths(bytes, divisor);
    if tenths >= UNIT_STEP * 10 && unit + 1 < Unit::VARIANTS.len() {
        divisor *= UNIT_STEP;
        unit += 1;
        tenths = rounded_tenths(bytes, divisor);
    }

    let name = Unit::VARIANTS.get(unit).copied().unwrap_or(Unit::Bytes);
    (format!("{}.{}", tenths / 10, tenths % 10), name)
}

const fn rounded_tenths(bytes: u128, divisor: u128) -> u128 {
    (bytes * 10 + divisor / 2) / divisor
}
