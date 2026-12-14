/// How to turn an exact value into a whole number of minor units.
///
/// The names and behavior follow Python's `decimal` module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    /// Toward zero: 2.7 → 2, -2.7 → -2 (`ROUND_DOWN`).
    Down,
    /// Away from zero: 2.1 → 3, -2.1 → -3 (`ROUND_UP`).
    Up,
    /// Toward negative infinity: 2.7 → 2, -2.1 → -3 (`ROUND_FLOOR`).
    Floor,
    /// Toward positive infinity: 2.1 → 3, -2.7 → -2 (`ROUND_CEILING`).
    Ceiling,
    /// Nearest; ties away from zero: 2.5 → 3, -2.5 → -3 (`ROUND_HALF_UP`).
    HalfUp,
    /// Nearest; ties toward zero: 2.5 → 2, -2.5 → -2 (`ROUND_HALF_DOWN`).
    HalfDown,
    /// Nearest; ties to the even neighbor: 2.5 → 2, 3.5 → 4 (`ROUND_HALF_EVEN`).
    HalfEven,
}
