#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyError {
    UnknownCurrency,
    CurrencyMismatch,
    Overflow,
    InvalidFormat,
    TooManyDecimals,
    DivisionByZero,
}
