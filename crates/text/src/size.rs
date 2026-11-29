/// The binary units a size is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Bytes,
    KiB,
    MiB,
    GiB,
    TiB,
    PiB,
}

impl Unit {
    const ALL: [Self; 6] = [
        Self::Bytes,
        Self::KiB,
        Self::MiB,
        Self::GiB,
        Self::TiB,
        Self::PiB,
    ];

    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Bytes => "B",
            Self::KiB => "KiB",
            Self::MiB => "MiB",
            Self::GiB => "GiB",
            Self::TiB => "TiB",
            Self::PiB => "PiB",
        }
    }
}

/// `bytes` with one decimal in the largest unit below it: `200.0 GiB`.
pub fn size(bytes: u64) -> String {
    let (number, unit) = size_parts(bytes);
    format!("{number} {}", unit.symbol())
}

/// The number and the unit of [`size`], for a text that writes the
/// decimal mark of its language.
pub fn size_parts(bytes: u64) -> (String, Unit) {
    let mut unit = 0;
    let mut divisor: u128 = 1;
    while u128::from(bytes) >= divisor * 1024 && unit + 1 < Unit::ALL.len() {
        divisor *= 1024;
        unit += 1;
    }

    let name = Unit::ALL.get(unit).copied().unwrap_or(Unit::Bytes);
    if unit == 0 {
        return (bytes.to_string(), name);
    }

    let tenths = (u128::from(bytes) * 10 + divisor / 2) / divisor;
    (format!("{}.{}", tenths / 10, tenths % 10), name)
}
