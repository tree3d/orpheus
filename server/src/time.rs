//! Musical time as exact fractions of a quarter note, so bar arithmetic can't drift.

use num_rational::Ratio;
use serde::{Deserialize, Deserializer, Serializer, de::Error};

pub type Q = Ratio<i64>;

/// Finest grid we accept: 1/96 of a quarter covers 64ths, triplets and triplet 32nds.
pub const FINEST: i64 = 96;

pub const fn q(n: i64, d: i64) -> Q {
    Ratio::new_raw(n, d)
}

pub fn whole(n: i64) -> Q {
    Ratio::from_integer(n)
}

pub fn to_f64(value: Q) -> f64 {
    *value.numer() as f64 / *value.denom() as f64
}

/// The largest multiple of `step` that is not after `value`.
pub fn floor_to(value: Q, step: Q) -> Q {
    (value / step).floor() * step
}

pub fn parse(text: &str) -> Option<Q> {
    let (n, d) = text.split_once('/').unwrap_or((text, "1"));
    let (n, d): (i64, i64) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
    ((1..=FINEST * 4).contains(&d) && n.abs() < 1_000_000).then(|| Ratio::new(n, d))
}

/// Serde support: fractions travel as strings such as `"3/2"`.
pub fn serialize<S: Serializer>(value: &Q, s: S) -> Result<S::Ok, S::Error> {
    s.collect_str(value)
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Q, D::Error> {
    let text = String::deserialize(d)?;
    parse(&text).ok_or_else(|| D::Error::custom(format!("\"{text}\" is not a fraction")))
}
